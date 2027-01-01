//! A trial of a web UI on quickRS's own audio engine: one window (Tauri: WebView2 on Windows) that opens a song and
//! shows its tab, with play, seek, loop and slow-down. It answers one question: does a play head drawn by a web page
//! keep in step with the engine's clock, smoothly?
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod chart;
mod guitar;
mod session;
mod steady;
mod strum;
mod teacher;
mod tuner;

use std::path::PathBuf;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use qrs_library::paths::{DataDir, PORTABLE_DIR};
use session::{AudioView, LeadIn, Playing, Session, SongRow, Update};
use steady::{Frames, Summary};
use tauri::ipc::Channel;
use tauri::{State, WebviewUrl, WebviewWindowBuilder};

type S<'a> = State<'a, Arc<Session>>;

// `(async)`: off the window's thread, so a command that waits never holds the picture still.
#[tauri::command(async)]
fn clock_now() -> u64 {
    qrs_audio::clock::now_ns()
}

#[tauri::command(async)]
fn subscribe(s: S, channel: Channel<Update>) {
    s.subscribe(channel);
}

#[tauri::command(async)]
fn subscribe_playing(s: S, channel: Channel<Playing>) {
    s.subscribe_playing(channel);
}

#[tauri::command(async)]
fn songs(s: S) -> (Vec<SongRow>, bool) {
    s.songs()
}

/// The cover as a `data:` address, or None.
#[tauri::command(async)]
fn art(s: S, path: String, song_key: String) -> Option<String> {
    let bytes = s.art(&path, &song_key)?;
    let kind = if bytes.starts_with(b"\x89PNG") {
        "png"
    } else {
        "jpeg"
    };
    Some(format!("data:image/{kind};base64,{}", BASE64.encode(bytes)))
}

#[tauri::command(async)]
fn open_song(s: S, path: String, song_key: String, part: String) -> Result<chart::ChartView, String> {
    s.open(&path, &song_key, &part)
}

#[tauri::command(async)]
fn resume(s: S, left: session::Left) {
    s.resume(left);
}

#[tauri::command(async)]
fn toggle_play(s: S) {
    s.toggle();
}

#[tauri::command(async)]
fn seek(s: S, t: f64) {
    s.seek(t);
}

#[tauri::command(async)]
fn set_loop(s: S, range: Option<(f64, f64)>) {
    s.set_loop(range);
}

#[tauri::command(async)]
fn set_by_note(s: S, on: bool) {
    s.set_by_note(on);
}

#[tauri::command(async)]
fn set_tuner(s: S, on: bool) {
    s.set_tuner(on);
}

#[tauri::command(async)]
fn listen_chords(s: S, chords: Option<Vec<strum::Shape>>) {
    s.listen_chords(chords);
}

#[tauri::command(async)]
fn skip_note(s: S) {
    s.skip_note();
}

#[tauri::command(async)]
fn teach(s: S, ask: teacher::Ask) {
    s.teach(ask);
}

#[tauri::command(async)]
fn lead_in(s: S) -> LeadIn {
    s.lead_in()
}

#[tauri::command(async)]
fn set_lead_in(s: S, lead: LeadIn) -> Result<(), String> {
    s.set_lead_in(lead)
}

#[tauri::command(async)]
fn picture(s: S) -> f64 {
    s.picture()
}

#[tauri::command(async)]
fn set_picture(s: S, ms: f64) -> Result<(), String> {
    s.set_picture(ms)
}

#[tauri::command(async)]
fn set_speed(s: S, speed: f64) {
    s.set_speed(speed);
}

#[tauri::command(async)]
fn set_volume(s: S, volume: f64) {
    s.set_volume(volume);
}

#[tauri::command(async)]
fn audio(s: S) -> AudioView {
    s.audio_view()
}

#[tauri::command(async)]
fn set_audio(s: S, input: Option<usize>, output: Option<usize>) -> Result<(), String> {
    s.set_audio(input, output)
}

#[tauri::command(async)]
fn set_channel(s: S, channel: i32) -> Result<(), String> {
    s.set_channel(channel)
}

#[tauri::command(async)]
fn full_screen(window: tauri::WebviewWindow) -> Result<(), String> {
    window
        .is_fullscreen()
        .and_then(|on| window.set_fullscreen(!on))
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn report(s: S, frames: Frames) -> Summary {
    s.report(&frames)
}

/// `--selftest SECONDS`: the page plays the test song by itself that long, then calls `selftest_done`.
#[tauri::command(async)]
fn selftest_seconds() -> Option<f64> {
    let mut args = std::env::args().skip_while(|a| a != "--selftest");
    args.next()?;
    Some(args.next().and_then(|v| v.parse().ok()).unwrap_or(30.0))
}

#[tauri::command(async)]
fn selftest_done(s: S, app: tauri::AppHandle, problem: Option<String>) {
    let ok = problem.is_none();
    s.note(&match problem {
        None => "selftest: the page finished its run".to_string(),
        Some(p) => format!("selftest: FAILED: {p}"),
    });
    app.exit(if ok { 0 } else { 1 });
}

/// Its own data folder, always: `QUICKRS_DATA`, else "quickRS Data" beside the program. Never the installed
/// quickRS's (`DataDir::locate` falls back to that one).
fn data_dir() -> DataDir {
    let root = std::env::var_os("QUICKRS_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join(PORTABLE_DIR)))
                .unwrap_or_else(|| PathBuf::from(PORTABLE_DIR))
        });
    DataDir::at(root)
}

fn main() {
    // (the ASIO helper, run by this program itself, exits here)
    qrs_audio::backend::asio_helper();
    let data = data_dir();
    let web_data = data.cache().join("webview");
    let session = Session::start(data);
    tauri::Builder::default()
        .manage(session)
        .invoke_handler(tauri::generate_handler![
            clock_now,
            subscribe,
            subscribe_playing,
            songs,
            art,
            open_song,
            resume,
            toggle_play,
            seek,
            set_loop,
            set_by_note,
            skip_note,
            set_tuner,
            listen_chords,
            teach,
            lead_in,
            set_lead_in,
            picture,
            set_picture,
            set_speed,
            set_volume,
            audio,
            set_audio,
            set_channel,
            full_screen,
            report,
            selftest_seconds,
            selftest_done
        ])
        .setup(move |app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("quickRS web UI prototype")
                .inner_size(1600.0, 960.0)
                .min_inner_size(720.0, 480.0)
                .data_directory(web_data)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the window couldn't open");
}
