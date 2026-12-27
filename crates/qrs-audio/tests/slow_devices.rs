//! Drivers that take their time: the app's calls don't wait on a device opening or being listed, what's asked
//! meanwhile isn't lost, and the position follows a jump back that lands late. (On their own: the null devices'
//! test hooks are for the whole process, so these run one at a time.)

use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use qrs_audio::backend::{Backend, BufferSize, DeviceId, null};
use qrs_audio::decode::SongBuffer;
use qrs_audio::devices::{Audio, AudioPrefs, Choice};
use qrs_audio::stretch::StretchJob;
use qrs_audio::{Engine, InputRoute, Route};

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Far longer than a call takes on a loaded machine, far shorter than the slow opening below.
const AT_ONCE: Duration = Duration::from_millis(400);
const SLOW_MS: u64 = 1500;

fn sleep(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

fn dev(id: &str) -> DeviceId {
    DeviceId {
        backend: Backend::Null,
        id: id.into(),
    }
}

fn route(input: &str, output: &str) -> Route {
    Route {
        input: Some(InputRoute {
            device: dev(input),
            channel: 0,
        }),
        output: Some(dev(output)),
        exclusive: false,
        buffer: BufferSize::Frames(256),
        base_channel: 0,
    }
}

fn song(value: i16) -> SongBuffer {
    SongBuffer {
        rate: 48000,
        samples: Arc::new(vec![value; 48000 * 2 * 120]),
    }
}

fn start(r: Route) -> Engine {
    let e = Engine::new();
    e.open(r);
    assert!(e.settle(Duration::from_secs(10)));
    e.load_song(song(8000));
    e
}

fn heard(e: &Engine) -> f64 {
    e.clock().at(qrs_audio::clock::now_ns())
}

/// The calls the player makes every frame, and the longest any frame took over `ms`.
fn frames(e: &Engine, ms: u64) -> Duration {
    let (t0, mut worst) = (Instant::now(), Duration::ZERO);
    while t0.elapsed() < Duration::from_millis(ms) {
        let f = Instant::now();
        e.set_onset_bass(false);
        let _ = (
            e.position(),
            e.monitor(),
            e.guitar_gain(),
            e.status(),
            e.take_onsets(),
        );
        worst = worst.max(f.elapsed());
        sleep(8);
    }
    worst
}

/// One device both ways (an ASIO interface): it opens again slowly, and the app carries on meanwhile.
#[test]
fn a_slow_duplex_opening_holds_nothing_up_and_loses_nothing() {
    let _one = ONE_AT_A_TIME.lock();
    let e = start(route("null:sine", "null:sine"));
    e.seek(20.0);
    e.play(None);
    sleep(200);
    null::set_slow(SLOW_MS, 0);
    e.open(route("null:sine", "null:sine"));
    sleep(200);
    let t0 = Instant::now();
    e.seek(60.0);
    e.set_song_gain(0.5);
    e.set_channel(1);
    assert!(t0.elapsed() < AT_ONCE, "a seek waited {:?}", t0.elapsed());
    let worst = frames(&e, 500);
    assert!(worst < AT_ONCE, "a frame waited {worst:?}");
    assert!(e.settle(Duration::from_secs(10)));
    null::set_slow(0, 0);
    sleep(300);
    assert!(e.status().duplex);
    assert!(e.playing(), "it plays on");
    assert!((60.0..62.0).contains(&heard(&e)), "from the seek: {}", heard(&e));
    assert_eq!(e.status().route.input.map(|i| i.channel), Some(1));
}

/// A song opened while the devices still open is the one that plays, from its start.
#[test]
fn a_song_loaded_during_an_opening_is_the_one_played() {
    let _one = ONE_AT_A_TIME.lock();
    let e = start(route("null:sine", "null:sine"));
    e.seek(50.0);
    e.play(None);
    sleep(100);
    null::set_slow(SLOW_MS, 0);
    e.open(route("null:sine", "null:sine"));
    sleep(200);
    e.load_song(song(100));
    assert!(e.settle(Duration::from_secs(10)));
    null::set_slow(0, 0);
    sleep(200);
    assert!(!e.playing(), "a new song waits at its start");
    assert!(e.position() < 0.1, "{}", e.position());
    e.play(None);
    sleep(300);
    assert!((0.05..2.0).contains(&heard(&e)), "{}", heard(&e));
}

/// The same when that device then doesn't open and the silent timer stands in for it.
#[test]
fn what_was_asked_during_an_opening_that_fails_isnt_lost() {
    let _one = ONE_AT_A_TIME.lock();
    let e = start(route("null:sine", "null:sine"));
    e.play(Some(50.0));
    sleep(100);
    null::set_slow(SLOW_MS, 0);
    null::set_unplugged(true);
    e.open(route("null:sine", "null:sine"));
    sleep(200);
    e.load_song(song(100));
    e.play(Some(10.0));
    assert!(e.settle(Duration::from_secs(20)));
    null::set_slow(0, 0);
    sleep(300);
    let (silent, playing, at) = (e.status().silent_output, e.playing(), heard(&e));
    null::set_unplugged(false);
    assert!(silent && playing, "silent {silent}, playing {playing}");
    assert!((10.0..13.0).contains(&at), "{at}");
}

/// The guitar on its own device drops out and comes back slowly: the song and the app carry on.
#[test]
fn a_slow_input_opening_holds_nothing_up() {
    let _one = ONE_AT_A_TIME.lock();
    let e = start(route("null:sine", "null"));
    e.play(None);
    sleep(200);
    null::set_slow(SLOW_MS, 0);
    null::set_unplugged(true);
    sleep(300);
    null::set_unplugged(false);
    let from = heard(&e);
    let worst = frames(&e, 2500);
    null::set_slow(0, 0);
    assert!(worst < AT_ONCE, "a frame waited {worst:?}");
    assert!(heard(&e) > from + 1.5, "the song plays on");
}

/// The device stops asking for audio for half a second just as the song jumps back: the position goes with the
/// jump when it lands (it stayed at the old time until the song caught up with it).
#[test]
fn a_jump_back_that_lands_late_is_followed() {
    let _one = ONE_AT_A_TIME.lock();
    let e = start(route("null:sine", "null"));
    e.play(Some(60.0));
    frames(&e, 300);
    null::stall_output(600);
    sleep(20);
    e.seek(30.0);
    frames(&e, 1500);
    let (shown, heard) = (e.position(), heard(&e));
    assert!((30.0..33.0).contains(&heard), "heard {heard}");
    assert!((shown - heard).abs() < 0.1, "shown {shown}, heard {heard}");
}

/// Listing the devices (one plugged in, Windows' default changed) doesn't hold up what the app reads every frame.
#[test]
fn a_slow_device_listing_holds_nothing_up() {
    let _one = ONE_AT_A_TIME.lock();
    let prefs = AudioPrefs {
        input: Choice::Off,
        output: Choice::Off,
        ..AudioPrefs::default()
    };
    let a = Audio::start(prefs);
    assert!(a.wait_ready(Duration::from_secs(20)));
    null::set_slow(0, SLOW_MS);
    a.rescan();
    let (t0, mut worst) = (Instant::now(), Duration::ZERO);
    while t0.elapsed() < Duration::from_millis(1000) {
        let f = Instant::now();
        let _ = (a.plan(), a.prefs(), a.ranked_inputs());
        worst = worst.max(f.elapsed());
        sleep(8);
    }
    null::set_slow(0, 0);
    assert!(worst < AT_ONCE, "a frame waited {worst:?}");
}

/// A slowed copy finished at the old rate when the output reopens at another isn't played (44.1k audio on a 48k
/// output is 8.8% fast), and the engine's own copy of the song is at the new rate, to make the next one from.
#[test]
fn a_slowed_copy_at_an_old_rate_is_not_played() {
    let _one = ONE_AT_A_TIME.lock();
    let e = start(route("null", "null"));
    let old = StretchJob::start(e.song().unwrap(), 0.5, 0.0);
    e.set_speed(0.5, Some(old.buffer.clone()));
    assert_eq!(e.speed(), 0.5);
    e.open(route("null:44100", "null:44100"));
    assert!(e.settle(Duration::from_secs(10)));
    assert_eq!(e.rate(), 44100);
    assert_eq!(e.speed(), 1.0, "dropped with the old output");
    e.set_speed(0.5, Some(old.buffer.clone()));
    assert_eq!(e.speed(), 1.0, "and not taken again");

    let song = e.song().unwrap();
    assert_eq!(song.rate, 44100);
    let new = StretchJob::start(song, 0.5, 0.0);
    e.set_speed(0.5, Some(new.buffer.clone()));
    assert_eq!(e.speed(), 0.5);
    let t0 = Instant::now();
    while !new.ready_at(0.0) && t0.elapsed() < Duration::from_secs(20) {
        sleep(10);
    }
    e.play(Some(0.0));
    sleep(300);
    let (a, w0) = (heard(&e), Instant::now());
    sleep(1000);
    let ran = (heard(&e) - a) / w0.elapsed().as_secs_f64();
    assert!((ran - 0.5).abs() < 0.03, "the song runs at {ran} of its speed");
}
