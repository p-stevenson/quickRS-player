// The sidebar's drawings: chord shapes and the neck.

const SVG = "http://www.w3.org/2000/svg";
export function svg(parent, name, attrs, text) {
  const e = document.createElementNS(SVG, name);
  for (const k in attrs) e.setAttribute(k, attrs[k]);
  if (text !== undefined) e.textContent = text;
  parent?.append(e);
  return e;
}

export const fretsText = (shape) => shape.frets.map((f) => (f < 0 ? "x" : f)).join(shape.frets.some((f) => f > 9) ? " " : "");

/** The frets a shape's diagram shows: from `first`, `rows` of them; with the nut while they reach it. */
export function shapeWindow(frets) {
  const held = frets.filter((f) => f > 0);
  const hi = Math.max(1, ...held);
  const lo = Math.min(hi, ...held);
  const first = hi <= 4 ? 1 : lo;
  return { first, rows: Math.max(4, hi - first + 1) };
}

/** A shape's diagram, `width` pixels wide. */
export function diagram(shape, strings, width, withFingers) {
  const [L, T, W, H] = [13, 14, 9, 50];
  const { first, rows } = shapeWindow(shape.frets.slice(0, strings));
  const right = L + W * (strings - 1);
  const step = H / rows;
  const box = [right + 8, T + H + 3];
  const s = svg(null, "svg", {
    viewBox: `0 0 ${box.join(" ")}`,
    width,
    height: Math.round((width * box[1]) / box[0]),
    role: "img",
    "aria-label": `${shape.name || "Chord"}: ${fretsText(shape)}`,
    class: "diagram",
  });
  for (let r = 0; r <= rows; r++) svg(s, "path", { d: `M${L} ${T + r * step}H${right}`, class: "fret" });
  for (let i = 0; i < strings; i++) svg(s, "path", { d: `M${L + i * W} ${T}V${T + H}`, class: "fret" });
  if (first === 1) svg(s, "path", { d: `M${L - 0.5} ${T}H${right + 0.5}`, class: "nut" });
  else svg(s, "text", { x: L - 6.5, y: T + step / 2, class: "from" }, first);
  shape.frets.slice(0, strings).forEach((f, i) => {
    const x = L + i * W;
    if (f < 0) svg(s, "path", { d: `M${x - 2.4} 5l4.8 4.8m0-4.8l-4.8 4.8`, class: "mute" });
    else if (f === 0) svg(s, "circle", { cx: x, cy: 7.4, r: 2.4, class: "open" });
    else {
      const y = T + (f - first + 0.5) * step;
      svg(s, "circle", { cx: x, cy: y, r: 4, class: "dot" });
      const finger = shape.fingers[i];
      if (withFingers && finger >= 0) svg(s, "text", { x, y, class: "finger" }, finger === 0 ? "T" : finger);
    }
  });
  return s;
}

const FRETS = 12;
const [NUT, FW] = [21, 22];
const DOTS = [3, 5, 7, 9, 12, 15, 17, 19, 21, 24];

/** The first fret left of the neck's window, moved from `base` only when a fret falls outside it. */
export function neckBase(base, frets) {
  const held = frets.filter((f) => f > 0);
  if (!held.length) return base;
  const [lo, hi] = [Math.min(...held), Math.max(...held)];
  if (hi <= FRETS) return 0;
  if (base > 0 && lo > base && hi <= base + FRETS) return base;
  return Math.max(0, Math.min(lo - 3, 24 - FRETS), hi - FRETS);
}

/** The neck with the notes to play now (filled) and next (outlined). */
export function neck(strings, base, now, next) {
  const bottom = 12 + 17 * (strings - 1) + 10;
  const right = NUT + FRETS * FW;
  const s = svg(null, "svg", { width: right + 2, height: bottom + 20, role: "img", "aria-label": "Neck with the notes to play now and next" });
  const y = (string) => 11 + (strings - 1 - string) * 17;
  const x = (fret) => (fret <= 0 ? 10 : NUT + (fret - base - 0.5) * FW);
  svg(s, "rect", { x: NUT, y: 0, width: right - NUT, height: bottom, rx: 4, class: "board" });
  for (const f of DOTS) {
    if (f <= base || f > base + FRETS) continue;
    const mid = bottom / 2;
    for (const cy of f % 12 ? [mid] : [mid - 17, mid + 17]) svg(s, "circle", { cx: x(f), cy, r: 4, class: "inlay" });
    svg(s, "text", { x: x(f), y: bottom + 12, class: "num" }, f);
  }
  for (let i = 1; i < FRETS; i++) svg(s, "path", { d: `M${NUT + i * FW} 1V${bottom - 1}`, class: "wire" });
  if (base === 0) svg(s, "path", { d: `M${NUT} 1V${bottom - 1}`, class: "neck-nut" });
  for (let i = 0; i < strings; i++) svg(s, "path", { d: `M${NUT} ${y(i)}H${right}`, class: "string", "stroke-width": 2.4 - i * 0.28 });
  const same = (a, b) => a.string === b.string && a.fret === b.fret;
  const spot = (n, kind) => {
    const g = svg(s, "g", { class: kind });
    svg(g, "circle", { cx: x(n.fret), cy: y(n.string), r: n.fret > 0 ? 9 : 8.5 });
    svg(g, "text", { x: x(n.fret), y: y(n.string) }, n.name);
  };
  const shown = (n) => n.fret === 0 || (n.fret > base && n.fret <= base + FRETS);
  for (const n of next) if (shown(n) && !now.some((m) => same(m, n))) spot(n, "next");
  for (const n of now) if (shown(n)) spot(n, "now");
  return s;
}
