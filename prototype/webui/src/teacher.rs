//! Teacher: how much of the chart you're given, phrase by phrase, by quickRS's own rules (`qrs_analysis::dyndiff`).
//! With Auto on, a phrase played clean gets more notes and one played badly twice gets fewer; in a loop, clean
//! passes bring the speed up first, and at full speed the notes. It belongs to the guitar's thread (`Ear`), which
//! tells it where the song is and what the scorer made of it.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use qrs_analysis::Judgement;
use qrs_analysis::detect::{IN_FLIGHT, LATE, NoteGroup};
use qrs_analysis::dyndiff::{Dd, Next, Pass, Saved};
use qrs_formats::{Arrangement, Ladder};
use qrs_library::Config;
use qrs_library::paths::{JsonFile, read_json_file, write_atomic};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// While the song plays, new levels show only on phrases starting at least this far ahead (chart seconds)...
const LEAD: f64 = 2.0;
/// ...or this far, for a loop's own step: it's made in the lead-in, which is shorter.
const LEAD_LOOP: f64 = 0.5;
/// A phrase entered within this of its start is played from its start.
const ENTER: f64 = 0.3;
/// Below this speed a clean phrase proves nothing about it at tempo: passes don't move the levels. A loop that's
/// given more notes goes back to it to learn them.
pub const LEVEL_SPEED: f64 = 0.85;
/// config.json, as quickRS keeps Auto.
const AUTO: [&str; 3] = ["dd_auto", "auto_level", "speed_ladder"];

/// What the page asks for. `phrase` is the one it was looking at.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(tag = "what", rename_all = "lowercase")]
pub enum Ask {
    /// This phrase a step harder or easier.
    Up {
        phrase: usize,
    },
    Down {
        phrase: usize,
    },
    /// Keep it where it is, or let it go again.
    Lock {
        phrase: usize,
    },
    /// The whole song a step.
    Harder,
    Easier,
    Auto,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PhraseView {
    pub level: i32,
    /// The level it has on the tab now, while a change waits for its next turn.
    pub shown: i32,
    pub locked: bool,
    pub mastered: bool,
    /// What moves it next.
    pub next: &'static str,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TeacherView {
    pub auto: bool,
    /// The song's level, 0..1; None for a chart with one level.
    pub level: Option<f64>,
    pub phrases: Vec<PhraseView>,
}

// -- a loop's steps ------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Speed(f64),
    More,
    Fewer,
    Stay,
}

/// A loop's passes: two clean ones step it up, rough ones back (`Ladder` in quickRS's player/progress.rs).
#[derive(Clone, Copy, Debug, Default)]
struct Loop {
    /// Where it started: it never goes slower than that.
    from: Option<f64>,
    clean: u32,
    rough: u32,
    shaky: u32,
    /// Steps up in notes that rough passes take back before the speed.
    levels: u32,
}

impl Loop {
    const CLEAN: f64 = 0.9;
    const SHAKY: f64 = 0.8;
    const ROUGH: f64 = 0.6;
    const STEP: f64 = 0.05;

    fn pass(&mut self, speed: f64, acc: f64) -> Step {
        let snap = |v: f64| ((v / Self::STEP).round() * Self::STEP * 100.0).round() / 100.0;
        let from = *self.from.get_or_insert(speed);
        if acc >= Self::CLEAN {
            (self.rough, self.shaky) = (0, 0);
            self.clean += 1;
            if self.clean < 2 {
                return Step::Stay;
            }
            self.clean = 0;
            return if speed < 1.0 - 1e-6 {
                Step::Speed(snap(speed + Self::STEP).min(1.0))
            } else {
                Step::More
            };
        }
        self.clean = 0;
        self.shaky = if acc < Self::SHAKY { self.shaky + 1 } else { 0 };
        self.rough = if acc < Self::ROUGH { self.rough + 1 } else { 0 };
        if self.rough < 2 && self.shaky < 3 {
            return Step::Stay;
        }
        (self.rough, self.shaky) = (0, 0);
        if self.levels > 0 {
            self.levels -= 1;
            Step::Fewer
        } else if speed > from + 1e-6 {
            Step::Speed(snap(speed - Self::STEP).max(from))
        } else {
            Step::Stay
        }
    }
}

