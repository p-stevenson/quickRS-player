Audio setup
-----------
quickRS plays the song and listens to your guitar. You tell it which devices to
use under *Sound*, at the top of the window. It never picks one for you, and
nothing plays until you've picked an output.

* [Pick your devices](#pick-your-devices)
* [Which entry to pick](#which-entry-to-pick)
* [Hearing your guitar](#hearing-your-guitar)
* [Setting your level](#setting-your-level)
* [Timing](#timing)
* [Calibrating with the older app](#calibrating-with-the-older-app)


### Pick your devices

![The Sound menu](../screenshots/sound.png)

1. **Output**: where you hear the song.
2. **Input**: what your guitar is plugged into.
3. **Guitar channel**: the number of the socket your guitar is in. Picking an
   input sets this to 1, so change it if you're plugged into another.
4. **Check it.** Open a song and play. The *Input* meter at the bottom right
   should move.

The lists also have *No sound (silent)* and *Test signal*. They're for testing
quickRS, not for playing.

*Both, mixed* is only offered on inputs with two channels. Some interfaces list
more channels than they have sockets. The extra ones are often *loopback*: the
computer's own sound coming back in.

The line at the foot of the *Sound* menu says what's running, for example
"48000 Hz, 128 frames a block, one device for both".

If you unplug your interface, quickRS waits for it and uses it again when it's
back. It never swaps to another device.


### Which entry to pick

On Windows the same interface can be listed twice:

* **With "(ASIO)" after its name**: the maker's own driver, usually with the
  lowest delay. Pick this if your interface has one, for **both** input and
  output, because only one ASIO driver can run at a time. Its buffer size and
  sample rate are set in the maker's own control panel.
* **Without it**: Windows' shared sound. It works with every device, and other
  programs can play at the same time.

An audio interface, a Real Tone Cable, a USB amp modeller and a microphone all
work. quickRS only needs to hear the guitar clearly, so a clean or lightly
driven sound is judged better than heavy distortion.


### Hearing your guitar

The main app never sends your guitar to the output. Listen to it through your
interface's direct monitoring, your amp, or an amp plugin in a VST host.

The *Song* slider at the bottom right sets the song's volume against it.


### Setting your level

1. Turn your guitar's volume all the way up.
2. Strum as hard as you ever do.
3. Turn the gain on your interface up until the meter moves well, and back
   down if the interface's clip light comes on.

quickRS counts a pluck when it's louder than a set threshold. The standard one
suits most inputs. If soft notes aren't heard, or noise is, calibrate the input
with [the older app](#calibrating-with-the-older-app).


### Timing

Two things can be out of step.

**The play head and the sound.** Open the timing test, first in the song list.
It clicks as the play head reaches each number. If the play head is ahead of or
behind the clicks, move *Play head timing* under *Sound* until they meet.

**Your playing and the song.** If nearly every note you play well shows as
early or late, your guitar's delay is off. The main app has no screen for this
yet. Use *Calibrate timing* in the older app, below.


### Calibrating with the older app

The older app has a guided setup, a level check and a timing tool, and the main
app uses what they save. Start it on the main app's data:
[how to do that](OLDER-APP.md#run-it-on-the-main-apps-data). Then:

* **Level**: Settings (`F2`) > *Sound* > *INPUT LEVEL* > *Check level*. Keep
  quiet for 2 seconds, then strum hard until the bar fills. The main app uses
  the *pluck sensitivity* it finds, for that input only.
* **Timing**: Settings > *Timing* > *Calibrate timing...*. Play a few bars along
  with the tab. This sets your guitar's delay, and can also change *Play head
  timing*.

Calibrate again after you change the interface's gain.
