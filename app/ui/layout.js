// Four bars to a row, and time to place and back. No page in here (tests/clock.test.mjs).

/** The tab sizes, in whole pixels so every string is drawn alike: between strings, over the top string (bar number, chord and section names), and the digits. */
export const SIZES = {
  small: { gap: 13, top: 32, digits: 8, name: 14 },
  medium: { gap: 17, top: 36, digits: 10, name: 16 },
  large: { gap: 20, top: 42, digits: 12, name: 18 },
};
const LANE = 12; // more over the top string, for the signs that go there (accents, bends, vibrato)
const FOOT = 30; // under the bottom string, the space between rows included; there's room in it for palm mutes
const RHYTHM = 18; // more under that for a strummed part's rhythm, and more again where that goes under palm mutes
const UNDER_PALM = 13;
export const LEFT = 26; // the string names
const PAD = 16; // from a bar line to its first beat
const PER_ROW = 4;
const BETWEEN = 3; // at least this between two numbers on a string
const COMFORT = 30; // and this between two notes, where there's the room
/** Every number has the tab size's size. A bar that's too full even so has all of its own narrowed alike, to no less
 * than this. */
const NARROWEST = 0.5;
/** A second play head comes into the next place from this far left of it, in at most this many seconds. */
const RUN_IN = { px: 42, s: 0.5 };

/** The last index whose key is <= x (-1: none). */
export function lastAtOrBefore(list, x, key = (v) => v) {
  let lo = 0;
  let hi = list.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (key(list[mid]) <= x) lo = mid + 1;
    else hi = mid;
  }
  return lo - 1;
}

/** `room` shared out alike, but for the bars that need more than that; in proportion when they all need too much. */
function share(need, room) {
  const total = need.reduce((a, b) => a + b, 0);
  if (total >= room) return need.map((n) => (n * room) / total);
  let left = room;
  let count = need.length;
  for (const n of [...need].sort((a, b) => b - a)) {
    if (n <= left / count) break;
    left -= n;
    count--;
  }
  return need.map((n) => Math.max(n, left / count));
}

/** What a bar's numbers need: for each length of number (in characters), its shortest gap to the next one on its string,
 * in seconds: [[characters, gap]]. And the shortest between any two notes. */
function crowding(spacing, bar) {
  const last = {};
  const gaps = new Map();
  let closest = Infinity;
  let before = -Infinity;
  for (let k = lastAtOrBefore(spacing, bar.start - 1e-6, (n) => n[0]) + 1; k < spacing.length && spacing[k][0] < bar.end + 0.002; k++) {
    const [t, string, chars] = spacing[k];
    // (the next bar's first number is one that this bar's last must leave room for)
    if (t - before > 0.02 && t < bar.end - 0.002) closest = Math.min(closest, t - before);
    before = t;
    const p = last[string];
    if (p && t > p[0]) {
      const wide = (chars + p[1]) / 2;
      gaps.set(wide, Math.min(gaps.get(wide) ?? Infinity, t - p[0]));
    }
    last[string] = [t, chars];
  }
  return { closest, gaps: [...gaps] };
}

/** A row's bars across `room`: each what its numbers need (`hard`), and the rest where notes are close (`comfort`). */
function widthsOf(hard, comfort, room) {
  const total = hard.reduce((a, b) => a + b, 0);
  if (total >= room) return hard.map((n) => (n * room) / total);
  const more = share(comfort, room).map((w, i) => Math.max(0, w - hard[i]));
  const all = more.reduce((a, b) => a + b, 0);
  return hard.map((n, i) => n + (more[i] * (room - total)) / all);
}

/** Whether a bar is in one of the chart's strummed stretches. */
export function isStrummed(spans, bar) {
  const s = spans[lastAtOrBefore(spans, bar.start + 1e-3, (s) => s[0])];
  return !!s && bar.start < s[1] - 1e-3;
}

