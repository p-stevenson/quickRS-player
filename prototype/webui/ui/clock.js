// Where the song is, from what the session sends. No page in here, so it's tested on its own (tests/clock.test.mjs).

/** The page's clock (performance.now, ms) against the engine's (ns): from the quickest of the questions asked. */
export class ClockMap {
  constructor() {
    this.offset = 0;
    this.asked = [];
  }

  /** The engine said `ns`, between the page's `sent` and `got`. */
  add(sent, got, ns) {
    this.asked.push({ trip: got - sent, offset: ns - ((sent + got) / 2) * 1e6, at: got });
    this.asked = this.asked.filter((a) => got - a.at < 60_000);
    this.best = this.asked.reduce((m, a) => (a.trip < m.trip ? a : m));
    this.offset = this.best.offset;
  }

  /** How far out it can be: half the quickest answer's trip. */
  get errorMs() {
    return this.best ? this.best.trip / 2 : Infinity;
  }

  ns(ms) {
    return ms * 1e6 + this.offset;
  }
}

/** A difference from the engine bigger than this is taken at once (s); a smaller one is eased out. */
const TAKE = 0.06;
/** How much of a small difference each update takes off. */
const EASE = 0.15;

/** The song's time between updates. It's carried on from the last one at the song's rate, so the play head moves by
 *  the screen's own frames and not by when messages arrive. */
export class SongClock {
  constructor() {
    this.base = null;
    this.last = -Infinity;
  }

  update(u) {
    const b = this.base;
    let t = u.t;
    if (b && b.jump === u.jump && b.rate === u.rate && u.rate > 0) {
      const mine = this.raw(u.ns);
      const off = u.t - mine;
      if (Math.abs(off) < TAKE) t = mine + off * EASE;
      else this.last = -Infinity;
    } else {
      this.last = -Infinity;
    }
    this.base = { ns: u.ns, t, rate: u.rate, jump: u.jump };
  }

  raw(ns) {
    const b = this.base;
    return b.t + (ns - b.ns) * 1e-9 * b.rate;
  }

  /** The time to show at `ns`: never backwards while the song plays on. */
  at(ns) {
    if (!this.base) return 0;
    if (this.base.rate === 0) return this.base.t;
    this.last = Math.max(this.last, this.raw(ns));
    return this.last;
  }

  get moving() {
    return !!this.base && this.base.rate > 0;
  }

  get jump() {
    return this.base ? this.base.jump : 0;
  }
}