// -- the teacher ---------------------------------------------------------------------------------------------------

/// The tab with other levels from `seam` (chart time) on.
pub struct Retab {
    pub arr: Arc<Arrangement>,
    pub seam: f64,
}

pub struct Teacher {
    /// No phrases for a chart with one level.
    ladder: Ladder,
    base: Arc<Arrangement>,
    dd: Dd,
    /// The level each phrase has on the tab.
    shown: Vec<i32>,
    /// The levels changed: the phrases ahead are to follow.
    follow: bool,
    /// The phrase being played from its start, and those played whose last notes aren't judged yet.
    through: Option<usize>,
    waiting: Vec<usize>,
    was: Option<(usize, f64)>,
    loops: HashMap<(i64, i64), Loop>,
    /// A loop's new speed, for its next turn (from this speed).
    speed: Option<(f64, f64)>,
    /// The loop pass going on was started before the last step: it says nothing about it.
    settling: bool,
    /// progress.json and the part's key in it; None: not kept.
    file: Option<(PathBuf, String)>,
    kept: Saved,
}

fn auto_on(c: &Config) -> bool {
    c.bool(AUTO[0], false) && c.bool(AUTO[1], true) && c.bool(AUTO[2], true)
}

pub fn keep_auto(c: &mut Config, on: bool) -> std::io::Result<()> {
    for k in AUTO {
        c.set(k, on);
    }
    c.save()
}

fn load(file: &(PathBuf, String)) -> Option<Saved> {
    let JsonFile::Object(all) = read_json_file(&file.0) else {
        return None;
    };
    let e = all.get("dd")?.get(&file.1)?;
    let ints = |k: &str| -> Option<Vec<i64>> { e.get(k)?.as_array()?.iter().map(Value::as_i64).collect() };
    let levels = |k| Some(ints(k)?.into_iter().map(|v| v as i32).collect());
    let places = |k| {
        let v = ints(k).unwrap_or_default().into_iter();
        v.filter_map(|v| usize::try_from(v).ok()).collect()
    };
    Some(Saved {
        tops: levels("tops")?,
        levels: levels("levels")?,
        locked: places("locked"),
        mastered: places("mastered"),
    })
}

/// As quickRS's own progress.json; one that's there but can't be read is never saved over.
fn store(file: &(PathBuf, String), s: &Saved, level: f64) -> std::io::Result<()> {
    let mut all = match read_json_file(&file.0) {
        JsonFile::Object(m) => m,
        JsonFile::Unreadable(e) => return Err(std::io::Error::other(e.to_string())),
        _ => Map::new(),
    };
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let dd = all.entry("dd").or_insert_with(|| json!({}));
    if !dd.is_object() {
        *dd = json!({});
    }
    dd[&file.1] = json!({"tops": s.tops, "levels": s.levels, "locked": s.locked, "mastered": s.mastered,
        "level": (level * 1000.0).round() / 1000.0, "at": at});
    write_atomic(&file.0, &Value::Object(all).to_string())
}

impl Teacher {
    /// `base`: the part with every note. The levels are the ones kept in `file`, else every note (or as config.json's
    /// `dd_start` has it).
    pub fn new(
        base: Arrangement,
        ladder: Option<Ladder>,
        file: Option<(PathBuf, String)>,
        config: &Config,
    ) -> Teacher {
        let ladder = ladder.unwrap_or_default();
        let mut dd = Dd::new(&ladder);
        let saved = file.as_ref().and_then(load);
        if dd.in_play() && !saved.is_some_and(|s| dd.restore(&s)) {
            match config.str("dd_start", "full").as_str() {
                "easy" => dd.start(&ladder.levels_hero(0)),
                "medium" | "auto" => dd.start(&ladder.levels_hero(1)),
                _ => {}
            }
        }
        dd.auto = auto_on(config);
        Teacher {
            shown: dd.levels(),
            kept: dd.save(),
            base: Arc::new(base),
            ladder,
            dd,
            follow: false,
            through: None,
            waiting: Vec::new(),
            was: None,
            loops: HashMap::new(),
            speed: None,
            settling: false,
            file,
        }
    }

    pub fn auto(&self) -> bool {
        self.dd.auto
    }

