quickRS
-------

This is a stripped down fork of arpan2711's
[quickRS-player v0.6.0](https://github.com/arpan2711/quickRS-player). It keeps
the original's audio engine, note detection and song library, switches to a web
UI that runs as a native Windows app, and removes a number of elements like the
3D highway, lessons, amps and pedals, NAM captures, takes and reviews,
recording, continuous mode, the synth guitar, bass mode and the updater.

![The song screen in the Gruvbox theme: tab in the middle, shapes, neck, technique and tuner on the left, score and Tutor on the right](screenshots/song.png)

*Work is ongoing. Some features that were in the original will be
reintroduced:*

* Standard notation, and exporting the tab as a PDF
* Ear mode
* The floating note widget
* Lyrics
* Transposing a song, and setting the level of each stem
* The guided setup, and the input level and timing calibration
* Screens for song folders and keys, and the song converter
  (`quickrs-cli` does [keys](docs/GETTING-SONGS.md#the-keys) and
  [converting](docs/GETTING-SONGS.md#converting-to-feedpaks) too)
* Favourites, playlists and saved licks
* Count-in, and a click on the beats
* Daily backups

Windows only for now. You need RS 2014 songs or feedpak files of your own, and
an audio interface, Real Tone Cable or a microphone. quickRS comes with no
songs and no keys.

1. **Get it.** Download the zip from
   [releases](https://github.com/p-stevenson/quickRS-player/releases), or build
   it: [CONTRIBUTING](CONTRIBUTING.md#what-to-install) lists what to install,
   then run `cd app`, and `cargo build --release`.
2. Extract the zip to a new folder, or copy `app\target\release\quickRS.exe`
   to one, and start it there. It keeps its data beside itself.
   ([Why](docs/INSTALL.md#give-it-a-folder))
3. **Give it the keys** to your RS songs, once:
   [The keys](docs/GETTING-SONGS.md#the-keys).
4. **Pick your sound.** Under *Sound* at the top, pick the output, your
   guitar's input and its channel: [Audio setup](docs/AUDIO-SETUP.md).


### Overview

* **Tab** displays four bars to a line, with chord names, phrases, and notation
  for how each note should be played. Strummed bars show their rhythm.
* Notes turn green when played on time, yellow and underlined when they're
  early or late, red and struck through when missed.
* **Looping.** Click and drag across the tab to select a loop, or click a
  section's name to loop the whole section.
* **Speed** can be set from 25% to 150% without changing the pitch.
* **Note by note** (`W`): the song waits at each note until you play it.
* **Tutor.** Set a goal, such as 3 passes in a row at 85%, and a loop you play
  well gets more notes, then more speed, then moves on to the next phrase.
* **Shapes, neck, technique and a strobe tuner** beside the tab.
* **Fret Food**, a small cooking game for practising chord changes.
* **Six colour presets, four tab fonts and three tab sizes.**
* **Starts where you left off**: same song, part, place, loop and speed.

More detailed instructions: [Playing](docs/PLAYING.md).


### Documentation

For playing:

* [Installing](docs/INSTALL.md): building and updating it, its data, backups.
* [Getting your songs in](docs/GETTING-SONGS.md): folders, keys, custom songs.
* [Audio setup](docs/AUDIO-SETUP.md): input, output, channel, timing.
* [Playing](docs/PLAYING.md): every part of the song screen, and Fret Food.
* [Troubleshooting](docs/TROUBLESHOOTING.md)
* [The older app](docs/OLDER-APP.md): what only it can do, and how.

For working on the code:

* [CONTRIBUTING](CONTRIBUTING.md): what to install, building, tests.
* [The app](app/README.md): how the main app works inside.
* [NOTE_DETECTION](NOTE_DETECTION.md): the original author's notes on tuning
  the note detection.
* [Building the older app on a Mac](docs/BUILDING-macOS.md)


### Keyboard shortcuts

On the song screen:

| Key | What it does |
| --- | --- |
| `Space` | Play / pause |
| `←` `→` | Previous / next bar |
| `Home` | Back to the start |
| `Z` | Play this bar again |
| `-` `=` | 5% slower / faster |
| `[` `]` | Loop from here / to here |
| `\` | Loop off, or on again |
| `Shift+L` | Loop this phrase, or stop |
| `W` | Note by note on / off |
| `Enter` | Skip the note it's waiting for |
| `N` / `B` | Left panel / right panel |

Anywhere: `F11` full screen. `Esc` closes an open menu.


### Legal

quickRS is not made by or affiliated with Ubisoft. Rocksmith is a trademark of
Ubisoft Entertainment. quickRS includes no songs and no decryption keys. It
plays songs you own and custom songs (CDLC); please don't share what you
extract.

The original quickRS was made by arpan2711 with a lot of help from an AI
coding assistant.

**Licences.** quickRS is [MIT](LICENSE). Fret Food, by cracklydisc, is
AGPL-3.0-or-later and is built into the main app, so **the built app as a whole
is passed on under the AGPL**, with its source
([details](app/README.md#licensing)). The fonts are SIL OFL
([the app's](app/ui/fonts/LICENSES.txt), [the older app's](assets/README.md))
and ww2ogg's codebooks are [BSD](assets/wem/LICENSE-ww2ogg.txt).


### Support the original

quickRS's author takes donations at
[ko-fi.com/arpanmitra](https://ko-fi.com/arpanmitra).
