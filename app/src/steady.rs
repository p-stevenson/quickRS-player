//! How steady the page's play head is. The page says, for every frame it drew, when it drew it and which chart time
//! the play head showed; the session keeps where the song really was (`Track`, from the engine's clock) and the two
//! are compared here. What a screen adds after the page has drawn (a frame or two) isn't seen by this.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

/// Where the song was at a moment (engine nanoseconds).
#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub ns: u64,
    pub t: f64,
    /// Counts the jumps (seeks, loop turns): times on either side of one aren't compared.
    pub jump: u64,
    pub moving: bool,
}

/// The last few seconds of `Point`s.
#[derive(Default)]
pub struct Track(VecDeque<Point>);

impl Track {
    const KEEP_NS: u64 = 5_000_000_000;

    pub fn push(&mut self, p: Point) {
        while self.0.front().is_some_and(|f| f.ns + Self::KEEP_NS < p.ns) {
            self.0.pop_front();
        }
        self.0.push_back(p);
    }

    /// Where the song was at `ns`, if it was moving with no jump around then.
    fn at(&self, ns: u64, jump: u64) -> Option<f64> {
        let i = self.0.partition_point(|p| p.ns <= ns);
        let (a, b) = (self.0.get(i.checked_sub(1)?)?, self.0.get(i)?);
        if a.jump != jump || b.jump != jump || !a.moving || !b.moving || b.ns <= a.ns {
            return None;
        }
        Some(a.t + (b.t - a.t) * (ns - a.ns) as f64 / (b.ns - a.ns) as f64)
    }

    /// When jump number `jump` was made, if the song was moving (one made while paused shows when it plays on).
    fn jumped_at(&self, jump: u64) -> Option<u64> {
        let i = self.0.iter().position(|p| p.jump == jump)?;
        // (its first point: only if the one before the jump is still here)
        (i > 0 && self.0[i - 1].moving).then(|| self.0[i].ns)
    }
}

/// About a second of frames, as the page sends them.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Frames {
    /// (engine ns when it was drawn, the chart time shown, the jump it was drawn after)
    pub drawn: Vec<(f64, f64, u64)>,
    /// Milliseconds from each frame to the next while the song moved.
    pub gaps_ms: Vec<f64>,
    /// The longest a frame's own drawing took.
    pub work_ms: f64,
    /// How far off the page's reading of the engine's clock may be.
    pub clock_error_ms: f64,
    pub user_agent: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Summary {
    pub seconds: f64,
    pub frames: usize,
    pub fps: f64,
    /// Frames the screen could have shown and didn't get.
    pub dropped: usize,
    pub dropped_percent: f64,
    pub longest_gap_ms: f64,
    /// Play head against the engine's clock: + is ahead.
    pub off_mean_ms: f64,
    /// 95 and 99.9 frames of a hundred are at least this close.
    pub off_p95_ms: f64,
    pub off_p999_ms: f64,
    pub off_max_ms: f64,
    pub jumps: usize,
    /// From a seek or loop turn to the first frame that shows it.
    pub jump_max_ms: f64,
    pub work_max_ms: f64,
    pub clock_error_ms: f64,
    pub user_agent: String,
}

/// Everything measured since the start.
#[derive(Default)]
pub struct Steady {
    off_ms: Vec<f32>,
    gaps_ms: Vec<f32>,
    jump_ms: Vec<f32>,
    last_jump: Option<u64>,
    work_ms: f64,
    clock_error_ms: f64,
    user_agent: String,
}

fn nth(sorted: &[f32], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    sorted[((sorted.len() - 1) as f64 * q).round() as usize] as f64
}

fn sorted(v: impl Iterator<Item = f32>) -> Vec<f32> {
    let mut v: Vec<f32> = v.collect();
    v.sort_by(f32::total_cmp);
    v
}

/// Frames missing from `gaps`, `usual` being the screen's own gap.
fn missing(gaps: &[f32], usual: f64) -> usize {
    gaps.iter()
        .map(|&g| (g as f64 / usual).round() as usize)
        .map(|n| n.saturating_sub(1))
        .sum()
}

