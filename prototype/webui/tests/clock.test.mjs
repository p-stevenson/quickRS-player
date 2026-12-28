// node --test "tests/*.mjs"
import assert from "node:assert/strict";
import test from "node:test";
import { ClockMap, SongClock } from "../ui/clock.js";
import { LEFT, Layout, SIZES, leadStart, nearest } from "../ui/layout.js";
import { Marks, along, percent } from "../ui/score.js";
import { fretsText, neckBase, shapeWindow } from "../ui/side.js";
import { nextWords, phraseAt, phraseSpan } from "../ui/teacher.js";
import { advice, drift, reading } from "../ui/tuner.js";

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

test("whole bars are marked from bar line to bar line, at every size", () => {
  for (const size of Object.values(SIZES)) {
    const l = new Layout(chart, 1400, size);
    const [first] = l.spans(0, 2);
    assert.equal(first.x, LEFT);
    assert.ok(Math.abs(first.w - l.bars[0].w) < 1e-9);
    assert.ok(l.stringY(0) < l.rowH && l.stringY(5) === l.top);
  }
});

test("the lead-in line starts where the session starts a turn", () => {
  const beats = Array.from({ length: 40 }, (_, i) => i / 2);
  const bars = Array.from({ length: 10 }, (_, i) => i * 2);
  const from = (lead, a) => leadStart(lead, a, beats, bars);
  assert.deepEqual(["none", "beat", "bar", "seconds"].map((l) => from(l, 8)), [8, 7.5, 6, 6.5]);
  assert.equal(from("bar", 9), 8);
  assert.equal(from("seconds", 1), 0);
});

test("shapes and the neck show every fret held", () => {
  assert.deepEqual(shapeWindow([0, 2, 2, 1, 0, 0]), { first: 1, rows: 4 });
  assert.deepEqual(shapeWindow([-1, 7, 9, 9, 9, 7]), { first: 7, rows: 4 });
  assert.deepEqual(shapeWindow([3, -1, 0, 0, 8, -1]), { first: 3, rows: 6 });
  assert.equal(fretsText({ frets: [-1, 7, 9, 9, 8, 7] }), "x79987");
  assert.equal(fretsText({ frets: [-1, 10, 12, 12, 0, 0] }), "x 10 12 12 0 0");
  assert.equal(neckBase(0, [0, 12, 3]), 0);
  const base = neckBase(0, [15, 17]);
  assert.ok(base < 15 && base + 12 >= 17);
  assert.equal(neckBase(base, [14]), base); // (it stays put while the frets are on it)
  assert.ok(neckBase(base, [24]) + 12 >= 24);
});

test("the play head goes over bar lines at a steady speed, and a second one comes into each row", () => {
  const l = new Layout(chart, 900);
  const speed = l.bars[0].run / 2;
  for (let i = 0; i + 1 < l.bars.length; i++) {
    const [a, b] = [l.bars[i], l.bars[i + 1]];
    if (a.row === b.row) {
      const [before, after] = [l.xIn(a, a.end - 0.01), l.xIn(b, b.start + 0.01)];
      assert.ok(after - before > 0 && after - before < speed * 0.03, `bar ${i}: ${before} to ${after}`);
    } else {
      assert.ok(Math.abs(l.xIn(a, a.end) - l.rows[a.row].right) < 1e-6);
      const near = l.runIn(b.start, 0.01);
      assert.equal(near.row, b.row);
      assert.ok(near.x < l.xIn(b, b.start) && near.x > l.xIn(b, b.start) - speed * 0.03);
      assert.equal(l.runIn(b.start, 1.5), null);
    }
  }
});

test("a chord's notes share their mark, and a mark taken back is gone", () => {
  const el = () => {
    const names = new Set();
    return { names, classList: { add: (c) => names.add(c), remove: (c) => names.delete(c) } };
  };
  const els = [el(), el(), el()];
  const m = new Marks();
  m.open([{ group: 0 }, { group: 0 }, { group: 1 }]);
  m.take([[0, 1], [1, 4]], els);
  assert.deepEqual(els.map((e) => [...e.names]), [["hit"], ["hit"], ["missed"]]);
  const again = [el(), el(), el()];
  m.redraw(again);
  assert.deepEqual(again.map((e) => [...e.names]), [["hit"], ["hit"], ["missed"]]);
  m.take([[0, 0], [1, 2]], again);
  assert.deepEqual(again.map((e) => [...e.names]), [[], [], ["off"]]);
});

test("the meter goes by decibels, and no score is a dash", () => {
  assert.deepEqual([along(0), along(1), along(0.001)].map((v) => Math.round(v * 100)), [0, 100, 0]);
  assert.equal(Math.round(along(0.0316) * 100), 50);
  assert.deepEqual([percent(null), percent(0.876)], ["–", "88%"]);
});

test("Teacher says what moves a phrase, and finds the one being played", () => {
  const p = { level: 3, shown: 3, next: "clean" };
  const how = { speed: 1, looping: false, byNote: false, goal: { target: 85, notes: true } };
  assert.equal(nextWords({ ...p, next: "top" }, { ...how, goal: { target: 85, notes: false } }), "Every note shows");
  assert.equal(nextWords(p, how), "85% adds notes");
  assert.match(nextWords(p, { ...how, speed: 0.8 }), /Below 85% speed/);
  assert.match(nextWords(p, { ...how, byNote: true }), /note by note/);
  assert.match(nextWords({ ...p, shown: 1 }, how), /^Level 3 from its next turn/);
  assert.equal(nextWords({ ...p, next: "locked" }, { ...how, byNote: true }), "Locked: it stays at this level");
  const chart = { length: 30, phrases: [[-1, 2], [10, 0], [20, 4]] };
  assert.deepEqual([-5, 0, 10, 29].map((t) => phraseAt(chart.phrases, t)), [0, 0, 1, 2]);
  assert.deepEqual(phraseSpan(chart, 0), [0, 10]);
  assert.deepEqual(phraseSpan(chart, 2), [20, 30]);
});

test("bars stay where they are when a level has fewer notes", () => {
  const bars = [0, 1, 2].map((i) => ({ start: i * 2, end: i * 2 + 2, number: i + 1 }));
  const times = Array.from({ length: 24 }, (_, i) => i / 4);
  const chart = { strings: ["E", "A"], bars, notes: times.map((t) => ({ t })), spacing: times };
  const full = new Layout(chart, 600);
  const easy = new Layout({ ...chart, notes: chart.notes.filter((_, i) => i % 8 === 0) }, 600);
  assert.deepEqual(easy.bars, full.bars);
});

test("the tuner finds the string and says which way to turn it", () => {
  const E = [40, 45, 50, 55, 59, 64];
  const near = (midi, only) => {
    const r = reading(midi, E, only);
    return [r.string, Math.round(r.cents), r.semis];
  };
  assert.deepEqual(near(45.04), [1, 4, 0]);
  assert.deepEqual(near(39.88), [0, -12, 0]);
  assert.deepEqual(near(38.1), [0, 10, -2]); // (still in Drop D)
  assert.deepEqual(near(52), [0, 0, 0]); // (the low E's 12th fret harmonic, not the D string two semitones off)
  assert.deepEqual(near(70), [null, 0, 0]);
  assert.deepEqual(near(36, 0), [0, 0, -4]);
  assert.equal(advice(reading(45.02, E), true), "In tune");
  assert.equal(advice(reading(44.9, E), false), "Tune up");
  assert.equal(advice(reading(47, E), false), "2 semitones sharp");
  assert.ok(drift(reading(45.1, E)) > 0 && drift(reading(38.1, E)) < 0);
});
