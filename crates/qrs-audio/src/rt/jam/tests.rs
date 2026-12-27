//! The jam on its own: clicks and drum hits on their exact samples, and none of it allocating.

use super::*;
use crate::jam::drums::{DrumKit, DrumStyle, Inst};

struct Rig {
    jam: Jam,
    sh: JamShared,
    trash: rtrb::Producer<Trash>,
    _trash_rx: rtrb::Consumer<Trash>,
}

fn rig(rate: u32) -> Rig {
    let (trash, rx) = rtrb::RingBuffer::new(256);
    Rig {
        jam: Jam::new(rate),
        sh: JamShared::default(),
        trash,
        _trash_rx: rx,
    }
}

impl Rig {
    fn cmd(&mut self, c: JamCmd) {
        self.jam.command(c, &mut self.trash);
    }

    /// `frames` of output in blocks of `block`; returns the left channel.
    fn run(&mut self, frames: usize, block: usize) -> Vec<f32> {
        let mut out = Vec::with_capacity(frames);
        let mut mix = vec![0.0f32; block * 2];
        while out.len() < frames {
            let n = block.min(frames - out.len());
            mix[..2 * n].fill(0.0);
            self.jam.process(&mut mix[..2 * n], n, 0, &self.sh);
            out.extend(mix[..2 * n].chunks(2).map(|f| f[0]));
        }
        out
    }
}

/// A kit whose chosen instruments are a single sample of 1.0 (the rest silent): each hit is one exact sample.
fn impulse_kit(rate: u32, only: &[Inst]) -> Arc<DrumKit> {
    let mut k = DrumKit::new(rate);
    for (i, s) in k.sounds.iter_mut().enumerate() {
        *s = if only.iter().any(|&x| x as usize == i) {
            vec![1.0]
        } else {
            Vec::new()
        };
    }
    Arc::new(k)
}

fn hits(x: &[f32]) -> Vec<(usize, f32)> {
    x.iter()
        .enumerate()
        .filter(|(_, v)| v.abs() > 1e-6)
        .map(|(i, v)| (i, *v))
        .collect()
}

/// Frame of beat `b` from a start at frame 0: the first frame at or after it.
fn frame(b: f64, bpm: f64, rate: u32) -> usize {
    (b * 60.0 * rate as f64 / bpm - 1e-6).ceil() as usize
}

#[test]
fn the_click_lands_on_exact_samples() {
    for (bpm, block) in [(120.0, 256), (113.0, 333), (87.5, 97)] {
        let rate = 48000;
        let mut r = rig(rate);
        r.cmd(JamCmd::Kit(impulse_kit(rate, &[Inst::ClickAccent, Inst::Click])));
        r.cmd(JamCmd::Tempo(bpm));
        r.cmd(JamCmd::Meter(4));
        r.cmd(JamCmd::Click(ClickParams {
            on: true,
            accent: true,
            volume: 1.0,
        }));
        r.cmd(JamCmd::Start { count_in: 0 });
        let x = r.run(rate as usize * 6, block);
        let h = hits(&x);
        let beats = (6.0 * bpm / 60.0) as usize;
        assert!(h.len() >= beats, "{bpm}: {} clicks", h.len());
        for (k, &(at, v)) in h.iter().enumerate() {
            assert_eq!(at, frame(k as f64, bpm, rate), "{bpm} bpm, beat {k}");
            let want = if k % 4 == 0 { 1.0 } else { 0.7 };
            assert!((v - want).abs() < 1e-6, "beat {k}: {v}");
        }
    }
}

#[test]
fn a_tempo_change_carries_on_from_the_beat_it_is_on() {
    let rate = 48000;
    let mut r = rig(rate);
    r.cmd(JamCmd::Kit(impulse_kit(rate, &[Inst::ClickAccent, Inst::Click])));
    r.cmd(JamCmd::Click(ClickParams {
        on: true,
        accent: false,
        volume: 1.0,
    }));
    r.cmd(JamCmd::Start { count_in: 0 });
    // 120 bpm for 30000 frames (beat 1.25), then 60 bpm: beat 2 is 0.75 beats (36000 frames) on
    let a = r.run(30000, 500);
    r.cmd(JamCmd::Tempo(60.0));
    let b = r.run(100000, 500);
    let all: Vec<f32> = a.into_iter().chain(b).collect();
    let h: Vec<usize> = hits(&all).iter().map(|h| h.0).collect();
    assert_eq!(h[..4], [0, 24000, 66000, 114000]);
}

