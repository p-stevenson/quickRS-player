//! The practice rules (new in quickRS, P37.11, owner request; D119-D121): how the practice features go together,
//! kept in one place so each feature asks here instead of checking the others itself.
//! - The practice range (D119): one stretch being practised, `loop_a`..`loop_b`. A drag across the tab, `[` `]`,
//!   L (a section) or a saved lick each set it (`set_range`), replacing the one before; `\`, Ctrl+[, the
//!   selection's x or Esc clear it (`clear_range`).
//!   Setting a range with the playhead outside it takes the playhead to its lead-in. The loop catches the song only
//!   when it plays out of the range's end (a seek past it plays on from there; the range waits); Home in a range is
//!   its lead-in, Home again the song's start; a jump to another section moves a section's loop with it.
//! - Speed (D120): whatever plays the song plays at the speed set: the song and its loops, and the selection's
//!   player (restarted at the new speed).
//! - The count-in (D121): config `countdown` (on by default). Every "play from here" that counted in goes through
//!   `count_in`: a song opening, the first Play, the whole song again. A seek during a count-in keeps counting in
//!   from the new place. Off, they all play at once.

use std::time::{Duration, Instant};

use super::{COUNTDOWN, LOOP_LEAD_IN, PlayerView};
use crate::state::AppState;

/// Where the practice range came from (what follows it: a section's loop moves with a jump to another section).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RangeFrom {
    /// `[` and `]`.
    Marks,
    /// L: this section (its index).
    Section(usize),
    /// A drag across the tab, Ctrl+click or its right-click menu (the tab's selection shows it).
    Selection,
    /// A saved lick.
    Lick,
}

/// Home within this of the range's lead-in goes to the song's start.
const HOME_AGAIN: f64 = 0.3;

impl PlayerView {
    // -- the count-in (D121) ---------------------------------------------------------------------------------

    /// Play from where the song is: after the count-in when it's on, else at once.
    pub(super) fn count_in(&mut self) {
        self.fresh = false;
        if self.countdown_on {
            self.countdown_until = Some(Instant::now() + Duration::from_secs_f32(COUNTDOWN));
        } else {
            self.countdown_until = None;
            if !self.transport.playing() {
                self.transport.play();
            }
        }
    }

    /// The count-in key (Shift C): on or off everywhere, kept in config.json.
    pub(super) fn toggle_countdown(&mut self, st: &mut AppState) {
        self.countdown_on = !self.countdown_on;
        st.config.set("countdown", self.countdown_on);
        if !self.countdown_on && self.countdown_until.take().is_some() {
            // (counting in now: play at once)
            self.transport.play();
        }
        if self.countdown_on {
            self.say("Count-in on: ", "3, 2, 1 before the song or a loop");
        } else {
            self.say("Count-in off: ", "everything plays at once");
        }
    }

    // -- the practice range (D119) ---------------------------------------------------------------------------

    /// The range being practised, if there's one.
    pub(super) fn range(&self) -> Option<(f64, f64)> {
        self.loop_a.zip(self.loop_b).filter(|(a, b)| b > a)
    }

    /// Practise [a, b] (chart seconds): it replaces the range (and a selection that isn't it); its passes start
    /// again; with the playhead outside it, the playhead goes to its lead-in (playing on, or stopped there).
    pub(super) fn set_range(&mut self, a: f64, b: f64, from: RangeFrom) {
        if from != RangeFrom::Selection {
            self.tab.sel = None;
        }
        self.stop_synth();
        self.loop_a = Some(a);
        self.loop_b = Some(b);
        self.range_from = Some(from);
        self.loop_passes = 0;
        self.loop_acc = None;
        let now = self.now();
        if now < a - LOOP_LEAD_IN - 0.05 || now >= b {
            self.seek_lead_in(a);
        }
    }

    /// To the lead-in of a stretch starting at chart time `a`: `LOOP_LEAD_IN` before it (not before the chart's
    /// start), as song time (`seek` takes song time: the chart's sync offset added, wherever a lead-in is sought).
    pub(super) fn seek_lead_in(&mut self, a: f64) {
        self.seek(lead_in_song_time(a, self.offset));
    }

