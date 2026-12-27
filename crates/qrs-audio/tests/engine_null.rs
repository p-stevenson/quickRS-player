//! The engine end to end on the null devices (no sound card): transport, clock, previews, the guitar path in
//! duplex and two-clock mode, onsets, reopening.

use std::sync::Arc;
use std::time::Duration;

use qrs_audio::backend::{Backend, BufferSize, DeviceId};
use qrs_audio::decode::SongBuffer;
use qrs_audio::rt::Clip;
use qrs_audio::{Engine, InputRoute, Route};

fn null(id: &str) -> DeviceId {
    DeviceId {
        backend: Backend::Null,
        id: id.into(),
    }
}

fn song(seconds: f64) -> SongBuffer {
    let n = (48000.0 * seconds) as usize;
    let mut s = Vec::with_capacity(n * 2);
    for i in 0..n {
        let v = ((i as f64 * 440.0 / 48000.0 * std::f64::consts::TAU).sin() * 8000.0) as i16;
        s.push(v);
        s.push(v);
    }
    SongBuffer {
        rate: 48000,
        samples: Arc::new(s),
    }
}

/// Long enough for a loaded machine (settle returns as soon as the engine is up).
const SETTLE: Duration = Duration::from_secs(10);

/// The null devices' clocks are threads woken every few ms, so a busy machine (a parallel build, a CI runner)
/// starves them now and then and the cushion runs dry: not the engine's fault. Strict with QUICKRS_STRICT_RT=1.
fn check_gaps(gaps: u32, stats: &impl std::fmt::Debug) {
    if std::env::var("QUICKRS_STRICT_RT").is_ok_and(|v| v == "1") {
        assert!(gaps <= 2, "{stats:?}");
    } else if gaps > 2 {
        eprintln!("monitor gaps: {gaps} (a loaded machine? QUICKRS_STRICT_RT=1 makes this fail) {stats:?}");
    }
}

