Installing quickRS
------------------
Download it, or build it from the source. The downloads on the
[original project's](https://github.com/arpan2711/quickRS-player) release page
are the original app, not this one.

* [Downloading it](#downloading-it)
* [Building it](#building-it)
* [Give it a folder](#give-it-a-folder)
* [The first start](#the-first-start)
* [Updating](#updating)
* [Your data](#your-data)
* [Backups](#backups)
* [Bringing your data from the older app](#bringing-your-data-from-the-older-app)
* [Uninstalling](#uninstalling)


### Downloading it

Get the newest `quickRS-...-windows-x64.zip` from
[releases](https://github.com/p-stevenson/quickRS-player/releases) and extract
all of it to a folder you can write to. Windows may say "Windows protected your
PC", because quickRS isn't signed: click *More info*, then *Run anyway*.

Beside `quickRS.exe` are `quickrs-cli.exe`, the command-line tool the guides
mention, and `Find my keys.cmd`, which runs its search for
[the keys](GETTING-SONGS.md#the-keys) with a double-click.


### Building it

[CONTRIBUTING](../CONTRIBUTING.md#what-to-install) lists what to install, once.
Then, from the repository's folder:

```
cd app
cargo build --release
```

The program is `app\target\release\quickRS.exe`.

quickRS shows its window with WebView2, which comes with Windows 11 and with
up-to-date Windows 10. If Windows says it's missing, install Microsoft's
*WebView2 Runtime* (Evergreen).

quickRS is used and tested on Windows. It also builds on Linux, but hasn't been
tried there with a guitar. It hasn't been built on a Mac.


### Give it a folder

Copy `quickRS.exe` into a folder of its own, somewhere you can write to (not
`C:\Program Files`), and start it there. For the Start menu, right-click it and
choose *Pin to Start*.

It keeps everything in a `quickRS Data` folder beside itself. If you run it
straight from `app\target\release`, your scores and settings are in there too,
and `cargo clean` deletes them.


### The first start

There's no guided setup in the main app yet. Three things to do by hand:

1. **The keys**, so your RS songs can be read:
   [The keys](GETTING-SONGS.md#the-keys).
2. **Your songs.** With RS in Steam they're found by themselves. Otherwise:
   [Song folders](GETTING-SONGS.md#song-folders).
3. **Your sound**: output, input and channel, under *Sound*. quickRS never
   picks a device for you, and is silent until you have:
   [Audio setup](AUDIO-SETUP.md).

The song list starts with a built-in timing test, which plays without keys or
songs. It's a quick way to check that you hear something.


### Updating

There's no updater. Close quickRS, download the new zip or build the new source,
and replace the programs in quickRS's folder. Leave `quickRS Data` where it is.


### Your data

Everything is in `quickRS Data`, beside the program. To use another folder, set
`QUICKRS_DATA` to it before you start quickRS.

| File | What's in it |
| --- | --- |
| `config.json` | Sound devices, volume, timing, lead-in, Tutor's goal, song folders |
| `userdata.json` | Your scores, and the favourites and playlists from the older app |
| `progress.json` | Each phrase's level, per song |
| `keys.json` | RS's keys, if you have them there |
| `logs` | One file per session: how smoothly it ran, and how each pass went |
| `.quickrs-cache` | The song list and covers, **and the `webview` folder below** |

Under *View* and *Home*, what you choose and what you played last are kept in
`.quickrs-cache\webview`. Deleting `.quickrs-cache` loses those. The rest of it
is made again at the next start.

Close quickRS before you edit or copy any of these, because it writes them
while it runs. Run only one copy at a time on the same folder: nothing stops a
second one yet, and the two would write over each other.


### Backups

The main app doesn't make backups yet. To make one yourself, close quickRS and
copy the `quickRS Data` folder.


### Bringing your data from the older app

The main app never reads the older app's own folder
(`%APPDATA%\quickRS\data`). To bring things across, close both apps, and copy
these from there into `quickRS Data`:

* `userdata.json`: scores, favourites and playlists (the last two have no
  screen in the main app yet, but they're kept)
* `progress.json`: each phrase's level
* `config.json`: song folders, sound devices and calibration
* `keys.json`

Copied files replace the main app's own, so do this before you have scores
there. The older app's folder isn't changed.


### Uninstalling

Delete quickRS's folder. That takes your scores and settings with it, because
`quickRS Data` is inside. quickRS never changes RS or your song files.