#[test]
fn a_count_in_clicks_a_bar_then_the_drums_come_in() {
    let rate = 8000;
    let mut r = rig(rate);
    r.cmd(JamCmd::Kit(impulse_kit(
        rate,
        &[Inst::ClickAccent, Inst::Click, Inst::Kick],
    )));
    r.cmd(JamCmd::Click(ClickParams {
        on: false,
        accent: true,
        volume: 1.0,
    }));
    r.cmd(JamCmd::Drums(DrumParams {
        on: true,
        style: DrumStyle::Rock,
        volume: 1.0,
        ..Default::default()
    }));
    r.cmd(JamCmd::Start { count_in: 1 });
    let x = r.run(8000 * 4, 64);
    let h = hits(&x);
    // 120 bpm at 8 kHz: 4000 frames a beat; four clicks, then the kick on bar 0's one
    let pos: Vec<usize> = h.iter().map(|h| h.0).collect();
    assert_eq!(pos[..5], [0, 4000, 8000, 12000, 16000]);
    assert!((h[0].1 - 1.0).abs() < 1e-6 && (h[1].1 - 0.7).abs() < 1e-6);
    assert!((h[4].1 - 0.8 * KIT_LEVEL).abs() < 1e-6, "the kick: {}", h[4].1);
}

#[test]
fn drum_patterns_play_on_their_ticks() {
    let rate = 48000;
    let bpm = 100.0;
    let groove = |style: DrumStyle, inst: Inst, fill_every: u32| {
        let mut r = rig(rate);
        r.cmd(JamCmd::Kit(impulse_kit(rate, &[inst])));
        r.cmd(JamCmd::Tempo(bpm));
        r.cmd(JamCmd::Click(ClickParams {
            on: false,
            ..Default::default()
        }));
        r.cmd(JamCmd::Drums(DrumParams {
            on: true,
            style,
            volume: 1.0,
            fill_every,
            ..Default::default()
        }));
        r.cmd(JamCmd::Start { count_in: 0 });
        // three bars
        let x = r.run(frame(12.0, bpm, rate), 300);
        hits(&x).iter().map(|h| h.0).collect::<Vec<_>>()
    };
    let at = |beats: &[f64]| beats.iter().map(|&b| frame(b, bpm, rate)).collect::<Vec<_>>();
    // rock: kick on 1, the "and" of 3, and 4 ("x.......x.x....."); snare on 2 and 4
    assert_eq!(
        groove(DrumStyle::Rock, Inst::Kick, 0),
        at(&[0.0, 2.0, 2.5, 4.0, 6.0, 6.5, 8.0, 10.0, 10.5])
    );
    assert_eq!(
        groove(DrumStyle::Rock, Inst::Snare, 0),
        at(&[1.0, 3.0, 5.0, 7.0, 9.0, 11.0])
    );
    // half-time: the snare on 3 only
    assert_eq!(groove(DrumStyle::HalfTime, Inst::Snare, 0), at(&[2.0, 6.0, 10.0]));
    // shuffle: hats on the beat and the third triplet
    let sh = groove(DrumStyle::Shuffle, Inst::HatClosed, 0);
    assert_eq!(sh[..4], at(&[0.0, 2.0 / 3.0, 1.0, 1.0 + 2.0 / 3.0])[..]);
    // funk: sixteenth hats, 15 of 16 a bar
    let funk = groove(DrumStyle::Funk, Inst::HatClosed, 0);
    assert_eq!(funk.iter().filter(|&&f| f < frame(4.0, bpm, rate)).count(), 15);
    assert_eq!(funk[1], frame(0.25, bpm, rate));
    // metal: sixteenth kicks
    assert_eq!(groove(DrumStyle::Metal, Inst::Kick, 0).len(), 48);
    // a fill every 2 bars: toms in bar 1's last beat, a crash on bar 2's one
    let toms = groove(DrumStyle::Rock, Inst::TomLow, 2);
    assert_eq!(toms, at(&[7.5, 7.75]));
    assert_eq!(groove(DrumStyle::Rock, Inst::Crash, 2), at(&[8.0]));
    assert!(groove(DrumStyle::Rock, Inst::TomLow, 0).is_empty());
}

#[test]
fn nothing_allocates_or_frees_on_the_audio_thread() {
    let rate = 48000;
    let mut r = rig(rate);
    // everything built first, as the engine does
    let kit = Arc::new(DrumKit::new(rate));
    let kit2 = Arc::new(DrumKit::new(rate));
    let mut cmds = vec![
        JamCmd::Kit(kit),
        JamCmd::Tempo(140.0),
        JamCmd::Click(ClickParams::default()),
        JamCmd::Drums(DrumParams {
            on: true,
            style: DrumStyle::Metal,
            fill_every: 2,
            ..Default::default()
        }),
        JamCmd::Start { count_in: 1 },
        JamCmd::Drums(DrumParams {
            on: true,
            style: DrumStyle::Funk,
            fill_every: 1,
            ..Default::default()
        }),
        JamCmd::Kit(kit2),
        JamCmd::Tempo(97.0),
        JamCmd::Stop,
    ];
    cmds.reverse();
    let mut mix = vec![0.0f32; 512 * 2];
    crate::alloc_count::watch();
    for block in 0..2000 {
        if block % 60 == 0
            && let Some(c) = cmds.pop()
        {
            r.jam.command(c, &mut r.trash);
        }
        let n = 128 + (block * 37) % 384;
        r.jam.process(&mut mix[..2 * n], n, 0, &r.sh);
    }
    let calls = crate::alloc_count::calls();
    assert!(cmds.is_empty());
    assert_eq!(calls, 0, "{calls} allocator calls on the audio thread");
}
