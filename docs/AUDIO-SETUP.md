Audio setup
-----------
quickRS listens to your guitar to score your notes and drive note by note and
ear mode. It needs a guitar input, the channel your guitar is on, and an
output. You pick all three, on the first page of the first-time setup or in
Settings (`F2`) > *Sound*. quickRS never picks a device or a channel for you,
and opens nothing until you have.

* [The guided setup](#the-guided-setup)
* [Inputs](#inputs)
* [ASIO, WASAPI and Turbo](#asio-wasapi-and-turbo)
* [Calibrating your input](#calibrating-your-input)
* [Hearing your guitar](#hearing-your-guitar)
* [Timing](#timing)


### The guided setup

*Set up my guitar again*, in Settings > *Sound*, walks you through everything
on this page in a couple of minutes. It's also the *Your guitar* page of the
[first-time setup](INSTALL.md#the-first-start), whose first page, *Your
sound*, has steps 1 and 2.

Every step has *Back*, *Skip* and *Next* (or `Backspace`, `S` and `Enter`).
`Esc` leaves.

1. **Pick your guitar's input**, then its channel: pluck a string and pick the
   one whose meter moves. *Next* waits until you've picked both. Nothing is
   heard from an input until its channel is picked.
2. **Pick where you hear it**: speakers or headphones. With an ASIO input pick
   the same device here, because only one ASIO driver can run at a time.
3. **What's plugged in?** *Guitar straight in* (a guitar cable into an
   interface, or a Real Tone Cable), *Amp modeller or processed*, or
   *Microphone*. *Automatic* guesses from the device's
   name.
4. **Is it working?** Play and watch the meter. It says, in words, whether
   nothing is coming in, it's very quiet, it's a good level, a little hot, or
   clipping, and what to turn. If it clips, turn the gain knob on your
   interface down until its light stays off on your hardest strum.
5. **Calibrate.** See [below](#calibrating-your-input). About 10 seconds.
6. **Your input settings.** What calibration recommends: the trim and the
   pluck sensitivity, as sliders, with meters that move as you play. Leave
   them, or move them and press *Back to recommended* to undo.
7. **Check the notes.** Play the open strings one at a time; each lights up
   when quickRS hears it. With a song open it asks for that song's tuning (and
   capo); otherwise pick E standard, Eb, D or Drop D.
8. **Timing.** Play a few bars along with a short tune on a tab, and quickRS
   sets your delay from how you played. An *Advanced* fold has a click
   measurement and the screen's timing.
9. **All set.** A summary of what was set. If you pressed *Next* past
   calibration or the timing step it says so ("Done, with 2 parts left to
   do") and offers them again. On Windows, when it would bring your sound
   back noticeably sooner, it also offers [Turbo](#asio-wasapi-and-turbo):
   *Try it* or *No thanks*.

Once a Real Tone Cable is your input, the setup starts at step 4.

Everything is saved for that input. Plug in another and set it up the same
way.


### Inputs

**Real Tone Cable.** Plug it in and pick it. Its
signal is a dry guitar, and quickRS adds no amp or effects to it.

**An audio interface** (Focusrite, Behringer, and so on). Plug the guitar into
an instrument (Hi-Z or INST) input, and pick that input's number as the
channel. Some interfaces list more channels than they have sockets: the extra
ones are loopback, the computer's own sound coming back in. Hearing one of
those through quickRS feeds back, so *Both mixed* is only offered on inputs
with two channels.

**An amp modeller or multi-effects over USB.** It works like an interface.
Set *This input is* to *Amp / modeller*. A VST host works too: quickRS only
needs the guitar's signal, and *Hear guitar* off (`M`) if you hear it from
there.

**A microphone**, for an acoustic guitar or an amp in the room. Set *This
input is* to *Mic*: it's heard as it is, and plucks count over the room's
noise. Calibrate it (below); the room's noise matters more than with a cable.

Plugging in and out while quickRS is open is fine: the song keeps time, and
your device is used again when it's back. No other device takes its place. A
new guitar input is offered to you.

On a Mac the first use of an input brings up macOS's microphone question. See
[INSTALL](INSTALL.md#macos). On Linux, pick your interface in your desktop's
sound settings and pick *System default input* in quickRS. See
[INSTALL](INSTALL.md#linux).


### ASIO, WASAPI and Turbo

These are Windows ways of talking to a sound device. The device lists say which is which (*ASIO: lowest delay*,
*Windows shared*).

* **ASIO** is the interface maker's own driver, and usually the lowest
  delay. Pick it when your interface has one.
* **WASAPI** ("Windows shared") works with every device, and other programs
  can play sound at the same time.
* **Turbo** is the *Low-latency output* switch (Settings > *Timing* > *REDUCE
  DELAY*, with a TURBO badge; also in a song's Controls > *Sound* > *TIMING*).
  It takes the output device for quickRS alone: what you play comes back
  sooner, but other programs go quiet while quickRS plays. It's off unless
  you turn it on. Crackles with it on? Turn it off again.

*Buffer*, in the same card, sets the block size. Smaller is less delay; if you
hear crackles, make it bigger. Settings > *Sound* counts audio glitches (sound
that wasn't made in time) since quickRS started, so you can see whether a
change helped.

quickRS tries each ASIO driver in a separate helper before using it, so a
driver that crashes can't take quickRS with it. A driver that crashed is left
out until quickRS restarts, and Settings > *Sound* > *All devices* names it;
the interface usually still works as *Windows shared*.

On macOS quickRS uses Core Audio, and on Linux your desktop's sound system
(PipeWire or PulseAudio); ASIO and Turbo don't apply there.


### Calibrating your input

Each input keeps its own level settings. Calibrate once per input, and again
after you change the interface's gain or the guitar. It works the way
RS's does: quickRS listens to your loudest playing and sets the level
from it, so nothing clips and soft notes still count.

It's step 5 of the [guided setup](#the-guided-setup), or on its own:
Settings > *Sound* > *INPUT LEVEL* > *Check level*.

1. Set your interface's gain so its light never goes red on your hardest
   strum. If it clips, turn the gain down.
2. Turn your guitar's volume and tone knobs all the way up.
3. Press *Check level* (or `C`).
4. Take your hands off the strings. It listens to the quiet for 2 seconds.
5. A count of 3, 2, 1, then *Go*: strum as hard as you can on all strings,
   again and again, until the bar fills.

It then recommends:

* **Trim**: brings your loudest playing to the level quickRS listens at.
* **Pluck sensitivity**: how loud a pluck has to be to count. It's set under
  your soft playing and above your room's noise and hum, so plucks count and
  hum doesn't.

In the guided setup both are shown as sliders, with meters, so you can play and
adjust them; *Back to recommended* puts them back. In Settings > *Sound* the
level is under *ADVANCED* > *Input boost by hand*, and *Back to what Check level
found* undoes a change.

If the interface clipped, or the input is very quiet, it says so and asks you
to change the gain on the interface and calibrate again. It can add up to
24 dB, no more.

*This input is* tells quickRS what it's hearing: *Dry guitar*, *Amp /
modeller* or *Mic* (plucks counted over the room's noise). *Auto* guesses from the device's name.

![Input level, labelled](../screenshots/input-level-labelled.png)


### Hearing your guitar

`M` turns your guitar on and off in the output. You hear it as it comes in:
quickRS adds no amp or effects.

`9` `0` set the song's volume, `7` `8` your guitar's (the two knobs at the
bottom right of the player).


### Timing

If the notes on screen don't line up with what you hear, use `,` and `.` to
move them (5 ms steps). If all your hits show as late or early, use `Ctrl+,`
and `Ctrl+.` to shift when your playing counts. Both are in Settings >
*Timing* too, with *Calibrate timing...*, which sets them for you: play a few
bars along with a tab and quickRS works out your delay.
