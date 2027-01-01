Playing
-------
How to use the main app: finding a song, the song screen, and Fret Food.
Anything here that isn't in the app yet says so. The
[README](../README.md#keyboard-shortcuts) has every key on one list.

* [Home](#home)
* [The song screen](#the-song-screen)
* [The tab](#the-tab)
* [Loops](#loops)
* [Slowing down](#slowing-down)
* [Note by note](#note-by-note)
* [The score](#the-score)
* [Teacher](#teacher)
* [The left panel](#the-left-panel)
* [Colours, fonts and sizes](#colours-fonts-and-sizes)
* [Fret Food](#fret-food)


### Home

![Home: every song, with its tuning, parts and level](../screenshots/home.png)

quickRS opens on the song you had last, paused as you left it. The arrow at
the top left goes to Home.

* The first card is the song you played last, with *Carry on at ...*, *From the
  start*, and its other parts. Beside it are the songs you played before that.
* Below is every song quickRS can play. Type in the search box to find a title
  or artist, and narrow the list by tuning or level (1 to 10; 1 to 3 is easy).
  A song's level is that of its easiest guitar part.
* Click a column's name to sort by it, and again to turn the order round.
* *Random* picks a song from the list as it's filtered now.
* Clicking a song opens its lead part, or its first part if it has no lead.

The first song in the list is a built-in timing test. See
[Timing](AUDIO-SETUP.md#timing).

Favourites and playlists have no screen here yet.


### The song screen

![The song screen, with a loop on](../screenshots/song.png)

(The songs in these pictures are made up, and the "guitar" is a test signal,
which is why it scores so badly.)

* **Top:** the song's parts (click one to switch), its tuning and capo, and the
  *Sound* and *View* menus. The two panel buttons show and hide the sides.
* **Middle:** the tab.
* **Left panel** (`N`): shapes, note and neck, technique, tuner.
* **Right panel** (`B`): score and Teacher.
* **Bottom:** the song's sections, to jump to, and the controls.

Click the heading of anything in a panel to fold it. It stays folded next time.
In a window under 1200 pixels wide, only one panel shows at a time.

The line at the foot of the right panel, *Play head: ...*, measures how
smoothly the tab is running. You can ignore it while you play.


### The tab

The tab is always four bars to a line. The bar you're in is lit, and a second,
fainter play head shows where the first will jump to next: the next line, or
the start of a loop.

* **Click** anywhere to go there. **Drag** to loop what you drag over.
* Click a **section's name** over the tab to loop that section, and again to
  stop.
* `←` `→` move a bar at a time, `Home` goes to the start, and `Z` plays this
  bar again.
* Scroll to look around. The tab follows the song again a few seconds later.

**Signs on the notes** show how each is played: hammer-ons, slides, bends, palm
mutes and so on. Point at one to see what it means. The *Technique* section in
the left panel explains them with a picture.

**Under strummed bars** there are rhythm signs, which say how long each strum
lasts. RS's songs don't store these, so quickRS works them out from when the
notes come.

**Capo songs** say so at the top ("capo 2"), and the numbers count from the
capo. There's no switch to play them without one yet.


### Loops

Any of these makes a loop:

* Drag across the tab.
* `[` where it should start and `]` where it should end. They snap to the
  nearest beat.
* *Loop phrase ...* in Teacher (`Shift+L`), or click a phrase in Teacher's strip.
* Click a section's name on the tab.

`\` or the *Loop* button turns it off, and on again where it last was.

The **lead-in** is what plays before the loop each time round, so you can get
ready: none, 1 beat, 1 bar or 1.5 seconds. It's the dropdown beside the loop
buttons, and it's shown as a fainter band over the tab.


### Slowing down

`-` and `=` change the speed by 5%, from 25% to 150%. The pitch stays the same.
Click the speed to go back to 100%.

The song plays on at the old speed for a moment while the new one is made.
Opening another song goes back to 100%.


### Note by note

`W`, or the *Note by note* button. The song stops at each note or chord and
waits until you play it. Practise at your own pace, with the band.

* *Play* says "Your turn" while it waits, and the note it wants pulses. A wrong
  note makes it flash red.
* `Enter` or *Skip* goes on without playing it.
* It needs your guitar's input picked under *Sound*.

In a loop, a pass counts the notes you got right first time. A run played note
by note is never kept as your best.


### The score

| On the tab | What it means |
| --- | --- |
| Green | Hit |
| Yellow, underlined | Right note, but early or late |
| Red, struck through | Missed |
| No colour | Not judged: the song's chart says to ignore it (often the start of a slide, or a trill) |

The *Score* section shows your accuracy, your streak and the counts. Early and
late notes count half. In a loop, each pass is scored by itself.

**best** is your best run of this part, in full: the whole song from start to
end, at 100% speed, with every note showing and note by note off. Slower runs
aren't kept as bests in this app yet.

A missed note may turn red and then yellow: it shows as missed quickly, and
changes if you play it just after.

Chords are judged as a whole, and not every string has to sound.

If good playing isn't counted, see
[Notes don't count](TROUBLESHOOTING.md#notes-dont-count).


### Teacher

Teacher decides what comes next when you play something well. You set a goal
and choose what reaching it does.

RS's songs are written at several levels: the same phrase with a few notes,
then more, up to what's on the record. Songs open with **every note showing**,
so if a part is too hard, start by turning it down.

**Your goal**

* *Accuracy*: how well you have to play a pass. 85% to begin with.
* *Repetitions*: how many good passes in a row, in a loop. 3 to begin with.

**What reaching it does.** Three steps, done in this order. Each has a switch:

1. **Difficulty**: more notes, until every note shows. `−` and `+` set the
   level of the phrase you're in, or of the loop, by hand.
2. **Speed**: 5% faster, from the speed on the left up to the speed on the
   right (130% at most).
3. **Next phrase**: the loop moves on to the next phrase, at your starting
   speed, with the same goal. A loop of a section moves to the next section, and
   a loop of 4 other bars to the next 4.

To begin with, only *Next phrase* is on. A step that's off is skipped. The one you're on is lit, with a box for each
good pass.

*An example.* You loop a phrase at 70% speed, with every note showing. The goal
is 85%, 3 times, and Speed goes to 100%. Three good passes take you to 75%.
Three more take you to 80%, and so on. Once you've done it three times at 100%,
the loop moves to the next phrase, back at 70%.

**If it goes badly.** Five passes in a row below the goal undo the last step:
5% slower, or fewer notes. It never goes below your starting speed. One good
pass starts the count again, and a pass where you play nothing isn't counted.

**Without a loop**, only Difficulty does anything. Play a phrase through and
reach the accuracy once, and that phrase gets more notes. New notes never
appear right under your fingers: they start at least two seconds ahead.

**The strip** has a column for each phrase, as high as its level. Click one to
loop it, and again to stop. Green means you've played it well with every note.

Some songs, custom ones especially, have only one level. Difficulty is greyed
out for those, and the rest still works.


### The left panel

* **Shapes**: the chord shape to hold now, with finger numbers (1 is your index
  finger, T your thumb), then the next three and how many bars away they are.
  A part with no chords says so.
* **Note and neck**: the note to play now, filled in, and the next one,
  outlined, on a picture of the neck.
* **Technique**: how to play what's coming up in this phrase or loop, rhythm
  signs included, with the one you're on lit.
* **Tuner**: set to the song's own tuning. Play one string. The bars drift left
  when it's flat and right when it's sharp, and stand still when it's in tune.
  It works out which string you're playing. To tune one that's far off, click
  that string first, and again to go back.


### Colours, fonts and sizes

*View*, at the top, has:

* **Colours**: Nord, Gruvbox, Mocha, Macchiato, Latte (light) and Plectrify.
* **Tab font**: Inter, JetBrains Mono, Atkinson or Plex Mono.
* **Tab size**: Small, Medium or Large.

`F11` is full screen.


### Fret Food

A game for practising chord changes: customers order dishes, and you cook them
by strumming the right chords. Open it with the *Fret Food* button at the top.
Your song is paused meanwhile.

Choose a mode before you start:

* **Practice**: new chord shapes in short recipes. You can't fail.
* **Loop**: one pair of chords, changed back and forth.

You also choose how many burners, and whether the fingering always shows
(*Guided*) or only the chord's name (*Memory*).

| Key | What it does |
| --- | --- |
| `P` | Pause |
| `H` | Show the fingering |
| `M` | The game's sound |
| `I` | Show what it heard |

*Scanlines* at the bottom turns the old-screen effect on and off.

* It listens through the input picked under *Sound*.
* Its own sounds come from Windows' default output, which may not be the one
  quickRS plays songs on.
* F and the barre F sound alike, so either counts.
* The original game's scored modes (Service and Sprint) aren't in this version.

Fret Food is by [cracklydisc](https://github.com/cracklydisc/feedBack-plugin-fret-food).
