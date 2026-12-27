// node --test "tests/*.mjs"
import assert from "node:assert/strict";
import test from "node:test";
import { ClockMap, SongClock } from "../ui/clock.js";
import { Layout, nearest } from "../ui/layout.js";

const up = (ms, t, more = {}) => ({ ns: ms * 1e6, t, rate: 1, jump: 0, ...more });

test("the quickest answer sets the clock", () => {
  const m = new ClockMap();
  m.add(100, 140, 5e9); // 40 ms there and back
  m.add(200, 201, 5.1e9 + 0.5e6);
  assert.equal(m.errorMs, 0.5);
  assert.equal(Math.round(m.ns(200.5)), Math.round(5.1e9 + 0.5e6));
});

test("the play head is smooth when updates are early, late and a little off", () => {
  const c = new SongClock();
  c.update(up(0, 0));
  let last = 0;
  for (let ms = 1; ms < 5000; ms++) {
    if (ms % 50 === 0) c.update(up(ms, ms / 1000 + (ms % 100 ? 0.004 : -0.004)));
    const t = c.at(ms * 1e6);
    assert.ok(t >= last && t - last < 0.003, `at ${ms}: ${last} to ${t}`);
    assert.ok(Math.abs(t - ms / 1000) < 0.005);
    last = t;
  }
});

test("a jump back is shown at once, and a pause holds", () => {
  const c = new SongClock();
  c.update(up(0, 8));
  assert.equal(c.at(500e6), 8.5);
  c.update(up(510, 2.5, { jump: 1 }));
  assert.ok(Math.abs(c.at(520e6) - 2.51) < 1e-9);
  c.update(up(600, 2.58, { jump: 1, rate: 0 }));
  assert.equal(c.at(900e6), 2.58);
});

const chart = {
  strings: ["E", "A", "D", "G", "B", "e"],
  bars: Array.from({ length: 20 }, (_, i) => ({ start: i * 2, end: i * 2 + 2, number: i + 1 })),
  notes: Array.from({ length: 160 }, (_, i) => ({ t: i / 4, string: i % 6 })),
};

test("every time has a place, and the place gives the time back", () => {
  const l = new Layout(chart, 900);
  assert.ok(l.rows.length > 1);
  for (let t = 0; t < 40; t += 0.13) {
    const b = l.barAt(t);
    assert.ok(Math.abs(l.timeAt(l.xIn(b, t), b.row * l.rowH + 50) - t) < 1e-6, `at ${t}`);
    assert.ok(b.x + b.w <= 900);
  }
});

test("a loop over rows covers each of them", () => {
  const l = new Layout(chart, 900);
  const spans = l.spans(1, 39);
  assert.equal(spans.length, l.rows.length);
  assert.ok(spans.every((s) => s.w > 0));
  assert.equal(nearest([0, 1, 2], 1.4), 1);
});
