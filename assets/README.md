# Assets

These are the older app's (`crates/qrs-app`) and the shared crates'. The main app has its own fonts and icons, in
`app/ui/fonts` ([licences](../app/ui/fonts/LICENSES.txt)) and `app/icons`.

| Folder | From | Licence |
|---|---|---|
| `fonts/` | Manrope (bundled by the Python app) | SIL OFL, `fonts/OFL.txt` |
| `icons/` | `../rocksmith-player/assets` (app icon, `.icns`, pick images, `options/` icon explorations; `tools/make_icon.py` draws them) | MIT (this project) |
| `wem/` | ww2ogg's packed aoTuV 6.03 codebooks (via `../rs-open-format`) | BSD-3, `wem/LICENSE-ww2ogg.txt` |
| `setup/` | crops of quickRS's own screenshots (shared build, scratch data, synthetic test feedpaks), made by `tools/setup-shots.py` for the first-time setup (P23.14) | MIT (this project) |

Sprites (hall, knobs, setup, transport, the sidebar picks) are lossless WebP since P54.4 (D210): the same
pixels as the PNGs that were rendered, 43% smaller. Render new art as PNG and run `python tools/png2webp.py <files>`
(checks the pixels, then deletes the PNG). The music font is `fonts/quickRS-Music.otf`, Bravura cut to the staff's
glyphs and renamed (D211; `tools/music_font.py`). The window and Linux icon is `icons/rsplay-256.png`;
`icons/rsplay.png` (1024 px) is the master it, the .ico and the .icns are made from (`tools/make_icon.py`).
