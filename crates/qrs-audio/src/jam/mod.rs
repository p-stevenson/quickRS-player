//! The metronome and drums (P22.4) the timing tool counts with and the Output step balances the guitar against.
//!
//! What runs on the audio thread is in `rt/jam.rs`; this module holds what the app sets (plain values sent over the
//! output's command queue), what it reads back (`JamState`) and the drum kit, built off the audio thread (`drums`).
//! `Engine` (engine.rs) has the methods: `set_jam_tempo`, `jam_play`, `set_click`, `set_drums`, `jam`...

pub mod drums;

pub use drums::{DrumKit, DrumStyle};

/// The metronome's click.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClickParams {
    pub on: bool,
    /// Beat one louder and higher.
    pub accent: bool,
    /// 0..1 (and a little over).
    pub volume: f32,
}

impl Default for ClickParams {
    fn default() -> Self {
        ClickParams {
            on: true,
            accent: true,
            volume: 0.6,
        }
    }
}

/// The drum loop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrumParams {
    pub on: bool,
    pub style: DrumStyle,
    /// The kit's level, and each part's (the page's VOL, KICK, SNARE, HAT).
    pub volume: f32,
    pub kick: f32,
    pub snare: f32,
    pub hats: f32,
    /// A fill in the last two beats of every n-th bar (0: no fills), a crash on the bar after.
    pub fill_every: u32,
}

impl Default for DrumParams {
    fn default() -> Self {
        DrumParams {
            on: false,
            style: DrumStyle::Rock,
            volume: 0.7,
            kick: 1.0,
            snare: 1.0,
            hats: 1.0,
            fill_every: 0,
        }
    }
}

/// The jam as the page shows it (read whenever it repaints).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct JamState {
    /// The click / drums are playing.
    pub running: bool,
    pub bpm: f64,
    pub beats_per_bar: u32,
    /// Beats since bar 0's downbeat, as heard now (negative in the count-in).
    pub beat: f64,
    /// The bar (negative in the count-in), the beat in it (0-based) and how far through that beat (0..1): the
    /// beat light is on for the first part of each beat.
    pub bar: i64,
    pub beat_in_bar: u32,
    pub phase: f64,
}
