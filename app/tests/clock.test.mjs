// node --test "tests/*.mjs"
import assert from "node:assert/strict";
import test from "node:test";
import { ClockMap, SongClock } from "../ui/clock.js";
import { LEFT, Layout, SIZES, isStrummed, leadStart, nearest } from "../ui/layout.js";
import { Marks, along, percent } from "../ui/score.js";
import { fretsText, neckBase, shapeWindow } from "../ui/side.js";
import { levelOf, phraseAt, phraseSpan, steps } from "../ui/teacher.js";
import { bendText, neighbours, palmRuns, rhythm, signs, tip, valueWays, valuesIn, waysIn } from "../ui/technique.js";
import { drift, reading } from "../ui/tuner.js";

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
  notes: Array.from({ length: 160 }, (_, i) => ({ t: i / 4, string: i % 6, token: "5" })),
};

test("every time has a place, and the place gives the time back", () => {
  const l = new Layout(chart, 900);
  assert.ok(l.rows.length > 1);
  for (let t = 0; t < 40; t += 0.13) {
    const b = l.barAt(t);
    assert.ok(Math.abs(l.timeAt(l.xIn(b, t), l.rows[b.row].y + 50) - t) < 1e-6, `at ${t}`);
    assert.ok(b.x + b.w <= 900);
  }
});

test("four bars to a row, alike but for the busy ones", () => {
  for (const width of [700, 1270, 1900]) {
    const busy = { ...chart, bars: chart.bars.slice(0, 18), spacing: [...Array(16)].map((_, i) => [2 + i / 8, 1, 1]) };
    const l = new Layout(busy, width);
    assert.deepEqual(l.rows.map((r) => r.count), [4, 4, 4, 4, 2]);
    const [a, b, c] = l.bars.map((x) => x.run);
    assert.ok(b > a && Math.abs(a - c) < 1e-9);
    assert.ok(l.rows.slice(0, 4).every((r) => Math.abs(r.right - (width - 2)) < 1e-6));
    assert.ok(Math.abs(l.bars[16].run - l.bars[8].run) < 1e-6, "a short last row isn't pulled out");
  }
});

