//! The song being practised, run on its own thread: the loop turns, the end of the song and the slowed version are
//! seen to here whether or not the page is drawing. The page only sends commands and draws from the clock it's sent.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use qrs_audio::clock::now_ns;
use qrs_audio::decode::{SongBuffer, decode_song};
use qrs_audio::stems::StemSet;
use qrs_audio::stretch::StretchJob;
use qrs_audio::{Audio, AudioPrefs, Choice, DevicePref, Engine};
use qrs_formats::{Keys, Package};
use qrs_library::paths::DataDir;
use qrs_library::{Config, Library, Prefer, group};
use serde::Serialize;
use tauri::ipc::Channel;

use crate::chart::{self, ChartView};
use crate::steady::{Frames, Point, Steady, Summary, Track};

/// Seconds played before the loop's start on each turn, as in quickRS.
pub const LOOP_LEAD_IN: f64 = 1.5;
/// How often the thread looks at the song.
const TICK: Duration = Duration::from_millis(4);
/// How often the page hears the clock while the song moves, and while it's still.
const SEND_MOVING: Duration = Duration::from_millis(50);
const SEND_STILL: Duration = Duration::from_millis(500);

/// The song's clock, as the page is sent it: chart time `t` at engine time `ns`, going at `rate`.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Update {
    pub ns: u64,
    pub t: f64,
    /// Chart seconds a second; 0 while paused or waiting for the slowed version.
    pub rate: f64,
    pub playing: bool,
    pub buffering: bool,
    pub speed: f64,
    pub jump: u64,
    pub range: Option<(f64, f64)>,
    /// How much of the slowed version is made, while it's being made.
    pub stretch: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SongRow {
    pub path: String,
    pub song_key: String,
    pub title: String,
    pub artist: String,
    pub parts: Vec<(String, String)>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DeviceRow {
    pub index: usize,
    pub label: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct AudioView {
    pub ready: bool,
    pub inputs: Vec<DeviceRow>,
    pub outputs: Vec<DeviceRow>,
    pub input: Option<usize>,
    pub output: Option<usize>,
    /// The song's volume, 0..1.
    pub volume: f32,
    /// What's playing now, or why nothing is.
    pub says: String,
    pub log: String,
}

#[derive(Default)]
struct Play {
    range: Option<(f64, f64)>,
    /// The chart time at the last tick (to see the loop's end go by).
    prev: Option<f64>,
    jump: u64,
    stretch: Option<StretchJob>,
    speed: f64,
    channel: Option<Channel<Update>>,
    sent: Option<(Instant, Update)>,
    track: Track,
}

pub struct Session {
    audio: Audio,
    engine: Arc<Engine>,
    data: DataDir,
    config: Mutex<Config>,
    keys: Keys,
    library: Arc<Library>,
    play: Mutex<Play>,
    steady: Mutex<Steady>,
    log: PathBuf,
    /// Seconds the chart runs behind the sound (quickRS's sync setting) and the picture ahead of it (its Screen one).
    offset: f64,
    display_offset: f64,
}

fn load_keys(data: &DataDir) -> Keys {
    let file = qrs_formats::keys::files_in(&data.root)
        .into_iter()
        .find(|p| p.is_file());
    qrs_formats::load_keys(file.as_deref(), &[]).unwrap_or_default()
}

/// Played out of the loop's end since the last look (a seek past it plays on), as quickRS's own rule.
fn loop_due(range: Option<(f64, f64)>, prev: Option<f64>, now: f64) -> bool {
    range.is_some_and(|(a, b)| now >= b && prev.is_some_and(|p| p < b && p >= a - LOOP_LEAD_IN - 1.0))
}

/// Neither in the loop nor in its lead-in (the little before that is for a jump to the lead-in landing a hair early).
fn outside((a, b): (f64, f64), now: f64) -> bool {
    now < a - LOOP_LEAD_IN - 0.05 || now >= b
}

impl Session {
    pub fn start(data: DataDir) -> Arc<Session> {
        let config = Config::load(data.config());
        let prefs: AudioPrefs = config
            .get("audio")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        let audio = Audio::start(prefs);
        let engine = audio.engine.clone();
        engine.set_song_gain(config.f64("volume", 0.8) as f32);
        // the guitar is never sent out from here
        engine.set_monitor(false);
        let keys = load_keys(&data);
        let library = Library::new();
        library.start_scan(keys.clone(), config.scan_dirs(), data.index());
        let logs = data.root.join("logs");
        let _ = std::fs::create_dir_all(&logs);
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let s = Arc::new(Session {
            audio,
            engine,
            offset: config.f64("av_offset", 0.0),
            display_offset: config.f64("display_offset", 0.0),
            data,
            config: Mutex::new(config),
            keys,
            library,
            play: Mutex::new(Play {
                speed: 1.0,
                ..Default::default()
            }),
            steady: Default::default(),
            log: logs.join(format!("play-head-{secs}.csv")),
        });
        let weak = Arc::downgrade(&s);
        std::thread::Builder::new()
            .name("webui-session".into())
            .spawn(move || run(weak))
            .expect("the session's thread");
        s
    }

    pub fn subscribe(&self, channel: Channel<Update>) {
        let mut p = self.play.lock();
        p.channel = Some(channel);
        p.sent = None;
    }

    /// Which file plays when a song has both kinds, as quickRS picks it.
    fn prefer(&self) -> Prefer {
        let by_keys = if self.keys.psarc.is_some() {
            Prefer::Psarc
        } else {
            Prefer::Feedpak
        };
        Prefer::parse(&self.config.lock().str("prefer", "")).unwrap_or(by_keys)
    }

    /// The songs that open (one row a song), the test song first, and whether the folders are still being read.
    pub fn songs(&self) -> (Vec<SongRow>, bool) {
        let list = self.library.snapshot();
        let mut rows: Vec<SongRow> = group::group(&list, self.prefer())
            .iter()
            .map(|g| &list[g.preferred])
            .filter(|e| e.playable())
            .map(|e| SongRow {
                path: e.path.clone(),
                song_key: e.song_key.clone(),
                title: e.display_title(),
                artist: e.artist.clone(),
                parts: e
                    .arrangements
                    .iter()
                    .map(|p| (p.key.clone(), p.name.clone()))
                    .collect(),
            })
            .collect();
        rows.sort_by_cached_key(|r| (r.artist.to_lowercase(), r.title.to_lowercase()));
        rows.insert(
            0,
            SongRow {
                path: String::new(),
                song_key: String::new(),
                title: chart::TEST_TITLE.into(),
                artist: String::new(),
                parts: vec![("lead".into(), "Lead".into())],
            },
        );
        (
            rows,
            self.library.scanning.load(std::sync::atomic::Ordering::Acquire),
        )
    }

    pub fn open(&self, path: &str, song_key: &str, part: &str) -> Result<ChartView, String> {
        // (the song is decoded at the output's rate, so the output comes first)
        self.audio.wait_ready(Duration::from_secs(20));
        self.engine.settle(Duration::from_secs(10));
        let rate = self.engine.rate();
        let (view, song) = if path.is_empty() {
            let song = chart::test_audio(rate);
            let view = ChartView::new(
                &chart::test_song(),
                chart::TEST_TITLE,
                "",
                "Lead",
                song.duration(),
            );
            (view, song)
        } else {
            read_song(Path::new(path), song_key, part, &self.keys, rate)?
        };
        self.engine.pause();
        let mut p = self.play.lock();
        if let Some(j) = p.stretch.take() {
            j.cancel();
        }
        p.range = None;
        p.speed = 1.0;
        self.engine.unload();
        self.engine.set_speed(1.0, None);
        self.engine.load_song(song);
        self.jump_to(&mut p, 0.0);
        Ok(view)
    }

    /// Song time to the chart time the page shows, and back.
    fn shown(&self, song: f64) -> f64 {
        song - self.offset + self.display_offset
    }

    /// To chart time `t`.
    fn jump_to(&self, p: &mut Play, t: f64) {
        self.engine.seek((t + self.offset).max(0.0));
        p.jump += 1;
        p.prev = None;
    }

    /// (With the session held throughout, so the song's end can't come in between.)
    pub fn toggle(&self) {
        let e = &self.engine;
        let mut p = self.play.lock();
        if e.playing() {
            e.pause();
            return;
        }
        if !self.go_to_loop(&mut p) && e.finished() {
            self.jump_to(&mut p, 0.0);
        }
        e.play(None);
    }

    pub fn seek(&self, t: f64) {
        let mut p = self.play.lock();
        self.jump_to(&mut p, t);
    }

    pub fn set_loop(&self, range: Option<(f64, f64)>) {
        let mut p = self.play.lock();
        p.range = range.filter(|(a, b)| a.is_finite() && b.is_finite() && b - a > 0.2);
        p.prev = None;
        self.go_to_loop(&mut p);
    }

    /// To the loop's lead-in when the song is outside the loop: as one is set, and as playing starts. (A click
    /// elsewhere while the song plays still plays on from there.) Whether it jumped.
    fn go_to_loop(&self, p: &mut Play) -> bool {
        let now = self.engine.position() - self.offset;
        let Some((a, _)) = p.range.filter(|&r| outside(r, now)) else {
            return false;
        };
        self.jump_to(p, (a - LOOP_LEAD_IN).max(-self.offset));
        true
    }

    pub fn set_speed(&self, speed: f64) {
        let speed = if speed.is_finite() {
            speed.clamp(0.25, 1.5)
        } else {
            1.0
        };
        let mut p = self.play.lock();
        self.restretch(&mut p, speed);
    }

    /// Play at `speed`: from a version of the song made for it, or the song itself at 100%.
    fn restretch(&self, p: &mut Play, speed: f64) {
        p.speed = speed;
        if let Some(j) = p.stretch.take() {
            j.cancel();
        }
        let Some(song) = self.engine.song().filter(|_| (speed - 1.0).abs() > 1e-6) else {
            self.engine.set_speed(1.0, None);
            return;
        };
        let job = StretchJob::start(song, speed, self.engine.position());
        self.engine.set_speed(speed, Some(job.buffer.clone()));
        p.stretch = Some(job);
    }

    pub fn set_volume(&self, v: f64) {
        let v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.8 };
        self.engine.set_song_gain(v as f32);
    }

    pub fn audio_view(&self) -> AudioView {
        let (devices, prefs) = (self.audio.devices(), self.audio.prefs());
        let rows = |input: bool| -> Vec<DeviceRow> {
            devices
                .iter()
                .enumerate()
                .filter(|(_, d)| {
                    (if input {
                        d.input_channels
                    } else {
                        d.output_channels
                    }) > 0
                })
                .map(|(index, d)| DeviceRow {
                    index,
                    label: d.label(),
                })
                .collect()
        };
        let find = |c: &Choice, input: bool| match c {
            Choice::Device(p) => devices.iter().position(|d| {
                d.id.backend == p.backend
                    && (d.id.id == p.id || d.name == p.name)
                    && (if input {
                        d.input_channels
                    } else {
                        d.output_channels
                    }) > 0
            }),
            _ => None,
        };
        let st = self.engine.status();
        let says = match (&st.output, st.silent_output, &st.output_error) {
            (_, _, Some(e)) => format!("No sound: {e}"),
            (Some(o), false, _) => format!(
                "{} Hz, {:.1} ms to be heard{}",
                self.engine.rate(),
                o.latency * 1000.0,
                if st.duplex { ", one device for both" } else { "" }
            ),
            _ if prefs.output == Choice::Unset => "Pick an output to hear the song".into(),
            _ => "No sound: running on a silent clock".into(),
        };
        AudioView {
            ready: self.audio.ready(),
            inputs: rows(true),
            outputs: rows(false),
            input: find(&prefs.input, true),
            output: find(&prefs.output, false),
            volume: self.engine.song_gain(),
            says,
            log: self.log.display().to_string(),
        }
    }

    /// Pick devices by their place in the list (None: no input, no sound), kept in this prototype's own config.json.
    pub fn set_audio(&self, input: Option<usize>, output: Option<usize>) -> Result<(), String> {
        let devices = self.audio.devices();
        let mut prefs = self.audio.prefs();
        let pick = |i: Option<usize>| {
            i.map_or(Some(Choice::Off), |i| {
                devices.get(i).map(|d| Choice::Device(DevicePref::of(d)))
            })
            .ok_or("that device has gone")
        };
        let new_input = pick(input)?;
        if new_input != prefs.input {
            prefs.channel = Some(0);
        }
        prefs.input = new_input;
        prefs.output = pick(output)?;
        let mut c = self.config.lock();
        c.set("audio", serde_json::to_value(&prefs).map_err(|e| e.to_string())?);
        self.audio.set_prefs(prefs);
        c.save().map_err(|e| format!("the choice couldn't be saved: {e}"))
    }

    // -- the measurements ---------------------------------------------------------------------------------------

    fn write(&self, line: &str) {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log)
        {
            let _ = writeln!(f, "{line}");
        }
    }

    /// A line of words in the log.
    pub fn note(&self, line: &str) {
        self.write(&format!("# {line}"));
    }

    /// The page's frames against the engine's clock: a line in the log, and the sums so far (also kept as
    /// `summary.json` beside it).
    pub fn report(&self, f: &Frames) -> Summary {
        let mut st = self.steady.lock();
        let (line, speed) = {
            let p = self.play.lock();
            (st.add(f, &p.track), p.speed)
        };
        let sum = st.summary();
        if !self.log.exists() {
            self.note(&format!("{}; {}", f.user_agent, self.audio_view().says));
            self.write(&format!("song_s,speed,{},audio_glitches", Steady::COLUMNS));
        }
        self.write(&format!(
            "{:.2},{speed:.2},{line},{}",
            self.engine.position(),
            self.engine.stats().glitches()
        ));
        if let Ok(json) = serde_json::to_vec_pretty(&sum) {
            let _ = std::fs::write(self.data.root.join("logs").join("summary.json"), json);
        }
        sum
    }

    // -- the thread ---------------------------------------------------------------------------------------------

    fn tick(&self) {
        let e = &self.engine;
        let mut p = self.play.lock();
        let playing = e.playing();
        let now = e.position() - self.offset;
        if playing && loop_due(p.range, p.prev, now) {
            let (a, _) = p.range.unwrap_or_default();
            self.jump_to(&mut p, (a - LOOP_LEAD_IN).max(-self.offset));
        } else {
            p.prev = playing.then_some(now);
        }
        // the output came back at another rate: the slowed version is made again for it
        if p.stretch.as_ref().is_some_and(|j| j.buffer.rate != e.rate()) {
            let speed = p.speed;
            self.restretch(&mut p, speed);
        }
        let clock = e.clock();
        let (t, ns) = (self.shown(e.position()), now_ns());
        let rate = if clock.playing { clock.rate } else { 0.0 };
        let jump = p.jump;
        p.track.push(Point {
            ns,
            t,
            jump,
            moving: rate > 0.0,
        });
        let up = Update {
            ns,
            t,
            rate,
            playing,
            buffering: e.buffering(),
            speed: p.speed,
            jump,
            range: p.range,
            stretch: p.stretch.as_ref().filter(|j| !j.done()).map(|j| j.progress()),
        };
        let every = if rate > 0.0 { SEND_MOVING } else { SEND_STILL };
        let due = p.sent.as_ref().is_none_or(|(at, last)| {
            at.elapsed() >= every
                || (
                    last.rate,
                    last.playing,
                    last.buffering,
                    last.jump,
                    last.range,
                    last.speed,
                ) != (up.rate, up.playing, up.buffering, up.jump, up.range, up.speed)
        });
        if due && let Some(c) = p.channel.clone() {
            p.sent = Some((Instant::now(), up.clone()));
            drop(p);
            let _ = c.send(up);
        }
    }

    /// At the song's end: stopped there.
    fn end(&self) {
        let e = &self.engine;
        let mut p = self.play.lock();
        if e.playing() && e.finished() {
            e.pause();
            self.jump_to(&mut p, e.duration() - self.offset);
        }
    }
}