export class Layout {
  /** `chart` across `width` pixels, at one of `SIZES`; `wide`: a digit's width as a part of its size. */
  constructor(chart, width, size = SIZES.medium, wide = 0.64) {
    this.strings = chart.strings.length;
    this.size = size;
    this.top = size.top + LANE;
    this.bottom = this.top + size.gap * (this.strings - 1);
    // a row with strummed bars is higher, for the rhythm
    const strummed = chart.strummed ?? [];
    const under = chart.palm ? UNDER_PALM : 0;
    this.rhythmY = this.bottom + 11 + under;
    let y = 0;
    const room = Math.max(200, width - LEFT - 2 - PAD);
    // what the bars need, with every note there (Teacher may show fewer)
    const spacing = chart.spacing ?? chart.notes.map((n) => [n.t, n.string, n.token.length]);
    const least = room * 0.12;
    const crowds = chart.bars.map((b) => crowding(spacing, b));
    const comfort = chart.bars.map((b, i) => {
      const inner = (COMFORT * (b.end - b.start)) / crowds[i].closest;
      return Math.max(least, Math.min(inner, room * 0.4));
    });
    // a bar's width for its numbers side by side, drawn at `fit` of their width
    const needs = (i, fit = 1) => {
      const { start, end } = chart.bars[i];
      return Math.max(0, ...crowds[i].gaps.map(([chars, gap]) => ((chars * size.digits * wide * fit + BETWEEN) * (end - start)) / gap));
    };
    const runs = [];
    for (let i = 0; i < comfort.length; i += PER_ROW) {
      const row = comfort.slice(i, i + PER_ROW);
      const hard = row.map((_, j) => Math.max(least, needs(i + j)));
      runs.push(...widthsOf(hard, row, (room * row.length) / PER_ROW));
    }
    const fits = runs.map((w, i) => {
      let fit = 1;
      while (fit > NARROWEST && needs(i, fit) > w + 0.5) fit -= 0.02;
      return fit;
    });
    this.bars = [];
    this.rows = [];
    for (let i = 0; i < runs.length; i += PER_ROW) {
      const row = chart.bars.slice(i, i + PER_ROW);
      let x = LEFT;
      row.forEach((bar, j) => {
        this.bars.push({ ...bar, row: this.rows.length, x, w: runs[i + j], run: runs[i + j], fit: fits[i + j] });
        x += runs[i + j];
      });
      // (a bar's time runs on to the next bar's first beat; a row's last bar has the room for that inside it)
      this.bars.at(-1).w += PAD;
      const rhythm = row.some((b) => isStrummed(strummed, b));
      const h = this.bottom + FOOT + (rhythm ? RHYTHM + under : 0);
      this.rows.push({ first: i, count: row.length, right: x + PAD, y, h });
      y += h;
    }
    this.height = y;
  }

  barIndex(t) {
    return Math.max(0, lastAtOrBefore(this.bars, t, (b) => b.start));
  }

  barAt(t) {
    return this.bars[this.barIndex(t)];
  }

  /** Where `t` is: a bar's first beat is a little in from its line, and its end is at the next bar's first beat, so
   * the play head goes over bar lines at a steady speed. */
  xIn(bar, t) {
    const f = Math.min(1, Math.max(0, (t - bar.start) / (bar.end - bar.start)));
    return bar.x + PAD + f * bar.run;
  }

  /** A play head on its way to `t`, `left` seconds before it gets there: {row, x, near} (near: 0..1), or null while
   * it's still too far off. */
  runIn(t, left) {
    const bar = this.barAt(t);
    const away = (left * bar.run) / (bar.end - bar.start);
    if (left <= 0 || left > RUN_IN.s || away > RUN_IN.px) return null;
    return { row: bar.row, x: this.xIn(bar, t) - away, near: 1 - away / RUN_IN.px };
  }

  /** The chart time at (x, y). */
  timeAt(x, y) {
    const row = this.rows[Math.max(0, lastAtOrBefore(this.rows, y, (r) => r.y))];
    const bars = this.bars.slice(row.first, row.first + row.count);
    const bar = bars[Math.max(0, lastAtOrBefore(bars, x, (b) => b.x + PAD))];
    const f = Math.min(1, Math.max(0, (x - bar.x - PAD) / bar.run));
    return bar.start + f * (bar.end - bar.start);
  }

  stringY(s) {
    return this.top + (this.strings - 1 - s) * this.size.gap;
  }

  /** The stretches of rows a range covers: {row, x, w}. A bar's own ends are its bar lines. */
  spans(a, b) {
    const from = this.barAt(a);
    const to = this.barAt(b - 1e-6);
    const out = [];
    for (let r = from.row; r <= to.row; r++) {
      const x0 = r !== from.row ? LEFT : a <= from.start + 0.01 ? from.x : this.xIn(from, a) - 8;
      const x1 = r !== to.row ? this.rows[r].right : b >= to.end - 0.01 ? to.x + to.w : this.xIn(to, b) - 8;
      out.push({ row: r, x: x0, w: Math.max(4, x1 - x0) });
    }
    return out;
  }
}

export function nearest(times, t) {
  const i = lastAtOrBefore(times, t);
  if (i < 0) return times.length ? times[0] : t;
  if (i + 1 >= times.length) return times[i];
  return t - times[i] <= times[i + 1] - t ? times[i] : times[i + 1];
}

/** Where a loop from `a` starts its turns, by the same rule as the session's (`LeadIn::start`). */
export function leadStart(lead, a, beats, bars) {
  const before = (times, or) => times[lastAtOrBefore(times, a - 0.02 - 1e-9)] ?? a - or;
  const t = { none: a, beat: before(beats, 0.5), bar: before(bars, 2), seconds: a - 1.5 }[lead] ?? a;
  return Math.max(0, t, a - 6);
}
