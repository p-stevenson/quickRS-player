Getting your songs in
---------------------
No songs come with quickRS. It plays two kinds of file:

* **psarc** (`.psarc`): RS 2014's own songs, and custom songs (CDLC). They're
  encrypted, so quickRS needs [two keys](#the-keys) to read them.
* **feedpak** (`.feedpak`): an open format with one file per song. No keys
  needed.

It reads them where they are and never changes them.

The main app has no screen for song folders or keys yet. This page shows how to
set them up with `quickrs-cli`, a command-line tool in this repository, or by
editing a file. [The older app](OLDER-APP.md#run-it-on-the-main-apps-data) has
screens for both, if you'd rather click.

* [Before you start](#before-you-start)
* [The keys](#the-keys)
* [Song folders](#song-folders)
* [Custom songs](#custom-songs)
* [New songs](#new-songs)
* [Converting to feedpaks](#converting-to-feedpaks)


### Before you start

Close quickRS first.

If you downloaded it, `quickrs-cli.exe` is in its folder: open PowerShell
there, and leave `.\target\release\` as `.\` in the commands below. To find
your keys you can double-click `Find my keys.cmd` instead.

Otherwise build the tool from the repository's folder:

```
cargo build --release -p qrs-cli
```

In the same PowerShell window, say where quickRS's data is, with your own path:

```
$env:QUICKRS_DATA = "C:\path\to\quickRS\quickRS Data"
```

Every `quickrs-cli` command below uses that, for as long as the window is open.
Without it they use the older app's data instead.


### The keys

There are two, the **PSARC key** and the **SNG key**. They're the same in every
copy of RS. They aren't a licence key and have nothing to do with your Steam
account. quickRS can't include them, but RS modding tools do.

**Find them by itself.** If RSMods, the Custom Song Toolkit, CFSM or DLC
Builder is on this PC:

```
.\target\release\quickrs-cli.exe keys --find --save
```

It says how many keys it found and where it saved them, and never prints them.
If you have none of those tools, install
[RSMods](https://github.com/Lovrom8/RSMods/releases) first (free, for RS on
Steam). If yours is somewhere unusual, put the path to its
`RocksmithToolkitLib.dll` at the end of the command.

**Or write the file.** If you have the keys, make a file called `keys.json` in
`quickRS Data`:

```
{
  "psarc_key": "the PSARC key, 64 characters",
  "sng_key": "the SNG key for PC, 64 characters"
}
```

Songs from RS's Mac edition (files ending `_m.psarc`) need a third key,
`"sng_mac_key"`. Notepad may save the file as `keys.json.txt`, which works too.

Then start quickRS. It reads the keys as it starts. Songs it has no keys for
aren't in the list.

Never share your `keys.json`.


### Song folders

With RS installed through Steam, its `dlc` folder is found by itself, and so is
a `feedpak` folder beside it. Subfolders are read too.

To add others, close quickRS and open `config.json` in `quickRS Data` with
Notepad. Keep a copy of it first. Add a `library_dirs` line after the first
`{`, or add to the one that's there:

```
{
  "library_dirs": ["D:\\Songs", "D:\\More songs"],
```

* Write every `\` twice.
* Keep the comma at the end if more lines follow.
* If the file has a mistake in it, quickRS starts with its standard settings
  and saves over it. That's what the copy is for.

If there's no `config.json` yet, start quickRS once and pick an output under
*Sound*.

Two more lines you can add:

| Line | What it does |
| --- | --- |
| `"search_rocksmith_dlc": false,` | Leaves RS's own `dlc` folder out |
| `"prefer": "feedpak",` | When you have a song in both formats, plays the feedpak (`"psarc"` for the other) |


### Custom songs

Custom songs (CDLC), the fan-made ones people share on CustomsForge and
elsewhere, are psarc files and use the same keys. Put them in RS's `dlc` folder
or in a folder you added.

Fans make them, so they vary: many have only one level, and some are charted
differently from RS's own.


### New songs

quickRS reads the folders when it starts. After you add songs, close it and
start it again. While it reads, the count over the list says "still reading
your folders...".


### Converting to feedpaks

This is optional. quickRS plays psarcs as they are. Feedpaks are for when you'd
rather have plain files that need no keys.

```
.\target\release\quickrs-cli.exe convert-folder "C:\...\Rocksmith2014\dlc" "C:\...\Rocksmith2014\feedpak"
```

The first folder is where your psarcs are, the second where the feedpaks go. It
takes about 2 to 3 seconds a song and about as much disk space as the psarcs.
Your psarcs aren't changed. Run it again after you add songs: those already
converted are skipped.

A feedpak can hold the instruments as separate tracks (*stems*). The main app
plays them all together. To turn one down, use the older app.
