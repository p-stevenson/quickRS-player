//! Teacher: how much of the chart you're given, phrase by phrase, by quickRS's own rules (`qrs_analysis::dyndiff`).
//! The player's goal decides what a pass leads to. In a loop: passes of so many percent, so many in a row, then
//! any of faster, more notes and the next part. Playing straight through, a phrase is a pass by itself: one that
//! reaches the target gets more notes, one played badly twice gets fewer. It belongs to the guitar's thread (`Ear`),
//! which tells it where the song is and what the scorer made of it.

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
/// config.json, as quickRS keeps its Auto: here it's the goal's `notes`.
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
    Goal {
        goal: Goal,
    },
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
    /// The song's level, 0..1; None for a chart with one level.
    pub level: Option<f64>,
    pub phrases: Vec<PhraseView>,
    pub goal: Goal,
    /// Passes in a row so far that reached the target, and how often the goal was reached since the song was opened.
    pub streak: u32,
    pub reached: u32,
    /// The loop's last passes: percent, and whether it reached the target then.
    pub passes: Vec<(u32, bool)>,
}

// -- a loop's goal and its steps -----------------------------------------------------------------------------------

/// Passes of `target` percent or better: in a loop `times` in a row, and until then it goes on; one of a phrase
/// played straight through. Everything that's on happens each time it's reached (`speed` and `next` in a loop only).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Goal {
    pub target: u32,
    pub times: u32,
    /// `STEP` faster, up to `TOP_SPEED`.
    pub speed: bool,
    /// More notes in the phrases played, up to every note.
    pub notes: bool,
    /// The loop moves on to the next phrase (or as many bars again).
    pub next: bool,
}

impl Default for Goal {
    fn default() -> Goal {
        Goal {
            target: 85,
            times: 3,
            speed: false,
            notes: false,
            next: true,
        }
    }
}

impl Goal {
    fn kept(c: &Config) -> Goal {
        let Some(v) = c.get(GOAL) else {
            return Goal {
                notes: auto_on(c),
                ..Goal::default()
            };
        };
        let mut goal: Goal = serde_json::from_value(v.clone()).unwrap_or_default();
        // (as build 8 kept it)
        if v.get("then").and_then(Value::as_str) == Some("up") {
            (goal.speed, goal.notes) = (true, true);
        }
        // (build 9 and before had both Auto and a goal)
        goal.notes |= auto_on(c);
        goal.checked()
    }

    fn checked(self) -> Goal {
        Goal {
            target: self.target.clamp(50, 100),
            times: self.times.clamp(1, 6),
            ..self
        }
    }
}

/// config.json: the goal.
const GOAL: &str = "webui_goal";
/// The passes the page shows.
const PASSES: usize = 10;

/// Where a loop's steps started, and its rough passes (as `Ladder` in quickRS's player/progress.rs).
#[derive(Clone, Copy, Debug, Default)]
struct Loop {
    /// It never goes slower than this.
    from: Option<f64>,
    rough: u32,
    shaky: u32,
    /// Steps up in notes that rough passes take back before the speed.
    levels: u32,
}

/// What a loop pass led to.
#[derive(Default)]
pub struct Passed {
    pub says: Option<String>,
    /// What's new on the tab, and a speed to go to now.
    pub tab: Option<Retab>,
    pub speed: Option<f64>,
    /// The loop is to move on.
    pub next: bool,
}

const STEP: f64 = 0.05;
const TOP_SPEED: f64 = 1.3;
fn snap(v: f64) -> f64 {
    ((v / STEP).round() * STEP * 100.0).round() / 100.0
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
    /// The speed the part before started at, when the goal has just moved the loop on.
    came_from: Option<f64>,
    /// A loop's new speed, for its next turn (from this speed).
    speed: Option<(f64, f64)>,
    /// The loop pass going on was started before the last step: it says nothing about it.
    settling: bool,
    goal: Goal,
    streak: u32,
    reached: u32,
    passes: Vec<(u32, bool)>,
    /// How the passes in a row were played: the speed, and note by note.
    how: Option<(f64, bool)>,
    /// progress.json and the part's key in it; None: not kept.
    file: Option<(PathBuf, String)>,
    kept: Saved,
}

