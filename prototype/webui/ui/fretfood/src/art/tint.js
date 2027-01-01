/*
 * THE KITCHEN IN THE PAGE'S COLOURS. Added for quickRS, 2027-01-01; not part of the original Fret Food.
 *
 * `globalThis.FRET_FOOD_THEME` holds the colours of quickRS's preset (set by ../../index.html before the game loads;
 * without it nothing changes). A colour keeps most of its own lightness, so the shading stays as it was drawn, and
 * moves towards the preset's hue. People, food and fire aren't touched.
 */
const theme = globalThis.FRET_FOOD_THEME || null;

const lin = (c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const gam = (c) => (c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055);

/** '#rrggbb' as OKLab [L, a, b]. */
export function lab(hex) {
  const [r, g, b] = [1, 3, 5].map((i) => lin(parseInt(hex.slice(i, i + 2), 16) / 255));
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}

export function hex([L, a, b]) {
  const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return '#' + [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ].map((c) => Math.round(Math.min(1, Math.max(0, gam(Math.min(1, Math.max(0, c))))) * 255).toString(16).padStart(2, '0')).join('');
}

/** `color` moved `hue` of the way to the preset's `name` in hue, and `light` of the way in lightness. */
export function towards(color, name, hue, light = 0) {
  const to = theme && theme[name];
  if (!/^#[0-9a-f]{6}$/i.test(to || '')) return color;
  const [c, t] = [lab(color), lab(to)];
  // (a shade darker than the preset's own has less colour too, as shadows do)
  const less = Math.min(1, Math.max(0.3, c[0] / t[0]));
  return hex([c[0] + (t[0] - c[0]) * light, c[1] + (t[1] * less - c[1]) * hue, c[2] + (t[2] * less - c[2]) * hue]);
}

/** Walls, wood, steel: the hue of the preset's quiet text, which has more of it than its background. */
const ROOM = 0.8;
export const room = (color) => towards(color, 'muted', ROOM);

const PALETTE = {
  muted: [ROOM, 0, ['teal', 'frame', 'frameHi', 'frameLo', 'brick', 'brickHi', 'brickLo', 'mortar', 'wood', 'woodHi', 'woodLo', 'woodInk',
    'steel', 'steelHi', 'steelLo', 'steelInk', 'ink', 'plate', 'plateHi', 'grey', 'greyLo', 'greyHi', 'night', 'nightHi', 'smoke']],
  acc: [0.7, 0.15, ['cyan', 'cyanLo', 'cyanHi']],
  hit: [0.6, 0, ['green', 'greenLo', 'greenHi']],
  late: [0.6, 0, ['amber', 'gold', 'amberLo']],
  bad: [0.4, 0, ['red', 'redLo', 'redHi']],
};

/** The game's palette in the preset's colours. */
export function tinted(P) {
  const out = { ...P };
  for (const [name, [hue, light, keys]] of Object.entries(PALETTE)) for (const k of keys) out[k] = towards(P[k], name, hue, light);
  return out;
}
