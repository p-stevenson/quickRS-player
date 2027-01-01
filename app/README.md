# quickRS, the app

The main quickRS app: a web UI (Tauri: WebView2 on Windows) on the audio engine, detector and library in `../crates`.
This page is about how it's built. How to use it is in [Playing](../docs/PLAYING.md), and how to install it in
[Installing](../docs/INSTALL.md).

It's its own Cargo workspace, so the other crates' build and checks don't carry Tauri. The app before it, drawn with
egui, is `../crates/qrs-app`: [the older app](../docs/OLDER-APP.md), kept until what only it has is brought across.
The [README](../README.md) lists what that is.

## How it works

- `src/session.rs` runs the song on its own thread, 250 times a second: loop turns, the song's end and the slowed
  version don't depend on the page drawing.
- `src/guitar.rs` scores what you play (`qrs_analysis::Scorer`), on another thread, so a slow look at the sound never
  holds up a loop turn. Each loop pass is scored by itself, its last notes included: they're judged after the turn. A
  note just before the place jumped to isn't missed. A note left out shows as missed 0.2 s after its time, and turns to
  late if it's played by 0.35 s, when it's judged. Notes the chart flags to be ignored aren't judged,
  and get no colour (a slide's start takes its end's); note by note waits for them like any other. Nothing is judged without a guitar input. Each pass, pause and song
  end is a line in the log, with how early or late the notes were. The best whole run at full speed is kept per part,
  in its own `userdata.json`.
- At another speed, the song plays on as it was until enough of the new version is made (`StretchJob::start_span`). The
  speed a loop's goal leads to next is made ahead, during the pass that may reach it.
- Note by note (W): the guitar's thread stops the song just before each note still to be played, and starts it again
  once the detector hears it, or on Skip (Enter). Such a run is never kept as a best.
- `src/tutor.rs` is Tutor: a level per phrase, by quickRS's rules (`qrs_analysis::dyndiff`), kept in its
  own `progress.json`. New levels show from a phrase at least two seconds ahead, or when the song jumps
  or a loop turns. The goal is one for loops and phrases: in a loop, passes of so many percent, so many
  in a row, then more notes until every one shows, 5% faster up to a top speed, and the next part (those that are on);
  five passes below it in a row take the last step back, never below the speed you set. A phrase played straight
  through gets more notes from one such pass. Note by note, a pass counts the notes right first time. A click on a phrase in
  Tutor's strip, or on a section's name on the tab, loops it. The tab is laid out for
  every note at any level, so only the notes change and nothing moves.
- `ui/technique.js` draws how notes are played as signs on the tab, each with a tooltip, and fills the Technique
  section: what the phrase or loop uses, rhythm signs included, with the one being played lit. `src/chart.rs` finds the strummed bars (at
  least half of what's struck is two strings or more, or the chart calls them chords); those have their rhythm under
  them. Charts hold no note values: `qrs_formats::rhythm` works them out from when the notes come.
- `src/tuner.rs` reads the guitar's pitch 20 times a second as quickRS's tuner does, only while the tuner is shown.
  `ui/tuner.js` finds which of the song's strings it is and draws the strobe.
- Fret Food (the button at the top) is a game of chord changes by cracklydisc, with a licence of its own, the AGPL:
  `ui/fretfood/CHANGES.md` says what was changed for quickRS. It runs in a frame (`ui/food.js`), which is there only while
  it's shown; the song is paused. `src/strum.rs` tells it which of its shapes each strum fits, about 0.2 s after it.
  Colours follow the preset.
- The page is sent the engine's clock 20 times a second and carries it on itself for every frame (`ui/clock.js`).
- The page reports each frame it drew. `src/steady.rs` compares them with the engine's clock. The line at the foot
  of the right panel shows the result, and `logs/` in the data folder keeps it: a CSV line a second, and `summary.json`.
  The delay a screen adds after a frame is drawn isn't part of that; the built-in timing test, which clicks as the
  play head reaches each number, is for judging that by eye and ear.

- The page is plain JavaScript modules, HTML and CSS with no build step: `app.js` (the song screen and commands),
  `home.js`, `side.js` (shapes and neck), `score.js`
  (the notes' colours and the score), `tutor.js`, `technique.js`, `tuner.js`, `food.js`, `look.js` (the View menu),
  `layout.js` (where everything on the tab goes), `clock.js`, `themes.css` and `style.css`.
  What you choose under View and what you played last are kept in the web view's own storage, in the data folder.
- It starts on the song you had last, paused as you left it: part, place, loop, speed and note by note (`keepPlace` and
  `takeUp` in `app.js`). With none, or when that one can't be opened, it starts on Home.

## Running it

    cd app
    cargo run --release

The program is `target/release/quickRS(.exe)`.

Its data is in `quickRS Data` beside the program, or in `QUICKRS_DATA`. It never uses the older app's folder
(`%APPDATA%\quickRS\data`), but the files have the same shape: see
[Bringing your data from the older app](../docs/INSTALL.md#bringing-your-data-from-the-older-app) and
[running the older app on this one's data](../docs/OLDER-APP.md#run-it-on-the-main-apps-data). The guitar is never sent
to the output.

`--selftest 30` plays the timing test by itself for 30 seconds (loop, slow-down, seek) and exits with 0 if it worked.

Tests: `cargo test` and `node --test "tests/*.mjs"`.

## Making a release

Raise the version in `Cargo.toml` and `tauri.conf.json`, edit `packaging/NOTES.md`, then run the `release-app` workflow
on GitHub. It builds the zip with every licence in it (`packaging/package.ps1`, which also runs on a PC) and puts it in a
draft release. Try that zip on a real PC, then publish the draft.

## Licensing

quickRS's own code is MIT (`../LICENSE`). Fret Food, in `ui/fretfood`, is AGPL-3.0-or-later (`ui/fretfood/LICENSE`) and
is built into the program. So the program as a whole is passed on under the AGPL's terms, with its source. Leave that
folder, `ui/food.js` and the Fret Food button out, and the rest is MIT alone.
