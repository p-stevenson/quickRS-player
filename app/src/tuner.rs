//! The tuner's ear: what pitch the guitar is at now, as quickRS's own tuner reads it (the McLeod method, the middle of
//! the last five readings). The page says which string that is and draws the strobe (ui/tuner.js).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use qrs_analysis::SampleSource;
use qrs_analysis::instrument::{Instrument, pitch_for};
use qrs_analysis::pitch::hz_to_midi;
use qrs_analysis::spectrum::Spectra;

/// How often it looks, and how long a pitch stays once nothing is heard.
const EVERY: Duration = Duration::from_millis(50);
const HOLD: Duration = Duration::from_millis(1500);
/// Quieter than this is no string, and below this clarity no one pitch.
const QUIET: f32 = 0.002;
const CLEAR: f64 = 0.85;

#[derive(Default)]
pub struct Tuner {
    spectra: Spectra,
    sound: Vec<f32>,
    last: VecDeque<f64>,
    looked: Option<Instant>,
    heard: Option<Instant>,
    /// The pitch as a MIDI note, to half a cent.
    pitch: Option<f64>,
}

impl Tuner {
    /// The pitch at `now`, looking again when it's time to.
    pub fn listen(
        &mut self,
        source: &impl SampleSource,
        level: f32,
        bass: bool,
        now: Instant,
    ) -> Option<f64> {
        if self.looked.is_some_and(|at| now.duration_since(at) < EVERY) {
            return self.pitch;
        }
        self.looked = Some(now);
        if let Some(midi) = self.read(source, level, bass) {
            self.last.push_back(midi);
            if self.last.len() > 5 {
                self.last.pop_front();
            }
            let mut sorted: Vec<f64> = self.last.iter().copied().collect();
            sorted.sort_by(f64::total_cmp);
            self.pitch = Some((sorted[sorted.len() / 2] * 200.0).round() / 200.0);
            self.heard = Some(now);
        } else if self.heard.is_none_or(|at| now.duration_since(at) > HOLD) {
            self.last.clear();
            self.pitch = None;
        }
        self.pitch
    }

    fn read(&mut self, source: &impl SampleSource, level: f32, bass: bool) -> Option<f64> {
        if level <= QUIET {
            return None;
        }
        let rate = source.rate();
        let (inst, window) = if bass {
            (Instrument::Bass, Instrument::Bass.pitch_window(rate))
        } else {
            // (as long a stretch of sound at 96 kHz as at 48)
            let times = (rate as usize / 48_000).max(1).next_power_of_two();
            (Instrument::Guitar, Instrument::Guitar.pitch_window(rate) * times)
        };
        self.sound.resize(window, 0.0);
        if !source.latest(&mut self.sound) {
            return None;
        }
        let (hz, clarity) = pitch_for(inst, &mut self.spectra, &self.sound, rate);
        (hz > 0.0 && clarity > CLEAR).then(|| hz_to_midi(hz))
    }
}

#[cfg(test)]
mod tests {
    use qrs_analysis::testsig::ks_pluck;

    use super::*;

    struct Tape(Vec<f32>, u32);

    impl SampleSource for Tape {
        fn rate(&self) -> u32 {
            self.1
        }
        fn written(&self) -> u64 {
            self.0.len() as u64
        }
        fn read(&self, start: u64, out: &mut [f32]) -> bool {
            let s = start as usize;
            let Some(x) = self.0.get(s..s + out.len()) else {
                return false;
            };
            out.copy_from_slice(x);
            true
        }
        fn latest(&self, out: &mut [f32]) -> bool {
            self.0.len() >= out.len() && self.read((self.0.len() - out.len()) as u64, out)
        }
    }

    #[test]
    fn every_string_reads_to_a_cent_or_two() {
        let t0 = Instant::now();
        for rate in [48_000, 96_000] {
            // (drop C to the high e, in tune and out of it)
            for (midi, bass) in [36, 38, 40, 45, 50, 55, 59, 64]
                .map(|m| (m, false))
                .into_iter()
                .chain([(28, true), (43, true)])
            {
                for cents in [-30.0, -4.0, 0.0, 12.0] {
                    let want = midi as f64 + cents / 100.0;
                    let tape = Tape(ks_pluck(want, rate, 0.6, 0.5, 0.5, 7), rate);
                    let got = Tuner::default().listen(&tape, 0.2, bass, t0);
                    let off = (got.unwrap_or(0.0) - want) * 100.0;
                    assert!(off.abs() < 2.0, "{want} at {rate}: {got:?}");
                }
            }
        }
    }

    #[test]
    fn a_pitch_is_held_a_moment_then_let_go() {
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        let tape = Tape(ks_pluck(45.0, 48_000, 0.6, 0.5, 0.5, 7), 48_000);
        let mut tuner = Tuner::default();
        assert_eq!(tuner.listen(&tape, 0.0, false, t0), None);
        let heard = tuner.listen(&tape, 0.2, false, at(60));
        assert!(heard.is_some());
        assert_eq!(tuner.listen(&tape, 0.0, false, at(1000)), heard);
        assert_eq!(tuner.listen(&tape, 0.0, false, at(1700)), None);
    }
}
