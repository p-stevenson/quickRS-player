//! The synth guitar's sound: a small amp sim its strings are played through (docs/PLAN.md §4.4, designed fresh). The
//! guitar you play is never processed: it's heard as it comes in.
//!
//! Chain: high-pass → noise gate → compressor → drive (pre-emphasis, 4x oversampled saturation) → tone stack
//! (bass, mid, treble, presence) → cabinet (speaker roll-off and resonance; skipped for bass and acoustic) →
//! chorus → delay → reverb → level.

pub mod dsp;

use dsp::{Biquad, Chorus, Compressor, Drive, Echo, Filter, Gate, Reverb, db_to_gain};

/// The knobs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToneParams {
    /// Noise gate threshold, dB (-80 = off).
    pub gate: f32,
    /// Compression 0..10.
    pub comp: f32,
    /// Drive, dB 0..40.
    pub drive: f32,
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub presence: f32,
    /// Mix 0..1.
    pub chorus: f32,
    /// Mix 0..0.6.
    pub delay: f32,
    /// Seconds 0.05..0.8.
    pub delay_time: f32,
    /// 0..0.8.
    pub feedback: f32,
    /// Wet 0..0.6.
    pub reverb: f32,
    /// 0..1.
    pub room: f32,
    /// Output, dB -24..12.
    pub volume: f32,
    /// Speaker cabinet simulation.
    pub cab: bool,
}

impl Default for ToneParams {
    fn default() -> Self {
        ToneParams {
            gate: -56.0,
            comp: 3.0,
            drive: 10.0,
            bass: 0.0,
            mid: 0.0,
            treble: 0.0,
            presence: 0.0,
            chorus: 0.0,
            delay: 0.0,
            delay_time: 0.32,
            feedback: 0.3,
            reverb: 0.12,
            room: 0.3,
            volume: 0.0,
            cab: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Clean,
    Crunch,
    Lead,
    Bass,
    Acoustic,
}

impl Preset {
    pub const ALL: [Preset; 5] = [
        Preset::Clean,
        Preset::Crunch,
        Preset::Lead,
        Preset::Bass,
        Preset::Acoustic,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Preset::Clean => "Clean",
            Preset::Crunch => "Crunch",
            Preset::Lead => "Lead",
            Preset::Bass => "Bass",
            Preset::Acoustic => "Acoustic",
        }
    }

    pub fn params(self) -> ToneParams {
        let base = ToneParams {
            chorus: 0.0,
            delay: 0.0,
            ..ToneParams::default()
        };
        match self {
            Preset::Clean => ToneParams {
                gate: -58.0,
                comp: 4.0,
                drive: 2.0,
                treble: 1.0,
                reverb: 0.12,
                room: 0.25,
                volume: 0.0,
                ..base
            },
            Preset::Crunch => ToneParams {
                gate: -52.0,
                comp: 0.0,
                drive: 24.0,
                mid: 3.0,
                treble: -1.0,
                reverb: 0.1,
                room: 0.2,
                ..base
            },
            Preset::Lead => ToneParams {
                gate: -52.0,
                comp: 5.0,
                drive: 34.0,
                mid: 4.0,
                delay: 0.16,
                delay_time: 0.32,
                feedback: 0.25,
                reverb: 0.14,
                room: 0.35,
                ..base
            },
            Preset::Bass => ToneParams {
                gate: -60.0,
                comp: 5.0,
                drive: 0.0,
                bass: 3.0,
                mid: -1.0,
                treble: -2.0,
                presence: -3.0,
                reverb: 0.0,
                cab: false,
                ..base
            },
            Preset::Acoustic => ToneParams {
                gate: -80.0,
                comp: 3.0,
                drive: 0.0,
                bass: -3.0,
                presence: 2.0,
                reverb: 0.15,
                room: 0.3,
                cab: false,
                ..base
            },
        }
    }
}

/// The running amp sim.
pub struct ToneChain {
    rate: f32,
    p: ToneParams,
    hpf: Biquad,
    gate: Gate,
    comp: Compressor,
    comp_on: bool,
    pre: Biquad,
    drive: Drive,
    drive_on: bool,
    drive_comp: f32,
    bass: Biquad,
    mid: Biquad,
    treble: Biquad,
    presence: Biquad,
    cab: [Biquad; 4],
    chorus: Chorus,
    echo: Echo,
    reverb: Reverb,
    level: f32,
    level_target: f32,
}

impl ToneChain {
    pub fn new(rate: u32, p: ToneParams) -> ToneChain {
        let r = rate as f32;
        let mut c = ToneChain {
            rate: r,
            p,
            hpf: Biquad::new(r, Filter::HighPass { f: 80.0, q: 0.707 }),
            gate: Gate::new(r),
            comp: Compressor::new(r),
            comp_on: false,
            pre: Biquad::new(
                r,
                Filter::Peak {
                    f: 720.0,
                    q: 0.8,
                    db: 0.0,
                },
            ),
            drive: Drive::new(r),
            drive_on: false,
            drive_comp: 1.0,
            bass: Biquad::new(r, Filter::LowShelf { f: 120.0, db: 0.0 }),
            mid: Biquad::new(
                r,
                Filter::Peak {
                    f: 800.0,
                    q: 0.8,
                    db: 0.0,
                },
            ),
            treble: Biquad::new(r, Filter::HighShelf { f: 3200.0, db: 0.0 }),
            presence: Biquad::new(
                r,
                Filter::Peak {
                    f: 5000.0,
                    q: 1.0,
                    db: 0.0,
                },
            ),
            cab: [
                Biquad::new(r, Filter::HighPass { f: 90.0, q: 0.7 }),
                Biquad::new(
                    r,
                    Filter::Peak {
                        f: 2400.0,
                        q: 1.4,
                        db: 3.0,
                    },
                ),
                Biquad::new(r, Filter::LowPass { f: 5400.0, q: 0.8 }),
                Biquad::new(r, Filter::LowPass { f: 6200.0, q: 0.6 }),
            ],
            chorus: Chorus::new(r),
            echo: Echo::new(r),
            reverb: Reverb::new(r),
            level: 1.0,
            level_target: 1.0,
        };
        c.update(p);
        c.level = c.level_target;
        c
    }

