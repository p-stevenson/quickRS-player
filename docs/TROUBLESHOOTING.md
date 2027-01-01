Troubleshooting
---------------
For the main app. If your problem is with the older app, its *F1* sheet and
[its page](OLDER-APP.md) are the place to look.

* [No songs, or some are missing](#no-songs-or-some-are-missing)
* [No sound](#no-sound)
* [Notes don't count](#notes-dont-count)
* [Everything is early or late](#everything-is-early-or-late)
* [The play head doesn't match the music](#the-play-head-doesnt-match-the-music)
* [A song has notes missing](#a-song-has-notes-missing)
* [Some notes never get a colour](#some-notes-never-get-a-colour)
* [Clicks or crackles](#clicks-or-crackles)
* [Feedback or an echo](#feedback-or-an-echo)
* [Fret Food is silent](#fret-food-is-silent)
* [The screen goes dark during a song](#the-screen-goes-dark-during-a-song)
* [My settings or scores are gone](#my-settings-or-scores-are-gone)
* [The logs](#the-logs)


### No songs, or some are missing

Songs quickRS can't read aren't listed at all.

1. **Keys.** If only the timing test is listed, or only your feedpaks, quickRS
   has no keys: [The keys](GETTING-SONGS.md#the-keys).
2. **Folders.** If RS isn't in Steam, or your songs are elsewhere, add the
   folder: [Song folders](GETTING-SONGS.md#song-folders).
3. **Restart.** quickRS reads the folders and the keys only when it starts.
4. **Filters.** Check the search box, the tuning and the level on Home.
5. **Mac songs** (files ending `_m.psarc`) need a third key.


### No sound

Open *Sound*. The line at the foot says what's wrong:

* *Pick an output to hear the song*: no output is picked.
* *No sound: ...*: the device couldn't be opened, and why. Another program may
  have it.
* *No sound: running on a silent clock*: the output is set to *No sound*, or
  the device you picked isn't connected.

If it looks right, try the timing test, then check *Song volume*. With an ASIO
input, pick the same device's ASIO entry as the output.


### Notes don't count

1. Play, and watch the *Input* meter at the bottom right. If it doesn't move,
   check *Input* and *Guitar channel* under *Sound*.
2. **Tune up**, with the tuner in the left panel. It uses the song's own
   tuning. A guitar a third of a semitone out loses notes.
3. **Capo songs**: put the capo where the top of the screen says.
4. **Level**: turn your guitar up, and your interface's gain up until just
   before it clips.
5. **Sound**: a clean or lightly driven sound is easier to judge than heavy
   distortion.
6. Still no good? [Calibrate the input](AUDIO-SETUP.md#calibrating-with-the-older-app).


### Everything is early or late

If well-timed notes show yellow and underlined, quickRS has your guitar's delay
wrong. [Calibrate the timing](AUDIO-SETUP.md#calibrating-with-the-older-app).
An ASIO driver, if your interface has one, keeps the delay short.


### The play head doesn't match the music

Use *Play head timing* under *Sound*, with the timing test:
[Timing](AUDIO-SETUP.md#timing).


### A song has notes missing

That's the song's level, not a fault. Press `+` in Teacher's *Difficulty* step
until it stops, and the phrase has every note. The heading says how much of the
whole song you have ("Song 100%"). Switch *Difficulty* off to stop levels
changing as you play. See [Teacher](PLAYING.md#teacher).


### Some notes never get a colour

The song's chart says to ignore them. They're often the start of a slide, or a
trill. They don't count for or against you. Note by note still waits for them.

If no notes get a colour at all, no input is picked under *Sound*.


### Clicks or crackles

* Make the buffer bigger. With ASIO, that's in your interface's own control
  panel.
* Close other programs that use sound or a lot of processor.
* If you use Windows' shared sound and your interface has an ASIO driver, try
  the ASIO entry.


### Feedback or an echo

quickRS doesn't send your guitar to the output, so the loop is somewhere else:
usually your interface's direct monitoring and an amp plugin both on, or a
loopback channel. Check that *Guitar channel* is the socket your guitar is in.


### Fret Food is silent

Its sounds go to Windows' default output, not to the output you picked for
songs. `M` turns its sound on and off.


### The screen goes dark during a song

The main app doesn't keep the screen awake yet. Set a longer time in Windows:
Settings > System > Power.


### My settings or scores are gone

They're in `quickRS Data`, beside the program you started. Another copy of
`quickRS.exe` in another folder has its own. See
[Your data](INSTALL.md#your-data).

The main app makes no backups yet, so keep your own:
[Backups](INSTALL.md#backups).


### The logs

`quickRS Data\logs` has a `play-head-....csv` file for each session. Lines that
start with `#` say how each loop pass or run went: how many notes were hit,
early or late, or missed, and how early or late you were in the middle. The
other lines say how smoothly the play head moved, and count audio glitches.
