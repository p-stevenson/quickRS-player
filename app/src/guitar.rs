//! What you play against the chart: quickRS's own detector (`qrs_analysis::Scorer`) fed on a thread of its own, so a
//! slow look at the sound never holds up a loop turn or the page. The session says where the song goes (`Move`).

use std::sync::Arc;

use qrs_analysis::detect::{EARLY, IN_FLIGHT, LATE, Live, NoteGroup};
use qrs_analysis::{Held, Judgement, Pluck, Scorer};
use qrs_formats::{Arrangement, Techs};
use serde::Serialize;

use crate::teacher::{Ask, Teacher};

/// Seconds (of the song) after a turn that a pluck just before it is left to the loop's last notes; then, if none of
/// them took it, it's the loop's first note played a little early.
const CARRY: f64 = 0.15;
/// A note this little before the place jumped to is still played (a jump to a bar lands on its first note).
const HAIR: f64 = 0.02;
/// Note by note: the song stops this far before a note, so the record's note is heard whole with yours.
pub const HOLD_LEAD: f64 = 0.03;
/// A pluck still being read as the song reaches a note may be that note, played in time: the song goes on up to this
/// far past it for the verdict.
const HOLD_GRACE: f64 = 0.15;

/// Seconds after a note that it's shown as missed unless a pluck that may be it is being read. The scorer itself waits
/// for one up to `LATE`, which left the colours three notes behind in quick playing; a note played later than this
/// turns from missed to late.
const SHOW_MISS: f64 = 0.2;
/// Seconds after a loop's turn that its last notes keep the marks of the pass before, to be seen at all.
const LINGER: f64 = 0.8;

/// Where the song went and what the page asked, in the order it happened (chart time; `wall` is the engine's clock, ns).
pub enum Move {
    /// Another song or part.
    Open(Box<Score>, Box<Teacher>),
    To {
        t: f64,
        wall: u64,
    },
    /// The loop went round, from `end` to where its turns start.
    Turn {
        start: f64,
        end: f64,
    },
    /// Played to the song's end.
    End,
    /// Note by note: past the note it's waiting at.
    Skip,
    Teach(Ask),
}

/// A pluck in chart time, and when it was played.
#[derive(Clone, Copy, Debug)]
pub struct Heard {
    pub pluck: Pluck,
    pub wall: u64,
}

/// What a run or a loop pass came to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Tally {
    pub hit: u32,
    /// Right, but early or late.
    pub off: u32,
    pub missed: u32,
    pub streak: u32,
}

impl Tally {
    pub fn judged(&self) -> u32 {
        self.hit + self.off + self.missed
    }

    /// 0..1, an early or late note counting half; None with nothing judged.
    pub fn accuracy(&self) -> Option<f64> {
        let n = self.judged();
        (n > 0).then(|| (self.hit as f64 + 0.5 * self.off as f64) / n as f64)
    }
}

/// Something finished that's worth a line in the log.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Done {
    Pass {
        tally: Tally,
        timing: Option<f64>,
        /// 0..1. Played note by note, only the notes right first time count.
        accuracy: f64,
    },
    /// The song's end; `whole` when every note was there to be played, at full speed.
    Song { tally: Tally, whole: bool },
}

/// The song as the scorer needs it for one step.
pub struct Now<'a> {
    pub t: f64,
    pub playing: bool,
    /// A run kept as a best may be played like this: at full speed, with every note, never stopped to wait.
    pub in_full: bool,
    pub range: Option<(f64, f64)>,
    /// None without a guitar input: nothing is judged then.
    pub live: Option<Live<'a>>,
    /// Seconds, any clock.
    pub wall: f64,
}

/// The pass before, until its last notes are judged.
struct Tail {
    end: f64,
    /// What the turn took off the song's time.
    shift: f64,
    range: Option<(f64, f64)>,
    /// Whether it was played from the loop's start.
    whole: bool,
    /// Notes that took more than one try, note by note.
    fumbled: usize,
    /// Plucks just before the turn that may be the next pass's first note.
    carry: Vec<Pluck>,
}

pub struct Score {
    pub part: String,
    /// The song's id in userdata.json; empty for the test song, whose runs aren't kept.
    pub song: String,
    scorer: Scorer,
    /// The pass before's, while `tail` is there; else blank or stale.
    other: Scorer,
    tail: Option<Tail>,
    /// `scorer` has other notes from this time on, which `other` gets once it has judged the pass before.
    behind: Option<(Arc<Arrangement>, f64)>,
    /// Where it was last played from, and where the song is now (None: nothing is judged).
    from: f64,
    now: Option<f64>,
    /// The latest turn's (start, end), until the song is `LINGER` past it.
    turned: Option<(f64, f64)>,
    /// Notes just before the place jumped to: never played, so never missed.
    skipped: Vec<usize>,
    recent: Vec<Pluck>,
    /// The notes a wrong one was played for, as the song waited at them.
    fumbled: Vec<usize>,
    range: Option<(f64, f64)>,
    /// Played from the song's start at full speed with nothing left out.
    whole: bool,
    /// This loop pass started where the loop does.
    pass: bool,
    /// Playing without a guitar input: judging starts afresh once there is one.
    deaf: bool,
    pub last_pass: Option<f64>,
    /// Note by note: every note is waited for, those the chart flags as not scored too (`unflagged`).
    by_note: bool,
}

