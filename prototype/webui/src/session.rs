//! The song being practised, run on its own thread: the loop turns, the end of the song and the slowed version are
//! seen to here whether or not the page is drawing. The page only sends commands and draws from the clock it's sent.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use qrs_analysis::detect::Live;
use qrs_analysis::{Held, Pluck};
use qrs_audio::clock::now_ns;
use qrs_audio::decode::{SongBuffer, decode_song};
use qrs_audio::rt::NO_CHANNEL;
use qrs_audio::stems::StemSet;
use qrs_audio::stretch::StretchJob;
use qrs_audio::{Audio, AudioPrefs, Choice, DevicePref, Engine};
use qrs_formats::{Arrangement, Keys, Ladder, Package};
use qrs_library::art::ArtCache;
use qrs_library::paths::DataDir;
use qrs_library::scan::{PartEntry, SongEntry};
use qrs_library::userdata::UserData;
use qrs_library::{Config, Library, Prefer, group};
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;

use crate::chart::{self, ChartView, Retabbed};
use crate::guitar::{Done, HOLD_LEAD, Heard, Move, Now, Score, Tally};
use crate::steady::{Frames, Point, Steady, Summary, Track};
use crate::strum::{Shape, Strum, Strums};
use crate::teacher::{Ask, Retab, Teacher, TeacherView};
use crate::tuner::Tuner;

/// What's played before the loop's start on each turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LeadIn {
    /// Straight back to the loop's start.
    None,
    Beat,
    Bar,
    /// A second and a half, as in quickRS.
    #[default]
    Seconds,
}

impl LeadIn {
    /// Where a turn starts, for a loop from `a`.
    fn start(self, a: f64, beats: &[f64], bars: &[f64]) -> f64 {
        let before = |times: &[f64], or: f64| {
            times[..times.partition_point(|&t| t < a - 0.02)]
                .last()
                .copied()
                .unwrap_or(a - or)
        };
        let t = match self {
            LeadIn::None => a,
            LeadIn::Beat => before(beats, 0.5),
            LeadIn::Bar => before(bars, 2.0),
            LeadIn::Seconds => a - 1.5,
        };
        t.max(a - 6.0)
    }
}

/// config.json: the lead-in.
const LEAD_IN: &str = "webui_lead_in";
/// How much of a new speed has to be there before the song goes over to it (`StretchJob::ready_at`), in song seconds.
const AHEAD: f64 = 3.0;
/// How often the thread looks at the song.
const TICK: Duration = Duration::from_millis(4);
/// How often the page hears the clock while the song moves, and while it's still.
const SEND_MOVING: Duration = Duration::from_millis(50);
const SEND_STILL: Duration = Duration::from_millis(500);

/// How often what's played is looked at, and how often the page hears the guitar's level.
const LISTEN: Duration = Duration::from_millis(8);
const SEND_LEVEL: Duration = Duration::from_millis(66);
/// The quietest pluck counted (RMS) on an input quickRS hasn't been calibrated for.
const PLUCK_FLOOR: f64 = 0.004;

/// What the page is told about the guitar, as it changes.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Playing {
    /// "none" (no input), "channel" (none picked on it) or "on".
    pub input: &'static str,
    /// The guitar's peak, 0..1.
    pub level: f32,
    /// Counts up with each song opened: marks from before belong to another chart.
    pub chart: u64,
    /// The groups whose mark changed: 0 none, 1 hit, 2 late, 3 early, 4 missed.
    pub marks: Vec<(usize, u8)>,
    pub tally: Tally,
    /// 0..1.
    pub accuracy: Option<f64>,
    /// The loop pass before this one's, and the best whole run's at full speed.
    pub last_pass: Option<f64>,
    pub best: Option<f64>,
    /// Note by note: the note the song is waiting at (its group), and the wrong ones played so far.
    pub held: Option<usize>,
    pub wrong: u32,
    /// When they've changed: the tab with other levels (sent before its marks), and what Teacher says.
    pub tab: Option<Box<Retabbed>>,
    pub teacher: Option<TeacherView>,
    /// While the tuner is shown and a string rings: its pitch, as a MIDI note.
    pub pitch: Option<f64>,
    /// Said once, while the page listens for chords: the strums just heard.
    pub strums: Vec<Strum>,
    /// Said once: what a loop's passes came to.
    pub says: Option<String>,
}

/// The song's clock, as the page is sent it: chart time `t` at engine time `ns`, going at `rate`.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Update {
    pub ns: u64,
    pub t: f64,
    /// Chart seconds a second; 0 while paused or waiting for the slowed version.
    pub rate: f64,
    pub playing: bool,
    pub buffering: bool,
    /// Note by note, and whether the song has stopped at a note to be played.
    pub by_note: bool,
    pub waiting: bool,
    /// Now, and as the player set it: a loop's goal goes up from there.
    pub speed: f64,
    pub start: f64,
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
    /// The first main part's.
    pub tuning: String,
    /// The easiest main part's, 1..10; None when it isn't known.
    pub level: Option<u8>,
    /// Seconds; 0 when it isn't known.
    pub length: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct DeviceRow {
    pub index: usize,
    pub label: String,
    /// Its input channels.
    pub channels: u16,
}

#[derive(Clone, Debug, Serialize)]
pub struct AudioView {
    pub ready: bool,
    pub inputs: Vec<DeviceRow>,
    pub outputs: Vec<DeviceRow>,
    pub input: Option<usize>,
    pub output: Option<usize>,
    /// The input's channel the guitar is on, from 0 (-1: both mixed).
    pub channel: Option<i32>,
    /// The song's volume, 0..1.
    pub volume: f32,
    /// What's playing now, or why nothing is.
    pub says: String,
    pub log: String,
}

/// How a song was left, kept by the page: where, its loop, the speed it was at and the one set by hand.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Left {
    pub t: f64,
    pub range: Option<(f64, f64)>,
    pub speed: f64,
    pub start: f64,
    pub by_note: bool,
}

/// The note the song is waiting at.
#[derive(Clone, Copy)]
struct Waiting {
    group: usize,
    /// How much of the guitar had been recorded as it stopped.
    since: u64,
}

