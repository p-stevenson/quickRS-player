quickRS
-------

A practice player for the RS 2014 songs you already own. You play along with
your real guitar, and it shows the song as scrolling tab and listens to what
you play. Loop a hard bit, slow it down, or make the song wait for each note.
It doesn't change your RS install.

This is a cut-down fork of
[arpan2711/quickRS-player](https://github.com/arpan2711/quickRS-player) 0.6.0.
It keeps the library, the tab, note detection and the practice tools, and
leaves out the 3D highway, lessons, amps and pedals, NAM captures, takes and
reviews, recording, continuous mode, the synth guitar, bass mode and the
updater. If you want those, use the original.

![The player](screenshots/player.png)

(The pictures here and in the docs are from the original 0.6.0, so some show
keys this fork doesn't have.)


### Start

The main app is now the one in [`app`](app/README.md), with a new look. What
follows still describes the app before it (`crates/qrs-app`), which stays until
its remaining features are brought across.

1. **Build it** ([CONTRIBUTING](CONTRIBUTING.md) lists what to install):
   `cargo build --release -p qrs-app -p qrs-cli`. Then start
   `target\release\quickrs.exe`.
2. **Follow the setup.** It has four pages: **Your sound** (pick
   your guitar's input, its channel and where you hear it), **Your songs** (quickRS finds your
   RS songs in Steam by itself; press *Find my keys* if it asks), **Your
   guitar** (plug in, play a little; about two minutes) and **Done**. Then pick
   a song, press `Space` and play.

You need Windows 10 or 11 (64-bit), RS 2014 songs of your own, and a way to
plug your guitar in: RS's Real Tone Cable, an audio interface, or a
microphone. quickRS comes with no songs and no keys. More in
[Installing](docs/INSTALL.md) and [Troubleshooting](docs/TROUBLESHOOTING.md).


### Your songs, the keys and custom songs

* **Your RS songs** are `.psarc` files in RS's `dlc` folder. quickRS finds that
  folder in your Steam libraries by itself and plays the songs from there. You
  don't need to copy or convert anything.
* **The keys.** psarc files are locked with two keys, the same in every copy of
  RS (not a licence key, nothing to do with your Steam account). quickRS can't
  include them. If you have an RS modding tool installed (RSMods, the Custom
  Song Toolkit, CFSM or DLC Builder), *Find my keys* reads them from it: in the
  setup's *Your songs* page, on Home when songs are waiting, or in Settings
  (`F2`) > *Library* > *RS KEYS*. If you don't have one, install
  [RSMods](https://github.com/Lovrom8/RSMods/releases) first (free, for RS on
  Steam), then press *Find my keys*. Or paste the keys in there. (Those tools
  are Windows programs: on a Mac or Linux, bring a keys file or feedpaks from
  a Windows PC.) See
  [Psarcs and the keys](docs/GETTING-SONGS.md#psarcs-and-the-keys).
* **Custom songs (CDLC)**, the fan-made songs people share (for example on
  CustomsForge), are psarc files too and use the same keys. Put them in RS's
  `dlc` folder or any folder you add in Settings > *Library*, and they play
  like any other song. See [Custom songs](docs/GETTING-SONGS.md#custom-songs-cdlc).
* **Feedpaks** (`.feedpak`) are an open one-file-per-song format that needs no
  keys. quickRS's converter (Settings > *Library* > *Convert songs to
  feedpaks*, or *Convert my songs* in the setup) turns your psarcs into
  feedpaks while you keep playing. It's optional: it takes about 2-3 seconds a song (about 40 minutes for 1,000
  songs) and the feedpaks take about as much disk space as the psarcs (about
  5 MB a song, so about 5 GB for 1,000). Your psarcs are left as they are. See
  [The converter](docs/GETTING-SONGS.md#the-converter).


### What it does

* **Tab.** The part as pages of tab with rhythm notation, and standard notation
  if you like (`S`). A song's parts are a key apart. Full screen (`F`) is all
  tab.
* **A teacher in every song.** Each phrase has its own level, taken from the
  song's own difficulty levels. Songs open with every note; turn on *Auto* in
  the *Teacher* tile and a phrase you struggle with eases off, then adds notes
  back as you play it clean. The tile shows the whole song phrase by phrase.
* **Shapes.** A tile with the chord shape to hold now and the next ones, as
  chord boxes with fingers.
* **Loops and slowing down.** Drag across bars on the tab to loop them
  (right-click a bar for more), `L` loops the section, and the speed goes from
  25% to 150% without changing the pitch. A loop you play cleanly speeds up by
  itself.
* **Note by note** (`W`): the song waits at each note until you play it.
  **Ear mode** (`H`): the notes stay hidden until you've played them.
* **Scores that count at every speed.** Your best run is kept for each speed
  and level, not only at full speed.
* **A click** on the song's beats (`Shift+M`), a count-in (`Shift+C`), a tuner on
  the song's own tuning, and chord names worked out from the notes.
* **Lyrics** under the tab. **Export the tab as a PDF**
  (Controls > *View*).
* **Capo songs** play with the capo the chart asks for ("Put a capo on fret
  2" before the song starts), or without one: Controls > *View* > *CAPO*.
* **Easy to read.** Three looks (Midnight, Graphite, Daylight), three text
  sizes (Settings > *Display* > *Text size*), and right, late and missed notes
  told apart by shape as well as colour.
* **Your data is looked after.** Scores and settings are backed up every day; Settings > *About* can restore a copy.

![The Teacher tile: every phrase at its own level; the notes it leaves out are faded on the tab](screenshots/teacher.png)

More, with pictures: [Playing](docs/PLAYING.md) and [Audio setup](docs/AUDIO-SETUP.md).


### Documentation

* [Installing](docs/INSTALL.md): building it, the first-time setup, where your
  data is kept, backups, uninstalling.
* [Getting your songs in](docs/GETTING-SONGS.md): song folders, finding a
  song, the keys, custom songs, feedpaks and the converter.
* [Audio setup](docs/AUDIO-SETUP.md): the guided guitar setup, interfaces,
  ASIO, Turbo, calibrating your input and timing.
* [Playing](docs/PLAYING.md): tab, levels and the Teacher, shapes, loops,
  slow-down, note by note, ear mode, capo songs, PDF export, scoring, pitch
  and stems.
* [Troubleshooting](docs/TROUBLESHOOTING.md).


### Keyboard shortcuts

Every button shows its key, and `F1` (or `?`) in a song shows them all on one
sheet. On a Mac, Ctrl is Cmd.

In a song:

| Key | What it does |
| --- | --- |
| `Space` | Play / pause |
| `←` `→` | Back / forward (held: further; with `Shift`: one second) |
| `-` / `Home` | Back 5 seconds / restart |
| `PgUp` / `PgDn` | Previous / next section |
| `=` / `Ctrl+=` | Faster / slower (pitch kept) |
| `Ctrl+↑` / `Ctrl+↓` | Harder / easier: every phrase a step |
| `Ctrl+Shift+↑` / `Ctrl+Shift+↓` | This phrase harder / easier |
| `Z` | Replay this bar |
| `L` / `Shift+L` | Loop this section / this phrase |
| `[` `]` | Loop start / end |
| `\` | Clear the loop |
| drag across the tab | Select bars (they loop); `Ctrl+click` selects one bar; right-click for what it can do |
| `P` / `S` | Hear the selection alone / slowly |
| `Ctrl+S` | Save the loop as a lick |
| `W` / `Enter` | Note by note / skip the note it waits for |
| `H` | Ear mode |
| `Shift+C` | Count-in on / off |
| `Shift+M` | Click on the song's beats |
| `M` | Hear your guitar on / off |
| `7` `8` / `9` `0` | Your guitar / the song quieter, louder |
| `Shift+↑` / `Shift+↓` | Transpose the song |
| `,` `.` / `Ctrl+,` `Ctrl+.` | Sync / your guitar's delay |
| `A` / `Shift+A`, `1`-`6` | Next / previous part, a part |
| `S` | Tab, tab and notation, notation |
| `F` | Full screen: all tab |
| `↑` `↓` | Zoom the tab |
| `C` / `N` / `K` | Compact rows / rhythm notation / chord names as charted or in the key |
| `Y` | Lyrics tile |
| `F1` or `?` | Every key |
| `Esc` | Back to the library |

Anywhere: `F2` Settings, `F11` full screen. In the library: type to search,
`Enter` plays, `Ctrl+D` favourite, `F5` reads the song folders again. You can
also drop a song file or a folder on the window.


### Building from source and contributing

See [CONTRIBUTING.md](CONTRIBUTING.md): what to install, and the build and test
commands. The Mac build is in
[docs/BUILDING-macOS.md](docs/BUILDING-macOS.md); `tools/linux/bundle.sh`
makes the Linux packages.


### Legal

quickRS is not made by or affiliated with Ubisoft. Rocksmith is a trademark of
Ubisoft Entertainment. quickRS includes no songs and no decryption keys. It
plays songs you own and custom songs (CDLC); please don't share what you
extract. quickRS was made by arpan2711 with a lot of help from an AI coding
assistant; this fork only takes things out. It is MIT licensed, except
Fret Food in `app/ui/fretfood`, which is AGPL-3.0-or-later and makes the built
app in `app` AGPL as a whole ([details](app/README.md#licensing)); the fonts are SIL OFL and ww2ogg's
codebooks are BSD (the licences come with the download).


### Support the original

quickRS's author takes donations at
[ko-fi.com/arpanmitra](https://ko-fi.com/arpanmitra).