fn sleep(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

/// Tight timing checks only with QUICKRS_STRICT_RT=1 (as `check_gaps`): the engine's state changes land on its
/// device thread, which a loaded machine starves (P54.13, D447: the tests read state right after a command and
/// failed in a full parallel run).
fn strict() -> bool {
    std::env::var("QUICKRS_STRICT_RT").is_ok_and(|v| v == "1")
}

/// Waits for `f` to hold, as long as `SETTLE` at most: a command reaches the engine's thread when that thread next
/// runs. True when it held.
fn wait_until(mut f: impl FnMut() -> bool) -> bool {
    let t = std::time::Instant::now();
    loop {
        if f() {
            return true;
        }
        if t.elapsed() > SETTLE {
            return false;
        }
        sleep(2);
    }
}

#[test]
fn transport_on_the_silent_timer() {
    let e = Engine::new();
    assert!(e.settle(SETTLE));
    assert!(e.status().silent_output);
    e.load_song(song(1.0));
    sleep(30);
    assert_eq!(e.position(), 0.0);
    let t0 = std::time::Instant::now();
    e.play(None);
    assert!(wait_until(|| e.playing()), "playing after play");
    // (waits for what's asserted below, up to SETTLE: a device thread starved for a while is late, not wrong;
    // round-3 E9)
    assert!(wait_until(|| e.position() > 0.2), "the position moves");
    sleep(300u64.saturating_sub(t0.elapsed().as_millis() as u64));
    let p = e.position();
    // (against the time that really passed: on a loaded machine the sleep overshoots; P37.4)
    let slept = t0.elapsed().as_secs_f64().min(1.0);
    assert!(
        p > 0.2 && p < slept + 0.15,
        "position after {:.0} ms: {p}",
        slept * 1000.0
    );
    e.pause();
    let p1 = e.position();
    sleep(100);
    assert!((e.position() - p1).abs() < 0.02, "paused position moved");
    e.seek(0.8);
    assert!(
        wait_until(|| (e.position() - 0.8).abs() < 0.01),
        "seek to 0.8: {}",
        e.position()
    );
    e.play(None);
    sleep(400);
    assert!(wait_until(|| !e.playing()), "song should have ended");
    assert!(e.finished());
    // play again from the start after the end
    let t1 = std::time::Instant::now();
    e.toggle();
    assert!(wait_until(|| e.playing()), "playing again");
    sleep(50);
    // (from the start: against the time that really passed, as above; a loaded CI Mac overshot the sleep)
    let slept = t1.elapsed().as_secs_f64();
    let p = e.position();
    assert!(
        e.playing() && p < slept + 0.15,
        "position {p} after {:.0} ms",
        slept * 1000.0
    );
}

#[test]
fn position_never_steps_back_while_playing() {
    let e = Engine::new();
    e.settle(SETTLE);
    e.load_song(song(2.0));
    sleep(20);
    e.play(Some(0.0));
    let mut last = 0.0;
    for _ in 0..200 {
        let p = e.position();
        assert!(p >= last, "{p} < {last}");
        last = p;
        std::thread::sleep(Duration::from_micros(700));
    }
}

/// A loop going round: a seek back while playing shows at once and the clock carries on from there (it used to stay
/// at the old time until the song caught up, so the tab stayed at the loop's end).
#[test]
fn a_seek_back_while_playing_is_seen_at_once() {
    let e = Engine::new();
    e.settle(SETTLE);
    e.load_song(song(3.0));
    sleep(20);
    e.play(Some(1.5));
    assert!(
        wait_until(|| e.position() > 1.6),
        "playing on from 1.5: {}",
        e.position()
    );
    e.seek(0.5);
    let t = std::time::Instant::now();
    let p = e.position();
    assert!((p - 0.5).abs() < 0.01, "right after the seek: {p}");
    sleep(150);
    // (on from 0.5 by the time that really passed: a starved device thread moves it less, never more)
    assert!(wait_until(|| e.position() >= 0.55), "150 ms on: {}", e.position());
    let p = e.position();
    let ran = t.elapsed().as_secs_f64();
    assert!(p < 0.5 + ran + 0.15, "{:.0} ms on: {p}", ran * 1000.0);
}

#[test]
fn preview_fades_in_and_out() {
    let e = Engine::new();
    e.settle(SETTLE);
    let clip = Clip {
        rate: 48000,
        samples: vec![0.1; 48000 * 2],
    };
    e.play_preview(clip, true, true);
    sleep(100);
    assert!(
        wait_until(|| e.previewing() && e.preview_position().0 > 0.0),
        "previewing"
    );
    let (pos, len) = e.preview_position();
    assert!(pos > 0.0 && (len - 1.0).abs() < 1e-6, "{pos} {len}");
    e.stop_preview(false);
    sleep(400);
    assert!(wait_until(|| !e.previewing()), "the preview stopped");
}

/// The loudest output over a while (the test signal plucks once a second and decays fast).
fn max_output_peak(e: &Engine, ms: u64) -> f32 {
    let start = std::time::Instant::now();
    let mut m = 0.0f32;
    while start.elapsed() < Duration::from_millis(ms) {
        m = m.max(e.meters().output_peak);
        sleep(5);
    }
    m
}

fn wait_onsets(e: &Engine, ms: u64) -> Vec<qrs_audio::rt::Onset> {
    let mut all = Vec::new();
    let start = std::time::Instant::now();
    while start.elapsed() < Duration::from_millis(ms) {
        all.extend(e.take_onsets());
        sleep(20);
    }
    all
}

#[test]
fn two_clock_guitar_path() {
    let e = Engine::new();
    e.open(Route {
        input: Some(InputRoute {
            device: null("null:sine"),
            channel: 0,
        }),
        output: Some(null("null")),
        exclusive: false,
        buffer: BufferSize::Frames(128),
        base_channel: 0,
    });
    assert!(e.settle(SETTLE));
    let st = e.status();
    assert!(st.input.is_some() && st.output.is_some() && !st.duplex, "{st:?}");
    e.load_song(song(5.0));
    sleep(20);
    e.take_onsets(); // plucks from before the song started
    e.play(Some(0.0));
    let onsets = wait_onsets(&e, 2300);
    assert!((2..=3).contains(&onsets.len()), "{} onsets", onsets.len());
    for o in &onsets {
        let t = o.song_time.expect("song time while playing");
        // the test signal plucks on whole seconds of input time
        assert!(t < 3.0, "{t}");
    }
    assert_eq!(e.meters().channel_count, 2);
    assert!(max_output_peak(&e, 1100) > 0.1, "the guitar is monitored");
    let mut buf = vec![0.0; 4096];
    assert!(e.capture().latest(&mut buf).is_some());
    assert!(buf.iter().any(|s| s.abs() > 0.01));
    // the two null clocks run in step, so the cushion shouldn't run dry after it primed
    check_gaps(e.stats().monitor_gaps, &e.stats());
}

#[test]
fn duplex_guitar_path() {
    let e = Engine::new();
    e.open(Route {
        input: Some(InputRoute {
            device: null("null:sine"),
            channel: 1,
        }),
        output: Some(null("null:sine")),
        exclusive: false,
        buffer: BufferSize::Frames(64),
        base_channel: 0,
    });
    assert!(e.settle(SETTLE));
    assert!(e.status().duplex);
    assert_eq!(e.channel(), 1, "the route's channel is the one listened to");
    let onsets = wait_onsets(&e, 1600);
    assert!(!onsets.is_empty());
    assert!(onsets.iter().all(|o| o.song_time.is_none()), "no song playing");
    assert!(max_output_peak(&e, 1100) > 0.1, "the guitar is monitored");
    e.set_monitor(false);
    sleep(100);
    assert!(max_output_peak(&e, 1100) < 0.001, "monitor off: {:?}", e.meters());
}

#[test]
fn reopening_keeps_the_song_and_position() {
    let e = Engine::new();
    e.settle(SETTLE);
    e.load_song(song(5.0));
    sleep(20);
    e.play(Some(1.0));
    assert!(wait_until(|| e.position() > 1.05), "playing from 1.0");
    sleep(200);
    let before = e.position();
    let t = std::time::Instant::now();
    e.open(Route {
        output: Some(null("null")),
        buffer: BufferSize::Frames(512),
        ..Default::default()
    });
    assert!(e.settle(SETTLE));
    sleep(50);
    assert!(wait_until(|| e.playing()), "still playing after reopen");
    let after = e.position();
    let ran = t.elapsed().as_secs_f64();
    assert!(
        after >= before - 0.05 && after < before + ran.max(0.35) + 0.15,
        "{before} -> {after} over {ran:.2} s"
    );
    assert_eq!(e.status().output.unwrap().block, 512);
}

#[test]
fn synth_player_renders_restarts_and_stops() {
    use qrs_audio::synth::{SynthNote, SynthPlayer, SynthState};
    use qrs_audio::tone::Preset;
    use qrs_formats::Techs;
    let e = Engine::new();
    e.settle(SETTLE);
    let note = |t: f64, string: i32, fret: i32| SynthNote {
        t,
        string,
        fret,
        sus: 0.0,
        tech: Techs::NONE,
        slide_to: -1,
        bend: 0.0,
        in_chord: false,
    };
    let notes = vec![
        note(0.0, 0, 3),
        note(0.25, 1, 5),
        note(0.5, 2, 5),
        note(0.75, 3, 4),
    ];
    let opens = vec![40, 45, 50, 55, 59, 64];
    let mut p = SynthPlayer::default();
    let wait_playing = |p: &mut SynthPlayer| {
        for _ in 0..300 {
            p.update(&e);
            if p.state == SynthState::Playing {
                return;
            }
            sleep(10);
        }
        panic!("the render never started");
    };
    let start = |p: &mut SynthPlayer, looped: bool| {
        p.start(
            notes.clone(),
            opens.clone(),
            0.0,
            1.0,
            1.0,
            false,
            looped,
            Preset::Clean.params(),
            e.rate(),
            Arc::new(|t| t),
        )
    };
    start(&mut p, false);
    assert_eq!(p.state, SynthState::Rendering);
    wait_playing(&mut p);
    sleep(100);
    let t = p.position(&e).expect("position while playing");
    assert!((0.0..1.0).contains(&t), "{t}");
    // restarting mid-way (Loop toggled): the new clip takes over
    start(&mut p, true);
    wait_playing(&mut p);
    sleep(1500); // longer than the clip: still going round
    p.update(&e);
    assert_eq!(p.state, SynthState::Playing);
    assert!(e.previewing());
    p.stop(&e);
    assert_eq!(p.state, SynthState::Idle);
    sleep(400);
    assert!(!e.previewing());
    // a one-shot runs out on its own
    start(&mut p, false);
    wait_playing(&mut p);
    sleep(2500);
    p.update(&e);
    assert_eq!(p.state, SynthState::Idle);
}

// -- the jam (P22.4) --------------------------------------------------------------------------------------------

#[test]
fn the_metronome_runs_and_the_beat_light_follows() {
    use qrs_audio::jam::ClickParams;
    let e = Engine::new();
    assert!(e.settle(SETTLE));
    e.set_jam_tempo(120.0);
    e.set_click(ClickParams {
        on: true,
        accent: true,
        volume: 0.8,
    });
    assert!(!e.jam().running);
    let t = std::time::Instant::now();
    e.jam_play(0);
    sleep(700);
    // (120 bpm: two beats a second, by the time that really passed; a starved device thread is behind, never ahead)
    assert!(
        wait_until(|| e.jam().running && e.jam().beat >= 0.8),
        "{:?}",
        e.jam()
    );
    let j = e.jam();
    let ran = t.elapsed().as_secs_f64();
    assert!(j.running && j.bpm == 120.0 && j.beats_per_bar == 4, "{j:?}");
    assert!(
        j.beat < 2.0 * ran + 0.4,
        "beat after {:.0} ms: {}",
        ran * 1000.0,
        j.beat
    );
    if strict() || ran < 1.8 {
        assert_eq!(j.bar, 0);
    }
    assert!(j.phase >= 0.0 && j.phase < 1.0);
    assert!(max_output_peak(&e, 600) > 0.2, "the click is heard");
    e.jam_stop();
    assert!(wait_until(|| !e.jam().running), "stopped");
    sleep(100);
    let b = e.jam().beat;
    sleep(200);
    assert!(!e.jam().running && e.jam().beat == b, "stopped");
    // a reopened output keeps the jam as it was
    e.jam_play(1);
    e.open(Route {
        output: Some(null("null")),
        buffer: BufferSize::Frames(256),
        ..Default::default()
    });
    assert!(e.settle(SETTLE));
    sleep(200);
    assert!(e.jam().running, "{:?}", e.jam());
}

#[test]
fn the_drums_play_and_follow_a_tempo_change() {
    use qrs_audio::jam::{ClickParams, DrumParams, DrumStyle};
    let e = Engine::new();
    assert!(e.settle(SETTLE));
    e.set_click(ClickParams {
        on: false,
        ..Default::default()
    });
    e.set_drums(DrumParams {
        on: true,
        style: DrumStyle::Rock,
        ..Default::default()
    });
    e.jam_play(0);
    sleep(300);
    assert!(max_output_peak(&e, 600) > 0.1, "the drums are heard");
    e.set_jam_tempo(96.0);
    sleep(300);
    assert_eq!(e.jam().bpm, 96.0);
    assert!(max_output_peak(&e, 600) > 0.1);
}