fn run(s: Weak<Session>) {
    while let Some(s) = s.upgrade() {
        s.end();
        s.tick();
        drop(s);
        std::thread::sleep(TICK);
    }
}

fn read_song(
    path: &Path,
    song_key: &str,
    part: &str,
    keys: &Keys,
    rate: u32,
) -> Result<(ChartView, SongBuffer), String> {
    let sk = (!song_key.is_empty()).then_some(song_key);
    let mut pkg = Package::open(path, keys, sk).map_err(|e| e.to_string())?;
    let arr = pkg.load(Some(part), 1.0).map_err(|e| e.to_string())?;
    let stems = match qrs_formats::song_audio::song_stems(&mut pkg) {
        Ok(Some((stems, full))) => StemSet::decode(rate, stems, full).ok(),
        _ => None,
    };
    let song = match stems {
        Some(set) => Ok(set.mix(&set.default_mix())),
        None => match qrs_formats::song_audio::song_audio(&mut pkg, false) {
            Ok(Some(a)) => decode_song(&a, rate).map_err(|e| e.to_string()),
            Ok(None) => Err("the song has no audio".into()),
            Err(e) => Err(e.to_string()),
        },
    };
    let (title, artist) = (pkg.title(), pkg.artist());
    let len = song.as_ref().map_or(0.0, |s| s.duration());
    let mut view = ChartView::new(&arr, &title, &artist, &arr.name, len);
    let song = song.unwrap_or_else(|why| {
        view.warning = format!("Playing without sound: {why}");
        SongBuffer::silent(rate, view.length)
    });
    Ok((view, song))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A session on no devices: the engine's silent timer.
    fn session(name: &str) -> (Arc<Session>, PathBuf) {
        let root = std::env::temp_dir().join(format!("qrs-webui-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("songs")).unwrap();
        std::fs::write(
            root.join("config.json"),
            r#"{"audio": {"input": {"mode": "off"}, "output": {"mode": "off"}}, "search_dlc": false}"#,
        )
        .unwrap();
        let s = Session::start(DataDir::at(root.clone()));
        s.open("", "", "lead").unwrap();
        (s, root)
    }

    fn until(what: &str, f: impl Fn() -> bool) {
        let t0 = Instant::now();
        while !f() {
            assert!(t0.elapsed() < Duration::from_secs(10), "never: {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_loop_goes_round_with_nobody_drawing() {
        let (s, root) = session("loop");
        s.set_loop(Some((4.0, 4.5)));
        s.seek(4.2);
        s.toggle();
        let jumps = s.play.lock().jump;
        until("two turns", || s.play.lock().jump >= jumps + 2);
        let t = s.engine.position();
        assert!((2.4..4.6).contains(&t), "at {t}");
        s.engine.pause();
        drop(s);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn playing_starts_in_the_loop_wherever_the_song_was() {
        let (s, root) = session("into-loop");
        let at = || s.engine.position();
        // set with the song past its end (as `]` does when the nearest beat is just behind), and before its start
        for from in [30.0, 14.1, 2.0] {
            s.set_loop(None);
            s.seek(from);
            s.set_loop(Some((10.0, 14.0)));
            assert!((at() - 8.5).abs() < 0.1, "from {from}: at {}", at());
        }
        // gone elsewhere while paused: playing comes back to it
        for from in [40.0, 1.0] {
            s.seek(from);
            s.toggle();
            until("in the loop", || {
                s.engine.playing() && (8.4..10.0).contains(&at())
            });
            s.toggle();
            until("paused", || !s.engine.playing());
        }
        // inside it, it stays where it is
        s.seek(12.0);
        s.toggle();
        assert!((11.9..13.0).contains(&at()), "at {}", at());
        s.engine.pause();
        drop(s);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn slowed_down_the_clock_runs_slower_and_the_end_stops() {
        let (s, root) = session("slow");
        s.seek(10.0);
        s.set_speed(0.5);
        s.toggle();
        until("half speed", || {
            let c = s.engine.clock();
            c.playing && (c.rate - 0.5).abs() < 1e-6
        });
        s.set_speed(1.0);
        s.seek(191.8);
        until("the end", || !s.engine.playing() && s.engine.finished());
        // and playing again starts over
        s.toggle();
        until("from the start", || {
            s.engine.playing() && s.engine.position() < 5.0
        });
        s.engine.pause();
        drop(s);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_jump_past_the_loop_plays_on() {
        let r = Some((4.0, 8.0));
        assert!(loop_due(r, Some(7.99), 8.0));
        assert!(!loop_due(r, None, 9.0));
        assert!(!loop_due(r, Some(8.5), 8.6));
        assert!(!loop_due(None, Some(7.9), 8.0));
    }

    #[test]
    fn a_psarc_song_opens_with_its_tab() {
        let dir = std::env::temp_dir().join(format!("qrs-webui-psarc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("demo_p.psarc");
        let keys = qrs_formats::testutil::test_keys();
        std::fs::write(&file, qrs_formats::testutil::demo_psarc(keys.psarc.as_ref())).unwrap();
        let songs = qrs_library::scan::read_entries(&file, &keys);
        let e = songs.iter().find(|e| !e.arrangements.is_empty()).expect("a song");
        let (v, song) = read_song(&file, &e.song_key, &e.arrangements[0].key, &keys, 48_000).unwrap();
        assert!(!v.notes.is_empty() && !v.bars.is_empty() && !v.title.is_empty());
        assert!(song.duration() > 0.0);
        let _ = std::fs::remove_dir_all(dir);
    }
}