    /// The part with its levels as they show.
    pub fn arrangement(&self) -> Arc<Arrangement> {
        if self.dd.in_play() {
            Arc::new(self.ladder.arrangement(&self.base, &self.shown))
        } else {
            self.base.clone()
        }
    }

    /// Where each phrase starts and its top level; empty for a chart with one level.
    pub fn phrases(&self) -> Vec<(f64, i32)> {
        if !self.dd.in_play() {
            return Vec::new();
        }
        self.ladder.phrases.iter().map(|p| (p.start, p.top)).collect()
    }

    /// Whether every note shows.
    pub fn full(&self) -> bool {
        self.ladder
            .phrases
            .iter()
            .zip(&self.shown)
            .all(|(p, &l)| l >= p.top)
    }

    pub fn view(&self) -> TeacherView {
        let phrases = if self.dd.in_play() { self.dd.phrases() } else { 0 };
        TeacherView {
            auto: self.dd.auto,
            level: (phrases > 0).then(|| self.ladder.fraction(&self.dd.levels())),
            phrases: (0..phrases)
                .map(|i| PhraseView {
                    level: self.dd.level(i),
                    shown: self.shown[i],
                    locked: self.dd.locked(i),
                    mastered: self.dd.group(i).is_some_and(|g| g.mastered),
                    next: match self.dd.next(i) {
                        Next::OneLevel => "one",
                        Next::Locked => "locked",
                        Next::Mastered => "mastered",
                        Next::Top => "top",
                        Next::ByHand => "hand",
                        Next::Clean { easing: true, .. } => "easing",
                        Next::Clean { more: 1, .. } => "clean",
                        Next::Clean { .. } => "clean2",
                    },
                })
                .collect(),
        }
    }

    pub fn ask(&mut self, ask: Ask) {
        self.follow |= match ask {
            Ask::Up { phrase } => self.dd.nudge(phrase, 1).moved(),
            Ask::Down { phrase } => self.dd.nudge(phrase, -1).moved(),
            Ask::Lock { phrase } => {
                self.dd.lock(phrase, !self.dd.locked(phrase));
                false
            }
            Ask::Harder => self.dd.nudge_all(1),
            Ask::Easier => self.dd.nudge_all(-1),
            Ask::Auto => {
                self.dd.auto = !self.dd.auto;
                self.loops.clear();
                (self.speed, self.settling) = (None, false);
                false
            }
        };
    }

    /// The song jumped to `t`, or a loop turned: the phrases from there on take their levels.
    pub fn jumped(&mut self, t: f64) -> Option<Retab> {
        (self.through, self.was) = (None, None);
        self.waiting.clear();
        self.retab(self.ladder.at_time(t)?)
    }

    /// Levels changed since the last look: on the tab from the phrase at `t` when the song is still, from the first
    /// one far enough ahead when it plays.
    pub fn follow(&mut self, t: f64, playing: bool) -> Option<Retab> {
        if !std::mem::take(&mut self.follow) {
            return None;
        }
        let from = if playing {
            self.ladder.phrases.iter().position(|p| p.start >= t + LEAD)?
        } else {
            self.ladder.at_time(t)?
        };
        self.retab(from)
    }

    fn retab(&mut self, from: usize) -> Option<Retab> {
        let want = self.dd.levels();
        let from = (from..want.len()).find(|&i| want[i] != self.shown[i])?;
        self.shown[from..].copy_from_slice(&want[from..]);
        Some(Retab {
            arr: self.arrangement(),
            seam: self.window(from).0,
        })
    }

    /// Phrase `i` as the ladder cuts the chart: the first reaches back to the start, the last on to the end.
    fn window(&self, i: usize) -> (f64, f64) {
        let p = &self.ladder.phrases;
        let lo = if i == 0 { f64::NEG_INFINITY } else { p[i].start };
        (lo, p.get(i + 1).map_or(f64::INFINITY, |n| n.start))
    }