fn mark(state: Option<Judgement>) -> u8 {
    match state {
        None => 0,
        Some(Judgement::Hit) => 1,
        Some(Judgement::Late) => 2,
        Some(Judgement::Early) => 3,
        Some(Judgement::Miss) => 4,
    }
}

fn tally(s: &Scorer, range: Option<(f64, f64)>) -> Tally {
    let mut out = Tally::default();
    for g in &s.groups {
        if range.is_some_and(|(a, b)| g.t < a - HAIR || g.t >= b - HAIR) {
            continue;
        }
        match g.state {
            Some(Judgement::Hit) => {
                out.hit += 1;
                out.streak += 1;
            }
            Some(Judgement::Late | Judgement::Early) => out.off += 1,
            Some(Judgement::Miss) => {
                out.missed += 1;
                out.streak = 0;
            }
            None => {}
        }
    }
    out
}

/// The middle of how far off the notes heard in `range` were (s; more than 0: late).
fn timing(s: &Scorer, range: Option<(f64, f64)>) -> Option<f64> {
    let mut v: Vec<f64> = s
        .groups
        .iter()
        .filter(|g| range.is_none_or(|(a, b)| g.t >= a - HAIR && g.t < b - HAIR))
        .filter(|g| !g.legato && !matches!(g.state, None | Some(Judgement::Miss)))
        .map(|g| g.dt)
        .collect();
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied()
}

/// The part with the notes it flags as not to be scored (`IGNORE`: a slide's start, a trill, a hard pinch) to be played
/// like the others. Not one that only holds on the note before it: it isn't struck.
fn unflagged(arr: &Arrangement) -> Arrangement {
    let mut out = arr.clone();
    out.notes.sort_by(|a, b| a.time.total_cmp(&b.time));
    for i in 0..out.notes.len() {
        let n = &out.notes[i];
        let before = out.notes[..i]
            .iter()
            .rev()
            .take_while(|p| n.time - p.time < 2.0)
            .find(|p| p.string == n.string && p.time < n.time);
        if !before.is_some_and(|p| p.has(Techs::LINK_NEXT) && p.fret == n.fret && p.slide_to < 0) {
            out.notes[i].techniques.remove(Techs::IGNORE);
        }
    }
    for c in &mut out.chords {
        c.techniques.remove(Techs::IGNORE);
        for n in &mut c.notes {
            n.techniques.remove(Techs::IGNORE);
        }
    }
    out
}

/// Whether a note was judged by this pluck.
fn took(s: &Scorer, p: &Pluck) -> bool {
    let near = s.groups.partition_point(|g| g.t < p.song_time - LATE - 0.1);
    s.groups[near..]
        .iter()
        .take_while(|g| g.t < p.song_time + EARLY + 0.1)
        .any(|g| !matches!(g.state, None | Some(Judgement::Miss)) && (g.t + g.dt - p.song_time).abs() < 1e-6)
}

impl Score {
    pub fn new(arr: &Arrangement, song: String, part: String) -> Score {
        Score {
            part,
            song,
            scorer: Scorer::new(arr),
            other: Scorer::new(arr),
            tail: None,
            behind: None,
            from: f64::NEG_INFINITY,
            now: None,
            turned: None,
            skipped: Vec::new(),
            recent: Vec::new(),
            fumbled: Vec::new(),
            range: None,
            whole: true,
            pass: false,
            deaf: false,
            last_pass: None,
            by_note: false,
        }
    }

    /// Each group's time: the chart's notes are matched to them for their colours.
    pub fn times(&self) -> Vec<f64> {
        self.scorer.groups.iter().map(|g| g.t).collect()
    }