fn auto_on(c: &Config) -> bool {
    c.bool(AUTO[0], false) && c.bool(AUTO[1], true) && c.bool(AUTO[2], true)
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
        let mut teacher = Teacher {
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
            came_from: None,
            speed: None,
            settling: false,
            goal: Goal::default(),
            streak: 0,
            reached: 0,
            passes: Vec::new(),
            how: None,
            file,
        };
        teacher.aim(Goal::kept(config));
        teacher
    }

    /// Takes the goal, for loops and phrases alike.
    fn aim(&mut self, goal: Goal) {
        self.goal = goal.checked();
        self.dd.auto = goal.notes;
        // (as it's shown: 84.6% is 85%)
        self.dd.clean = (f64::from(self.goal.target) - 0.5) / 100.0;
    }

    /// Keeps the goal in config.json.
    pub fn keep_choices(&self, c: &mut Config) -> std::io::Result<()> {
        for k in AUTO {
            c.set(k, self.goal.notes);
        }
        c.set(GOAL, json!(self.goal));
        c.save()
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
            goal: self.goal,
            streak: self.streak,
            reached: self.reached,
            passes: self.passes.clone(),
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
            Ask::Goal { goal } => {
                self.aim(goal);
                self.streak = 0;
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

    // -- loops --

    /// Another loop, or none.
    pub fn new_loop(&mut self) {
        (self.speed, self.settling) = (None, false);
        self.streak = 0;
        self.passes.clear();
    }

    /// A pass of `range` came to `acc`. Its last notes are judged a little after the turn, so the song is at `t`
    /// again by now, at `speed`.
    pub fn loop_pass(&mut self, range: (f64, f64), speed: f64, by_note: bool, acc: f64, t: f64) -> Passed {
        let mut out = Passed::default();
        // (as it's shown: 89.6% is 90%)
        let percent = (acc * 100.0).round() as u32;
        let good = percent >= self.goal.target;
        if self.passes.len() == PASSES {
            self.passes.remove(0);
        }
        self.passes.push((percent, good));
        // (passes in a row are all played the same way)
        if self.how.replace((speed, by_note)) != Some((speed, by_note)) {
            self.streak = 0;
        }
        if std::mem::take(&mut self.settling) {
            return out;
        }
        let ms = |v: f64| (v * 1000.0).round() as i64;
        let key = (ms(range.0), ms(range.1));
        // (note by note goes at your own speed)
        let goal = self.goal;
        let faster = goal.speed && !by_note;
        let entry = self.loops.entry(key).or_default();
        // (a part the goal moved on to steps back as far as the part before it could)
        let from = *entry
            .from
            .get_or_insert(self.came_from.take().map_or(speed, |v| v.min(speed)));
        if !good {
            self.streak = 0;
            entry.shaky = if acc < 0.8 { entry.shaky + 1 } else { 0 };
            entry.rough = if acc < 0.6 { entry.rough + 1 } else { 0 };
            if entry.rough < 2 && entry.shaky < 3 {
                return out;
            }
            // what the goal stepped up, a step back
            (entry.rough, entry.shaky) = (0, 0);
            let fewer = goal.notes && entry.levels > 0;
            if fewer {
                entry.levels -= 1;
            }
            let fewer = fewer && self.dd.lower(&self.looped(range));
            let to = (faster && speed > from + 1e-6).then(|| snap(speed - STEP).max(from));
            let mut what = Vec::new();
            what.extend(to.map(|v| format!("back to {:.0}% speed", v * 100.0)));
            what.extend(fewer.then(|| "fewer notes again".to_string()));
            if !what.is_empty() {
                out.says = Some(format!("Rough passes: {}.", what.join(", ")));
                self.change(range, t, speed, to, fewer, &mut out);
            }
            return out;
        }
        (entry.rough, entry.shaky) = (0, 0);
        self.streak += 1;
        if self.streak < goal.times {
            return out;
        }
        self.streak = 0;
        self.reached += 1;
        out.next = goal.next;
        self.came_from = goal.next.then_some(from);
        let more = goal.notes && self.dd.raise(&self.looped(range));
        if more {
            self.loops.entry(key).or_default().levels += 1;
        }
        let to = (faster && speed < TOP_SPEED - 1e-6).then(|| snap(speed + STEP).min(TOP_SPEED));
        let mut says = "Goal reached!".to_string();
        if let Some(v) = to {
            says += &format!(" Speed up to {:.0}%.", v * 100.0);
        } else if faster {
            says += " That's the top speed.";
        }
        if more {
            says += " More notes.";
        } else if goal.notes {
            says += " You have every note.";
        }
        out.says = Some(says);
        if to.is_some() || more {
            self.change(range, t, speed, to, more, &mut out);
        }
        out
    }

    /// A loop's step: in the lead-in it's made this time round, else it waits for the next turn, and the pass going
    /// on doesn't count.
    fn change(
        &mut self,
        range: (f64, f64),
        t: f64,
        speed: f64,
        to: Option<f64>,
        notes: bool,
        out: &mut Passed,
    ) {
        // (moving on, the song jumps now)
        if t > range.0 - LEAD_LOOP && !out.next {
            self.speed = to.map(|v| (speed, v));
            self.settling = true;
            return;
        }
        out.speed = to;
        if notes {
            let p = &self.ladder.phrases;
            let first = p.iter().rposition(|p| p.start <= range.0 + 1e-3);
            out.tab = first
                .filter(|&i| self.window(i).0 > t)
                .and_then(|i| self.retab(i));
            self.settling = out.tab.is_none() && !out.next;
        }
    }

    /// Where a loop of `range` moves on to: the next phrase with anything to play, or (for a loop that isn't a
    /// phrase) as many bars again.
    pub fn after(
        &self,
        range: (f64, f64),
        bars: &[f64],
        length: f64,
        groups: &[NoteGroup],
    ) -> Option<(f64, f64)> {
        let near = |a: f64, b: f64| (a - b).abs() < 0.02;
        let phrases: Vec<f64> = self.ladder.phrases.iter().map(|p| p.start.max(0.0)).collect();
        let end = |v: &[f64], i: usize| v.get(i).copied().unwrap_or(length);
        let is_phrase =
            (0..phrases.len()).any(|i| near(phrases[i], range.0) && near(end(&phrases, i + 1), range.1));
        let (starts, n) = if is_phrase {
            (&phrases[..], 1)
        } else {
            let inside = bars
                .iter()
                .filter(|&&b| b >= range.0 - 0.05 && b < range.1 - 0.05);
            (bars, inside.count().max(1))
        };
        let first = starts.partition_point(|&s| s < range.1 - 0.05);
        (first..starts.len())
            .step_by(n)
            .map(|i| (starts[i], end(starts, i + n)))
            .find(|&(a, b)| b - a > 0.2 && groups.iter().any(|g| g.t >= a - 0.02 && g.t < b - 0.02))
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

    /// The test song: twelve phrases of 16 s (0, 16, 32 ...), three levels each. `notes`: the goal adds them.
    fn teacher(notes: bool) -> Teacher {
        let arr = chart::test_song();
        let ladder = chart::test_ladder(&arr);
        let mut c = Config::load(std::env::temp_dir().join("qrs-webui-no-such-config.json"));
        c.set("dd_auto", notes);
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

    /// `on`: any of "speed notes next".
    fn goal(t: &mut Teacher, target: u32, times: u32, on: &str) {
        let has = |what| on.contains(what);
        t.ask(Ask::Goal {
            goal: Goal {
                target,
                times,
                speed: has("speed"),
                notes: has("notes"),
                next: has("next"),
            },
        });
    }

    #[test]
    fn a_goal_is_so_many_passes_in_a_row_at_the_target_or_better() {
        let mut t = teacher(false);
        goal(&mut t, 90, 3, "");
        let range = (16.0, 32.0);
        let pass = |t: &mut Teacher, acc: f64| t.loop_pass(range, 0.7, false, acc, 15.0).says.is_some();
        // (89.6% shows as 90%)
        assert!(!pass(&mut t, 0.896) && !pass(&mut t, 0.95));
        assert_eq!(t.view().streak, 2);
        // one below it starts again
        assert!(!pass(&mut t, 0.89) && !pass(&mut t, 0.9) && !pass(&mut t, 0.9));
        assert!(pass(&mut t, 1.0));
        let v = t.view();
        assert_eq!((v.streak, v.reached, v.passes.len()), (0, 1, 6));
        assert_eq!(v.passes[2], (89, false));
        // an easier one
        goal(&mut t, 70, 1, "");
        assert!(!pass(&mut t, 0.69) && pass(&mut t, 0.7));
        // another speed starts the row again
        goal(&mut t, 70, 2, "");
        assert!(!pass(&mut t, 0.9));
        assert!(t.loop_pass(range, 0.8, false, 0.9, 15.0).says.is_none());
        t.new_loop();
        assert_eq!((t.view().streak, t.view().passes.len()), (0, 0));
    }

    #[test]
    fn everything_thats_on_happens_when_the_goal_is_reached() {
        let mut t = teacher(false);
        let range = (16.0, 32.0);
        let pass = |t: &mut Teacher, speed: f64, acc: f64| t.loop_pass(range, speed, false, acc, 14.0);
        goal(&mut t, 85, 1, "speed notes");
        let p = pass(&mut t, 0.9, 0.85);
        assert_eq!(
            (p.speed, p.tab.expect("more notes").seam, p.next),
            (Some(0.95), 16.0, false)
        );
        // two rough passes take both back
        assert!(pass(&mut t, 0.95, 0.3).says.is_none());
        let p = pass(&mut t, 0.95, 0.3);
        assert!(p.speed == Some(0.9) && p.tab.is_some());
        assert_eq!(t.view().phrases[1].level, 0);
        // never below where it started
        pass(&mut t, 0.9, 0.3);
        assert!(pass(&mut t, 0.9, 0.3).says.is_none());
        // the speed alone: past 100%, to 130% and no further
        goal(&mut t, 85, 1, "speed");
        assert_eq!(pass(&mut t, 1.0, 1.0).speed, Some(1.05));
        assert_eq!(pass(&mut t, 1.25, 1.0).speed, Some(1.3));
        let p = pass(&mut t, 1.3, 1.0);
        assert!(p.speed.is_none() && p.tab.is_none() && p.says.unwrap().contains("top speed"));
        // the notes alone leave the speed as it is, and so does note by note
        goal(&mut t, 85, 1, "notes");
        let p = pass(&mut t, 1.0, 1.0);
        assert!(p.speed.is_none() && p.tab.is_some());
        goal(&mut t, 85, 1, "speed");
        let p = t.loop_pass(range, 1.0, true, 1.0, 14.0);
        assert!(p.speed.is_none() && p.says.is_some());
        // moving on, a step doesn't wait for a turn that won't come
        goal(&mut t, 85, 1, "speed next");
        let p = t.loop_pass(range, 0.9, false, 1.0, 16.6);
        assert!(p.next && p.speed == Some(0.95));
        // (the first pass there counts, with more notes in the part left behind too)
        let mut u = teacher(false);
        goal(&mut u, 85, 1, "notes next");
        assert!(u.loop_pass(range, 0.9, false, 1.0, 16.6).next);
        assert!(u.loop_pass((32.0, 48.0), 0.9, false, 1.0, 30.0).next);
        // the next part can go back to the speed this one started at
        let next = (32.0, 48.0);
        t.loop_pass(next, 0.95, false, 0.3, 30.0);
        assert_eq!(t.loop_pass(next, 0.95, false, 0.3, 30.0).speed, Some(0.9));
    }

    #[test]
    fn a_phrase_played_straight_through_has_the_same_target() {
        // three notes of four on time, the last one late: 87.5%
        let nearly = |t: &mut Teacher| {
            let mut at = 0.0;
            while at < 17.0 {
                let mut groups = played(t, Judgement::Hit);
                for g in groups.iter_mut().step_by(4) {
                    g.state = Some(Judgement::Late);
                }
                t.play(at, &groups, true);
                at += 0.1;
            }
            t.view().phrases[0].level
        };
        for (target, on, level) in [(85, "notes", 1), (90, "notes", 0), (85, "speed next", 0)] {
            let mut t = teacher(false);
            goal(&mut t, target, 3, on);
            t.jumped(0.0);
            assert_eq!(nearly(&mut t), level, "{target} {on}");
        }
    }

    #[test]
    fn a_goal_kept_by_build_8_is_understood() {
        let mut c = Config::load(std::env::temp_dir().join("qrs-webui-no-such-config.json"));
        assert_eq!(Goal::kept(&c), Goal::default());
        c.set(GOAL, json!({"target": 90, "times": 10, "then": "up"}));
        let g = Goal::kept(&c);
        assert_eq!(
            (g.target, g.times, g.speed, g.notes, g.next),
            (90, 6, true, true, true)
        );
        // Auto on, beside a goal that had no notes
        c.set(GOAL, json!({"target": 80, "times": 2}));
        assert!(!Goal::kept(&c).notes);
        c.set("dd_auto", true);
        assert!(Goal::kept(&c).notes);
    }

    #[test]
    fn with_no_lead_in_a_loops_step_waits_for_its_turn() {
        let mut t = teacher(false);
        goal(&mut t, 90, 2, "speed notes");
        let range = (16.0, 32.0);
        let pass = |t: &mut Teacher, speed: f64| t.loop_pass(range, speed, false, 1.0, 16.6);
        pass(&mut t, 0.7);
        let p = pass(&mut t, 0.7);
        assert!(p.tab.is_none() && p.speed.is_none() && p.says.is_some());
        assert_eq!(t.turned(0.7), Some(0.75));
        assert_eq!(t.turned(0.7), None);
        // the pass that was going on doesn't count toward the next step
        assert!(pass(&mut t, 0.7).says.is_none());
        assert!(pass(&mut t, 0.75).says.is_none());
        assert!(pass(&mut t, 0.75).says.is_some());
        // changed by hand meanwhile: that stands
        assert_eq!(t.turned(0.9), None);
    }

    #[test]
    fn a_loop_moves_on_to_the_next_phrase_or_as_many_bars() {
        let mut t = teacher(false);
        goal(&mut t, 90, 1, "next");
        assert!(t.loop_pass((16.0, 32.0), 1.0, false, 1.0, 15.0).next);
        let mut groups = played(&t, Judgement::Hit);
        let bars: Vec<f64> = (0..96).map(|i| i as f64 * 2.0).collect();
        let after = |r, g: &[NoteGroup]| t.after(r, &bars, 192.0, g);
        assert_eq!(after((16.0, 32.0), &groups), Some((32.0, 48.0)));
        assert_eq!(after((176.0, 192.0), &groups), None);
        // two bars, then the two after them
        assert_eq!(after((4.0, 8.0), &groups), Some((8.0, 12.0)));
        // a phrase with nothing to play is passed over
        groups.retain(|g| !(32.0..48.0).contains(&g.t));
        assert_eq!(after((16.0, 32.0), &groups), Some((48.0, 64.0)));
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
        assert!(t.full() && !t.view().goal.notes);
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