    /// The song plays on at `t`: each phrase played from its start to its end is a pass, once its notes are judged.
    /// `counts`: passes count now.
    pub fn play(&mut self, t: f64, groups: &[NoteGroup], counts: bool) {
        let Some(i) = self.ladder.at_time(t) else { return };
        match self.was.replace((i, t)) {
            Some((before, at)) if (at - 0.3..=at + 1.0).contains(&t) => {
                if before != i {
                    if self.through == Some(before) && before + 1 == i {
                        self.waiting.push(before);
                    }
                    self.through = Some(i);
                }
            }
            _ => {
                self.waiting.clear();
                let first = groups.first().map_or(0.0, |g| g.t);
                let from_start = t <= self.ladder.phrases[i].start + ENTER || (i == 0 && t <= first);
                self.through = from_start.then_some(i);
            }
        }
        if !counts {
            self.waiting.clear();
            self.through = None;
            return;
        }
        while let Some(&k) = self.waiting.first() {
            if t < self.window(k).1 + LATE + IN_FLIGHT + 0.05 {
                break;
            }
            self.waiting.remove(0);
            self.judge(k, groups);
        }
    }

    /// Played to the song's end, everything judged.
    pub fn end(&mut self, groups: &[NoteGroup], counts: bool) {
        let mut due = std::mem::take(&mut self.waiting);
        // (a phrase that isn't the last was left by a jump)
        due.extend(self.through.take().filter(|i| i + 1 == self.ladder.phrases.len()));
        self.was = None;
        if counts {
            for k in due {
                self.judge(k, groups);
            }
        }
    }

    fn judge(&mut self, i: usize, groups: &[NoteGroup]) {
        let (lo, hi) = self.window(i);
        let mut pass = Pass::default();
        for g in groups.iter().filter(|g| g.t >= lo && g.t < hi) {
            pass.total += 1;
            match g.state {
                Some(Judgement::Hit) => pass.hit += 1,
                Some(Judgement::Late | Judgement::Early) => pass.off += 1,
                _ => {}
            }
        }
        self.follow |= self.dd.pass(i, self.shown[i], pass).moved();
    }

    // -- loops, with Auto on --

    /// Another loop, or none.
    pub fn new_loop(&mut self) {
        (self.speed, self.settling) = (None, false);
    }

    /// A pass of `range` came to `acc`. Its last notes are judged a little after the turn, so the song is at `t`
    /// again by now, at `speed`. Returns words for the page, what's new on the tab, and a speed to go to now.
    pub fn loop_pass(
        &mut self,
        range: (f64, f64),
        speed: f64,
        acc: f64,
        t: f64,
    ) -> Option<(String, Option<Retab>, Option<f64>)> {
        if !self.dd.auto || std::mem::take(&mut self.settling) {
            return None;
        }
        let ms = |v: f64| (v * 1000.0).round() as i64;
        let pc = |v: f64| (v * 100.0).round();
        let entry = self.loops.entry((ms(range.0), ms(range.1))).or_default();
        let step = entry.pass(speed, acc);
        let looped = self.looped(range);
        let (says, to) = match step {
            Step::Stay => return None,
            Step::Speed(v) if v > speed => (format!("Two clean passes: speed up to {}%", pc(v)), Some(v)),
            Step::Speed(v) => (format!("Rough passes: back to {}% speed", pc(v)), Some(v)),
            Step::More => {
                if !self.dd.raise(&looped) {
                    return None;
                }
                let entry = self.loops.entry((ms(range.0), ms(range.1))).or_default();
                entry.levels += 1;
                entry.from = Some(entry.from.map_or(LEVEL_SPEED, |f| f.min(LEVEL_SPEED)));
                let back = (speed > LEVEL_SPEED + 1e-6).then_some(LEVEL_SPEED);
                (
                    match back {
                        Some(v) => format!("Two clean passes: more notes, at {}% speed to learn them", pc(v)),
                        None => "Two clean passes: more notes".into(),
                    },
                    back,
                )
            }
            Step::Fewer => {
                if !self.dd.lower(&looped) {
                    return None;
                }
                ("Rough passes: fewer notes again".into(), None)
            }
        };
        // in the lead-in it can still change this time round; else it waits for the next turn
        if t <= range.0 - LEAD_LOOP {
            let tab = self
                .ladder
                .phrases
                .iter()
                .rposition(|p| p.start <= range.0 + 1e-3)
                .filter(|&i| self.window(i).0 > t || !self.dd.in_play())
                .and_then(|i| self.retab(i));
            self.settling = tab.is_none() && !matches!(step, Step::Speed(_));
            return Some((says, tab, to));
        }
        self.speed = to.map(|v| (speed, v));
        self.settling = true;
        Some((says, None, None))
    }