test("a busy bar has the room its numbers need, and one that's still too full has them narrowed alike", () => {
  const bars = Array.from({ length: 100 }, (_, i) => ({ start: i * 2, end: i * 2 + 2, number: i + 1 }));
  const fast = (from, count, step) => Array.from({ length: count }, (_, i) => [from + i * step, 1, 2]);
  const at = (spacing) => new Layout({ strings: [..."EADGBe"], bars, notes: [], spacing }, 1184);
  // 16th notes of two digits in every bar
  assert.ok(at(fast(0, 1600, 0.125)).bars.every((b) => b.fit === 1));
  // one bar twice as fast takes room from its row
  const one = at([...fast(0, 16, 0.125), ...fast(2, 32, 0.0625), ...fast(4, 32, 0.25)]);
  assert.ok(one.bars[1].fit === 1 && one.bars[1].run > one.bars[3].run * 1.5);
  // a whole row of those is too much
  const wild = at([...fast(0, 128, 0.0625), ...fast(8, 760, 0.25)]);
  assert.ok(wild.bars.slice(0, 4).every((b) => b.fit < 0.8) && wild.bars.slice(4).every((b) => b.fit === 1));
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
    assert.ok(l.stringY(0) < l.rows[0].h && l.stringY(5) === l.top);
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

test("Teacher's steps: the one going on, the ones done, and the ones folded", () => {
  const goal = { notes: true, speed: true, next: true, top: 100 };
  const at = { looping: true, level: { full: 0.75, says: "9/12" }, start: 70, speed: 70, step: "notes", opened: new Set() };
  const look = (goal, at) => Object.values(steps(goal, at)).map((s) => [s.now ? "now" : s.done ? "done" : "", s.controls, s.says]);
  assert.deepEqual(look(goal, at), [["now", false, "9/12"], ["", false, "70% → 100%"], ["", false, ""]]);
  // setting up: every control, and no words twice
  assert.deepEqual(look(goal, { ...at, looping: false }), [["", true, ""], ["", true, ""], ["", false, ""]]);
  const full = { ...at, level: { full: 1, says: "12/12" }, step: "speed", speed: 85 };
  assert.deepEqual(look(goal, full), [["done", true, "12/12"], ["now", false, "85%"], ["", false, ""]]);
  assert.equal(steps(goal, full).speed.full, 0.5);
  assert.deepEqual(look({ ...goal, next: false }, { ...full, speed: 100, step: null })[1], ["done", true, "100%"]);
  // one opened by hand, and one that's off
  assert.equal(steps(goal, { ...at, opened: new Set(["speed"]) }).speed.controls, true);
  assert.equal(steps({ ...goal, notes: false }, full).notes.done, false);
});

test("Teacher finds the phrase being played, and adds up a loop's levels", () => {
  const phrases = [{ level: 3 }, { level: 0 }, { level: 6 }];
  assert.deepEqual(levelOf(phrases, [12, 0, 12], [0, 0]), { full: 0.25, says: "3/12" });
  assert.deepEqual(levelOf(phrases, [12, 0, 12], [0, 2]), { full: 0.375, says: "38%" });
  assert.deepEqual(levelOf(phrases, [12, 0, 12], [1, 1]), { full: 1, says: "" });
  const chart = { length: 30, phrases: [[-1, 2], [10, 0], [20, 4]] };
  assert.deepEqual([-5, 0, 10, 29].map((t) => phraseAt(chart.phrases, t)), [0, 0, 1, 2]);
  assert.deepEqual(phraseSpan(chart, 0), [0, 10]);
  assert.deepEqual(phraseSpan(chart, 2), [20, 30]);
});

test("bars stay where they are when a level has fewer notes", () => {
  const bars = [0, 1, 2].map((i) => ({ start: i * 2, end: i * 2 + 2, number: i + 1 }));
  const times = Array.from({ length: 24 }, (_, i) => i / 4);
  const chart = { strings: ["E", "A"], bars, notes: times.map((t) => ({ t })), spacing: times.map((t) => [t, 0, 1]) };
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
  assert.ok(drift(reading(45.1, E)) > 0 && drift(reading(38.1, E)) < 0);
});

const plain = (t, string, fret, tech, more) => ({ t, string, token: String(fret), fret, sustain: 0, ...(tech && { tech }), ...more });

test("a note's tooltip says how it's played, and a bend is written as tab does", () => {
  assert.equal(tip(plain(0, 0, 3)), null);
  const n = plain(0, 0, 5, ["slide", "vibrato"], { to: 7 });
  assert.equal(tip(n), "Slide: Keep pressing as you slide to fret 7\nVibrato: Rock the string up and down a little as it rings");
  assert.match(tip(plain(0, 0, 5, ["bend"], { bend: 1 })), /until it sounds 1 fret higher/);
  assert.deepEqual([0.5, 1, 2, 3, 4, undefined].map(bendText), ["¼", "½", "full", "1½", "2", ""]);
});

test("palm mutes run on until a note without one, and strings struck together count once", () => {
  const notes = [
    ...[0, 0.5, 1].flatMap((t) => [plain(t, 0, 0, ["palm"]), plain(t, 1, 2, ["palm"])]),
    plain(1.5, 2, 5, ["hammer"]),
    plain(2, 0, 0, ["palm"]),
  ];
  assert.deepEqual(palmRuns(notes), [[0, 1], [2, 2]]);
  assert.deepEqual(waysIn(notes, 0, 2), [["palm", 3], ["hammer", 1]]);
});

test("rows with strummed bars are higher, and a beat's short values share a beam", () => {
  const bars = Array.from({ length: 8 }, (_, i) => ({ start: i * 2, end: i * 2 + 2, number: i + 1 }));
  const l = new Layout({ strings: [..."EADGBe"], bars, notes: [], strummed: [[10, 12]], palm: true }, 1184);
  assert.ok(l.rows[1].h > l.rows[0].h && l.rows[1].y === l.rows[0].h);
  assert.deepEqual(bars.map((b) => isStrummed([[10, 12]], b)).indexOf(true), 5);
  const values = [0, 0.25, 0.5, 1].map((t, k) => ({ t: 10 + t, beat: 20 + [0, 0, 1, 2][k], flags: [1, 1, 1, 0][k] }));
  const items = rhythm({ layout: l, i: 5, values });
  const beams = items.filter(([, a]) => a.class === "beam");
  assert.equal(beams.length, 1);
  assert.equal(beams[0][1].d.match(/M/g).length, 1);
});

test("a sign that reaches back joins the two notes on its string", () => {
  const bars = [{ start: 0, end: 2, number: 1 }];
  const notes = [plain(0, 4, 5), plain(0.25, 3, 5), plain(0.5, 4, 7, ["hammer"])];
  const layout = new Layout({ strings: [..."EADGBe"], bars, notes }, 1184);
  const x = notes.map((n) => layout.xIn(layout.bars[0], n.t));
  const [sign, ...rest] = signs({ layout, notes, i: 0, ks: [0, 1, 2], x, half: [5, 5, 5], near: neighbours(notes), runs: [] });
  assert.equal(rest.length, 0);
  assert.equal(Number(sign.items[0][1].d.match(/^M([\d.]+)/)[1]), Math.round((x[0] + 3) * 10) / 10);
  assert.equal(sign.items[1][2], "H");
});

test("a rhythm sign is named, what's special about it first", () => {
  assert.deepEqual(valueWays({ flags: 1 }), ["eighth"]);
  assert.deepEqual(valueWays({ flags: 0, dot: true, tied: true }), ["tie", "dotted", "quarter"]);
  assert.deepEqual(valueWays({ flags: 1, triplet: true }), ["triplet"]);
  assert.deepEqual(valueWays({ flags: 0, rest: true }), ["rest"]);
  const rhythm = [{ t: 1, flags: 2 }, { t: 2, flags: 1 }, { t: 3, flags: 0 }, { t: 3.5, flags: 1, rest: true }];
  assert.deepEqual(valuesIn({ rhythm, strummed: [[2, 4]] }, 0, 4), ["quarter", "eighth", "rest"]);
});
