Working on quickRS
==================

This is a fork of [arpan2711/quickRS-player](https://github.com/arpan2711/quickRS-player) 0.6.0 that goes its own
way: large parts were removed, so upstream's changes don't merge cleanly.

What's where
------------

| Folder | What it is |
|---|---|
| `app/` | **The main app** (Tauri: Rust with a web page for its window). Its own Cargo workspace. [How it works](app/README.md) |
| `crates/qrs-audio` | The audio engine: devices, playback, slow-down, pluck and pitch detection |
| `crates/qrs-analysis` | Scoring, note detection, difficulty levels |
| `crates/qrs-formats` | Reading psarc and feedpak songs, charts, rhythm |
| `crates/qrs-library` | The song list, settings and scores on disk |
| `crates/qrs-cli` | `quickrs-cli`: keys, conversion, song info, detection benches |
| `crates/qrs-app`, `crates/qrs-ui` | [The older app](docs/OLDER-APP.md), drawn with egui. Kept until its features have moved |
| `vendor/asio-sys` | A patched copy of the ASIO bindings |

New features go in `app/`. The shared crates serve both apps, so a change there has to keep the older one building.

What to install
---------------

On Windows, once:

1. Rust: `winget install Rustlang.Rustup` (or https://rustup.rs). The `rust-toolchain.toml` files pick the exact
   Rust version, with rustfmt and clippy, the first time you build.
2. The Visual Studio Build Tools with "Desktop development with C++" (the MSVC compiler and the Windows SDK):
   https://visualstudio.microsoft.com/visual-cpp-build-tools/
3. LLVM, for libclang (the ASIO bindings and the time-stretcher need it): `winget install LLVM.LLVM`. The build
   finds it in `C:\Program Files\LLVM` (or Visual Studio's own LLVM) by itself. Only if it's somewhere else, tell
   the build where `libclang.dll` is:

   ```
   $env:LIBCLANG_PATH = "D:\LLVM\bin"        # PowerShell
   ```

4. Node.js, only to run the page's tests: `winget install OpenJS.NodeJS`. The app itself doesn't need it.

The first build downloads the ASIO SDK from steinberg.net into `%TEMP%\asio_sdk`, so it needs the internet.

On Linux, install what the older app's `tools/linux/bundle.sh` lists at its top, plus `libwebkit2gtk-4.1-dev` for the
main app. On a Mac only the older app has been built: [docs/BUILDING-macOS.md](docs/BUILDING-macOS.md).

Building and running
--------------------

The main app:

```
cd app
cargo run --release
```

The older app and the command-line tools, from the repository's folder:

```
cargo build --release -p qrs-app -p qrs-cli
```

A first build takes several minutes. The two have separate `target` folders: `app\target\release\quickRS.exe` and
`target\release\quickrs.exe`.

**Run your build on its own data.** The main app uses `quickRS Data` beside the program, so a build in `app\target`
is already apart from the copy you play with. The older app and `quickrs-cli` use your real data
(`%APPDATA%\quickRS\data`) unless you point them elsewhere:

```
$env:QUICKRS_DATA = "C:\scratch\quickRS-dev"
.\target\release\quickrs.exe
```

Before you open a pull request
------------------------------

`.github/workflows/ci.yml` runs these on Windows for every pull request. To run them yourself first:

```
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

cd app
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
node --test "tests/*.mjs"
```

To check the main app as a whole, `quickRS --selftest 30` plays the timing test by itself for 30 seconds and exits
with 0 if it worked.

* Add a test for what you change where it can be tested: formats and analysis especially. Tests use
  synthetic songs made in the test code, never real ones.
* Say in the pull request what you changed and how you checked it. For a change you can see, add a
  before / after screenshot (made with the timing test or a song of your own making, not a commercial song's art).
* Nothing on the audio thread may allocate, lock or do file I/O (that code lives in
  `crates/qrs-audio/src/rt/`).
* `config.json`, `userdata.json` and `progress.json` keep their shapes: both apps read them, and people's settings,
  favourites and scores carry over.
* If you change what the app does or move a feature into it, change the page in `docs/` that describes it, and the
  list of features still to come back in the [README](README.md).

Comments in the code with codes such as `P54.13` or `D424` point to the original author's own planning notes, which
aren't in this repository.

Never commit
------------

* Song files or anything taken from them: `.psarc`, `.feedpak` of real songs, `.wem`, `.sng`, charts,
  decoded audio, album art, lyrics. They are copyrighted.
* The RS decryption keys (`keys.json`, or the keys written anywhere in code, tests or issues).
* Your own `config.json` or `userdata.json`.

`.gitignore` covers the usual file names, but please check `git status` before you commit.

Licence
-------

quickRS is MIT licensed, and Fret Food (`app/ui/fretfood`) is AGPL-3.0-or-later. By opening a pull request you agree
that your change is released under the licence of the part it changes. See
[the app's licensing](app/README.md#licensing).
