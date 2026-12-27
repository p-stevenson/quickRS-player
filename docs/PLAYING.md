Playing
-------
Pick a song in the library and press `Enter` (or `Shift+Enter` to pick the
part). `Space` plays and pauses. `Esc` goes back to the library. Every button
shows its key (on a Mac, Ctrl is Cmd); `F1` (or `?`) shows every key on one sheet, and the
[README](../README.md#keyboard-shortcuts) has the full list.

![The player, labelled](../screenshots/player-labelled.png)

The screen has three parts. The **tab** takes the left and
most of the room. The column on the right starts with a **song card**: the
song, the part and its tuning, the speed, a key for each part, and your guitar
input with its meter. Under it are the **tiles**, what you glance at while you
play: the note you're playing, the Teacher, chord shapes, lyrics,
score and a tuner. The *Tiles | Controls* switch at the foot of the column
swaps them for the **controls**: three pages, *Practise*, *Sound* and *View*.
Along the bottom are the transport and the seek bar, with the *note by note*
key over it.

* [The tab](#the-tab)
* [Levels and the Teacher](#levels-and-the-teacher)
* [Shapes](#shapes)
* [Loops and slowing down](#loops-and-slowing-down)
* [Selections and licks](#selections-and-licks)
* [Note by note](#note-by-note)
* [Ear mode](#ear-mode)
* [Scoring](#scoring)
* [Capo songs](#capo-songs)
* [The tab as a PDF](#the-tab-as-a-pdf)
* [Pitch and stems](#pitch-and-stems)
* [What's switched on](#whats-switched-on)
* [Tiles](#tiles)


### The tab

The whole part as pages of tab. The current bar is lit, the cursor moves
through it, and the next notes are ringed. The row you're on sits near the top
so you see what's coming. Scroll away and the page waits; it follows again
after a few seconds of playing. Click anywhere to jump there.

* `↑` `↓` zoom.
* `Alt+←` `Alt+→` make bars narrower or wider; `Alt+↑` `Alt+↓` move the
  strings further apart or closer. `Alt+0` puts both back.
* `C` compact rows: more rows on screen.
* `F` full-screen tab: the whole window is tab. `F` or `Esc` leaves.
  `F11` makes the window itself full screen.
* `N` rhythm notation under the tab.
* `S` sight reading: standard notation over each row of tab, then notation
  alone, then back to tab. Guitar is written on a treble clef an octave up, as
  guitar music is; a song's bass part on a bass clef.
* `A` / `Shift+A` next or previous part; `1`-`6` pick one.
* `Ctrl+↑` / `Ctrl+↓` harder or easier (see
  [Levels and the Teacher](#levels-and-the-teacher)).

A small toolbar floats at the tab's top right: *Tab size* and full screen. *Tab size* opens a card with zoom, bar
width and string spacing; click a value to put it back.

![The tab's toolbar with the Tab size card open](../screenshots/tab-tools.png)

Everything else about how the tab is drawn is in Controls > *View* > *ON THE
TAB*:

* *Written as*: tab, both, or notation (`S`).
* *Lyrics under the notes*: the song's words on a line under each row, each
  syllable under its note.
* *Rhythm notation* (`N`), *Chord names* as charted or in the key (`K`),
  *Compact rows* (`C`), *Full screen* (`F`).
* *Bars the same width*: every bar of a row the same width, like a printed
  songbook, instead of wide bars for busy ones.
* *Notes the level leaves out, faded*: see
  [Levels and the Teacher](#levels-and-the-teacher).
* *Export ... as PDF...*: see [The tab as a PDF](#the-tab-as-a-pdf).

Point at a marked note (a bend, a slide, a palm mute, a harmonic) and a tip
says what the mark means and how to play it.

**Full screen.** In the full-screen tab your score, the Teacher and the
Shapes panel float over the tab as see-through cards, folded to small pills
to begin with ("SCORE 3,100 · 15%"). Click a pill to open its card. They stay
clear of the row you're reading and the next one, and move to another corner
when the rows come down to them.

![The full-screen tab, with the Teacher, Shapes and score floating at the foot](../screenshots/tab-full.png)


### Levels and the Teacher

RS's songs come with difficulty levels: the same phrase written with a few
notes, then more, up to everything that's on the record. quickRS uses them so
a song can grow with you, phrase by phrase.

* **Every phrase has its own level.** With *Auto* on (it's off until you
  turn it on), play a phrase through and get 90% or more of it, and it steps up (further if every note was on time). Get less
  than 60% twice in a row and it eases off a little. In between, it stays.
  Phrases that are the same riff move together.
* **Slow practice doesn't add notes.** Passes count only at 85% speed or
  more, so slowing right down to learn the moves never makes a phrase harder.
* **A change waits its turn.** A step that happens while you play shows up a
  couple of seconds ahead, never under your fingers.
* **Where a song starts.** Every song starts with every note (*Full*), and
  the Teacher tile starts at *By hand*: nothing moves until you turn on
  *Auto* or press its − / + keys. Controls > *Practise* > *NEW SONGS
  START AT* changes the start: *Easy* or *Medium* (RS's own levels), or *Auto*
  (full for a song you've scored at full difficulty, else about where you've
  got to in your other songs).
* **What you see.** On the tab, the notes a level leaves out are drawn faded,
  and a small "lvl 41%" by the bar number marks where a simplified phrase
  starts. (Controls > *View* > *Notes the level leaves out, faded* turns the
  faded notes off.)

The **Teacher** tile is where you see and steer all this:

* The song's level, with `−` and `+` (`Ctrl+↓` / `Ctrl+↑`): every phrase a
  step easier or harder. The *DIFFICULTY* slider in Controls > *Practise*
  sets it too.
* A bar for the whole song: a column for each phrase, as wide as the phrase
  is long and filled to its level. Mastered phrases are green. Click a column
  to go there.
* *THIS PHRASE*: its level ("Level 12 of 29"), `−` and `+` for this phrase
  alone (`Ctrl+Shift+↓` / `Ctrl+Shift+↑`) and a lock that keeps it where it
  is.
* *Replay bar* (`Z`) and *Loop phrase* (`Shift+L`), and the speed.
* *AUTO | BY HAND*. On *By hand* nothing moves unless you move it. The same
  switch is *Auto: adapt as I play* in Controls > *Practise*.

A song with a single level (many custom songs) says "Every note shows", and
the practice keys still work. Your levels are remembered for each song and
part. A run at less than the full level is kept as a run at that level
("88% lvl 60%" in the library), so it never counts as a full-difficulty
score.

![The Teacher tile: the song's level, a column for every phrase, and this phrase's level and lock. On the tab, the notes the level leaves out are faded](../screenshots/teacher.png)


### Shapes

The **Shapes** tile shows how to hold what's coming:

* The shape to hold now as a large chord box: fingers in the dots, a barre as
  one bar, `x` and `o` over muted and open strings, with its name and a bar
  that runs out as the change comes ("change in 1.4 s").
* Between shapes, the next one, large ("NEXT SHAPE · IN 2.1 S").
* Then the next three, smaller, each with its name and when it comes.
* *RS | quickRS*: *RS* shows the hand shapes written in the song's file;
  *quickRS* works them out from the notes. A part whose file has none (mostly
  single-note parts) uses quickRS's.

Under a capo, shapes are drawn and named as you hold them ("A7sus4 · sounds
B7sus4"). In the full-screen tab the same thing is a floating
panel.

![The Shapes tile: the shape to hold now, and the next three](../screenshots/shapes.png)


### Loops and slowing down

* `[` and `]` set the loop's start and end. They snap to the beat, and each
  pass has a short lead-in.
* `L` loops the section you're in, `Shift+L` the phrase. `\` clears the loop.
* `PgUp` / `PgDn` go to the previous or next section. Click the section name
  by the seek bar for a list. Sections say *Riff*, *Chords* or *Solo* where
  the song's file does, and a thin strip under the seek bar shows where they
  are.
* `=` and `Ctrl+=` speed up and slow down, 25% to 150%. The pitch stays the
  same.

*Controls* > *Practise* has all of it: the speed with 50 / 70 / 100 keys, the
difficulty, the loop keys, and *PRACTISE IT* with note by note, ear
mode, the count-in (`Shift+C`) and the click (`Shift+M`).

**The click** plays on the song's beats, the first of each bar a little
louder, at whatever speed the song is playing.

**Loops that climb.** With *Auto* on, two clean passes of a loop (90% or
better) take its speed up 5%. At full speed, two clean passes add notes (the
loop's phrases go up a level) and the speed drops back to 85% to climb again.
Two rough passes take the last step back. The loop's chip counts ("1 of 2
clean"), and the next time you set the same loop it starts where you left
off.

![The practice controls, labelled](../screenshots/controls-labelled.png)

![A loop, labelled](../screenshots/loop-labelled.png)


### Selections and licks

Drag across bars on the tab to select them (a plain click still jumps there);
`Ctrl+click` selects one whole bar, and dragging an edge of the selection
moves it. The selection is the loop. For your first songs a small note says so.

Right-click a bar, or the selection, for what it can do, each with its key:
loop it, hear it alone (`P`), hear it slowly
(`S`, 70%), save it as a lick (`Ctrl+S`), *Practise it* (from 70%, faster as
it gets clean), loop the whole section, or clear the loop (`\`; `Esc` clears a selection).

Right-click the seek bar to loop the section there. Where the song's file
marks them, it offers *Loop the solo* or *Loop this riff* instead.

`Ctrl+S` saves the selection (or else the loop) as a lick. The *Saved licks*
page, in the sidebar under Home, lists them with song, part, section and bars.
`Enter` opens one with the loop set; `Del` deletes it.

![Right-click a selection: everything it can do, with its keys](../screenshots/tab-menu.png)


### Note by note

`W`, the *note by note* key over the seek bar, or *Note by note* in
*Controls* > *Practise*. The song stops at each note or chord and waits until
you play it, then goes on. Practise at your own speed, with the band.

While it waits, the key's name says "your note · Enter skips", or "not that
one" after a wrong note. On the tab, the note it waits for breathes, and a
wrong note rings red.

* `Enter` skips the note it's waiting on.
* `Space` pauses for real.
* Seeking carries on from the new place.

Note by note isn't scored, and levels and loops don't step up while it's on.
It turns itself off if the guitar input goes away.

![Note by note, labelled](../screenshots/note-by-note-labelled.png)

![A wrong note while it waits](../screenshots/note-by-note-wrong.png)


### Ear mode

`H` hides the tab's notes. Each one appears when you play it right. Use it to
work a part out by ear with the song as your guide.

![Ear mode](../screenshots/ear-mode.png)


### Scoring

As you play, each note is judged, and marked by shape as well as colour so
they're easy to tell apart: a hit is green, an early or late note is blue
with a short bar under it (to the left for early, to the right for late), and
a miss is red and struck through. At the end a card gives accuracy, score,
hits, early and late notes, misses, and your best runs for that part. Its close key (or `Esc`) hides the
card and leaves you on the song, to play it again; `Backspace` goes to the
library.

**Bests at every speed.** A whole run, start to end, is kept as your best
for the speed and level you played it at. Finish a song at 75% and the card
says "New best at 75% speed", with your bests at other speeds beside it; the
library's *BEST* column and Home show a slow best as "88% at 75%" until you
have a full-speed one. Your full-speed, full-difficulty high score is still
kept apart.

A chord is one hit or one miss, as in RS. It counts when at least half
its notes sound (both notes of a double stop), so up-strums and loose
down-strums count, while a wrong shape doesn't. If quickRS hears that your
guitar has drifted out of tune, it tells you once in the song ("Your guitar
sounds 32¢ flat · tune up a little") rather than quietly marking you down.

For good scoring, [calibrate your input](AUDIO-SETUP.md#calibrating-your-input)
and check [timing](AUDIO-SETUP.md#timing).


### Capo songs

A song charted with a capo says so: "Capo 2" beside the tuning, and "Put a
capo on fret 2" before the song starts. The library shows it too ("E Standard
· capo 2", and *Capo songs* under *TUNING* in the sidebar).

Controls > *View* > *CAPO* (only on a capo song) has two switches:

* *Count frets from the capo* (on): the tab and the chord shapes count from the capo, as songbooks do, so an open string is 0
  and the shapes are the ones you hold.
* *Play without a capo*: no capo to hand? The open strings move to the capo's
  fret and everything else follows.


### The tab as a PDF

Controls > *View* > *ON THE TAB* ends with *Export ... as PDF...*. Its label
says what will be on the page ("Export tab + rhythm + chord names + lyrics as
PDF..."): whatever the tab is showing now, so pick tab, notation or both, and
the rows you want, first.

The PDF is A4, black on white whichever look you use, with the title, artist,
part, tuning, capo and tempo at the top and page numbers at the foot. It
prints every note of the part; turn on *PDF as I play it now* to print the
level you're playing instead (the page says which). When it's saved, a notice
offers *Open*.


### Pitch and stems

Both are in *Controls* > *Sound*: *PITCH*, and *STEMS* for a song that has
them.

![The PITCH and STEMS cards, labelled](../screenshots/stems-labelled.png)

(The picture is from a small example pack with guitar, drums, vocals and click
stems.)

**Pitch.** `Shift+↑` and `Shift+↓` (or the `−` and `+` of *TRANSPOSE* on the
song card, beside the tuning) move the song up or down a semitone at a time,
from 12 down to 12 up. *Original pitch* puts it back. The tab stays as
written: the frets don't change, only what you hear. Scoring, the tuner's
and *this song* tuning expect the shifted pitch, so you can play a song in E standard along with a record tuned down a half
step. Pitch shift works together with slow-down. A change takes a moment: the
old version plays until the new one is ready.

![TRANSPOSE on the song card: as written, and two semitones up](../screenshots/transpose.png)

**Stems.** A feedpak can carry the song as separate stems: guitar, bass,
drums, vocals and so on. quickRS plays all of them together. For each stem
you get on/off, a level (`−` and `+`) and *SOLO*; a muted stem stays silent
even when soloed. Turn the guitar down to play the part yourself, or solo the
bass to hear what it's doing. *As the pack sets them* goes back to the
pack's own mix (when the pack has a full mixdown, that plays then).

Psarcs have one mixed track, so they have pitch but no stems.

The pitch and the mix are remembered per song.


### What's switched on

The player shows what you've changed. Red means something is taken away: with
your guitar muted (`M`) the GUITAR knob reads MUTED. Amber means something is
changed from normal: the speed knob off 100%, a pitch shift (*TRANSPOSE*
shows the amount and what to tune to), a loop, a sync or guitar timing change.

While a mode is on (a loop, ear mode), a chip beside the *note by note* key
says so; click it, or its
×, to turn it off. Nothing shows there when nothing is on. A key that does
something shows its keycap and what it did at the tab's foot.


### Tiles

The column at the right has tiles, in this order to begin with: *Note & chord* (on a
piano or the guitar neck), *Teacher*, *Shapes*, *Lyrics* (`Y`), *Score* and
*Tuner*. Drag a tile by its top edge to move it. Hover a tile and the key at
its top folds it to a slim strip; click the strip to open it again. Settings >
*Display* > *SONG SCREEN* sets the order too. The *Tiles | Controls* switch
at the foot of the column swaps the tiles for the
[controls](#loops-and-slowing-down), and the keyboard key beside it opens the
sheet of every key (`F1`).

**The tuner** opens on the song's own tuning (what it sounds like, with a pitch
shift) and works out by itself whether it's a guitar or a bass part: a bass
part gets a bass tuner. The dots
beside *TUNER* pick its face: rack lamps, a needle meter, a strobe, a pedal, or
the digital one. Click a string to tune that one
alone, however far off it is; click it again to go back. The sliders key opens
the string editor: up and down keys set any string to any note (a dropped
string for a song the chart has in standard, say), and the round arrow goes
back to the song's tuning.

**The note widget** is a small window that stays on top of everything, for
when quickRS is behind another program: the note you're playing, the key
quickRS thinks you're in, and that key's scale on the neck. Its three views
are *NOTE* (just the note), *NECK* and *ALL*, which adds strips you can fold:
*SCALE*, *CHORD*, *HOLD* (how to hold what the open song plays now, with
fingers) and *HEAT* (where you've been playing). It follows the look you
picked. Right-click it for its menu: the views, size, opacity, a lock that
lets clicks through, and *Close*. It's off to begin
with: turn it on in the first-time setup's *EXTRAS*, or in Settings >
*Display* > *NOTE WIDGET*.
