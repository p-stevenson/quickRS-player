The older app
-------------
quickRS 0.6.0 (`crates/qrs-app`) is the app this fork had before the main one
in [`app`](../app/README.md). It stays until its remaining features have moved.
This page covers what only it can do.

* [Build it](#build-it)
* [Run it on the main app's data](#run-it-on-the-main-apps-data)
* [Setup, keys and song folders](#setup-keys-and-song-folders)
* [Calibration](#calibration)
* [Standard notation and PDF](#standard-notation-and-pdf)
* [Ear mode](#ear-mode)
* [Pitch and stems](#pitch-and-stems)
* [Playing without a capo](#playing-without-a-capo)
* [Lyrics](#lyrics)
* [The note widget](#the-note-widget)
* [Favourites, playlists and licks](#favourites-playlists-and-licks)
* [Count-in and click](#count-in-and-click)
* [Backups](#backups)
* [Mac and Linux](#mac-and-linux)

The pictures are from the original 0.6.0, so some show things this fork has
removed.


### Build it

From the repository's folder:

```
cargo build --release -p qrs-app -p qrs-cli
```

The program is `target\release\quickrs.exe`. (The main app's is
`app\target\release\quickRS.exe`. Windows treats the two names as the same, so
don't copy one into the other's folder.)

`F2` opens its Settings, and `F1` in a song shows every key.


### Run it on the main app's data

Started as it is, it uses its own folder, `%APPDATA%\quickRS\data`, and nothing
you do there reaches the main app. To have it work on the main app's data:

1. **Close the main app.** Both write the same files, and the last one to save
   wins.
2. In PowerShell, from the repository's folder, with your own path:

   ```
   $env:QUICKRS_DATA = "C:\path\to\quickRS\quickRS Data"
   .\target\release\quickrs.exe
   ```

3. Do what you came for, **close it**, and start the main app again.

Song folders, keys, sound devices, calibration, scores, favourites and each
phrase's level are shared this way. Make [a backup](INSTALL.md#backups) first
if you have scores you care about.


### Setup, keys and song folders

A guided setup opens by itself until your input and output are picked: *Your
sound*, *Your songs*, *Your guitar* and *Done*. To open it any time, click *Set up
quickRS* on Home.

![The first-time setup: Your songs](../screenshots/setup.png)

Settings > *Library* has the rest:

* *SONG FOLDERS*: *Add folder...*, *Remove* and *Rescan folders*.
* *RS KEYS*: *Find my keys* reads them from a modding tool on this PC. You can
  also load a `keys.json` or paste the keys in, then press *Save keys*.
* *SONGS IN BOTH FORMATS*: which copy plays.
* *Convert songs to feedpaks*: pick where from and where to, then *Convert*.

![The keys in Settings > Library](../screenshots/settings-keys-labelled.png)


### Calibration

* **Input level**: Settings > *Sound* > *INPUT LEVEL* > *Check level*. It
  listens to 2 seconds of quiet, then to your hardest strumming.
* **Timing**: Settings > *Timing* > *Calibrate timing...*. Play a few bars along
  with a tab.
* **Everything, step by step**: Settings > *Sound* > *Set up my guitar again*.

![Input level](../screenshots/input-level-labelled.png)

On Windows, Settings > *Timing* > *REDUCE DELAY* has the buffer size and
*Low-latency output* (Turbo), which takes the output for quickRS alone. Other
programs go quiet while it's on.


### Standard notation and PDF

`S` switches between tab, tab with notation over it, and notation alone.

To save a part as a PDF: Controls > *View* > *ON THE TAB* > *Export ... as
PDF...*. It prints what the tab is showing now (tab, notation or both, with or
without rhythm, chord names and lyrics), on A4, with every note of the part. To
print the level you're playing instead, turn on *PDF as I play it now* first.


### Ear mode

`H` hides the notes. Each appears when you play it right.

![Ear mode](../screenshots/ear-mode.png)


### Pitch and stems

Both are in *Controls* > *Sound*.

* **Pitch**: `Shift+↑` and `Shift+↓` move the song by a semitone, up to 12
  either way. The frets stay as written, and scoring and the tuner follow.
* **Stems**: for feedpaks with separate tracks. Each has on/off, a level and
  *SOLO*.

They're remembered per song, but the main app doesn't use them yet: it plays
every song at its original pitch, with all its stems.

![The PITCH and STEMS cards](../screenshots/stems-labelled.png)


### Playing without a capo

On a capo song, Controls > *View* > *CAPO* > *Play without a capo* moves the
open strings to the capo's fret.


### Lyrics

`Y` shows the lyrics tile. Controls > *View* > *Lyrics under the notes* puts
each word under its note.


### The note widget

A small window that stays on top of other programs and shows the note you're
playing, the key, and its scale on the neck. Turn it on in Settings >
*Display* > *NOTE WIDGET*. Right-click it for its size, opacity and views.


### Favourites, playlists and licks

* `Ctrl+D` in the library makes a song a favourite. Favourites and playlists are
  in the sidebar.
* `Ctrl+S` in a song saves the loop as a *lick*. *Saved licks* under Home opens
  them again.


### Count-in and click

`Shift+C` turns the count-in on and off, and `Shift+M` a click on the song's
beats.


### Backups

It copies your settings and scores into the data folder's `backups` once a day,
and keeps 7 days. Settings > *About* > *YOUR DATA · BACKUPS* restores one.


### Mac and Linux

The scripts that make a Mac app and a Linux AppImage build this older app, not
the main one, and so does `share\package.ps1`, which makes a zip for Windows.

* Mac: [Building on a Mac](BUILDING-macOS.md).
* Linux: `tools/linux/bundle.sh`. The packages it needs are listed at its top.