    /// Each group's mark, as the page is sent it.
    pub fn marks(&self) -> impl Iterator<Item = u8> + '_ {
        // (with other notes since the turn, the pass before's don't go with these)
        let ends = self.turned.filter(|_| self.behind.is_none());
        self.scorer
            .groups
            .iter()
            .enumerate()
            .map(move |(i, g)| match g.state {
                None if self.passed_by(&self.scorer, g, 0.0) => 4,
                None => match ends {
                    Some((start, end))
                        if g.t >= (end - LINGER).max((start + end) / 2.0) && g.t < end - HAIR =>
                    {
                        match &self.other.groups[i] {
                            g if g.state.is_none() && self.passed_by(&self.other, g, end - start) => 4,
                            g => mark(g.state),
                        }
                    }
                    _ => 0,
                },
                state => mark(state),
            })
    }

    /// Whether a note of `s` not judged yet can be shown as missed (see `SHOW_MISS`), with the song `on` past now.
    fn passed_by(&self, s: &Scorer, g: &NoteGroup, on: f64) -> bool {
        self.now.is_some_and(|now| g.t + SHOW_MISS < now + on)
            && g.t >= self.from - HAIR
            && !s.in_flight(g.t - EARLY)
    }

    pub fn tally(&self) -> Tally {
        tally(&self.scorer, self.range)
    }

    pub fn timing(&self) -> Option<f64> {
        timing(&self.scorer, self.range)
    }

    pub fn points(&self) -> u32 {
        self.scorer.score()
    }

    /// Judge afresh from `t` on; the notes just before it won't be played.
    fn start_at(&mut self, t: f64) {
        self.scorer.reset_from(t);
        self.from = t;
        self.now = None;
        self.recent.clear();
        self.fumbled.clear();
        self.skipped = self
            .scorer
            .groups
            .iter()
            .enumerate()
            .filter(|(_, g)| g.state.is_none() && g.t >= t - LATE - 0.1 && g.t < t - HAIR)
            .map(|(i, _)| i)
            .collect();
    }

    fn turn(&mut self, start: f64, end: f64) {
        let carry = self
            .recent
            .iter()
            .filter(|p| p.song_time >= end - EARLY && p.song_time < end)
            .copied()
            .collect();
        std::mem::swap(&mut self.scorer, &mut self.other);
        // (the notes before the loop keep how they were played)
        for (g, was) in self.scorer.groups.iter_mut().zip(&self.other.groups) {
            (g.state, g.dt) = if g.t < start - EARLY {
                (was.state, was.dt)
            } else {
                (None, 0.0)
            };
        }
        self.tail = Some(Tail {
            end,
            shift: end - start,
            range: self.range,
            whole: self.pass,
            fumbled: self
                .fumbled
                .iter()
                .filter(|&&i| self.other.groups[i].state == Some(Judgement::Hit))
                .count(),
            carry,
        });
        self.start_at(start);
        self.turned = Some((start, end));
        self.pass = true;
        self.whole = false;
    }

    /// The pass before is over: what it came to.
    fn close_tail(&mut self, done: &mut Vec<Done>) {
        if let Some(tail) = self.tail.take() {
            self.sum_up(&tail, done);
        }
        self.catch_up();
    }

    fn catch_up(&mut self) {
        if let Some((arr, seam)) = self.behind.take() {
            self.other.rechart(&arr, seam);
        }
    }

    fn sum_up(&mut self, tail: &Tail, done: &mut Vec<Done>) {
        let sum = tally(&self.other, tail.range);
        if tail.whole && sum.judged() > 0 {
            let accuracy = sum.accuracy().unwrap_or(0.0) - tail.fumbled as f64 / sum.judged() as f64;
            self.last_pass = Some(accuracy);
            done.push(Done::Pass {
                tally: sum,
                accuracy,
                timing: timing(&self.other, tail.range),
            });
        }
    }

    /// The chart has other notes from `seam` on, with the song at `t`. What was judged before the seam stays.
    pub fn rechart(&mut self, arr: Arc<Arrangement>, seam: f64, t: f64) {
        let arr = if self.by_note {
            Arc::new(unflagged(&arr))
        } else {
            arr
        };
        self.scorer.rechart(&arr, seam);
        let seam_other = self.behind.as_ref().map_or(seam, |b| b.1.min(seam));
        self.behind = Some((arr, seam_other));
        if self.tail.is_none() {
            self.catch_up();
        }
        if seam <= t {
            // (the first notes are still all to come before the song has started)
            self.whole &= t < self.first() - 0.5;
            self.start_at(t);
        }
    }

    pub fn groups(&self) -> &[NoteGroup] {
        &self.scorer.groups
    }

    // -- note by note --

    /// Note by note goes on or off. True when that's other notes to play: then the chart is to be given again
    /// (`rechart`), from its start.
    pub fn set_by_note(&mut self, on: bool, arr: impl FnOnce() -> Arc<Arrangement>) -> bool {
        if self.by_note == on {
            return false;
        }
        self.by_note = on;
        let arr = arr();
        let flagged = |t: Techs| t.has(Techs::IGNORE);
        arr.notes.iter().any(|n| flagged(n.techniques))
            || arr
                .chords
                .iter()
                .any(|c| flagged(c.techniques) || c.notes.iter().any(|n| flagged(n.techniques)))
    }

    /// The note the song, at `t`, is to stop at: the first still to be played, from just behind it to `HOLD_LEAD`
    /// ahead; none yet while a pluck being read may be it.
    pub fn hold_at(&self, t: f64) -> Option<usize> {
        let groups = &self.scorer.groups;
        let i0 = groups.partition_point(|g| g.t < t - HOLD_GRACE - 0.05);
        let gi = (i0..groups.len())
            .take_while(|&i| groups[i].t <= t + HOLD_LEAD)
            .find(|&i| groups[i].state.is_none() && !self.skipped.contains(&i))?;
        let at = groups[gi].t;
        (t >= at + HOLD_GRACE || !self.scorer.in_flight(at - EARLY)).then_some(gi)
    }

    /// While the song waits at note `gi`: whether these plucks (by their place in the sound) are it. Only one from
    /// `since` on can be wrong: one before was meant for the note before.
    pub fn listen(&mut self, gi: usize, since: u64, plucks: &[u64], live: &Live, wall: f64) -> Held {
        let Some(song_time) = self.scorer.groups.get(gi).map(|g| g.t) else {
            return Held::Played;
        };
        self.scorer
            .feed(plucks.iter().map(|&index| Pluck { index, song_time }));
        let held = self.scorer.wait_on(gi, since, live, wall);
        if held == Held::Wrong && !self.fumbled.contains(&gi) {
            self.fumbled.push(gi);
        }
        held
    }

    /// Past note `gi` without playing it: missed.
    pub fn skip(&mut self, gi: usize, wall: f64) {
        self.scorer.pass(gi, wall);
    }

    fn first(&self) -> f64 {
        self.scorer.groups.first().map_or(0.0, |g| g.t)
    }

    /// One look: the moves since the last one, the plucks heard, and the song now.
    pub fn step(&mut self, moves: &[Move], heard: &[Heard], now: &Now) -> Vec<Done> {
        let mut done = Vec::new();
        if self.range != now.range {
            // (the pass going on isn't the new loop's; where it starts is told by the moves below)
            self.close_tail(&mut done);
            self.turned = None;
            self.range = now.range;
            self.pass = false;
            self.last_pass = None;
        }
        let mut since = 0;
        for m in moves {
            match *m {
                Move::Open(..) | Move::Skip | Move::Teach(_) => {}
                Move::To { t, wall } => {
                    since = wall;
                    self.tail = None;
                    self.turned = None;
                    self.catch_up();
                    if t < self.first() - 0.5 {
                        self.scorer.reset_from(f64::NEG_INFINITY);
                        self.whole = true;
                    } else {
                        self.whole = false;
                    }
                    self.start_at(t);
                    self.pass = self.range.is_some_and(|(a, _)| t <= a + HAIR);
                }
                Move::Turn { start, end } => {
                    // (plucks before the turn, only just found: the pass before's)
                    let middle = (start + end) / 2.0;
                    let late: Vec<Pluck> = heard
                        .iter()
                        .map(|h| h.pluck)
                        .filter(|p| p.song_time > middle)
                        .collect();
                    self.recent.extend(&late);
                    self.scorer.feed(late);
                    self.close_tail(&mut done);
                    self.turn(start, end);
                }
                Move::End => {
                    if let Some(live) = now.live.as_ref().filter(|_| !self.deaf) {
                        let last = self.scorer.groups.last().map_or(0.0, |g| g.end);
                        self.scorer
                            .update(last.max(now.t) + LATE + IN_FLIGHT + 1.0, Some(live), now.wall);
                        self.unskip();
                        let sum = self.tally();
                        if sum.judged() > 0 {
                            done.push(Done::Song {
                                tally: sum,
                                whole: self.whole && self.range.is_none(),
                            });
                        }
                    }
                }
            }
        }
        if !now.playing {
            return done;
        }
        self.whole &= now.in_full;
        let Some(live) = &now.live else {
            self.deaf = true;
            self.now = None;
            return done;
        };
        if std::mem::take(&mut self.deaf) {
            self.start_at(now.t);
            (self.whole, self.pass) = (false, false);
        }
        let last = moves
            .iter()
            .rev()
            .find(|m| !matches!(m, Move::Skip | Move::Teach(_)));
        let turned = match last {
            Some(&Move::Turn { start, end }) => Some((start + end) / 2.0),
            _ => None,
        };
        let new: Vec<Pluck> = heard
            .iter()
            .filter(|h| h.wall >= since && turned.is_none_or(|m| h.pluck.song_time <= m))
            .map(|h| h.pluck)
            .collect();
        self.recent.extend(&new);
        self.recent.retain(|p| p.song_time > now.t - 0.5);
        self.scorer.feed(new);
        if let Some(tail) = &mut self.tail {
            let then = now.t + tail.shift;
            self.other.update(then, Some(live), now.wall);
            let over = then > tail.end + LATE + IN_FLIGHT;
            if then > tail.end + CARRY {
                let free = std::mem::take(&mut tail.carry);
                let shift = tail.shift;
                self.scorer.feed(
                    free.into_iter()
                        .filter(|p| !took(&self.other, p))
                        .map(|p| Pluck {
                            song_time: p.song_time - shift,
                            ..p
                        })
                        .collect::<Vec<_>>(),
                );
            }
            if over {
                self.close_tail(&mut done);
            }
        }
        self.scorer.update(now.t, Some(live), now.wall);
        self.unskip();
        self.now = Some(now.t);
        self.turned = self.turned.filter(|&(start, _)| now.t < start + LINGER);
        done
    }

    fn unskip(&mut self) {
        for &i in &self.skipped {
            let g = &mut self.scorer.groups[i];
            if g.state == Some(Judgement::Miss) {
                g.state = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use qrs_analysis::SampleSource;
    use qrs_formats::model::Note;

    use super::*;

    const RATE: u32 = 48_000;

    /// A guitar recorded so far up to `now` samples.
    struct Tape {
        x: Vec<f32>,
        now: usize,
    }

    impl SampleSource for Tape {
        fn rate(&self) -> u32 {
            RATE
        }
        fn written(&self) -> u64 {
            self.now as u64
        }
        fn read(&self, start: u64, out: &mut [f32]) -> bool {
            let s = start as usize;
            if s + out.len() > self.now {
                return false;
            }
            out.copy_from_slice(&self.x[s..s + out.len()]);
            true
        }
        fn latest(&self, out: &mut [f32]) -> bool {
            self.now >= out.len() && self.read((self.now - out.len()) as u64, out)
        }
    }

    /// Notes on the A string at these times and frets.
    fn chart(notes: &[(f64, i32)]) -> Arrangement {
        let mut a = Arrangement::new("Lead");
        a.notes = notes.iter().map(|&(t, f)| Note::new(t, 1, f)).collect();
        a
    }

    /// The song looped `start..end` from `start` with no lead-in, and frets played at these seconds from then.
    struct Practice {
        score: Score,
        tape: Tape,
        plucks: Vec<f64>,
        done: Vec<Done>,
        range: (f64, f64),
        wall: f64,
    }

    impl Practice {
        fn new(notes: &[(f64, i32)], range: (f64, f64), played: &[(f64, i32)]) -> Practice {
            let mut x = vec![0.0f32; 20 * RATE as usize];
            for (k, &(at, fret)) in played.iter().enumerate() {
                let hz = 110.0 * 2f64.powf(fret as f64 / 12.0);
                let from = (at * RATE as f64) as usize;
                // (a string stops as it's played again)
                let to = played
                    .get(k + 1)
                    .map_or(from + 96_000, |n| (n.0 * RATE as f64) as usize);
                for (i, s) in x[from..to].iter_mut().enumerate() {
                    let t = i as f64 / RATE as f64;
                    let w = std::f64::consts::TAU * hz * t;
                    let v = w.sin() + 0.5 * (2.0 * w).sin() + 0.25 * (3.0 * w).sin();
                    *s = (0.3 * (-t * 3.0).exp() * v) as f32;
                }
            }
            Practice {
                score: Score::new(&chart(notes), String::new(), "Lead".into()),
                tape: Tape { x, now: 0 },
                plucks: played.iter().map(|p| p.0).collect(),
                done: Vec::new(),
                range,
                wall: 0.0,
            }
        }

        /// Runs to `to` seconds, looking every 10 ms.
        fn until(&mut self, to: f64) {
            let (a, b) = self.range;
            let at = |wall: f64| a + wall % (b - a);
            while self.wall < to {
                let first = self.wall == 0.0;
                let was = at(self.wall);
                self.wall += 0.01;
                let t = at(self.wall);
                self.tape.now = (self.wall * RATE as f64) as usize;
                let moves = if first {
                    vec![Move::To { t: a, wall: 0 }]
                } else if t < was {
                    vec![Move::Turn { start: a, end: b }]
                } else {
                    vec![]
                };
                let heard: Vec<Heard> = self
                    .plucks
                    .iter()
                    .filter(|&&p| p > self.wall - 0.01 && p <= self.wall)
                    .map(|&p| Heard {
                        pluck: Pluck {
                            index: (p * RATE as f64) as u64,
                            song_time: at(p),
                        },
                        wall: (p * 1e9) as u64,
                    })
                    .collect();
                let now = Now {
                    t,
                    playing: true,
                    in_full: true,
                    range: Some(self.range),
                    live: Some(Live {
                        source: &self.tape,
                        level: 0.1,
                        latency: 0.0,
                    }),
                    wall: self.wall,
                };
                self.done.extend(self.score.step(&moves, &heard, &now));
            }
        }
    }

    /// A slide whose start the chart flags, between two plain notes.
    fn flagged_slide() -> Arrangement {
        let mut a = chart(&[(4.0, 0), (4.5, 7), (4.7, 9), (5.5, 5)]);
        a.notes[1].techniques = Techs::SLIDE | Techs::LINK_NEXT | Techs::IGNORE;
        a.notes[1].slide_to = 9;
        a
    }

    #[test]
    fn note_by_note_waits_for_notes_the_chart_leaves_unscored() {
        let arr = Arc::new(flagged_slide());
        let mut s = Score::new(&arr, String::new(), "Lead".into());
        assert_eq!(s.times(), [4.0, 4.7, 5.5]);
        assert_eq!(s.hold_at(4.48), None);
        assert!(s.set_by_note(true, || arr.clone()) && !s.set_by_note(true, || arr.clone()));
        s.rechart(arr.clone(), f64::NEG_INFINITY, 4.2);
        assert_eq!(s.times(), [4.0, 4.5, 4.7, 5.5]);
        assert_eq!(s.hold_at(4.48), Some(1));
        assert!(s.groups()[2].legato); // (slid to, not struck)
        assert!(s.set_by_note(false, || arr.clone()));
        s.rechart(arr.clone(), f64::NEG_INFINITY, 4.2);
        assert_eq!(s.times(), [4.0, 4.7, 5.5]);
        // a part with none flagged stays as it is
        let plain = Arc::new(chart(&FOUR));
        assert!(!Score::new(&plain, String::new(), "Lead".into()).set_by_note(true, || plain.clone()));
        // held on from the note before, it isn't struck
        let mut held = chart(&[(4.0, 5), (4.5, 5)]);
        held.notes[0].techniques = Techs::LINK_NEXT;
        held.notes[1].techniques = Techs::IGNORE | Techs::VIBRATO;
        assert!(unflagged(&held).notes[1].has(Techs::IGNORE));
    }

    /// `arr`'s part note by note, with what's `played` on the A string: (seconds from the start, fret, picked). Which
    /// notes it had waited at, and been played on from, by `end` seconds.
    fn waited(arr: &Arc<Arrangement>, played: &[(f64, i32, bool)], end: f64) -> Vec<usize> {
        let mut x = vec![0.0f32; (end * RATE as f64) as usize];
        let (mut phase, mut picked) = (0.0f64, f64::NEG_INFINITY);
        let mut next = played.iter().peekable();
        let mut hz = 0.0;
        for (i, s) in x.iter_mut().enumerate() {
            let t = i as f64 / RATE as f64;
            if let Some(&(at, fret, pick)) = next.next_if(|p| p.0 <= t) {
                hz = 110.0 * 2f64.powf(fret as f64 / 12.0);
                if pick {
                    (picked, phase) = (at, 0.0);
                }
            }
            phase += std::f64::consts::TAU * hz / RATE as f64;
            let v = phase.sin() + 0.5 * (2.0 * phase).sin() + 0.25 * (3.0 * phase).sin();
            *s = (0.3 * (-(t - picked) * 1.5).exp() * v) as f32;
        }
        let mut tape = Tape { x, now: 0 };
        let mut s = Score::new(arr, String::new(), "Lead".into());
        if s.set_by_note(true, || arr.clone()) {
            s.rechart(arr.clone(), f64::NEG_INFINITY, 0.0);
        }
        let (mut t, mut at, mut out) = (3.9, None, vec![]);
        let mut moves = vec![Move::To { t, wall: 0 }];
        for k in 1..(end * 100.0) as usize {
            let wall = k as f64 / 100.0;
            tape.now = (wall * RATE as f64) as usize;
            let live = Live {
                source: &tape,
                level: 0.1,
                latency: 0.0,
            };
            let plucks = played.iter().filter(|p| p.2 && p.0 > wall - 0.01 && p.0 <= wall);
            let plucks: Vec<u64> = plucks.map(|p| (p.0 * RATE as f64) as u64).collect();
            if let Some((gi, since)) = at {
                if s.listen(gi, since, &plucks, &live, wall) == Held::Played {
                    out.push(gi);
                    at = None;
                }
                continue;
            }
            t += 0.01;
            let heard: Vec<Heard> = plucks
                .iter()
                .map(|&index| Heard {
                    pluck: Pluck { index, song_time: t },
                    wall: 1,
                })
                .collect();
            let now = Now {
                t,
                playing: true,
                in_full: false,
                range: None,
                live: Some(live),
                wall,
            };
            s.step(&std::mem::take(&mut moves), &heard, &now);
            if let Some(gi) = s.hold_at(t) {
                t = s.groups()[gi].t - HOLD_LEAD;
                at = Some((gi, tape.now as u64));
            }
        }
        out
    }

    #[test]
    fn a_slide_or_trill_is_played_through_without_picking_every_note() {
        // the same slide twice, its start flagged; then a flagged trill, only its first note picked
        let mut a = chart(&[
            (4.0, 7),
            (4.2, 9),
            (4.8, 7),
            (5.0, 9),
            (6.0, 2),
            (6.1, 4),
            (6.2, 2),
            (6.3, 4),
        ]);
        for i in [0, 2] {
            a.notes[i].techniques = Techs::SLIDE | Techs::LINK_NEXT | Techs::IGNORE;
            a.notes[i].slide_to = 9;
        }
        for (i, way) in [(5, Techs::HAMMER_ON), (6, Techs::PULL_OFF), (7, Techs::HAMMER_ON)] {
            a.notes[i].techniques = way | Techs::IGNORE;
        }
        let slides = [(1.0, 7, true), (1.3, 9, false), (3.0, 7, true), (3.3, 9, false)];
        let trill = [(5.0, 2, true), (5.4, 4, false), (5.8, 2, false), (6.2, 4, false)];
        let arr = Arc::new(a);
        let all = [slides, trill].concat();
        assert_eq!(waited(&arr, &all, 7.5), (0..8).collect::<Vec<_>>());
        // the slide not made: it stays at the note it goes to
        assert_eq!(waited(&arr, &[(1.0, 7, true)], 3.0), [0]);
    }

    const FOUR: [(f64, i32); 4] = [(4.0, 0), (4.5, 3), (5.0, 5), (5.5, 7)];

    #[test]
    fn right_notes_hit_wrong_and_left_out_ones_miss() {
        let mut p = Practice::new(&FOUR, (4.0, 6.0), &[(0.02, 0), (0.5, 3), (1.0, 8)]);
        p.until(1.8);
        let t = p.score.tally();
        assert_eq!((t.hit, t.off, t.missed), (2, 0, 1), "{t:?}");
        assert_eq!(p.score.marks().collect::<Vec<_>>(), [1, 1, 4, 4]);
    }

    #[test]
    fn a_note_left_out_shows_soon_and_one_played_late_still_counts() {
        let mut p = Practice::new(&FOUR, (4.0, 6.0), &[(0.8, 3)]);
        p.until(0.19);
        assert_eq!(p.score.marks().next(), Some(0));
        p.until(0.22);
        assert_eq!(p.score.marks().next(), Some(4));
        assert_eq!(p.score.tally().missed, 0); // (the score waits for it)
        p.until(0.72);
        assert_eq!(p.score.marks().nth(1), Some(4));
        p.until(1.0);
        assert_eq!(p.score.marks().nth(1), Some(2));
    }

    #[test]
    fn a_loops_last_notes_show_after_the_turn() {
        let notes = [(4.0, 0), (5.0, 5), (5.7, 3), (5.9, 7)];
        let mut p = Practice::new(&notes, (4.0, 6.0), &[]);
        p.until(1.95);
        assert_eq!(p.score.marks().collect::<Vec<_>>(), [4, 4, 4, 0]);
        p.until(2.12);
        assert_eq!(p.score.marks().collect::<Vec<_>>(), [0, 0, 4, 4]);
        // (judged, and until a little later)
        p.until(2.7);
        assert_eq!(p.score.marks().collect::<Vec<_>>(), [4, 0, 4, 4]);
        p.until(2.85);
        assert_eq!(p.score.marks().collect::<Vec<_>>(), [4, 0, 0, 0]);
    }

    /// A part of a song with nothing played: when each note shows as missed and when it's judged, and the notes
    /// that never are. `SONG`: the file; `PART`: such as rhythm2; `CHARTS_DATA`: a data folder with the keys.
    #[test]
    #[ignore = "needs a song"]
    fn a_part_with_nothing_played() {
        let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("{k} isn't set"));
        let keys = crate::session::load_keys(&qrs_library::paths::DataDir::at(var("CHARTS_DATA").into()));
        let mut pkg = qrs_formats::Package::open(std::path::Path::new(&var("SONG")), &keys, None).unwrap();
        let (arr, _) = pkg.load_ladder(Some(&var("PART")), 1.0).unwrap();
        let mut s = Score::new(&arr, String::new(), "Lead".into());
        let mut v = crate::chart::ChartView::new(&arr, "", "", "", 0.0);
        v.link(&s.times());
        let times = s.times();
        let end = times.last().unwrap() + 1.0;
        let mut tape = Tape {
            x: vec![0.0; ((end + 1.0) * RATE as f64) as usize],
            now: 0,
        };
        let (mut shown, mut judged) = (vec![f64::NAN; times.len()], vec![f64::NAN; times.len()]);
        let mut moves = vec![Move::To { t: 0.0, wall: 0 }];
        for k in 0..(end / 0.008) as usize {
            let t = k as f64 * 0.008;
            tape.now = (t * RATE as f64) as usize;
            let now = Now {
                t,
                playing: true,
                in_full: true,
                range: None,
                live: Some(Live {
                    source: &tape,
                    level: 0.0,
                    latency: -0.041,
                }),
                wall: t,
            };
            s.step(&std::mem::take(&mut moves), &[], &now);
            for (i, m) in s.marks().enumerate() {
                if m == 4 && shown[i].is_nan() {
                    shown[i] = t - times[i];
                }
                if s.groups()[i].state.is_some() && judged[i].is_nan() {
                    judged[i] = t - times[i];
                }
            }
        }
        let behind = |after: &[f64]| {
            let n = times
                .iter()
                .zip(after)
                .map(|(t, a)| times.iter().filter(|&u| u > t && *u <= t + a).count());
            let n: Vec<usize> = n.collect();
            (
                n.iter().sum::<usize>() as f64 / n.len() as f64,
                n.iter().max().copied(),
            )
        };
        let most = |v: &[f64]| v.iter().copied().fold(0.0, f64::max);
        let never = |v: &[f64]| v.iter().filter(|a| a.is_nan()).count();
        println!(
            "{} notes drawn, {} struck together or alone",
            v.notes.len(),
            times.len()
        );
        for (what, a) in [("shown", &shown), ("judged", &judged)] {
            println!(
                "{what}: {:.3} s after at most; (mean, most) notes behind {:?}; never {}",
                most(a),
                behind(a),
                never(a)
            );
        }
        let left: Vec<_> = v.notes.iter().filter(|n| n.group.is_none()).collect();
        println!("{} drawn notes nothing judges:", left.len());
        for n in &left {
            println!("  {:.3} s, string {}, {} {:?}", n.t, n.string, n.token, n.tech);
        }
    }

    #[test]
    fn a_pass_counts_its_last_notes_after_the_turn() {
        // the last note only 0.1 s before the loop's end: judged once the song is back at the start
        let notes = [(4.0, 0), (5.0, 5), (5.9, 7)];
        let mut p = Practice::new(&notes, (4.0, 6.0), &[(0.01, 0), (1.0, 5), (1.92, 7)]);
        p.until(2.0);
        assert!(p.done.is_empty());
        p.until(2.7);
        let hits = Tally {
            hit: 3,
            streak: 3,
            ..Default::default()
        };
        let [Done::Pass { tally, timing, .. }] = p.done[..] else {
            panic!("{:?}", p.done)
        };
        assert_eq!(tally, hits);
        assert!((timing.unwrap() - 0.01).abs() < 0.015, "{timing:?}");
        // and left out, it's missed
        let mut p = Practice::new(&notes, (4.0, 6.0), &[(0.01, 0), (1.0, 5)]);
        p.until(2.7);
        let [Done::Pass { tally, .. }] = p.done[..] else {
            panic!("{:?}", p.done)
        };
        assert_eq!((tally.hit, tally.missed), (2, 1));
        assert!((p.score.last_pass.unwrap() - 2.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn the_first_note_played_just_before_the_turn_counts() {
        let mut p = Practice::new(
            &FOUR,
            (4.0, 6.0),
            &[(0.01, 0), (0.5, 3), (1.0, 5), (1.5, 7), (1.95, 0)],
        );
        p.until(2.45);
        assert_eq!(p.score.marks().next(), Some(1));
    }

    #[test]
    fn notes_before_the_place_jumped_to_arent_missed() {
        let notes = [(3.8, 3), (4.0, 0), (5.0, 5)];
        let mut p = Practice::new(&notes, (4.0, 6.0), &[(0.01, 0)]);
        p.until(1.9);
        assert_eq!(p.score.marks().collect::<Vec<_>>(), [0, 1, 4]);
    }

    #[test]
    fn other_notes_after_a_turn_leave_the_pass_before_to_be_judged() {
        // the last note is judged after the turn; meanwhile the loop is given two more notes
        let few = [(4.0, 0), (5.9, 7)];
        let mut p = Practice::new(&few, (4.0, 6.0), &[(0.01, 0), (1.92, 7), (2.51, 3), (3.01, 5)]);
        p.until(2.02);
        let more = Arc::new(chart(&[(4.0, 0), (4.5, 3), (5.0, 5), (5.9, 7)]));
        p.score.rechart(more, 4.0, 4.02);
        assert_eq!(p.score.groups().len(), 4);
        p.until(2.68);
        let [Done::Pass { tally, .. }] = p.done[..] else {
            panic!("{:?}", p.done)
        };
        assert_eq!((tally.hit, tally.missed), (2, 0));
        p.until(3.9);
        assert_eq!(p.score.marks().collect::<Vec<_>>(), [4, 1, 1, 0]);
        // and the next turn has them all
        p.until(4.7);
        let Some(Done::Pass { tally, .. }) = p.done.last() else {
            panic!("{:?}", p.done)
        };
        assert_eq!((tally.hit, tally.missed), (2, 2));
        assert_eq!(p.score.groups().len(), 4);
    }

    #[test]
    fn note_by_note_a_pass_counts_notes_right_first_time() {
        let mut p = Practice::new(&FOUR, (4.0, 6.0), &[(0.01, 0), (0.5, 3), (1.0, 5), (1.5, 7)]);
        p.until(1.0);
        p.score.fumbled.push(1);
        p.until(2.7);
        let [Done::Pass { tally, accuracy, .. }] = p.done[..] else {
            panic!("{:?}", p.done)
        };
        assert_eq!((tally.hit, accuracy), (4, 0.75));
        assert!(p.score.fumbled.is_empty());
    }

    #[test]
    fn the_song_stops_at_the_next_note_still_to_play() {
        let mut s = Score::new(
            &chart(&[(0.5, 0), (1.0, 3), (2.0, 5)]),
            String::new(),
            "Lead".into(),
        );
        s.scorer.groups[1].state = Some(Judgement::Hit);
        assert_eq!(s.hold_at(0.4), None);
        assert_eq!(s.hold_at(0.48), Some(0));
        assert_eq!(s.hold_at(1.5), None);
        assert_eq!(s.hold_at(1.98), Some(2));
        assert_eq!(s.hold_at(2.1), Some(2));
        // a pluck still being read may be it
        s.scorer.feed([Pluck {
            index: 0,
            song_time: 1.95,
        }]);
        assert_eq!(s.hold_at(2.1), None);
        assert_eq!(s.hold_at(2.16), Some(2));
    }

    #[test]
    fn without_a_guitar_nothing_is_judged() {
        let mut s = Score::new(&chart(&FOUR), String::new(), "Lead".into());
        for k in 0..100 {
            let now = Now {
                t: k as f64 * 0.1,
                playing: true,
                in_full: true,
                range: None,
                live: None,
                wall: 0.0,
            };
            s.step(&[], &[], &now);
        }
        assert_eq!(s.tally(), Tally::default());
    }
}
