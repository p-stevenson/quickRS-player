# Fret Food in quickRS

This folder is [Fret Food](https://github.com/cracklydisc/feedBack-plugin-fret-food) 0.2.0 by cracklydisc, a chord game
made as a plugin for fee[dB]ack. It is licensed under the GNU AGPL, version 3 or later (see `LICENSE`), and so are the
changes here. The rest of quickRS is under the MIT licence; quickRS with this folder in it is to be passed on under the
AGPL's terms.

Changed for quickRS, 2027-01-01:

- `src/input/quickrs.js` (new) brings the chords from quickRS's own ear. The original's guitar inputs, its bot and its
  host's settings page and control kit (`src/kit`) are left out, as are two picture sheets it doesn't draw from.
- `src/art/tint.js` (new) moves the kitchen's colours towards quickRS's colour preset; `src/art/pix.js`,
  `src/art/props.js` and `src/scene.js` use it.
- `src/options.js` offers Practice and Loop only, and starts on Practice with three burners.
- `src/game.js` starts from `page.js` instead of the plugin host, and waits for an input instead of closing.
- `index.html`, `page.css` and `page.js` (new) are the page around it; it draws the scanlines.
