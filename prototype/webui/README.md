# Web UI prototype

A small separate app that tries a web UI (Tauri: WebView2 on Windows) on quickRS's own audio engine. The app itself
is untouched, and this is its own Cargo workspace so the app's build and checks don't carry Tauri.

It answers one question: does a play head drawn by a web page stay in step with the engine, smoothly? It opens a
song and shows its tab, with play, seek, loop and slow-down. It has the new look (colour presets, tab fonts and sizes
under View), Home with the song list, and a sidebar with chord shapes and the neck. Scoring, note detection, the tuner,
Teacher, note by note and rhythm notation aren't here.

## How it works

- `src/session.rs` runs the song on its own thread, 250 times a second: loop turns, the song's end and the slowed
  version don't depend on the page drawing.
- The page is sent the engine's clock 20 times a second and carries it on itself for every frame (`ui/clock.js`).
- The page reports each frame it drew. `src/steady.rs` compares them with the engine's clock. The line at the bottom
  of the window shows the result, and `logs/` in the data folder keeps it: a CSV line a second, and `summary.json`.
  The delay a screen adds after a frame is drawn isn't part of that; the built-in timing test, which clicks as the
  play head reaches each number, is for judging that by eye and ear.

- The page is plain JavaScript modules, HTML and CSS with no build step: `app.js` (the song screen and commands),
  `home.js`, `side.js` (shapes and neck), `look.js` (what View chooses), `layout.js`, `themes.css` and `style.css`.
  What you choose under View and what you played last are kept in the web view's own storage, in the data folder.

## Running it

    cargo run --release

Its data is in `quickRS Data` beside the program, or in `QUICKRS_DATA`. It never uses the installed quickRS's folder.
A `config.json` and `keys.json` copied there from quickRS bring its song folders, devices and keys. The guitar is
never sent to the output.

`--selftest 30` plays the timing test by itself for 30 seconds (loop, slow-down, seek) and exits with 0 if it worked.

Tests: `cargo test` and `node --test "tests/*.mjs"`.