    /// New knob values on the running chain.
    pub fn update(&mut self, p: ToneParams) {
        let r = self.rate;
        self.p = p;
        self.hpf.set(
            r,
            Filter::HighPass {
                f: if p.cab { 80.0 } else { 35.0 },
                q: 0.707,
            },
        );
        self.gate.set_threshold_db(p.gate);
        self.comp_on = p.comp > 0.05;
        self.comp.threshold_db = -14.0 - 2.0 * p.comp;
        self.comp.ratio = 1.0 + p.comp * 0.7;
        self.comp.makeup = db_to_gain(p.comp * 0.9);
        self.drive_on = p.drive > 0.5;
        self.pre.set(
            r,
            Filter::Peak {
                f: 720.0,
                q: 0.8,
                db: (p.drive / 40.0) * 6.0,
            },
        );
        self.drive.gain = db_to_gain(p.drive);
        // keep the level roughly constant as the drive goes up
        self.drive_comp = db_to_gain(-p.drive * 0.45);
        self.bass.set(r, Filter::LowShelf { f: 120.0, db: p.bass });
        self.mid.set(
            r,
            Filter::Peak {
                f: 800.0,
                q: 0.8,
                db: p.mid,
            },
        );
        self.treble.set(
            r,
            Filter::HighShelf {
                f: 3200.0,
                db: p.treble,
            },
        );
        self.presence.set(
            r,
            Filter::Peak {
                f: 5000.0,
                q: 1.0,
                db: p.presence,
            },
        );
        self.chorus.mix = p.chorus;
        self.echo.mix = p.delay;
        self.echo.time_s = p.delay_time;
        self.echo.feedback = p.feedback;
        self.reverb.wet = p.reverb;
        self.reverb.room = p.room;
        self.reverb.dry = 1.0 - p.reverb * 0.4;
        self.level_target = db_to_gain(p.volume);
    }

    pub fn params(&self) -> ToneParams {
        self.p
    }
}

impl ToneChain {
    /// Process mono samples in place.
    pub fn process(&mut self, x: &mut [f32]) {
        let n = x.len().max(1) as f32;
        let step = (self.level_target - self.level) / n;
        for s in x.iter_mut() {
            let mut v = self.hpf.tick(*s);
            v = self.gate.tick(v);
            if self.comp_on {
                v = self.comp.tick(v);
            }
            if self.drive_on {
                v = self.drive.tick(self.pre.tick(v)) * self.drive_comp;
            }
            v = self
                .presence
                .tick(self.treble.tick(self.mid.tick(self.bass.tick(v))));
            if self.p.cab {
                for b in &mut self.cab {
                    v = b.tick(v);
                }
            }
            if self.p.chorus > 0.005 {
                v = self.chorus.tick(v);
            }
            if self.p.delay > 0.005 {
                v = self.echo.tick(v);
            }
            v = self.reverb.tick(v);
            self.level += step;
            *s = v * self.level;
        }
        self.level = self.level_target;
    }
}

#[cfg(test)]
mod tests {
    use super::dsp::{rms, sine};
    use super::*;

    fn run(preset: Preset, x: &[f32]) -> Vec<f32> {
        let mut t = ToneChain::new(48000, preset.params());
        let mut y = x.to_vec();
        for chunk in y.chunks_mut(128) {
            t.process(chunk);
        }
        y
    }

    #[test]
    fn every_preset_is_finite_bounded_and_keeps_a_sensible_level() {
        let x = sine(48000.0, 196.0, 48000, 0.3);
        for p in Preset::ALL {
            let y = run(p, &x);
            assert!(y.iter().all(|v| v.is_finite()), "{p:?}");
            let level = rms(&y[24000..]);
            assert!((0.03..1.5).contains(&level), "{p:?}: rms {level}");
        }
    }

    #[test]
    fn silence_stays_silent() {
        let x = vec![0.0f32; 48000];
        for p in Preset::ALL {
            let y = run(p, &x);
            assert!(rms(&y) < 1e-4, "{p:?}");
        }
    }

    #[test]
    fn knob_changes_apply_in_place() {
        let mut t = ToneChain::new(48000, Preset::Clean.params());
        let mut p = t.params();
        p.volume = -12.0;
        t.update(p);
        let mut x = sine(48000.0, 440.0, 9600, 0.2);
        t.process(&mut x);
        assert_eq!(t.params().volume, -12.0);
    }

    #[test]
    fn cost_per_block_is_small() {
        let mut t = ToneChain::new(48000, Preset::Lead.params());
        let mut x = sine(48000.0, 196.0, 128, 0.3);
        let start = std::time::Instant::now();
        for _ in 0..375 {
            // 1 s of audio in 128-frame blocks
            t.process(&mut x);
        }
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        // debug builds are slow; release is ~10x faster. Keep well under real time even in debug.
        assert!(ms < 900.0, "{ms} ms for 1 s of audio");
    }
}
