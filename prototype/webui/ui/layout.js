// Four bars to a row, and time to place and back. No page in here (tests/clock.test.mjs).

/** The tab sizes, in whole pixels so every string is drawn alike: between strings, over the top string (bar number, chord and section names), and the digits. */
export const SIZES = {
  small: { gap: 13, top: 32, digits: 12, name: 14 },
  medium: { gap: 17, top: 36, digits: 15, name: 16 },
  large: { gap: 20, top: 42, digits: 18.5, name: 18 },
};
const LANE = 12; // more over the top string, for the signs that go there (accents, bends, vibrato)
const FOOT = 30; // under the bottom string, the space between rows included; there's room in it for palm mutes
const RHYTHM = 18; // more under that for a strummed part's rhythm, and more again where that goes under palm mutes
const UNDER_PALM = 13;
export const LEFT = 26; // the string names
const PAD = 16; // from a bar line to its first beat
const PER_ROW = 4;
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

/** How wide each of a bar's notes may be drawn, 1 being its own width, so that none covers the next on its string.
 * `notes`: {x, string, w}, in order. */
export function squeeze(notes) {
  const out = notes.map(() => 1);
  const last = {};
  notes.forEach((n, i) => {
    const p = last[n.string];
    if (p !== undefined && n.x > notes[p].x) {
      const fit = Math.max(0.45, (n.x - notes[p].x - 3) / ((n.w + notes[p].w) / 2));
      out[i] = Math.min(out[i], fit);
      out[p] = Math.min(out[p], fit);
    }
    last[n.string] = i;
  });
  return out;
}

/** Whether a bar is in one of the chart's strummed stretches. */
export function isStrummed(spans, bar) {
  const s = spans[lastAtOrBefore(spans, bar.start + 1e-3, (s) => s[0])];
  return !!s && bar.start < s[1] - 1e-3;
}

export class Layout {
  /** `chart` across `width` pixels, at one of `SIZES`. */
  constructor(chart, width, size = SIZES.medium) {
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
    // what each bar's closest two notes need, with every note there (Teacher may show fewer)
    const times = chart.spacing ?? chart.notes.map((n) => n.t);
    const need = chart.bars.map((b) => {
      let k = lastAtOrBefore(times, b.start - 1e-6) + 1;
      let closest = Infinity;
      for (; k + 1 < times.length && times[k + 1] < b.end; k++) {
        const gap = times[k + 1] - times[k];
        if (gap > 0.02) closest = Math.min(closest, gap);
      }
      const inner = closest === Infinity ? 0 : (size.digits * 2.3 * (b.end - b.start)) / closest;
      return Math.max(room * 0.12, Math.min(inner, room * 0.4));
    });
    this.bars = [];
    this.rows = [];
    for (let i = 0; i < need.length; i += PER_ROW) {
      const row = chart.bars.slice(i, i + PER_ROW);
      const widths = share(need.slice(i, i + PER_ROW), (room * row.length) / PER_ROW);
      let x = LEFT;
      row.forEach((bar, j) => {
        this.bars.push({ ...bar, row: this.rows.length, x, w: widths[j], run: widths[j] });
        x += widths[j];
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