    /// No range: the loop, the selection, all go.
    pub(super) fn clear_range(&mut self) {
        self.loop_a = None;
        self.loop_b = None;
        self.range_from = None;
        self.loop_passes = 0;
        self.loop_acc = None;
        self.tab.sel = None;
        self.stop_synth(); // (also a passage still going round after its selection went)
    }

    /// Every frame while playing: the song played out of the range's end goes round. One that jumped past the end
    /// (a seek: `prev` is none or already past it) plays on.
    pub(super) fn loop_due(&self, prev: Option<f64>, now: f64) -> bool {
        let Some((a, b)) = self.range() else {
            return false;
        };
        now >= b && prev.is_some_and(|p| p < b && p >= a - LOOP_LEAD_IN - 1.0)
    }

    /// Home: the range's lead-in (again: the song's start), else the song's start.
    pub(super) fn restart(&mut self) {
        if let Some((a, _)) = self.range() {
            let lead = (a - LOOP_LEAD_IN).max(0.0);
            if (self.now() - lead).abs() > HOME_AGAIN {
                self.seek(lead + self.offset);
                self.say("Restart the loop", "  \u{b7}  Home again: the song's start");
                return;
            }
        }
        self.seek(0.0);
        self.say("Restart", "");
    }

    /// A jump to section `i` (the menu, Page Up / Down): a section's loop moves with it.
    pub(super) fn range_follows_section(&mut self, i: usize) {
        if !matches!(self.range_from, Some(RangeFrom::Section(_))) || self.range().is_none() {
            return;
        }
        let Some(sec) = self.chart.sections.get(i).cloned() else {
            return;
        };
        self.loop_a = Some(sec.start);
        self.loop_b = Some(sec.end);
        self.range_from = Some(RangeFrom::Section(i));
        self.loop_passes = 0;
        self.loop_acc = None;
    }

    // -- speed (D120) ------------------------------------------------------------------------------------------

    /// A new speed took over: what else is playing the song follows it.
    pub(super) fn speed_applied(&mut self) {
        if self.synth.state != qrs_audio::synth::SynthState::Idle && self.tab.sel.is_some() {
            self.play_selection(false); // (the selection again, at the new speed)
        }
    }
}

/// The song time of the lead-in to a stretch starting at chart time `a`, with the chart's sync `offset` (song time
/// = chart time + offset): `LOOP_LEAD_IN` before `a`, not before the chart's start.
pub(super) fn lead_in_song_time(a: f64, offset: f64) -> f64 {
    (a - LOOP_LEAD_IN).max(0.0) + offset
}

/// A loop's key in what's kept per loop: its ends in milliseconds.
pub(super) fn loop_key(a: f64, b: f64) -> (i64, i64) {
    ((a * 1000.0).round() as i64, (b * 1000.0).round() as i64)
}

/// "Bars 5-11" for the stretch [a, b] of a part ("Bar 5", "The loop").
pub(super) fn bars_label(arr: &qrs_formats::Arrangement, a: f64, b: f64) -> String {
    let bars = qrs_analysis::similar::Bars::new(arr);
    let range = bars.in_span(a, b);
    let (b0, b1) = (
        bars.bars.get(range.start).map(|b| b.number),
        bars.bars.get(range.end.saturating_sub(1)).map(|b| b.number),
    );
    match (b0, b1) {
        (Some(a), Some(b)) if a != b && !range.is_empty() => format!("Bars {a}-{b}"),
        (Some(a), _) if !range.is_empty() => format!("Bar {a}"),
        _ => "The loop".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lead_in_is_the_same_stretch_of_chart_whatever_the_offset() {
        for offset in [-2.0, -0.3, 0.0, 0.25, 1.0] {
            // (chart time = song time - offset: always 1.5 s before the stretch)
            assert!((lead_in_song_time(10.0, offset) - offset - (10.0 - LOOP_LEAD_IN)).abs() < 1e-9);
        }
        // not before the chart's start
        assert!((lead_in_song_time(0.5, 0.25) - 0.25).abs() < 1e-9);
    }

    #[test]
    fn a_loop_key_is_its_ends_in_ms() {
        assert_eq!(loop_key(1.0004, 2.5), (1000, 2500));
    }
}
