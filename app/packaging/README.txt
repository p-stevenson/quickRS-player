quickRS {{VERSION}}

A practice player for your own RS 2014 songs, played with your real guitar.
You need 64-bit Windows 10 or 11, a guitar plugged into the PC, and songs of
your own. No songs and no keys come with it.


Start
-----
1. Extract the whole zip to a folder you can write to, such as Documents. Not
   C:\Program Files.
2. Double-click quickRS.exe. Windows may say "Windows protected your PC",
   because the program isn't signed. If you trust where you got it, click
   "More info", then "Run anyway".
3. Under Sound, pick your output, your guitar's input and its channel. quickRS
   is silent until you do.
4. Close quickRS and double-click "Find my keys.cmd". RS's songs are locked
   with two keys, and this looks for them in RSMods, the Custom Song Toolkit,
   CFSM or DLC Builder, if one of those is on this PC. Feedpaks need no keys.
5. Start quickRS again. Songs in RS's dlc folder (Steam) are found by
   themselves.

If the window doesn't open, install Microsoft's WebView2 Runtime (Evergreen).
Windows 11 and up-to-date Windows 10 already have it.

Guides: https://github.com/p-stevenson/quickRS-player/tree/v{{VERSION}}#readme
They cover adding song folders, typing in keys, sound and playing. Where they
say .\target\release\quickrs-cli.exe, use the quickrs-cli.exe in this folder.


Your data
---------
Everything is in "quickRS Data", beside quickRS.exe. To update, replace the
programs and leave that folder. To back up, close quickRS and copy it.


Licences and source
-------------------
quickRS's own code is MIT. It has the game Fret Food by cracklydisc built in,
which is AGPL-3.0-or-later, so quickRS.exe as a whole is passed on under the
GNU AGPL, version 3 or later. It comes with no warranty. The full source of
this version, with how to build it:
https://github.com/p-stevenson/quickRS-player/tree/v{{VERSION}}

The licences folder has every licence, the libraries' included.

ASIO is a trademark and software of Steinberg Media Technologies GmbH. The
ASIO SDK is used under the GNU GPL, version 3.

quickRS isn't made by or connected with Ubisoft. Rocksmith is a trademark of
Ubisoft Entertainment. The original quickRS is by arpan2711:
https://github.com/arpan2711/quickRS-player