    /// The loop turned at `speed`: the speed it goes on at, when a step waited for this.
    pub fn turned(&mut self, speed: f64) -> Option<f64> {
        let (from, to) = self.speed.take()?;
        ((from - speed).abs() < 1e-6).then_some(to)
    }

    /// The phrases whose middle is in the loop, else the one its own middle is in.
    fn looped(&self, (a, b): (f64, f64)) -> Vec<usize> {
        let p = &self.ladder.phrases;
        let end = |i: usize| p.get(i + 1).map_or(p[i].end.max(p[i].start), |n| n.start);
        let inside: Vec<usize> = (0..p.len())
            .filter(|&i| (a..b).contains(&((p[i].start + end(i)) / 2.0)))
            .collect();
        if inside.is_empty() {
            self.ladder.at_time((a + b) / 2.0).into_iter().collect()
        } else {
            inside
        }
    }

    /// Keeps the levels, if they changed.
    pub fn save(&mut self) -> std::io::Result<()> {
        let now = self.dd.save();
        if now == self.kept || !self.dd.in_play() {
            return Ok(());
        }
        self.kept = now;
        match &self.file {
            Some(f) => store(f, &self.kept, self.ladder.fraction(&self.dd.levels())),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart;

    /// The test song: twelve phrases of 16 s (0, 16, 32 ...), three levels each.
    fn teacher(auto: bool) -> Teacher {
        let arr = chart::test_song();
        let ladder = chart::test_ladder(&arr);
        let mut c = Config::load(std::env::temp_dir().join("qrs-webui-no-such-config.json"));
        c.set("dd_auto", auto);
        c.set("dd_start", "easy");
        Teacher::new(arr, Some(ladder), None, &c)
    }

    /// The tab's groups, every one judged so.
    fn played(t: &Teacher, how: Judgement) -> Vec<NoteGroup> {
        let mut g = qrs_analysis::detect::build_groups(&t.arrangement());
        g.iter_mut().for_each(|g| g.state = Some(how));
        g
    }

    fn play(t: &mut Teacher, from: f64, to: f64, how: Judgement) -> Vec<Retab> {
        let mut out = Vec::new();
        let mut at = from;
        while at < to {
            let groups = played(t, how);
            t.play(at, &groups, true);
            out.extend(t.follow(at, true));
            at += 0.1;
        }
        out
    }

    #[test]
    fn a_phrase_played_clean_gets_more_notes_next_time() {
        let mut t = teacher(true);
        assert!(!t.full());
        t.jumped(0.0);
        assert!(play(&mut t, 0.0, 17.0, Judgement::Hit).is_empty());
        let v = t.view();
        // its own two steps up (32 notes, all hit); the phrases after it are other phrases
        assert_eq!((v.phrases[0].level, v.phrases[0].shown), (2, 0));
        assert_eq!(v.phrases[1].level, 0);
        // and it shows once the song is back there
        let tab = t.jumped(0.0).expect("a new tab");
        assert_eq!(tab.seam, f64::NEG_INFINITY);
        assert_eq!(tab.arr.notes.iter().filter(|n| n.time < 15.9).count(), 32);
        assert_eq!(t.view().phrases[0].shown, 2);
    }

    #[test]
    fn by_hand_nothing_moves_by_itself_and_a_step_waits_for_a_phrase_ahead() {
        let mut t = teacher(false);
        t.jumped(0.0);
        play(&mut t, 0.0, 17.0, Judgement::Hit);
        assert_eq!(t.view().phrases[0].level, 0);
        t.ask(Ask::Harder);
        let tab = t.follow(31.0, true).expect("a new tab");
        assert_eq!(tab.seam, 48.0, "the phrase at 32 is too near");
        assert_eq!(t.view().phrases[2].shown, 0);
        // stopped, the phrase you're in changes at once
        t.ask(Ask::Up { phrase: 1 });
        assert_eq!(t.follow(20.0, false).expect("a new tab").seam, 16.0);
        assert_eq!(t.view().phrases[1].shown, 2);
        assert!(t.follow(20.0, false).is_none());
    }

    #[test]
    fn a_jump_into_a_phrase_isnt_a_pass_of_it() {
        let mut t = teacher(true);
        t.jumped(5.0);
        play(&mut t, 5.0, 33.0, Judgement::Hit);
        let v = t.view();
        assert_eq!((v.phrases[0].level, v.phrases[1].level), (0, 2));
        // the last phrase is judged at the song's end
        t.jumped(176.0);
        play(&mut t, 176.0, 191.9, Judgement::Hit);
        let groups = played(&t, Judgement::Hit);
        t.end(&groups, true);
        assert_eq!(t.view().phrases[11].level, 2);
    }

    #[test]
    fn a_loop_speeds_up_then_gets_more_notes_and_rough_passes_take_them_back() {
        let mut t = teacher(true);
        let range = (16.0, 32.0);
        assert!(t.loop_pass(range, 0.95, 1.0, 15.0).is_none());
        let (_, tab, to) = t.loop_pass(range, 0.95, 0.95, 15.0).unwrap();
        assert!(tab.is_none());
        assert_eq!(to, Some(1.0));
        assert!(t.loop_pass(range, 1.0, 1.0, 15.0).is_none());
        let (_, tab, to) = t.loop_pass(range, 1.0, 1.0, 15.0).unwrap();
        assert_eq!((tab.expect("more notes").seam, to), (16.0, Some(LEVEL_SPEED)));
        assert!(t.loop_pass(range, 0.85, 0.3, 15.0).is_none());
        let (_, tab, to) = t.loop_pass(range, 0.85, 0.3, 15.0).unwrap();
        assert!(tab.is_some() && to.is_none());
        assert_eq!(t.view().phrases[1].level, 0);
    }

    #[test]
    fn with_no_lead_in_a_loops_step_waits_for_its_turn() {
        let mut t = teacher(true);
        let range = (16.0, 32.0);
        t.loop_pass(range, 0.7, 1.0, 16.6);
        let (_, tab, to) = t.loop_pass(range, 0.7, 1.0, 16.6).unwrap();
        assert!(tab.is_none() && to.is_none());
        assert_eq!(t.turned(0.7), Some(0.75));
        assert_eq!(t.turned(0.7), None);
        // the pass that was going on doesn't count toward the next step
        assert!(t.loop_pass(range, 0.75, 1.0, 16.6).is_none());
        assert!(t.loop_pass(range, 0.75, 1.0, 16.6).is_none());
        assert!(t.loop_pass(range, 0.75, 1.0, 16.6).is_some());
        // changed by hand meanwhile: that stands
        assert_eq!(t.turned(0.9), None);
    }

    #[test]
    fn the_levels_are_kept_and_other_songs_are_left_alone() {
        let file = std::env::temp_dir().join(format!("qrs-webui-levels-{}.json", std::process::id()));
        std::fs::write(&file, r#"{"a|Lead": [1], "dd": {"a|Lead": {"tops": [1]}}}"#).unwrap();
        let open = || {
            let arr = chart::test_song();
            let ladder = chart::test_ladder(&arr);
            let c = Config::load(std::env::temp_dir().join("qrs-webui-no-such-config.json"));
            Teacher::new(arr, Some(ladder), Some((file.clone(), "b|Lead".into())), &c)
        };
        let mut t = open();
        assert!(t.full() && !t.auto());
        t.ask(Ask::Down { phrase: 3 });
        t.ask(Ask::Lock { phrase: 4 });
        t.save().unwrap();
        let v = open().view();
        assert_eq!(
            (v.phrases[3].level, v.phrases[3].shown, v.phrases[4].locked),
            (1, 1, true)
        );
        let all: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(
            (&all["a|Lead"], &all["dd"]["a|Lead"]),
            (&json!([1]), &json!({"tops": [1]}))
        );
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn a_chart_with_one_level_has_nothing_to_pick() {
        let c = Config::load(std::env::temp_dir().join("qrs-webui-no-such-config.json"));
        let mut t = Teacher::new(chart::test_song(), None, None, &c);
        assert!(t.full() && t.phrases().is_empty());
        t.ask(Ask::Easier);
        t.ask(Ask::Down { phrase: 0 });
        assert!(t.jumped(0.0).is_none() && t.follow(0.0, false).is_none());
        t.play(1.0, &[], true);
        assert_eq!((t.view().level, t.view().phrases.len()), (None, 0));
    }
}