#[derive(Default)]
struct Play {
    range: Option<(f64, f64)>,
    lead: LeadIn,
    beats: Vec<f64>,
    bars: Vec<f64>,
    /// The chart time at the last tick (to see the loop's end go by).
    prev: Option<f64>,
    jump: u64,
    stretch: Option<StretchJob>,
    speed: f64,
    /// The version for another speed, made while the song plays on at this one.
    coming: Option<StretchJob>,
    /// The version for the speed a loop's goal goes to next, for that loop.
    spare: Option<((f64, f64), StretchJob)>,
    /// The speed the player set, where each loop starts.
    start: f64,
    channel: Option<Channel<Update>>,
    by_note: bool,
    waiting: Option<Waiting>,
    /// The page shows the tuner; the part open is a bass's.
    tuner: bool,
    bass: bool,
    /// The chords the page listens for, on the Fret Food page.
    chords: Option<Arc<Vec<Shape>>>,
    /// Where the song went, for the guitar's thread.
    moves: Vec<Move>,
    /// The page's channel for what's played; `greet`: it hasn't had everything yet.
    playing: Option<Channel<Playing>>,
    greet: bool,
    /// Counts the songs opened.
    charts: u64,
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
    /// What the page was last told of the guitar, with every mark (the tests look here).
    #[cfg(test)]
    shown: Mutex<(Playing, Vec<u8>, u64)>,
    #[cfg(test)]
    strummed: Mutex<Vec<Strum>>,
    log: PathBuf,
    /// Seconds the chart runs behind the sound (quickRS's sync setting) and the picture ahead of it (its Screen one).
    offset: f64,
    /// Seconds added to each pluck's time (quickRS's guitar timing).
    input_offset: f64,
    /// `config.json`'s, as quickRS's timing tool sets it; the page can change it.
    display_offset: Mutex<f64>,
}

pub fn load_keys(data: &DataDir) -> Keys {
    let file = qrs_formats::keys::files_in(&data.root)
        .into_iter()
        .find(|p| p.is_file());
    qrs_formats::load_keys(file.as_deref(), &[]).unwrap_or_default()
}

/// Played out of the loop's end since the last look (a seek past it plays on), as quickRS's own rule. `start` is
/// where the loop's turns start.
fn loop_due(end: f64, start: f64, prev: Option<f64>, now: f64) -> bool {
    now >= end && prev.is_some_and(|p| p < end && p >= start - 1.0)
}

/// Neither in the loop nor in its lead-in (the little before that is for a jump to the lead-in landing a hair early).
fn outside(start: f64, end: f64, now: f64) -> bool {
    now < start - 0.05 || now >= end
}

/// Its guitar parts that aren't bonus ones (all of them when there are no others).
fn main_parts(e: &SongEntry) -> Vec<&PartEntry> {
    let main = |p: &&PartEntry| !p.bonus && !p.name.to_lowercase().contains("bass");
    let some: Vec<_> = e.arrangements.iter().filter(main).collect();
    if some.is_empty() {
        e.arrangements.iter().collect()
    } else {
        some
    }
}

impl Play {
    /// Where the loop's turns start, and its end.
    /// The speed it's at, or changing to.
    fn target(&self) -> f64 {
        self.coming.as_ref().map_or(self.speed, |j| j.speed)
    }

