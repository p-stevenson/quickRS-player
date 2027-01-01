import assert from "node:assert/strict";
import { test } from "node:test";

globalThis.FRET_FOOD_THEME = { muted: "#b4bccb", acc: "#88c0d0", hit: "#a8c98a", late: "#f0cd80", bad: "#f0959e" };
const { choose, createQuickrsAdapter, known } = await import("../ui/fretfood/src/input/quickrs.js");
const { createPort } = await import("../ui/fretfood/src/input/port.js");
const { hex, lab, room } = await import("../ui/fretfood/src/art/tint.js");

const fit = (name, score = 2, whole = 1) => ({ name, score, whole });

test("the shapes go out as pitches", () => {
  assert.deepEqual(known().find((s) => s.name === "C"), { name: "C", midis: [48, 52, 55, 60, 64] });
  assert.equal(known().length, 28);
});

test("a wanted shape is taken only when it fits about as well", () => {
  assert.equal(choose([fit("A"), fit("Asus2", 1.9)], ["Asus2"]).chord, "Asus2");
  assert.equal(choose([fit("A"), fit("Asus2", 1.2)], ["Asus2"]).chord, "A");
  assert.equal(choose([fit("F"), fit("F+")], ["F+"]).chord, "F+", "either F");
  assert.equal(choose([], ["C"]), null);
});

test("what a strum means to the counter", () => {
  let now = 0;
  let input = "on";
  const asked = [];
  const port = createPort("detector");
  const ear = createQuickrsAdapter(port, { listen: (s) => asked.push(s?.length ?? null), input: () => input }, () => now);
  const got = [];
  port.on("strum", (e) => got.push(e.chord));
  ear.start();
  assert.ok(port.ready);
  const strum = (name, after = 1000) => {
    now += after;
    ear.heard({ fits: name ? [fit(name)] : [], heard: [48] });
  };
  port.setCandidates(["C"]);
  strum("C");
  port.setCandidates(["Am"]);
  strum("C"); // still held
  strum(null); // not a chord
  strum("G"); // nobody wants it
  strum("Am", 100); // too quick after the G
  strum("Am");
  port.setCandidates(["Am", "C"]);
  strum("Am"); // wanted again
  assert.deepEqual(got, ["C", "Am", "Am"]);
  ear.stop();
  strum("C");
  assert.equal(got.length, 3);
  assert.deepEqual(asked, [28, null]);
});

test("a tinted wall keeps its lightness and takes the preset's hue", () => {
  assert.equal(hex(lab("#764c38")), "#764c38");
  const [was, is] = [lab("#764c38"), lab(room("#764c38"))];
  assert.ok(Math.abs(was[0] - is[0]) < 0.01);
  assert.ok(is[2] < was[2] / 3, "less brown");
});