impl Steady {
    /// Take in a batch; the line for the log: this batch alone.
    pub fn add(&mut self, f: &Frames, track: &Track) -> String {
        let from = (self.off_ms.len(), self.gaps_ms.len());
        for &(ns, shown, jump) in &f.drawn {
            let ns = ns.max(0.0) as u64;
            if self.last_jump.is_some_and(|l| l < jump)
                && let Some(at) = track.jumped_at(jump)
            {
                self.jump_ms.push((ns.saturating_sub(at) as f64 / 1e6) as f32);
            }
            self.last_jump = Some(jump);
            if let Some(t) = track.at(ns, jump) {
                self.off_ms.push(((shown - t) * 1000.0) as f32);
            }
        }
        self.gaps_ms.extend(
            f.gaps_ms
                .iter()
                .filter(|g| g.is_finite() && **g > 0.0)
                .map(|&g| g as f32),
        );
        self.work_ms = self.work_ms.max(f.work_ms);
        self.clock_error_ms = f.clock_error_ms;
        if !f.user_agent.is_empty() {
            self.user_agent.clone_from(&f.user_agent);
        }
        let off = &self.off_ms[from.0..];
        let gaps = &self.gaps_ms[from.1..];
        let mean = off.iter().sum::<f32>() / off.len().max(1) as f32;
        let worst = off.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let gap = gaps.iter().fold(0.0f32, |m, &v| m.max(v));
        let dropped = missing(gaps, self.usual_gap());
        format!(
            "{},{dropped},{gap:.2},{mean:.2},{worst:.2},{:.2},{:.2}",
            gaps.len(),
            f.work_ms,
            f.clock_error_ms
        )
    }

    /// The columns `add` gives.
    pub const COLUMNS: &str =
        "frames,dropped,longest_gap_ms,off_mean_ms,off_worst_ms,longest_draw_ms,clock_error_ms";

    /// The screen's own gap between frames: the middle one.
    fn usual_gap(&self) -> f64 {
        nth(&sorted(self.gaps_ms.iter().copied()), 0.5).max(1.0)
    }

    pub fn summary(&self) -> Summary {
        let gaps = sorted(self.gaps_ms.iter().copied());
        let off = sorted(self.off_ms.iter().map(|v| v.abs()));
        let usual = nth(&gaps, 0.5).max(1.0);
        let dropped = missing(&gaps, usual);
        let ms: f64 = gaps.iter().map(|&g| g as f64).sum();
        let n = self.off_ms.len().max(1) as f64;
        Summary {
            seconds: ms / 1000.0,
            frames: gaps.len(),
            fps: if gaps.is_empty() { 0.0 } else { 1000.0 / usual },
            dropped,
            dropped_percent: 100.0 * dropped as f64 / (gaps.len() + dropped).max(1) as f64,
            longest_gap_ms: nth(&gaps, 1.0),
            off_mean_ms: self.off_ms.iter().map(|&v| v as f64).sum::<f64>() / n,
            off_p95_ms: nth(&off, 0.95),
            off_p999_ms: nth(&off, 0.999),
            off_max_ms: nth(&off, 1.0),
            jumps: self.jump_ms.len(),
            jump_max_ms: self.jump_ms.iter().fold(0.0f32, |m, &v| m.max(v)) as f64,
            work_max_ms: self.work_ms,
            clock_error_ms: self.clock_error_ms,
            user_agent: self.user_agent.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: u64 = 1_000_000;

    /// Three seconds from chart time 10, a jump to 5 at 2 s.
    fn track() -> Track {
        let mut tr = Track::default();
        for i in 0..750u64 {
            let ns = i * 4 * MS;
            let s = ns as f64 / 1e9;
            let after = s >= 2.0;
            tr.push(Point {
                ns,
                t: if after { 5.0 + s - 2.0 } else { 10.0 + s },
                jump: after as u64,
                moving: true,
            });
        }
        tr
    }

    #[test]
    fn a_late_play_head_and_a_missed_frame_are_counted() {
        let mut st = Steady::default();
        // 60 frames, 3 ms behind; one gap of three frames
        let drawn = (1..60)
            .map(|i| {
                let ns = i as f64 * 16.0 * MS as f64;
                (ns, 10.0 + ns / 1e9 - 0.003, 0)
            })
            .collect();
        let mut gaps_ms = vec![16.0; 58];
        gaps_ms.push(48.0);
        st.add(
            &Frames {
                drawn,
                gaps_ms,
                ..Default::default()
            },
            &track(),
        );
        let s = st.summary();
        assert!((s.off_mean_ms + 3.0).abs() < 0.01, "{s:?}");
        assert!((s.off_max_ms - 3.0).abs() < 0.01, "{s:?}");
        assert_eq!((s.dropped, s.longest_gap_ms), (2, 48.0));
    }

    #[test]
    fn a_jump_is_timed_and_never_compared_across() {
        let mut st = Steady::default();
        let f = |ms: u64, t: f64, jump: u64| ((ms * MS) as f64, t, jump);
        st.add(
            &Frames {
                // the frame at 2.01 s still shows the old place: not an error in the play head, but a late jump
                drawn: vec![
                    f(1990, 11.99, 0),
                    f(2010, 12.01, 0),
                    f(2030, 5.03, 1),
                    f(2050, 5.05, 1),
                ],
                ..Default::default()
            },
            &track(),
        );
        let s = st.summary();
        assert!(s.off_max_ms < 0.01, "{s:?}");
        assert_eq!(s.jumps, 1);
        assert!((s.jump_max_ms - 30.0).abs() < 0.01, "{s:?}");
    }

    #[test]
    fn nothing_measured_is_all_zeros() {
        assert_eq!(Steady::default().summary(), Summary::default());
    }
}
