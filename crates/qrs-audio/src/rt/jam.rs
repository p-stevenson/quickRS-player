//! The jam on the output audio thread (P22.4): the metronome and the drum loop, timed by frames of the output: a
//! click or a drum hit lands on the exact sample its beat falls on. The timing tool and the Output step play it.
//!
//! - The transport: beats are a straight line through the output's frames (`anchor_t`, `anchor_beat`, the bpm); a
//!   tempo change re-anchors where it's applied. Beat `b` sounds at frame `ceil(anchor_t + (b - anchor_beat) *
//!   frames per beat)`. Drums and the click run on a grid of 12 ticks a beat (sixteenths and triplets).
//! - Drum hits and clicks are one-shot voices (a fixed pool) reading the kit's clips; a closed hat chokes an open
//!   one.
//!
//! No allocation, locks or I/O: everything new comes in through `JamCmd`, everything let go goes to the trash.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use super::{Trash, discard};
use crate::clock::{ClockCell, SongClock};
use crate::jam::drums::{Inst, TICKS_PER_BEAT};
use crate::jam::{ClickParams, DrumKit, DrumParams};

const MAX_VOICES: usize = 32;
/// The kit's level under its volume knob: a full groove (kick, snare, hats and a crash at once) peaks near -6 dBFS
/// at the default volume, under the guitar.
pub const KIT_LEVEL: f32 = 0.5;

/// What the jam publishes for the page.
pub struct JamShared {
    /// Beats as a clock: `song_time` is the beat heard at `wall_ns`, `rate` beats a second while running.
    pub clock: ClockCell,
    pub beats_per_bar: AtomicU32,
    pub bpm: AtomicU64,
}

impl Default for JamShared {
    fn default() -> Self {
        JamShared {
            clock: ClockCell::default(),
            beats_per_bar: AtomicU32::new(4),
            bpm: AtomicU64::new(120f64.to_bits()),
        }
    }
}

/// Commands for the jam (inside `OutCmd::Jam`).
pub enum JamCmd {
    Tempo(f64),
    Meter(u32),
    /// Start the click / drums from bar 0, after `count_in` bars of click.
    Start {
        count_in: u32,
    },
    Stop,
    Click(ClickParams),
    Drums(DrumParams),
    Kit(Arc<DrumKit>),
}

#[derive(Clone, Copy)]
struct Transport {
    running: bool,
    bpm: f64,
    bpb: u32,
    anchor_t: u64,
    anchor_beat: f64,
    rate: f64,
}

impl Transport {
    /// Frames per beat.
    fn spb(&self) -> f64 {
        60.0 * self.rate / self.bpm
    }
    /// The beat at frame `t` (stopped: where it stopped).
    fn beat_at(&self, t: u64) -> f64 {
        if !self.running {
            return self.anchor_beat;
        }
        self.anchor_beat + (t as f64 - self.anchor_t as f64) / self.spb()
    }
    /// The first frame at or after beat `b`.
    fn frame_of(&self, b: f64) -> i64 {
        self.anchor_t as i64 + ((b - self.anchor_beat) * self.spb() - 1e-6).ceil() as i64
    }
    fn reanchor(&mut self, t: u64) {
        self.anchor_beat = self.beat_at(t);
        self.anchor_t = t;
    }
}

#[derive(Clone, Copy, Default)]
struct Voice {
    active: bool,
    inst: u8,
    /// Samples into the sound.
    pos: usize,
    /// Frame in the current block it starts at (0 once it's playing).
    start: usize,
    gl: f32,
    gr: f32,
    /// Choked: fades from `fade_from` to silence at `end` (sound sample indexes).
    fade_from: usize,
    end: usize,
}

pub struct Jam {
    /// Output frames since the jam started (its timeline).
    t: u64,
    tr: Transport,
    click: ClickParams,
    drums: DrumParams,
    kit: Option<Arc<DrumKit>>,
    voices: [Voice; MAX_VOICES],
}

impl Jam {
    pub fn new(rate: u32) -> Jam {
        Jam {
            t: 0,
            tr: Transport {
                running: false,
                bpm: 120.0,
                bpb: 4,
                anchor_t: 0,
                anchor_beat: 0.0,
                rate: rate as f64,
            },
            click: ClickParams::default(),
            drums: DrumParams::default(),
            kit: None,
            voices: [Voice::default(); MAX_VOICES],
        }
    }

    /// Frames since the jam started.
    pub fn timeline(&self) -> u64 {
        self.t
    }

    pub fn command(&mut self, cmd: JamCmd, trash: &mut rtrb::Producer<Trash>) {
        let t0 = self.t;
        match cmd {
            JamCmd::Tempo(bpm) => {
                self.tr.reanchor(t0);
                self.tr.bpm = bpm.clamp(20.0, 400.0);
            }
            JamCmd::Meter(b) => {
                self.tr.reanchor(t0);
                self.tr.bpb = b.clamp(1, 16);
            }
            JamCmd::Start { count_in } => {
                self.tr.running = true;
                self.tr.anchor_t = t0;
                self.tr.anchor_beat = -((count_in.min(8) * self.tr.bpb) as f64);
            }
            JamCmd::Stop => {
                self.tr.reanchor(t0);
                self.tr.running = false;
            }
            JamCmd::Click(p) => self.click = p,
            JamCmd::Drums(p) => self.drums = p,
            JamCmd::Kit(k) => {
                if let Some(old) = self.kit.replace(k) {
                    discard(trash, Trash::Kit(old));
                }
            }
        }
    }

    // -- the block -------------------------------------------------------------------------------------------