    fn turn(&self) -> Option<(f64, f64)> {
        self.range
            .map(|(a, b)| (self.lead.start(a, &self.beats, &self.bars), b))
    }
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
        let lead = config
            .get(LEAD_IN)
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        let s = Arc::new(Session {
            audio,
            engine,
            offset: config.f64("av_offset", 0.0),
            input_offset: config.f64("input_offset", 0.0),
            display_offset: Mutex::new(config.f64("display_offset", 0.0)),
            data,
            config: Mutex::new(config),
            keys,
            library,
            play: Mutex::new(Play {
                speed: 1.0,
                start: 1.0,
                lead,
                ..Default::default()
            }),
            steady: Default::default(),
            #[cfg(test)]
            shown: Default::default(),
            #[cfg(test)]
            strummed: Default::default(),
            log: logs.join(format!("play-head-{secs}.csv")),
        });
        let weak = Arc::downgrade(&s);
        std::thread::Builder::new()
            .name("webui-session".into())
            .spawn(move || run(weak))
            .expect("the session's thread");
        let weak = Arc::downgrade(&s);
        std::thread::Builder::new()
            .name("webui-guitar".into())
            .spawn(move || listen(weak))
            .expect("the guitar's thread");
        s
    }

    pub fn subscribe(&self, channel: Channel<Update>) {
        let mut p = self.play.lock();
        p.channel = Some(channel);
        p.sent = None;
    }

    pub fn subscribe_playing(&self, channel: Channel<Playing>) {
        let mut p = self.play.lock();
        p.playing = Some(channel);
        p.greet = true;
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
                tuning: main_parts(e)
                    .first()
                    .map(|p| p.tuning.clone())
                    .unwrap_or_default(),
                level: main_parts(e)
                    .iter()
                    .filter_map(|p| p.level.as_ref().map(|l| l.level))
                    .min(),
                length: e.length,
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
                tuning: "E Standard".into(),
                level: None,
                length: chart::test_song().song_length,
            },
        );
        (
            rows,
            self.library.scanning.load(std::sync::atomic::Ordering::Acquire),
        )
    }

    /// The song's cover as a JPEG or PNG file's bytes, kept in this prototype's own cache.
    pub fn art(&self, path: &str, song_key: &str) -> Option<Vec<u8>> {
        let list = self.library.snapshot();
        let e = list.iter().find(|e| e.path == path && e.song_key == song_key)?;
        let cache = ArtCache::new(self.data.art());
        let file = cache.ensure(&e.id(), Path::new(path), song_key, &self.keys, 128)?;
        std::fs::read(file).ok()
    }

    pub fn open(&self, path: &str, song_key: &str, part: &str) -> Result<ChartView, String> {
        // (the song is decoded at the output's rate, so the output comes first)
        self.audio.wait_ready(Duration::from_secs(20));
        self.engine.settle(Duration::from_secs(10));
        let rate = self.engine.rate();
        let (mut view, song, arr, ladder) = if path.is_empty() {
            let song = chart::test_audio(rate);
            let arr = chart::test_song();
            let view = ChartView::new(&arr, chart::TEST_TITLE, "", "Lead", song.duration());
            let ladder = chart::test_ladder(&arr);
            (view, song, arr, Some(ladder))
        } else {
            read_song(Path::new(path), song_key, part, &self.keys, rate)?
        };
        let id = if path.is_empty() {
            String::new()
        } else {
            qrs_library::userdata::song_id(Path::new(path), song_key)
        };
        // (the test song's levels aren't kept, as its runs aren't)
        let file = (!id.is_empty()).then(|| {
            let file = self.data.root.join("progress.json");
            (file, format!("{id}|{}", view.part))
        });
        let teacher = Teacher::new(arr, ladder, file, &self.config.lock());
        let arr = teacher.arrangement();
        let bass = arr.is_bass;
        let score = Score::new(&arr, id, view.part.clone());
        let shown = ChartView::retabbed(&arr, 0, &score.times());
        (view.notes, view.chords, view.shapes) = (shown.notes, shown.chords, shown.shapes);
        view.phrases = teacher.phrases();
        self.engine.pause();
        let mut p = self.play.lock();
        p.charts += 1;
        view.id = p.charts;
        p.moves.clear();
        p.moves.push(Move::Open(Box::new(score), Box::new(teacher)));
        p.waiting = None;
        p.bass = bass;
        (p.stretch, p.coming, p.spare) = (None, None, None);
        p.range = None;
        (p.speed, p.start) = (1.0, 1.0);
        p.beats.clone_from(&view.beats);
        p.bars = view.bars.iter().map(|b| b.start).collect();
        self.engine.unload();
        self.engine.set_speed(1.0, None);
        self.engine.load_song(song);
        self.jump_to(&mut p, 0.0);
        Ok(view)
    }

    /// Song time to the chart time the page shows, and back.
    fn shown(&self, song: f64) -> f64 {
        song - self.offset + *self.display_offset.lock()
    }

    /// To chart time `t`.
    fn jump_to(&self, p: &mut Play, t: f64) {
        p.moves.push(Move::To { t, wall: now_ns() });
        self.place(p, t);
        self.go_on(p); // (waiting at a note: it plays on from there)
    }

    /// The jump itself; what's played hears of it as something else.
    fn place(&self, p: &mut Play, t: f64) {
        self.engine.seek((t + self.offset).max(0.0));
        p.jump += 1;
        p.prev = None;
    }

    /// The song stops waiting at a note, and plays on.
    fn go_on(&self, p: &mut Play) {
        if p.waiting.take().is_some() {
            self.engine.play(None);
        }
    }

    pub fn set_tuner(&self, on: bool) {
        self.play.lock().tuner = on;
    }

    /// Listens for these chords being strummed, whatever the song does; None: no more.
    pub fn listen_chords(&self, chords: Option<Vec<Shape>>) {
        self.play.lock().chords = chords.map(Arc::new);
    }

    pub fn set_by_note(&self, on: bool) {
        let mut p = self.play.lock();
        p.by_note = on;
        if !on {
            self.go_on(&mut p);
        }
    }

    /// Past the note the song is waiting at.
    pub fn skip_note(&self) {
        let mut p = self.play.lock();
        if p.waiting.is_some() {
            p.moves.push(Move::Skip);
        }
    }

    pub fn teach(&self, ask: Ask) {
        self.play.lock().moves.push(Move::Teach(ask));
    }

    /// (With the session held throughout, so the song's end can't come in between.)
    pub fn toggle(&self) {
        let e = &self.engine;
        let mut p = self.play.lock();
        // (waiting at a note, the song has stopped already: this makes it a pause)
        if p.waiting.take().is_some() {
            return;
        }
        if e.playing() {
            e.pause();
            return;
        }
        // (`finished` lags a jump by a block: the position has the last word)
        let ended = e.finished() && e.position() >= e.duration() - 0.05;
        if !self.go_to_loop(&mut p) && ended {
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
        self.back_to_start(&mut p);
    }

    /// The song just opened, as it was left: paused there, with its loop and speeds. Unlike a loop being set or a jump
    /// then a speed, none of it moves the others.
    pub fn resume(&self, left: Left) {
        let speed = |v: f64| if v.is_finite() { v.clamp(0.25, 1.5) } else { 1.0 };
        let mut p = self.play.lock();
        p.range = left
            .range
            .filter(|(a, b)| a.is_finite() && b.is_finite() && b - a > 0.2);
        p.by_note = left.by_note;
        p.start = speed(left.start);
        self.jump_to(&mut p, if left.t.is_finite() { left.t } else { 0.0 });
        self.restretch(&mut p, speed(left.speed));
    }

    /// Another loop or none: at the speed the player set, if a goal had changed it.
    fn back_to_start(&self, p: &mut Play) {
        if (p.target() - p.start).abs() > 1e-6 {
            let start = p.start;
            self.restretch(p, start);
        }
    }

    /// To the loop's lead-in when the song is outside the loop: as one is set, and as playing starts. (A click
    /// elsewhere while the song plays still plays on from there.) Whether it jumped.
    fn go_to_loop(&self, p: &mut Play) -> bool {
        let now = self.engine.position() - self.offset;
        let Some((start, _)) = p.turn().filter(|&(start, end)| outside(start, end, now)) else {
            return false;
        };
        self.jump_to(p, start);
        true
    }

    /// How far the picture runs ahead of the sound (ms; less than 0: behind it).
    pub fn picture(&self) -> f64 {
        *self.display_offset.lock() * 1000.0
    }

    pub fn set_picture(&self, ms: f64) -> Result<(), String> {
        let s = if ms.is_finite() {
            ms.clamp(-150.0, 150.0)
        } else {
            0.0
        } / 1000.0;
        // (as a jump, so the page takes the new place at once and the measurements don't compare across it)
        {
            let mut p = self.play.lock();
            *self.display_offset.lock() = s;
            p.jump += 1;
        }
        let mut c = self.config.lock();
        c.set("display_offset", s);
        c.save().map_err(|e| format!("the choice couldn't be saved: {e}"))
    }

    pub fn lead_in(&self) -> LeadIn {
        self.play.lock().lead
    }

    /// From the loop's next turn on; kept in config.json.
    pub fn set_lead_in(&self, lead: LeadIn) -> Result<(), String> {
        self.play.lock().lead = lead;
        let mut c = self.config.lock();
        c.set(LEAD_IN, serde_json::to_value(lead).map_err(|e| e.to_string())?);
        c.save().map_err(|e| format!("the choice couldn't be saved: {e}"))
    }

    pub fn set_speed(&self, speed: f64) {
        let speed = if speed.is_finite() {
            speed.clamp(0.25, 1.5)
        } else {
            1.0
        };
        let mut p = self.play.lock();
        p.start = speed;
        self.restretch(&mut p, speed);
    }

    /// Play at `speed`: from a version of the song made for it, or the song itself at 100%. While that's being made
    /// the song plays on as it was.
    fn restretch(&self, p: &mut Play, speed: f64) {
        p.coming = None;
        let rate = self.engine.rate();
        if (speed - p.speed).abs() < 1e-6 && p.stretch.as_ref().is_none_or(|j| j.buffer.rate == rate) {
            return;
        }
        let Some(song) = self.engine.song().filter(|_| (speed - 1.0).abs() > 1e-6) else {
            return self.take_speed(p, speed, None);
        };
        let ready = p.spare.take_if(|(range, j)| {
            p.range == Some(*range) && (j.speed - speed).abs() < 1e-6 && j.buffer.rate == rate
        });
        let job = match ready {
            Some((_, job)) => job,
            None => {
                // (all of a loop at once: it's come back to)
                let now = self.engine.position();
                let turn = p.turn().map(|(a, b)| (a + self.offset, b + self.offset));
                let span = turn.filter(|&(a, b)| !outside(a, b, now)).unwrap_or((now, now));
                StretchJob::start_span(song, speed, (span.0, span.1 + AHEAD), false)
            }
        };
        if self.engine.playing() && !self.engine.buffering() {
            p.coming = Some(job);
            self.take_coming(p);
        } else {
            self.take_speed(p, speed, Some(job));
        }
    }

    /// Goes over to the version being made, once there's enough of it here.
    fn take_coming(&self, p: &mut Play) {
        let now = self.engine.position();
        if let Some(j) = &p.coming {
            j.toward(now);
        }
        let playing = self.engine.playing();
        if let Some(job) = p.coming.take_if(|j| !playing || j.ready_at(now)) {
            self.take_speed(p, job.speed, Some(job));
        }
    }

    fn take_speed(&self, p: &mut Play, speed: f64, job: Option<StretchJob>) {
        p.speed = speed;
        if let Some(j) = &job {
            j.go_on();
        }
        self.engine
            .set_speed(speed, job.as_ref().map(|j| j.buffer.clone()));
        p.stretch = job;
    }

    /// Makes a loop's next speed before it's needed.
    fn prepare(&self, p: &mut Play, range: (f64, f64), speed: f64) {
        let rate = self.engine.rate();
        let there = p
            .spare
            .as_ref()
            .is_some_and(|(r, j)| *r == range && (j.speed - speed).abs() < 1e-6 && j.buffer.rate == rate);
        if there || p.coming.is_some() || p.range != Some(range) || (speed - 1.0).abs() < 1e-6 {
            return;
        }
        p.spare = self.engine.song().zip(p.turn()).map(|(song, (a, b))| {
            let span = (a + self.offset, b + self.offset + AHEAD);
            (range, StretchJob::start_span(song, speed, span, true))
        });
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
                    channels: d.input_channels,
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
                "{} Hz, {} frames a block{}",
                self.engine.rate(),
                o.block,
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
            channel: prefs.channel,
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

    /// The input's channel the guitar is on (-1: both of two, mixed).
    pub fn set_channel(&self, channel: i32) -> Result<(), String> {
        let mut prefs = self.audio.prefs();
        prefs.channel = Some(channel);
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
        let clock = e.clock();
        let heard = e.position();
        // The loop turns by the sound already handed to the device, a tick early, so a turn is heard on the beat:
        // waiting for the end to be heard would play the device's delay past it. (Just after a jump that is still
        // the old place, far from what `position` says: then it isn't used.)
        let made = clock.limit + clock.rate * TICK.as_secs_f64();
        let now = if clock.rate > 0.0 && (made - heard).abs() < 0.1 {
            made.max(heard)
        } else {
            heard
        } - self.offset;
        let turn = p.turn().filter(|&(start, end)| loop_due(end, start, p.prev, now));
        if let Some((start, end)) = turn.filter(|_| playing) {
            p.moves.push(Move::Turn { start, end });
            self.place(&mut p, start);
        } else {
            p.prev = playing.then_some(now);
        }
        // the output came back at another rate: the slowed version is made again for it
        if p.stretch.as_ref().is_some_and(|j| j.buffer.rate != e.rate()) {
            let speed = p.target();
            self.restretch(&mut p, speed);
        }
        self.take_coming(&mut p);
        if let Some(j) = &p.stretch {
            j.toward(e.position());
        }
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
            by_note: p.by_note,
            waiting: p.waiting.is_some(),
            speed: p.target(),
            start: p.start,
            jump,
            range: p.range,
            stretch: p
                .coming
                .as_ref()
                .or(p.stretch.as_ref())
                .filter(|j| !j.done())
                .map(|j| j.progress()),
        };
        let every = if rate > 0.0 { SEND_MOVING } else { SEND_STILL };
        let due = p.sent.as_ref().is_none_or(|(at, last)| {
            at.elapsed() >= every
                || (
                    last.rate,
                    last.playing,
                    last.buffering,
                    (last.by_note, last.waiting),
                    last.jump,
                    last.range,
                    (last.speed, last.start),
                ) != (
                    up.rate,
                    up.playing,
                    up.buffering,
                    (up.by_note, up.waiting),
                    up.jump,
                    up.range,
                    (up.speed, up.start),
                )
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
            p.moves.push(Move::End);
            self.place(&mut p, e.duration() - self.offset);
        }
    }
}

/// What the guitar's thread keeps between looks.
#[derive(Default)]
struct Ear {
    score: Option<Box<Score>>,
    teacher: Option<Box<Teacher>>,
    /// The levels moved since the page was told.
    taught: Option<TeacherView>,
    wrong: u32,
    chart: u64,
    /// The input open now, if any: its delay (s), which calibration is on for it, and when that was last asked.
    delay: Option<f64>,
    device: String,
    asked: Option<Instant>,
    was_playing: bool,
    marks: Vec<u8>,
    best: Option<f64>,
    sent: Playing,
    tuner: Tuner,
    strums: Strums,
    sent_range: Option<(f64, f64)>,
    level_at: Option<Instant>,
}

impl Session {
    /// The input open now; as it changes, quickRS's calibration for it (how loud a pluck has to be).
    fn ask_input(&self, ear: &mut Ear) {
        if ear
            .asked
            .is_some_and(|at| at.elapsed() < Duration::from_millis(500))
        {
            return;
        }
        ear.asked = Some(Instant::now());
        let input = self.engine.status().input;
        ear.delay = input.as_ref().map(|i| i.latency);
        let device = input.map_or(String::new(), |i| {
            format!("{:?}:{}", i.device.backend, i.device.id)
        });
        if device != ear.device {
            let c = self.config.lock();
            let set = c
                .get("input_cal")
                .and_then(|m| m.get(&device))
                .and_then(|m| m.get("onset"));
            let floor = set
                .and_then(|v| v.as_f64())
                .filter(|&v| v > 0.0)
                .unwrap_or(PLUCK_FLOOR);
            self.engine.set_onset_floor(floor as f32);
            ear.device = device;
        }
    }

    /// What was played since the last look.
    fn hear(&self, ear: &mut Ear) {
        let e = &self.engine;
        self.ask_input(ear);
        // (before the moves: a pluck found is never from after a move not yet known)
        let onsets = e.take_onsets();
        let heard: Vec<Heard> = onsets
            .iter()
            .filter_map(|o| {
                Some(Heard {
                    pluck: Pluck {
                        index: o.index,
                        song_time: o.song_time? - self.offset + self.input_offset,
                    },
                    wall: o.wall_ns,
                })
            })
            .collect();
        let (mut moves, t, playing, (start, speed), range, by_note, waiting, tuner, chords, channel, greet) = {
            let mut p = self.play.lock();
            (
                std::mem::take(&mut p.moves),
                e.position() - self.offset,
                e.playing(),
                (p.start, p.speed),
                p.range,
                p.by_note,
                p.waiting,
                p.tuner.then_some(p.bass),
                p.chords.clone(),
                p.playing.clone(),
                std::mem::take(&mut p.greet),
            )
        };
        if let Some(i) = moves.iter().rposition(|m| matches!(m, Move::Open(..))) {
            if let Move::Open(score, teacher) = moves.remove(i) {
                ear.best = self.best(&score);
                ear.score = Some(score);
                ear.teacher = Some(teacher);
            }
            moves.drain(..i);
            ear.chart = self.play.lock().charts;
            ear.marks.clear();
            ear.taught = None;
        }
        let meters = e.meters();
        let input = match ear.delay {
            None => "none",
            Some(_) if e.channel() == NO_CHANNEL => "channel",
            Some(_) => "on",
        };
        let live = |delay: f64| Live {
            source: e.capture(),
            level: meters.level,
            latency: delay,
        };
        let wall = now_ns() as f64 / 1e9;
        let mut now = Playing {
            input,
            level: ear.sent.level,
            best: ear.best,
            ..Default::default()
        };
        if let Some(bass) = tuner.filter(|_| input == "on") {
            now.pitch = ear.tuner.listen(e.capture(), meters.level, bass, Instant::now());
        }
        match chords.filter(|_| input == "on") {
            Some(chords) => {
                now.strums = ear
                    .strums
                    .listen(e.capture(), onsets.iter().map(|o| o.index), &chords)
            }
            None => ear.strums.clear(),
        }
        if let Some((score, teacher)) = ear.score.as_mut().zip(ear.teacher.as_mut()) {
            // waiting at a note: until it's played, skipped, or there's no guitar to play it on
            if let Some(w) = waiting {
                let mut over = input != "on";
                if moves.iter().any(|m| matches!(m, Move::Skip)) {
                    score.skip(w.group, wall);
                    over = true;
                } else if !over {
                    let plucks: Vec<u64> = onsets.iter().map(|o| o.index).collect();
                    match score.listen(w.group, w.since, &plucks, &live(0.0), wall) {
                        Held::Played => over = true,
                        Held::Wrong => ear.wrong += 1,
                        Held::Waiting => {}
                    }
                }
                if over {
                    self.go_on(&mut self.play.lock());
                }
            }
            if ear.sent_range != range {
                ear.sent_range = range;
                teacher.new_loop();
            }
            let at = Now {
                t,
                playing,
                in_full: (speed - 1.0).abs() < 1e-6 && !by_note && teacher.full(),
                range,
                live: ear
                    .delay
                    .filter(|_| input == "on")
                    .map(|delay| live(delay - self.input_offset)),
                wall,
            };
            let done = score.step(&moves, &heard, &at);
            // -- Teacher: the page's asks, the phrases and loop passes played, and the levels where the song is
            let counts = input == "on" && !by_note && range.is_none();
            let mut tabs: Vec<Retab> = Vec::new();
            let mut to_speed = None;
            for m in &moves {
                match *m {
                    Move::Teach(ask) => {
                        teacher.ask(ask);
                        if matches!(ask, Ask::Goal { .. })
                            && let Err(err) = teacher.keep_choices(&mut self.config.lock())
                        {
                            now.says = Some(format!("The choice couldn't be saved: {err}"));
                        }
                    }
                    Move::To { t, .. } => tabs.extend(teacher.jumped(t)),
                    Move::Turn { start, .. } => {
                        tabs.extend(teacher.jumped(start));
                        to_speed = teacher.turned(speed);
                    }
                    Move::End => teacher.end(score.groups(), counts),
                    Move::Open(..) | Move::Skip => {}
                }
            }
            if playing {
                teacher.play(t, score.groups(), counts);
            }
            for d in &done {
                match d {
                    Done::Pass {
                        tally,
                        timing,
                        accuracy,
                    } => {
                        self.note_score("loop pass", tally, *timing, ear.delay);
                        let Some(range) = range else { continue };
                        let mut passed = teacher.loop_pass(range, (start, speed), by_note, *accuracy, t);
                        if passed.next {
                            let on = self.next_loop(range, |bars, length| {
                                teacher.after(range, bars, length, score.groups())
                            });
                            let what = if on {
                                "On to the next part."
                            } else {
                                "That's the last part."
                            };
                            passed.says = passed.says.map(|says| format!("{says} {what}"));
                        }
                        if let Some(says) = &passed.says {
                            self.note(&format!("teacher: {says}"));
                            now.says = passed.says;
                        }
                        tabs.extend(passed.tab);
                        to_speed = passed.speed.or(to_speed);
                    }
                    Done::Song { tally, whole } => {
                        self.note_score("song's end", tally, score.timing(), ear.delay);
                        if *whole {
                            ear.best = self.keep_run(score, tally);
                            now.best = ear.best;
                        }
                    }
                }
            }
            tabs.extend(teacher.follow(t, playing));
            if score.set_by_note(by_note, || teacher.arrangement()) {
                tabs.push(Retab {
                    seam: f64::NEG_INFINITY,
                    arr: teacher.arrangement(),
                });
            }
            if let Some((r, v)) = range.zip(range.and_then(|r| teacher.faster_soon(r, speed, by_note)))
                && playing
            {
                self.prepare(&mut self.play.lock(), r, v);
            }
            if let Some(v) = to_speed {
                let mut p = self.play.lock();
                // (unless it was changed by hand just now)
                if (p.target() - speed).abs() < 1e-6 {
                    self.restretch(&mut p, v);
                }
            }
            if let Some(last) = tabs.pop() {
                let seam = tabs.iter().fold(last.seam, |a, b| a.min(b.seam));
                score.rechart(last.arr.clone(), seam, t);
                let mut p = self.play.lock();
                // (another song opened meanwhile has its own number already)
                if !p.moves.iter().any(|m| matches!(m, Move::Open(..))) {
                    p.charts += 1;
                    ear.chart = p.charts;
                    if seam <= t {
                        self.go_on(&mut p); // (the note it waited at was the old tab's)
                    }
                }
                drop(p);
                now.tab = Some(Box::new(ChartView::retabbed(
                    &last.arr,
                    ear.chart,
                    &score.times(),
                )));
                ear.marks.clear();
            }
            if let Err(err) = teacher.save() {
                now.says = Some(format!("Teacher's levels couldn't be saved: {err}"));
            }
            let view = teacher.view(range.map(|r| (r, speed, by_note)));
            if greet || ear.taught.as_ref() != Some(&view) {
                ear.taught = Some(view.clone());
                now.teacher = Some(view);
            }
            // -- note by note: stopped at a note still to be played
            if by_note && playing && input == "on" && waiting.is_none() {
                self.hold(score, t);
            }
            if done.is_empty()
                && ear.was_playing
                && !playing
                && waiting.is_none()
                && !by_note
                && score.tally().judged() > 0
            {
                self.note_score("paused", &score.tally(), score.timing(), ear.delay);
            }
            ear.marks.resize(score.marks().count(), 0);
            for (i, m) in score.marks().enumerate() {
                if ear.marks[i] != m || (greet && m != 0) {
                    ear.marks[i] = m;
                    now.marks.push((i, m));
                }
            }
            now.tally = score.tally();
            now.accuracy = now.tally.accuracy();
            now.last_pass = score.last_pass;
        }
        now.chart = ear.chart;
        now.wrong = ear.wrong;
        now.held = self.play.lock().waiting.map(|w| w.group);
        ear.was_playing = playing;
        if ear.level_at.is_none_or(|at| at.elapsed() >= SEND_LEVEL) {
            ear.level_at = Some(Instant::now());
            now.level = (meters.peak.clamp(0.0, 1.0) * 500.0).round() / 500.0;
        }
        #[cfg(test)]
        {
            let last = heard.last().map(|h| h.wall);
            let mut s = self.shown.lock();
            *s = (now.clone(), ear.marks.clone(), last.unwrap_or(s.2));
            drop(s);
            self.strummed.lock().extend(now.strums.iter().cloned());
        }
        // (`sent` is without what's said only once)
        if greet || now != ear.sent {
            ear.sent = Playing {
                marks: Vec::new(),
                tab: None,
                teacher: None,
                strums: Vec::new(),
                says: None,
                ..now.clone()
            };
            if let Some(c) = channel {
                let _ = c.send(now);
            }
        }
    }

    /// Moves the loop on from `range` to where `after` (given the bars and the song's length) says, with its lead-in.
    /// Whether it did.
    fn next_loop(&self, range: (f64, f64), after: impl FnOnce(&[f64], f64) -> Option<(f64, f64)>) -> bool {
        let mut p = self.play.lock();
        let next = after(&p.bars, self.engine.duration() - self.offset);
        // (unless the loop was changed by hand just now)
        if next.is_none() || p.range != Some(range) {
            return false;
        }
        p.range = next;
        p.prev = None;
        self.go_to_loop(&mut p);
        self.back_to_start(&mut p);
        true
    }

    /// Note by note: stops the song, seen at `t`, if it has come to a note still to be played.
    fn hold(&self, score: &Score, t: f64) {
        let Some(group) = score.hold_at(t) else { return };
        let e = &self.engine;
        let mut p = self.play.lock();
        // (it went elsewhere meanwhile: looked at again next time)
        if !p.moves.is_empty() || !e.playing() || !p.by_note {
            return;
        }
        e.pause();
        self.place(&mut p, score.groups()[group].t - HOLD_LEAD);
        p.waiting = Some(Waiting {
            group,
            since: e.capture().written(),
        });
    }

    fn note_score(&self, what: &str, sum: &Tally, timing: Option<f64>, delay: Option<f64>) {
        let ms = |v: Option<f64>| v.map_or("unknown".into(), |v| format!("{:+.0} ms", v * 1000.0));
        self.note(&format!(
            "{what} at {:.1} s: {} hit, {} early or late, {} missed; timing (middle) {}; input delay {}",
            self.engine.position(),
            sum.hit,
            sum.off,
            sum.missed,
            ms(timing),
            ms(delay),
        ));
    }

    /// The part's best whole run, in this prototype's own userdata.json.
    fn best(&self, score: &Score) -> Option<f64> {
        if score.song.is_empty() {
            return None;
        }
        let runs = UserData::load(self.data.userdata()).top(std::slice::from_ref(&score.song), &score.part);
        runs.iter().filter_map(|r| r.acc).max_by(f64::total_cmp)
    }

    fn keep_run(&self, score: &Score, sum: &Tally) -> Option<f64> {
        if !score.song.is_empty() {
            let mut data = UserData::load(self.data.userdata());
            data.completed(
                &score.song,
                &score.part,
                score.points() as i64,
                sum.accuracy().unwrap_or(0.0),
                1.0,
            );
        }
        self.best(score)
    }
}

fn listen(s: Weak<Session>) {
    let mut ear = Ear::default();
    while let Some(s) = s.upgrade() {
        s.hear(&mut ear);
        drop(s);
        std::thread::sleep(LISTEN);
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
) -> Result<(ChartView, SongBuffer, Arrangement, Option<Ladder>), String> {
    let sk = (!song_key.is_empty()).then_some(song_key);
    let mut pkg = Package::open(path, keys, sk).map_err(|e| e.to_string())?;
    let (arr, ladder) = pkg.load_ladder(Some(part), 1.0).map_err(|e| e.to_string())?;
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
    Ok((view, song, arr, ladder))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::teacher::Goal;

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

    /// Another chart for the song that's open.
    fn give(s: &Session, arr: Arrangement) {
        let score = Score::new(&arr, "test".into(), "Lead".into());
        let teacher = Teacher::new(arr, None, None, &s.config.lock());
        let open = Move::Open(Box::new(score), Box::new(teacher));
        s.play.lock().moves.push(open);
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
    fn a_song_is_taken_up_as_it_was_left() {
        let (s, root) = session("resume");
        let left = Left {
            t: 11.0,
            range: Some((10.0, 14.0)),
            speed: 0.8,
            start: 0.7,
            by_note: false,
        };
        s.resume(left);
        std::thread::sleep(Duration::from_millis(100));
        {
            let p = s.play.lock();
            assert_eq!((p.range, p.start, p.target()), (left.range, 0.7, 0.8));
        }
        assert!(!s.engine.playing());
        assert!(
            (s.engine.position() - 11.0).abs() < 0.01,
            "at {}",
            s.engine.position()
        );
        // playing goes on from there, not from the loop's start
        s.toggle();
        until("it plays", || s.engine.position() > 11.05);
        assert!(s.engine.position() < 12.0);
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
        assert!(loop_due(8.0, 2.5, Some(7.99), 8.0));
        assert!(!loop_due(8.0, 2.5, None, 9.0));
        assert!(!loop_due(8.0, 2.5, Some(8.5), 8.6));
    }

    #[test]
    fn the_lead_in_goes_by_the_songs_own_beats() {
        let (beats, bars) = ([0.0, 0.6, 1.2, 1.8, 2.4, 3.0], [0.0, 2.4]);
        let at = |l: LeadIn, a: f64| l.start(a, &beats, &bars);
        assert_eq!(at(LeadIn::None, 2.4), 2.4);
        assert_eq!(at(LeadIn::Beat, 2.4), 1.8);
        assert_eq!(at(LeadIn::Bar, 2.4), 0.0);
        assert_eq!(at(LeadIn::Bar, 3.0), 2.4);
        assert!((at(LeadIn::Seconds, 2.4) - 0.9).abs() < 1e-9);
    }

    #[test]
    fn with_no_lead_in_each_turn_takes_the_loops_length() {
        let (s, root) = session("no-lead");
        s.set_lead_in(LeadIn::None).unwrap();
        s.set_loop(Some((4.0, 5.0)));
        let first = s.play.lock().jump;
        s.toggle();
        let mut turns = Vec::new();
        for k in 1..=4 {
            until("a turn", || s.play.lock().jump >= first + k);
            turns.push(Instant::now());
            let t = s.engine.position();
            assert!((3.99..4.2).contains(&t), "turned to {t}");
        }
        let took = (turns[3] - turns[0]).as_secs_f64();
        assert!((took - 3.0).abs() < 0.09, "three turns of a second took {took}");
        s.engine.pause();
        // and it's remembered
        assert!(
            std::fs::read_to_string(root.join("config.json"))
                .unwrap()
                .contains("\"none\"")
        );
        drop(s);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_click_past_the_loop_while_playing_isnt_pulled_back() {
        let (s, root) = session("click-past");
        s.set_loop(Some((4.0, 8.0)));
        s.toggle();
        until("playing in the loop", || s.engine.position() > 3.0);
        for _ in 0..20 {
            s.seek(6.0);
            std::thread::sleep(Duration::from_millis(23));
            s.seek(20.0);
            std::thread::sleep(Duration::from_millis(37));
            let t = s.engine.position();
            assert!(t > 19.9, "pulled back to {t}");
        }
        s.engine.pause();
        drop(s);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_plucked_string_is_heard_and_scored() {
        let (s, root) = session("guitar");
        // the test signal: an open A plucked every second
        let i = s
            .audio_view()
            .inputs
            .iter()
            .find(|d| d.label.contains("Test signal"))
            .map(|d| d.index);
        assert!(i.is_some(), "{:?}", s.audio_view().inputs);
        s.set_audio(i, None).unwrap();
        until("the input", || s.shown.lock().0.input == "on");
        // the tuner reads it, while it's shown
        assert_eq!(s.shown.lock().0.pitch, None);
        s.set_tuner(true);
        let a = |p: Option<f64>| p.is_some_and(|p| (p - 45.0).abs() < 0.05);
        until("an A on the tuner", || a(s.shown.lock().0.pitch));
        s.set_tuner(false);
        until("no tuner", || s.shown.lock().0.pitch.is_none());
        // with no song playing its strums are told, while they're listened for (one string is no chord)
        s.listen_chords(Some(vec![Shape {
            name: "A".into(),
            midis: vec![45, 52, 57, 61, 64],
        }]));
        until("two strums", || s.strummed.lock().len() > 1);
        s.listen_chords(None);
        assert!(s.strummed.lock().iter().all(|k| k.fits.is_empty()));
        // a chart that wants it on each second, and another note between
        let mut arr = Arrangement::new("Lead");
        for k in 1..=4 {
            arr.notes.push(qrs_formats::model::Note::new(k as f64, 1, 0));
            arr.notes
                .push(qrs_formats::model::Note::new(k as f64 + 0.5, 1, 4));
        }
        give(&s, arr);
        // played so that its plucks fall on the seconds (plucks are only timed while a song plays, so: find one
        // first, then start the song again a whole number of seconds after it)
        s.toggle();
        until("a pluck", || s.shown.lock().2 > 0);
        s.toggle();
        s.seek(0.0);
        let pluck = s.shown.lock().2;
        let next = pluck + 1_000_000_000 * ((now_ns() - pluck) / 1_000_000_000 + 1);
        std::thread::sleep(Duration::from_nanos(next - now_ns()));
        s.toggle();
        until("four seconds", || s.engine.position() > 5.2);
        s.engine.pause();
        let (now, marks, _) = s.shown.lock().clone();
        assert_eq!(marks, [1, 4, 1, 4, 1, 4, 1, 4], "{now:?}");
        assert_eq!(now.accuracy, Some(0.5));
        drop(s);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn note_by_note_the_song_waits_for_the_right_note() {
        let (s, root) = session("by-note");
        let i = s
            .audio_view()
            .inputs
            .iter()
            .find(|d| d.label.contains("Test signal"))
            .map(|d| d.index);
        s.set_audio(i, None).unwrap();
        until("the input", || s.shown.lock().0.input == "on");
        // the guitar plucks an open A every second; the chart wants it twice, then something else
        let mut arr = Arrangement::new("Lead");
        for (t, fret) in [(1.0, 0), (1.3, 0), (1.6, 4), (30.0, 0)] {
            arr.notes.push(qrs_formats::model::Note::new(t, 1, fret));
        }
        // (the chart doesn't score the second: it's waited for all the same)
        arr.notes[1].techniques = qrs_formats::Techs::IGNORE;
        give(&s, arr);
        s.set_by_note(true);
        s.toggle();
        let held = || s.shown.lock().0.held;
        until("the first note", || held() == Some(0));
        assert!((s.engine.position() - 0.97).abs() < 0.02 && !s.engine.playing());
        until("the second, once the first was played", || held() == Some(1));
        until("the third", || held() == Some(2));
        // the open A isn't it
        until("a wrong note", || s.shown.lock().0.wrong >= 1);
        assert_eq!(held(), Some(2));
        // Space pauses there, and playing again waits there again
        s.toggle();
        until("let go", || held().is_none());
        std::thread::sleep(Duration::from_millis(100));
        assert!(!s.engine.playing());
        s.toggle();
        until("held again", || held() == Some(2));
        s.skip_note();
        until("on after it", || s.engine.playing() && s.engine.position() > 1.7);
        assert_eq!(s.shown.lock().1, [1, 1, 4, 0]);
        // turned off while it waits, the song plays on
        s.seek(0.9);
        until("held at the start", || held() == Some(0));
        s.set_by_note(false);
        until("playing on", || s.engine.playing() && s.engine.position() > 1.5);
        assert_eq!(s.shown.lock().1.len(), 3);
        s.engine.pause();
        drop(s);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn note_by_note_goes_round_a_loop() {
        let (s, root) = session("by-note-loop");
        let i = s
            .audio_view()
            .inputs
            .iter()
            .find(|d| d.label.contains("Test signal"))
            .map(|d| d.index);
        s.set_audio(i, None).unwrap();
        until("the input", || s.shown.lock().0.input == "on");
        let mut arr = Arrangement::new("Lead");
        for t in [4.0, 4.3] {
            arr.notes.push(qrs_formats::model::Note::new(t, 1, 0));
        }
        give(&s, arr);
        s.set_by_note(true);
        s.set_lead_in(LeadIn::None).unwrap();
        s.set_loop(Some((4.0, 4.6)));
        s.toggle();
        let held = || s.shown.lock().0.held;
        for _ in 0..2 {
            until("the first note", || held() == Some(0));
            until("the second", || held() == Some(1));
        }
        s.engine.pause();
        drop(s);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_goal_moves_the_loop_on() {
        let (s, root) = session("goal");
        let i = s
            .audio_view()
            .inputs
            .iter()
            .find(|d| d.label.contains("Test signal"))
            .map(|d| d.index);
        s.set_audio(i, None).unwrap();
        until("the input", || s.shown.lock().0.input == "on");
        // an open A every half second for four bars; note by note, the test signal plays them all, right first time
        let mut arr = Arrangement::new("Lead");
        for k in 0..16 {
            arr.notes
                .push(qrs_formats::model::Note::new(k as f64 * 0.5, 1, 0));
        }
        give(&s, arr);
        let goal = Goal {
            target: 100,
            times: 1,
            next: true,
            ..Default::default()
        };
        s.teach(Ask::Goal { goal });
        s.set_speed(0.8);
        s.set_lead_in(LeadIn::Seconds).unwrap();
        s.set_by_note(true);
        s.set_loop(Some((2.0, 4.0)));
        s.seek(2.0);
        s.toggle();
        // (as if the goal had stepped it up)
        {
            let mut p = s.play.lock();
            s.restretch(&mut p, 0.9);
        }
        until("the next bar", || s.play.lock().range == Some((4.0, 6.0)));
        assert!(
            (s.play.lock().target() - 0.8).abs() < 1e-6,
            "the next part starts at the speed that was set"
        );
        until("playing there", || {
            let t = s.engine.position();
            s.shown.lock().0.held.is_some() && (2.4..6.1).contains(&t)
        });
        assert!(
            std::fs::read_to_string(root.join("config.json"))
                .unwrap()
                .contains("\"next\": true")
        );
        s.engine.pause();
        drop(s);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_song_plays_on_while_another_speed_is_made() {
        let (s, root) = session("speeds");
        s.set_lead_in(LeadIn::None).unwrap();
        s.set_loop(Some((10.0, 14.0)));
        s.toggle();
        until("playing", || s.engine.position() > 10.3);
        // by hand, to and fro, and as a goal does with the next one made before it's needed
        for (speed, ready) in [
            (0.8, false),
            (0.85, true),
            (0.7, false),
            (1.0, false),
            (0.9, false),
        ] {
            if ready {
                s.prepare(&mut s.play.lock(), (10.0, 14.0), speed);
                until("the spare", || {
                    s.play
                        .lock()
                        .spare
                        .as_ref()
                        .is_some_and(|(_, j)| j.ready_at(10.0))
                });
            }
            let at = Instant::now();
            s.set_speed(speed);
            let mut last = (Instant::now(), s.engine.position());
            while (s.engine.clock().rate - speed).abs() > 1e-6 || at.elapsed().as_secs_f64() < 0.3 {
                assert!(at.elapsed().as_secs() < 20, "never at {speed}");
                assert!(!s.engine.buffering(), "it stopped on the way to {speed}");
                let t = s.engine.position();
                if (t - last.1).abs() > 1e-6 {
                    last = (Instant::now(), t);
                }
                assert!(
                    last.0.elapsed().as_secs_f64() < 0.1,
                    "it stood still on the way to {speed}"
                );
                std::thread::sleep(Duration::from_millis(2));
            }
            if ready {
                assert!(at.elapsed().as_secs_f64() < 0.4, "the spare wasn't used");
            }
        }
        s.engine.pause();
        drop(s);
        let _ = std::fs::remove_dir_all(root);
    }

    /// Not a check: the tab of every song in a folder, for `tools/crowded.mjs`.
    /// `CHARTS_FROM=<songs> CHARTS_DATA=<a data folder with keys> CHARTS_TO=<file> cargo test charts -- --ignored`
    #[test]
    #[ignore]
    fn charts_of_a_folder() {
        let var = |k: &str| PathBuf::from(std::env::var(k).unwrap_or_else(|_| panic!("{k} isn't set")));
        let keys = load_keys(&DataDir::at(var("CHARTS_DATA")));
        let mut out = std::io::BufWriter::new(std::fs::File::create(var("CHARTS_TO")).unwrap());
        let mut folders = vec![var("CHARTS_FROM")];
        while let Some(folder) = folders.pop() {
            for f in std::fs::read_dir(folder).unwrap().flatten().map(|f| f.path()) {
                if f.is_dir() {
                    folders.push(f);
                } else if let Ok(mut pkg) = Package::open(&f, &keys, None) {
                    for part in ["lead", "rhythm"] {
                        if let Ok((arr, _)) = pkg.load_ladder(Some(part), 1.0) {
                            let v = ChartView::new(&arr, &pkg.title(), "", part, 0.0);
                            serde_json::to_writer(&mut out, &v).unwrap();
                            std::io::Write::write_all(&mut out, b"\n").unwrap();
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn teachers_levels_change_the_tab() {
        let (s, root) = session("teacher");
        let marks = || s.shown.lock().1.len();
        until("the chart", || marks() == 384);
        s.teach(Ask::Down { phrases: (0, 0) });
        until("fewer notes in its first phrase", || marks() == 384 - 16);
        s.seek(20.0);
        s.teach(Ask::Down { phrases: (1, 11) });
        // (stopped: from the phrase it's in on)
        until("in the phrases from there on", || marks() == 384 - 16 - 11 * 16);
        let goal = Goal {
            notes: true,
            ..Default::default()
        };
        s.teach(Ask::Goal { goal });
        until("the goal kept", || {
            std::fs::read_to_string(root.join("config.json")).is_ok_and(|c| c.contains("\"dd_auto\": true"))
        });
        drop(s);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_whole_run_is_kept_as_the_best() {
        let (s, root) = session("best");
        let score = Score::new(&chart::test_song(), "a.psarc|x".into(), "Lead".into());
        assert_eq!(s.best(&score), None);
        let sum = Tally {
            hit: 9,
            missed: 1,
            ..Default::default()
        };
        assert_eq!(s.keep_run(&score, &sum), Some(0.9));
        let worse = Tally {
            hit: 5,
            missed: 5,
            ..Default::default()
        };
        assert_eq!(s.keep_run(&score, &worse), Some(0.9));
        drop(s);
        let _ = std::fs::remove_dir_all(root);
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
        let (v, song, ..) = read_song(&file, &e.song_key, &e.arrangements[0].key, &keys, 48_000).unwrap();
        assert!(!v.notes.is_empty() && !v.bars.is_empty() && !v.title.is_empty());
        assert!(song.duration() > 0.0);
        let _ = std::fs::remove_dir_all(dir);
    }
}
