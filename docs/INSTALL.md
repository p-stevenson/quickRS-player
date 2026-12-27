Installing quickRS
------------------
This is a cut-down fork of
[arpan2711/quickRS-player](https://github.com/arpan2711/quickRS-player). It has
no downloads of its own: build it from the source
([CONTRIBUTING](../CONTRIBUTING.md) lists what to install), or make a zip with
`share\package.ps1`. The downloads on the original project's release page are
the original app, with everything this fork took out.

You also need your guitar and a way to plug it in (RS's Real Tone Cable, an
audio interface or a microphone), and RS 2014 songs of your own: quickRS comes
with no songs and no keys.

* [Building and starting it](#building-and-starting-it)
* [The first start](#the-first-start)
* [Where your data lives](#where-your-data-lives)
* [Backups](#backups)
* [Uninstalling](#uninstalling)


### Building and starting it

```
cargo build --release -p qrs-app -p qrs-cli
```

The programs are in `target\release`: `quickrs.exe` is the player, and
`quickrs-cli.exe` the command-line tools (song info, tabs, conversion,
devices). For a Desktop shortcut: in quickRS, Settings (`F2`) > *About* >
**Create desktop shortcut**.

It uses the same data folder as the original quickRS, so your settings, scores
and song folders carry over. To try a build without touching them, set
`QUICKRS_DATA` to another folder before you start it.

There is no updater. To update, pull the new source and build again.

* **Mac**: [BUILDING-macOS](BUILDING-macOS.md). There is no ASIO and no Turbo
  there, and macOS asks for the microphone the first time.
* **Linux**: `tools/linux/bundle.sh` makes an AppImage. Pick your interface in
  your desktop's sound settings and pick *System default input* in quickRS.


### The first start

The first time you start quickRS, the first-time setup opens over the app.
It has four pages; *Next* goes on, *Back* goes back, *Skip* leaves a page as
it is, and you can close it any time.

1. **Your sound.** Pick your guitar's input, the channel it's on, and where you
   hear it. quickRS doesn't pick any of these for you, and stays silent until
   you have. See [AUDIO-SETUP](AUDIO-SETUP.md#the-guided-setup).
2. **Your songs.** The folders quickRS reads songs from. With Steam, RS's
   `dlc` folder is usually found already. Add another with *Add folder...* (or
   drag a folder onto the window). If songs need RS's keys, the page says how
   many: press **Find my keys** (it reads them from an RS modding tool on this
   PC, such as RSMods or the Custom Song Toolkit, and says where it's looking).
   No tool? Install [RSMods](https://github.com/Lovrom8/RSMods/releases) (free,
   for RS on Steam; the page's *Get RSMods...* key opens it), then press *Find
   my keys* again. Or *Load keys file...*, or *Type them in...*. You can also
   convert the songs to feedpaks there: that needs the keys once, then the
   feedpaks play without them. See [GETTING-SONGS](GETTING-SONGS.md#psarcs-and-the-keys).
3. **Your guitar**. The rest of the guided guitar setup: a level check,
   calibration and the open strings. About two minutes; have the guitar plugged
   in and tuned. See [AUDIO-SETUP](AUDIO-SETUP.md#the-guided-setup).
4. **Done.** A summary of what's set. Its *EXTRAS* card has the optional
   things, each one click: the look (Midnight, Graphite or Daylight), Turbo
   (Windows: low-latency output, so what you play comes back sooner) and the
   note widget (a small always-on-top window with the note you play).

![The first-time setup: Your songs](../screenshots/setup.png)

To go through it again: Settings (`F2`) > *About* runs the setup again, and
*Set up quickRS* on Home does too. It also opens by itself when you update
from a version that picked the devices for you. It opens with what you already set.
Everything in it is also in Settings.

Next: [get your songs in](GETTING-SONGS.md).


### Where your data lives

Settings, scores, favourites, playlists and saved licks are kept apart from the
program, so replacing the program keeps them.

| | Folder |
| --- | --- |
| Windows | `%APPDATA%\quickRS\data` (paste it into File Explorer's address bar) |
| macOS | `~/Library/Application Support/quickRS` |
| Linux | `~/.local/share/quickrs` |
| Portable | the program's own folder, or a `quickRS Data` folder next to it (on a Mac, next to quickRS.app), if it has a `config.json` or `userdata.json` |

In it: `config.json` (settings and song folders), `userdata.json` (scores,
favourites, playlists, saved licks, each song's pitch and stem mix),
`progress.json` (your bests at every speed, and each song's levels),
`keys.json` if you saved keys in Settings, `backups` (see below) and `.quickrs-cache` (the library index,
covers and `quickrs.log`; safe to delete).

The original quickRS also keeps `reviews.json`, `takes` and `captures` there,
and recordings in `quickRS Recordings` in your Music folder. This version
doesn't use them, and leaves them alone.


### Backups

quickRS copies your settings, scores and bests into the data folder's
`backups` folder once a day (the last 7 days are kept), when a new
version first starts, and before a restore. Settings (`F2`) > *About* > *YOUR DATA · BACKUPS* lists
the newest ones, each with **Restore...**: it asks first, then quickRS starts
again with that copy. *Open the backups folder* shows them all. Your songs and
keys aren't in a backup and aren't touched by a restore.

If one of these files is ever damaged (a crash or a full disk while saving),
quickRS doesn't write over it: it keeps the damaged file beside it (ending
`.bad`), starts without it, and tells you which backup has the last good copy.


### Uninstalling

Delete the quickRS folder (Windows), drag quickRS from Applications to the
Bin (macOS), or delete the AppImage (Linux; if you added it to the app menu,
also delete `~/.local/share/applications/quickrs.desktop`). To remove your
settings and scores too, delete the data folder above. quickRS never changes
RS or your song files.