    fn trigger(&mut self, inst: Inst, gain: f32, at: usize) {
        if gain <= 0.0 {
            return;
        }
        let Some(kit) = self.kit.as_ref() else { return };
        let len = kit.sound(inst).len();
        if inst == Inst::HatClosed {
            // the closed hat chokes an open one
            for v in self.voices.iter_mut() {
                if v.active && v.inst == Inst::HatOpen as u8 && at >= v.start {
                    let idx = v.pos + (at - v.start);
                    v.fade_from = v.fade_from.min(idx);
                    v.end = v.end.min(idx + 96);
                }
            }
        }
        let slot = match self.voices.iter().position(|v| !v.active) {
            Some(i) => i,
            None => {
                // steal the voice furthest into its sound
                let mut best = 0;
                for (i, v) in self.voices.iter().enumerate() {
                    if v.pos > self.voices[best].pos {
                        best = i;
                    }
                }
                best
            }
        };
        let pan = inst.pan();
        self.voices[slot] = Voice {
            active: true,
            inst: inst as u8,
            pos: 0,
            start: at,
            gl: gain * (1.0 - pan).min(1.0),
            gr: gain * (1.0 + pan).min(1.0),
            fade_from: len,
            end: len,
        };
    }

    /// Clicks and drum hits on the ticks that fall in this block.
    fn schedule(&mut self, t0: u64, frames: usize) {
        let tr = self.tr;
        let end = (t0 + frames as u64) as i64;
        let tpb = TICKS_PER_BEAT as i64;
        let mut g = (tr.beat_at(t0) * tpb as f64).floor() as i64 - 1;
        loop {
            let f = tr.frame_of(g as f64 / tpb as f64);
            if f >= end {
                break;
            }
            if f >= t0 as i64 {
                self.tick(g, (f - t0 as i64) as usize);
            }
            g += 1;
        }
    }

    fn tick(&mut self, g: i64, at: usize) {
        let tpb = TICKS_PER_BEAT as i64;
        let bpb = self.tr.bpb as i64;
        let per_bar = tpb * bpb;
        let bar = g.div_euclid(per_bar);
        let in_bar = g.rem_euclid(per_bar);
        let (beat, sub) = (in_bar / tpb, in_bar % tpb);
        if sub == 0 && (self.click.on || bar < 0) {
            let accent = beat == 0 && (self.click.accent || bar < 0);
            let (inst, g) = if accent {
                (Inst::ClickAccent, 1.0)
            } else {
                (Inst::Click, 0.7)
            };
            self.trigger(inst, g * self.click.volume, at);
        }
        if !self.drums.on || bar < 0 {
            return;
        }
        let Some(kit) = self.kit.clone() else { return };
        let d = self.drums;
        let (groove, fill) = &kit.patterns[d.style.index().min(kit.patterns.len() - 1)];
        let every = d.fill_every as i64;
        let fill_bar = every > 0 && (bar + 1) % every == 0;
        let (pat, pb) = if fill_bar && beat + 2 >= bpb {
            (fill, 4 - (bpb - beat))
        } else {
            (groove, beat % 4)
        };
        let groups = [d.kick, d.snare, d.hats];
        let ptick = (pb.clamp(0, 3) * tpb + sub) as u32;
        for h in pat.at(ptick) {
            let gain = h.vel * d.volume * KIT_LEVEL * groups[h.inst.group().min(2)];
            self.trigger(h.inst, gain, at);
        }
        if every > 0 && bar > 0 && bar % every == 0 && in_bar == 0 {
            self.trigger(Inst::Crash, 0.8 * d.volume * KIT_LEVEL * d.hats, at);
        }
    }

    fn render_voices(&mut self, mix: &mut [f32], frames: usize) {
        let Some(kit) = self.kit.as_ref() else {
            for v in self.voices.iter_mut() {
                v.active = false;
            }
            return;
        };
        for v in self.voices.iter_mut().filter(|v| v.active) {
            let s = &kit.sounds[(v.inst as usize).min(kit.sounds.len() - 1)];
            let end = v.end.min(s.len());
            let mut i = v.start;
            let mut idx = v.pos;
            while i < frames && idx < end {
                let mut x = s[idx];
                if idx >= v.fade_from {
                    x *= (end - idx) as f32 / (end - v.fade_from).max(1) as f32;
                }
                mix[2 * i] += x * v.gl;
                mix[2 * i + 1] += x * v.gr;
                i += 1;
                idx += 1;
            }
            v.pos = idx;
            v.start = 0;
            if idx >= end {
                v.active = false;
            }
        }
    }

    /// One block: `mix` is stereo (2 x frames), `wall_ns` when the block's first frame is heard.
    pub fn process(&mut self, mix: &mut [f32], frames: usize, wall_ns: u64, sh: &JamShared) {
        let t0 = self.t;
        if self.tr.running {
            self.schedule(t0, frames);
        }
        self.render_voices(mix, frames);
        self.t += frames as u64;
        self.publish(t0, frames, wall_ns, sh);
    }

    fn publish(&self, t0: u64, frames: usize, wall_ns: u64, sh: &JamShared) {
        let tr = &self.tr;
        let running = tr.running;
        sh.clock.store(&SongClock {
            wall_ns,
            song_time: tr.beat_at(t0),
            rate: if running { tr.bpm / 60.0 } else { 0.0 },
            limit: tr.beat_at(t0 + frames as u64),
            playing: running,
        });
        sh.beats_per_bar.store(tr.bpb, Ordering::Relaxed);
        sh.bpm.store(tr.bpm.to_bits(), Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests;
