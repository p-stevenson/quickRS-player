// Bars packed into rows, and time to place and back. No page in here (tests/clock.test.mjs).

export const GAP = 20; // between strings
export const TOP = 46; // over the top string: section, chord names, bar numbers
export const FOOT = 26;
export const LEFT = 34; // the string names
const PAD = 14; // inside a bar's ends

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

export class Layout {
  /** `chart` across `width` pixels. */
  constructor(chart, width) {
    this.strings = chart.strings.length;
    this.rowH = TOP + GAP * (this.strings - 1) + FOOT;
    const room = Math.max(200, width - LEFT - 8);
    const times = chart.notes.map((n) => n.t);
    // each bar is as wide as its closest two notes need
    const need = chart.bars.map((b) => {
      let k = lastAtOrBefore(times, b.start - 1e-6) + 1;
      let closest = Infinity;
      for (; k + 1 < times.length && times[k + 1] < b.end; k++) {
        const gap = times[k + 1] - times[k];
        if (gap > 0.02) closest = Math.min(closest, gap);
      }
      const inner = closest === Infinity ? 60 : (26 * (b.end - b.start)) / closest;
      return Math.min(room, Math.max(110, Math.min(inner, 720) + 2 * PAD));
    });
    this.bars = [];
    this.rows = [];
    let i = 0;
    while (i < need.length) {
      let n = 1;
      let sum = need[i];
      while (i + n < need.length && sum + need[i + n] <= room) sum += need[i + n++];
      // the last row isn't pulled out to the full width
      const k = i + n === need.length ? Math.min(room / sum, 1.3) : room / sum;
      let x = LEFT;
      for (let j = i; j < i + n; j++) {
        this.bars.push({ ...chart.bars[j], row: this.rows.length, x, w: need[j] * k });
        x += need[j] * k;
      }
      this.rows.push({ first: i, count: n, right: x });
      i += n;
    }
    this.height = this.rows.length * this.rowH;
  }

  barAt(t) {
    return this.bars[Math.max(0, lastAtOrBefore(this.bars, t, (b) => b.start))];
  }

  xIn(bar, t) {
    const f = Math.min(1, Math.max(0, (t - bar.start) / (bar.end - bar.start)));
    return bar.x + PAD + f * (bar.w - 2 * PAD);
  }

  /** The chart time at (x, y). */
  timeAt(x, y) {
    const row = this.rows[Math.min(this.rows.length - 1, Math.max(0, Math.floor(y / this.rowH)))];
    const bars = this.bars.slice(row.first, row.first + row.count);
    const bar = bars[Math.max(0, lastAtOrBefore(bars, x, (b) => b.x))];
    const f = Math.min(1, Math.max(0, (x - bar.x - PAD) / (bar.w - 2 * PAD)));
    return bar.start + f * (bar.end - bar.start);
  }

  stringY(s) {
    return TOP + (this.strings - 1 - s) * GAP;
  }

  /** The stretches of rows a range covers: {row, x, w}. */
  spans(a, b) {
    const from = this.barAt(a);
    const to = this.barAt(b - 1e-6);
    const out = [];
    for (let r = from.row; r <= to.row; r++) {
      const x0 = r === from.row ? this.xIn(from, a) - 8 : LEFT;
      const x1 = r === to.row ? this.xIn(to, b) : this.rows[r].right;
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
