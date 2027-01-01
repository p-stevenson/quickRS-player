// The page: it draws the tab and the play head and sends commands. Loops, the song's end and the slowed version are
// the session's (src/session.rs).
import { ClockMap, SongClock } from "./clock.js";
import { FretFood } from "./food.js";
import { length, mainPart, remember, setSongs, showHome, startHome } from "./home.js";
import { LEFT, Layout, SIZES, isStrummed, lastAtOrBefore, leadStart, nearest } from "./layout.js";
import { keep, kept, look, lookMenu, showLook } from "./look.js";
import { Marks, showLevel, showScore } from "./score.js";
import { diagram, fretsText, neck, neckBase, svg } from "./side.js";
import { TechniquePanel, draw, neighbours, palmRuns, rhythm, signs, tip } from "./technique.js";
import { TeacherPanel, phraseAt, phraseSpan } from "./teacher.js";
import { Tuner } from "./tuner.js";

const { invoke, Channel } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);

const map = new ClockMap();
const song = new SongClock();
let chart = null;
let layout = null;
let state = { playing: false, buffering: false, speed: 1, start: 1, range: null, stretch: null };
let current = null; // the open song: its row in the list, and the part
let noteEls = [];
const marks = new Marks();
const teacher = new TeacherPanel($, {
  loop: (i) => loopOver(phraseSpan(chart, i)),
  change: (goal) => send("teach", { ask: { what: "goal", goal } }),
  start: (percent) => setSpeed(percent),
});
const technique = new TechniquePanel($);
const tuner = new Tuner($);
const food = new FretFood($("food"), {
  listen: (chords) => send("listen_chords", { chords }),
  input: () => playing?.input,
  fullScreen: () => send("full_screen"),
});
let taught = null; // Teacher's levels as last sent (they can come before the chart they're of)
let playing = null; // what the session last said of the guitar

function say(text) {
  $("notice").textContent = text;
  $("notice").hidden = false;
  clearTimeout(say.timer);
  say.timer = setTimeout(() => ($("notice").hidden = true), 6000);
}

/** A command to the session; what goes wrong is shown. */
async function ask(name, args) {
  try {
    return await invoke(name, args);
  } catch (e) {
    say(String(e));
    throw e;
  }
}
const send = (name, args) => void ask(name, args).catch(() => {});

// -- the tab -------------------------------------------------------------------------------------------------------

const ruler = document.createElement("canvas").getContext("2d");
function widthOf(text, font) {
  ruler.font = font;
  return ruler.measureText(text).width;
}

/** Where to put a text's baseline so that its letters, as high as `like`, are centred on `y`: on a whole screen pixel,
 * as the browser would round it anyway, and not always the same way. */
function centred(like, weight, px, family, y) {
  // (measured large, since the measures come in whole pixels)
  ruler.font = `${weight} 1000px ${family}`;
  const high = (ruler.measureText(like).actualBoundingBoxAscent * px) / 1000;
  const dots = window.devicePixelRatio || 1;
  return Math.round((y + high / 2) * dots) / dots;
}

/** What's written over a bar: its number, the chords where they come (pushed right rather than over one another),
 * and a section's name after them, or before them when it wouldn't fit. */
function barWords(bar, chords, section) {
  const nameFont = `650 ${layout.size.name}px "Inter"`;
  const number = { text: bar.number > 0 ? String(bar.number) : "", x: bar.x + 8, class: "number" };
  const start = number.x + (number.text ? widthOf(number.text, '12.5px "JetBrains Mono"') + 7 : 0);
  const end = bar.x + bar.w;
  const flow = (x) => {
    const out = [];
    for (const c of chords) {
      const at = Math.max(x, layout.xIn(bar, c.t) - 6);
      const w = widthOf(c.name, nameFont);
      if (out.length && at + w > end) break;
      out.push({ text: c.name, x: at, class: "chord", "font-size": layout.size.name });
      x = at + w + 9;
    }
    return [out, x];
  };
  let [words, x] = flow(start);
  if (section) {
    const w = widthOf(section, '500 13px "Inter"') + 9;
    if (x + w > end && chords.length) {
      words = flow(start + w)[0];
      x = start;
    }
    words.push({ text: section, x, class: "section" });
  }
  return [number, ...words];
}

/** What each bar holds: its words (a chord again only where it changes or a row starts), and its notes by index. */
function barContents() {
  const over = layout.bars.map(() => ({ chords: [], section: "", notes: [] }));
  for (const s of chart.sections) over[layout.barIndex(s.t + 1e-3)].section = s.name;
  let named = { name: "", row: -1 };
  for (const c of chart.chords) {
    const i = layout.barIndex(c.t + 1e-3);
    const row = layout.bars[i].row;
    if (c.name === named.name && row === named.row) continue;
    named = { name: c.name, row };
    over[i].chords.push(c);
  }
  chart.notes.forEach((n, k) => over[layout.barIndex(n.t)].notes.push(k));
  return over;
}

let barEls = [];
let digitY = [];
let filled = []; // what's drawn in each bar: {key, els}
/** The notes and names in their bars; only the bars that hold something else than they did are drawn again. */
function fillBars() {
  const { size } = layout;
  const all = chart.notes;
  noteEls = new Array(all.length);
  const digitFont = `650 ${layout.size.digits}px ${getComputedStyle($("rows")).getPropertyValue("--tab-font")}`;
  const widths = {};
  const digitsWide = (token) => (widths[token] ??= widthOf(token.replace(/\d/g, "0"), digitFont));
  const contents = barContents();
  const values = layout.bars.map(() => []);
  chart.rhythm.forEach((v, k) => values[layout.barIndex(v.t)].push(k));
  // where every number goes and how wide it is, since a sign can reach for a note in another bar
  const x = all.map((n) => layout.xIn(layout.barAt(n.t), n.t));
  const wide = all.map((n) => digitsWide(n.token));
  const half = [];
  contents.forEach(({ notes }, i) => notes.forEach((k) => (half[k] = (wide[k] * layout.bars[i].fit) / 2)));
  const near = neighbours(all);
  const runs = palmRuns(all);
  contents.forEach(({ chords, section, notes }, i) => {
    const bar = layout.bars[i];
    const how = signs({ layout, notes: all, i, ks: notes, x, half, near, runs });
    const under = isStrummed(chart.strummed, bar)
      ? rhythm({ layout, i, values: values[i].map((k) => chart.rhythm[k]), before: chart.rhythm[values[i][0] - 1] })
      : [];
    const key = JSON.stringify([chords, section, notes.map((k) => [all[k].t, all[k].string, all[k].token]), how, under]);
    if (filled[i]?.key !== key) {
      barEls[i].replaceChildren();
      for (const { text, ...at } of barWords(bar, chords, section)) {
        const word = svg(barEls[i], "text", { ...at, y: size.name + 3 }, text);
        if (text === section && at.class === "section") {
          word.dataset.bar = i;
          svg(word, "title", {}, `Loop ${section}, or stop`);
        }
      }
      const drawn = notes.map((k) => {
        const at = { x: x[k], y: digitY[all[k].string], "font-size": layout.size.digits };
        if (bar.fit < 1) Object.assign(at, { textLength: 2 * half[k], lengthAdjust: "spacingAndGlyphs" });
        return [at, all[k]];
      });
      // (every gap in the strings before any number, so that none cuts into the number next to it)
      for (const [at, n] of drawn) svg(barEls[i], "text", { ...at, class: "bg", "aria-hidden": "true" }, n.token);
      for (const s of how) draw(barEls[i], "signs", s.items, s.tip);
      if (under.length) draw(barEls[i], "rhythm", under);
      const els = drawn.map(([at, n]) => {
        const e = svg(barEls[i], "text", at, n.token);
        if (tip(n)) svg(e, "title", {}, tip(n));
        return e;
      });
      filled[i] = { key, els };
    }
    notes.forEach((k, j) => (noteEls[k] = filled[i].els[j]));
  });
}

/** The same part with other levels: nothing moves, some bars have more notes or fewer. */
function retab(tab) {
  if (!chart || tab.id <= chart.id) return;
  Object.assign(chart, tab);
  marks.open(chart.notes);
  if (!layout) return;
  for (const e of noteEls) e.removeAttribute("class");
  fillBars();
  lit = { from: 0, to: 0 };
  held = null;
  $("skip").disabled = true;
  Object.assign(side, { shape: null, group: null });
  technique.again();
}

function drawTab() {
  const width = $("tab").clientWidth;
  if (!chart || !width) return;
  const family = getComputedStyle($("rows")).getPropertyValue("--tab-font");
  layout = new Layout(chart, width, SIZES[look.size], widthOf("0", `650 100px ${family}`) / 100);
  const { top, bottom, size } = layout;
  // (a string's line fills the pixel under its y: its middle is half a pixel down)
  const names = chart.strings.map((s, i) => centred(s === s.toLowerCase() ? "x" : "E", 500, size.digits, family, layout.stringY(i) + 0.5));
  const digits = chart.strings.map((_, i) => centred("1", 650, layout.size.digits, family, layout.stringY(i) + 0.5));
  const rows = layout.rows.map((r) => {
    const s = svg(null, "svg", { width, height: r.h });
    for (let i = 0; i < chart.strings.length; i++) {
      const y = layout.stringY(i);
      svg(s, "line", { x1: LEFT, x2: r.right, y1: y + 0.5, y2: y + 0.5 });
      svg(s, "text", { x: 5, y: names[i], class: "string", "font-size": size.digits }, chart.strings[i]);
    }
    return s;
  });
  // (down over the bottom string's line, which is a pixel deep)
  $("rows").style.setProperty("--says", `${Math.max(8, size.digits - 1)}px`);
  barEls = layout.bars.map((b, i) => {
    const s = rows[b.row];
    if (i === layout.rows[b.row].first) svg(s, "line", { x1: b.x, x2: b.x, y1: top, y2: bottom + 1, class: "bar" });
    svg(s, "line", { x1: b.x + b.w, x2: b.x + b.w, y1: top, y2: bottom + 1, class: "bar" });
    return svg(s, "g", {});
  });
  digitY = digits;
  filled = [];
  fillBars();
  marks.redraw(noteEls);
  $("rows").replaceChildren(...rows);
  for (const h of [$("head"), $("head-next")]) h.style.height = `${bottom - top + 11}px`;
  $("head-next").hidden = true;
  $("head").hidden = $("now").hidden = false;
  lit = { from: 0, to: 0 };
  headRow = -1;
  hereBar = -1;
  drawRange();
  const group = held;
  held = null;
  showHeld(group);
}

let lead = "seconds";
let turn = 0; // where the loop's turns start
function drawRange(dragged = null) {
  if (!layout) return;
  const range = dragged ?? state.range;
  turn = state.range ? leadStart(lead, state.range[0], chart.beats, chart.bars.map((b) => b.start)) : 0;
  // a band behind the bar numbers and names
  const bands = (a, b, cls) =>
    layout.spans(a, b).map((s, i, all) => {
      const d = document.createElement("div");
      d.className = `${cls}${i === 0 ? " first" : ""}${i === all.length - 1 ? " last" : ""}`;
      d.style.cssText = `left:${s.x}px;width:${s.w}px;top:${layout.rows[s.row].y}px;height:${dragged ? layout.rows[s.row].h - 14 : layout.size.top - 10}px`;
      return d;
    });
  const out = range ? bands(...range, dragged ? "dragged" : "loop") : [];
  if (range && !dragged) {
    if (turn < range[0] - 0.01) out.push(...bands(turn, range[0], "lead"));
  }
  const [a, b] = range && !dragged ? [layout.barIndex(turn + 0.01), layout.barIndex(range[1] - 0.01)] : [0, -1];
  barEls.forEach((g, i) => g.classList.toggle("banded", i >= a && i <= b));
  $("range").replaceChildren(...out);
}

// -- note by note ---------------------------------------------------------------------------------------------------

let held = null; // the group the song is waiting at
const heldNotes = () => marks.notes.get(held) ?? [];
function showHeld(group) {
  if (group === held) return;
  for (const i of heldNotes()) noteEls[i].classList.remove("held", "wrong");
  held = group;
  for (const i of heldNotes()) noteEls[i].classList.add("held");
  $("skip").disabled = held === null;
}

/** A wrong note flashes. */
function showWrong() {
  for (const i of heldNotes()) {
    noteEls[i].classList.remove("wrong");
    void noteEls[i].getBoundingClientRect(); // (so it flashes again)
    noteEls[i].classList.add("wrong");
  }
}

function byNote() {
  const on = !state.by_note;
  send("set_by_note", { on });
  if (on) say(playing?.input === "on" ? "Note by note: the song waits for each note" : "Note by note needs your guitar: pick its input under Sound");
}

// -- every frame ---------------------------------------------------------------------------------------------------

let lit = { from: 0, to: 0 };
let headRow = -1;
let hereBar = -1;
let handsOff = 0; // you scrolled: the page isn't moved until then
let frames = { drawn: [], gaps_ms: [], work_ms: 0 };
let lastFrame = null;

function light(t) {
  const last = lastAtOrBefore(chart.notes, t + 1e-4, (n) => n.t);
  const to = last + 1;
  if (to === lit.to) return;
  let from = to;
  while (from > 0 && chart.notes[last].t - chart.notes[from - 1].t < 0.01) from--;
  for (let i = lit.from; i < lit.to; i++) noteEls[i].classList.remove("lit");
  for (let i = from; i < to; i++) noteEls[i].classList.add("lit");
  lit = { from, to };
}

function inView(row) {
  const s = $("scroll");
  return layout.rows[row].y + layout.rows[row].h - 14 <= s.scrollTop + s.clientHeight;
}

/** A second play head, coming into the place the first will jump to: the next row, or the loop's start. */
function showNextHead(t, bar, i) {
  const h = $("head-next");
  let to = null;
  const range = state.range;
  if (range && t < range[1] && t >= turn - 0.05) to = layout.runIn(turn, range[1] - t);
  const next = layout.bars[i + 1];
  if (!to && next && next.row !== bar.row && !(range && Math.abs(range[1] - bar.end) < 0.05)) {
    to = layout.runIn(next.start, bar.end - t);
  }
  if (h.hidden !== !to) h.hidden = !to;
  if (!to) return;
  h.style.opacity = to.near;
  h.style.transform = `translate3d(${to.x}px, ${layout.rows[to.row].y + layout.top - 5}px, 0)`;
}

/** The bar being played, lit up. */
function lightBar(i) {
  if (i === hereBar) return;
  barEls[hereBar]?.classList.remove("here");
  barEls[i].classList.add("here");
  hereBar = i;
  const b = layout.bars[i];
  $("now").style.width = `${b.w}px`;
  const { y, h } = layout.rows[b.row];
  $("now").style.height = `${h - 14}px`;
  $("now").style.transform = `translate(${b.x}px, ${y}px)`;
}

/** Keeps `row` in view; `along` is how far (0..1) the play head is in it. */
function follow(row, along) {
  if (row === headRow) return;
  // the next row is in view already: the page moves up only once its first beats have been played
  if (row === headRow + 1 && song.moving && along < 0.25 && inView(row)) return;
  const far = Math.abs(row - headRow) > 1;
  headRow = row;
  if (performance.now() < handsOff) return;
  // the row before stays in view when there's the height for it
  const above = $("scroll").clientHeight >= layout.rows[row].h * 2.6 ? 1 : 0;
  const { y: top } = layout.rows[Math.max(0, row - above)];
  $("scroll").scrollTo({ top, behavior: far ? "instant" : "smooth" });
}

function frame(stamp) {
  requestAnimationFrame(frame);
  const start = performance.now();
  if (!layout || !song.base) return;
  const ns = map.ns(start);
  const t = song.at(ns);
  const i = layout.barIndex(t);
  const bar = layout.bars[i];
  const x = layout.xIn(bar, t);
  $("head").style.transform = `translate3d(${x}px, ${layout.rows[bar.row].y + layout.top - 5}px, 0)`;
  showNextHead(t, bar, i);
  // (a bar lights up as the play head goes over its line, a little before its first beat)
  lightBar(x >= bar.x + bar.w && layout.bars[i + 1]?.row === bar.row ? i + 1 : i);
  // (waiting, the song has stopped just before the note)
  light(held === null ? t : Math.max(t, chart.notes[heldNotes()[0]]?.t ?? t));
  showSide(t);
  if (tunerOn) tuner.frame(start);
  follow(bar.row, (x - LEFT) / (layout.rows[bar.row].right - LEFT));
  const moving = song.moving && document.visibilityState === "visible";
  if (moving) {
    frames.drawn.push([ns, t, song.jump]);
    if (lastFrame !== null) frames.gaps_ms.push(stamp - lastFrame);
    frames.work_ms = Math.max(frames.work_ms, performance.now() - start);
  }
  lastFrame = moving ? stamp : null;
}

// -- the sidebar and the bar at the bottom --------------------------------------------------------------------------

const side = { shape: null, bar: -1, group: null, base: 0 };
const STRINGS = ["Low E", "A", "D", "G", "B", "High e"];

function showSide(t) {
  if (!shown.tools) return;
  const shape = lastAtOrBefore(chart.shapes, t + 1e-3, (s) => s.t);
  if ((shape !== side.shape || hereBar !== side.bar) && $("shapes").open) {
    if (shape !== side.shape) drawShapes(shape);
    side.shape = shape;
    side.bar = hereBar;
    showWhen(shape);
  }
  if (lit.from !== side.group && $("notes").open) {
    side.group = lit.from;
    drawNeck();
  }
  if ($("technique").open) {
    technique.show({ chart, layout, span: state.range ?? phraseHere(), looped: !!state.range, now: lit, t, playing: state.playing, bar: hereBar });
  }
}

function drawShapes(i) {
  const strings = chart.strings.length;
  const now = chart.shapes[i];
  const text = (cls, words) => {
    const d = document.createElement("div");
    d.className = cls;
    d.textContent = words;
    return d;
  };
  if (!chart.shapes.length) $("shape-now").replaceChildren(text("quiet", "This part has no chord shapes."));
  else if (!now) $("shape-now").replaceChildren(text("quiet", "No shape yet."));
  else {
    const words = document.createElement("div");
    words.append(text(`shape-name${now.name.length > 5 ? " long" : ""}`, now.name || "–"), text("shape-frets mono quiet", fretsText(now)));
    $("shape-now").replaceChildren(diagram(now, strings, 112, true), words);
  }
  $("shape-next").replaceChildren(
    ...chart.shapes.slice(i + 1, i + 4).map((s) => {
      const d = document.createElement("div");
      const name = text("next-name", `${s.name || fretsText(s)} `);
      name.append(document.createElement("span"));
      name.lastChild.className = "quiet";
      d.append(name, diagram(s, strings, 70, false));
      return d;
    }),
  );
}

/** How many bars away the next shapes are. */
function showWhen(i) {
  const next = chart.shapes.slice(i + 1, i + 4).map((s) => layout.barIndex(s.t + 1e-3) - hereBar);
  next.forEach((n, k) => ($("shape-next").children[k].querySelector(".quiet").textContent = n > 0 ? `in ${n}` : "now"));
  const n = next[0];
  $("shape-in").textContent = n === undefined ? "" : n > 0 ? `next in ${n} ${n === 1 ? "bar" : "bars"}` : "next this bar";
}

function drawNeck() {
  const { notes, strings } = chart;
  const now = notes.slice(lit.from, lit.to);
  let end = lit.to;
  while (end < notes.length && notes[end].t - notes[lit.to].t < 0.01) end++;
  const next = notes.slice(lit.to, end);
  const says = (group) => (group.length ? group.map((n) => n.name).join(" ") : "–");
  $("note-now").textContent = says(now);
  $("note-next").textContent = next.length ? says(next) : "the end";
  const string = (n) => (strings.length === 6 ? STRINGS[n.string] : strings[n.string]);
  $("note-where").textContent =
    now.length === 1 ? `${string(now[0])} ${now[0].fret || "open"}` : now.length ? `${now.length} strings` : "";
  // the window has both on it when they fit; the notes to play now come first
  const both = [...now, ...next].map((n) => n.fret).filter((f) => f > 0);
  const fits = Math.max(...both) - Math.min(...both) < 12;
  side.base = neckBase(side.base, fits ? both : (now.length ? now : next).map((n) => n.fret));
  $("neck").replaceChildren(neck(strings.length, side.base, now, next));
}

let strip = [];
function drawStrip() {
  const cuts = chart.sections.filter((s) => s.t < chart.length - 0.1);
  const list = cuts.length && cuts[0].t <= 0.5 ? cuts : [{ t: 0, name: "" }, ...cuts];
  strip = list.map((s, i) => {
    const from = i === 0 ? 0 : s.t;
    const to = list[i + 1]?.t ?? chart.length;
    const b = document.createElement("button");
    const part = (cls) => {
      const e = document.createElement("span");
      e.className = cls;
      b.append(e);
      return e;
    };
    const [done, looped, name] = [part("done"), part("looped"), part("name")];
    name.textContent = s.name;
    b.style.flex = `${to - from} 0 0`;
    b.title = `${s.name || "Start"}, ${length(from)}`;
    // (a song with no sections is one long block: a click goes to its place in it)
    b.addEventListener("click", (e) => go(list.length > 1 ? from : (chart.length * e.offsetX) / b.clientWidth));
    if (to - from < chart.length / 60) b.style.padding = "0";
    return { b, done, looped, from, to, name: s.name };
  });
  $("strip").replaceChildren(...strip.map((s) => s.b));
}

const within = (s, t) => Math.min(1, Math.max(0, (t - s.from) / (s.to - s.from)));

/** The slow parts of the page, a few times a second. */
let keptAt = 0;
function showPlace() {
  if (!layout || !song.base) return;
  const t = here();
  $("time-now").textContent = length(Math.max(0, t));
  $("time-all").textContent = `/ ${length(chart.length)} · bar ${Math.max(0, layout.barAt(t).number)}`;
  for (const s of strip) {
    const f = within(s, t);
    if (f !== s.shown) s.done.style.transform = `scaleX(${f})`;
    s.shown = f;
  }
  teacher.show({
    t: phrasePlace(),
    name: placeName(),
    range: state.range,
    start: speedTimer ? speed : Math.round(state.start * 100),
    speed: Math.round(state.speed * 100),
    byNote: state.by_note,
  });
  if (!state.playing || performance.now() - keptAt > 5000) keepPlace();
}

/** The phrase being played, or its section where the part has no phrases: [start, end]. */
function phraseHere(t = phrasePlace()) {
  if (chart.phrases.length) return phraseSpan(chart, phraseAt(chart.phrases, t));
  const s = strip.findLast((s) => s.from <= t + 0.05) ?? strip[0];
  return [s.from, s.to];
}
const loopIs = ([a, b]) => !!state.range && Math.abs(state.range[0] - a) < 0.02 && Math.abs(state.range[1] - b) < 0.02;

/** What's looped, or the phrase being played: "Phrase 4", a section's name, or "Bars 5–8". */
function placeName() {
  const [a, b] = state.range ?? phraseHere();
  const same = ([x, y]) => Math.abs(x - a) < 0.02 && Math.abs(y - b) < 0.02;
  if (chart.phrases.length) {
    const i = phraseAt(chart.phrases, a);
    if (same(phraseSpan(chart, i))) return `Phrase ${i + 1}`;
  }
  const section = strip.find((s) => same([s.from, s.to]))?.name;
  if (section) return section;
  const [first, last] = [layout.barAt(a + 0.01).number, layout.barAt(b - 0.01).number];
  return first === last ? `Bar ${first}` : `Bars ${first}–${last}`;
}

/** Loops `range` and goes to its start; no loop any more when that's the one going on. */
async function loopOver(range) {
  if (loopIs(range)) return loopOff();
  const [a, b] = range;
  if (b - a <= 0.2) return go(a);
  from = null;
  // (one after the other: the session itself only goes to a loop it's outside of)
  await ask("set_loop", { range }).then(
    () => go(leadStart(lead, a, chart.beats, chart.bars.map((b) => b.start))),
    () => {},
  );
}

const loopPhrase = () => chart && (loopIs(phraseHere()) ? loopOff() : void loopOver(phraseHere()));

/** The section whose name is on `bar`. */
const sectionOn = (bar) => strip.findLast((s) => layout.barIndex(s.from + 1e-3) === bar);

/** Back to this bar's first beat, or the bar before's when this one has only just begun. */
function replayBar() {
  if (!layout) return;
  const t = songPlace();
  const i = lastAtOrBefore(layout.bars, t + 1e-3, (b) => b.start);
  const back = i > 0 && t - layout.bars[i].start < 0.6 ? 1 : 0;
  go(Math.max(0, layout.bars[Math.max(0, i - back)].start));
  if (!running()) toggle();
}

/** How you have the song now, when that has changed: for the next start, and for Home's Carry on. */
let settled = false; // the song is open, and where it was asked to be
let asKept = null; // as last kept; null: just taken up again, which isn't a change
function keepPlace() {
  keptAt = performance.now();
  if (!settled) return;
  const t = Math.round(Math.max(0, songPlace()) * 100) / 100;
  const { range, speed, start, by_note } = state;
  const left = { part: current.part, t, range, speed, start, by_note: !!by_note };
  const now = JSON.stringify(left);
  if (asKept !== null && now !== asKept) {
    keep("last", { row: current.row, left });
    remember(current.row, current.part, t);
  }
  asKept = now;
}

function showState() {
  $("play").textContent = state.waiting ? "Your turn" : state.playing ? (state.buffering ? "Wait…" : "Pause") : "Play";
  $("by-note").setAttribute("aria-pressed", !!state.by_note);
  const r = state.range;
  $("loop").setAttribute("aria-pressed", !!r);
  if (r && layout) {
    const [a, b] = [layout.barAt(r[0] + 0.01).number, layout.barAt(r[1] - 0.01).number];
    $("loop").textContent = a === b ? `Loop ${a}` : `Loop ${a}–${b}`;
  } else $("loop").textContent = from === null ? "Loop" : "Loop from here…";
  for (const s of strip) {
    const [a, b] = r ? [within(s, r[0]), within(s, r[1])] : [0, 0];
    s.looped.style.left = `${a * 100}%`;
    s.looped.style.width = `${(b - a) * 100}%`;
  }
  if (!speedTimer) showSpeed(Math.round(state.speed * 100));
}

function heard(u) {
  const ranged = JSON.stringify(u.range) !== JSON.stringify(state.range);
  const changed = ranged || ["playing", "buffering", "speed", "by_note", "waiting"].some((k) => u[k] !== state[k]);
  song.update(u);
  state = u;
  if (ranged) {
    drawRange();
    if (playing) played({ ...playing, marks: [], tab: null, teacher: null, says: null });
  }
  if (changed) showState();
}

/** What was played: marks on the notes, the score and the guitar's level. */
function played(u) {
  if (u.tab) retab(u.tab);
  if (u.teacher) {
    taught = { chart: u.chart, view: u.teacher };
    if (chart && u.chart === chart.id) teacher.take(u.teacher);
  }
  if (u.says) say(u.says);
  const mine = chart && u.chart === chart.id;
  if (mine && u.marks.length) marks.take(u.marks, noteEls);
  if (layout) showHeld(mine ? u.held : null);
  if (u.wrong > (playing?.wrong ?? 0)) showWrong();
  const { level, marks: _, tab: _tab, teacher: _teacher, says: _says, held: _held, wrong: _wrong, pitch, strums, ...score } = u;
  tuner.hear(u.input, pitch);
  for (const strum of strums) food.hear(strum);
  if (level !== playing?.level) showLevel($, level);
  const key = JSON.stringify([score, !!state.range]);
  if (key !== played.key) showScore($, u);
  played.key = key;
  playing = u;
}

// -- the measurements ----------------------------------------------------------------------------------------------

let summary = null;
async function report() {
  if (frames.drawn.length === 0) return;
  const batch = { ...frames, clock_error_ms: map.errorMs, user_agent: navigator.userAgent };
  frames = { drawn: [], gaps_ms: [], work_ms: 0 };
  // (after the session has seen a little past the last frame)
  await new Promise((r) => setTimeout(r, 30));
  summary = await invoke("report", { frames: batch });
  const s = summary;
  $("steady").textContent =
    `Play head: ${s.fps.toFixed(0)} frames a second · ${s.dropped} dropped (${s.dropped_percent.toFixed(2)}%) · ` +
    `longest gap ${s.longest_gap_ms.toFixed(0)} ms · off by ${s.off_p95_ms.toFixed(1)} ms or less (95% of frames), ` +
    `worst ${s.off_max_ms.toFixed(1)} ms · measured for ${length(s.seconds)}`;
}

async function syncClock(times) {
  for (let i = 0; i < times; i++) {
    const sent = performance.now();
    const ns = await invoke("clock_now");
    map.add(sent, performance.now(), ns);
  }
}

// -- songs and sound -----------------------------------------------------------------------------------------------

let songs = [];
async function loadSongs() {
  const [list, scanning] = await ask("songs");
  songs = list;
  setSongs(list, scanning);
  if (scanning) setTimeout(() => void loadSongs().catch(() => {}), 1000);
}

function showView(view) {
  if (view !== "food") food.close();
  document.body.dataset.view = view;
  showTuner();
  for (const b of document.querySelectorAll(".menu > button")) fold(b);
}

/** Playing, or waiting at a note. */
const running = () => state.playing || state.waiting;

function goHome() {
  if (running()) send("toggle_play");
  keepPlace();
  showView("home");
  showHome();
}

/** Fret Food, and back to the page it was opened from. */
let before = "home";
function openFood() {
  if (running()) send("toggle_play");
  keepPlace();
  before = document.body.dataset.view;
  showView("food");
  food.open();
}
function leaveFood() {
  showView(before);
  if (before === "home") showHome();
}

let opening = 0;
let opened = Promise.resolve(); // the session opens one song at a time, so the last one asked for is the one it has
/** `left`: take it up as it was left (see keepPlace), instead of from `t`. */
async function openSong(row, part = mainPart(row), t = 0, left = null) {
  if (chart && current?.row.path === row.path && current.row.song_key === row.song_key && current.part === part) {
    showView("song");
    go(t);
    return;
  }
  const mine = ++opening;
  const playing = running();
  chart = layout = null;
  settled = false;
  held = null;
  $("skip").disabled = true;
  current = { row, part };
  from = null;
  $("rows").replaceChildren();
  $("range").replaceChildren();
  $("strip").replaceChildren();
  $("shape-now").replaceChildren();
  $("shape-next").replaceChildren();
  $("neck").replaceChildren();
  for (const id of ["shape-in", "note-now", "note-where", "note-next", "time-all", "about", "warning"]) $(id).textContent = "";
  strip = [];
  $("head").hidden = $("now").hidden = true;
  $("title").textContent = row.title;
  $("artist").textContent = row.artist;
  $("parts").replaceChildren(
    ...row.parts.map(([key, name]) => {
      const b = document.createElement("button");
      b.textContent = name;
      b.setAttribute("aria-pressed", key === part);
      b.addEventListener("click", () => void openSong(row, key, Math.max(0, songPlace())).catch(() => {}));
      return b;
    }),
  );
  $("opening").textContent = "Opening…";
  $("opening").hidden = false;
  showView("song");
  let c;
  try {
    if (playing) await ask("toggle_play");
    const turn = opened.then(() => mine === opening && ask("open_song", { path: row.path, songKey: row.song_key, part }));
    opened = turn.catch(() => {});
    c = await turn;
  } catch (e) {
    if (mine === opening) {
      current = null;
      goHome();
    }
    throw e;
  }
  if (mine !== opening) return;
  chart = c;
  marks.open(c.notes);
  teacher.open(c);
  tuner.open(c);
  if (taught?.chart === c.id) teacher.take(taught.view);
  $("opening").hidden = true;
  $("about").textContent = [c.tuning, c.capo ? `capo ${c.capo}` : ""].filter(Boolean).join(" · ");
  $("warning").textContent = c.warning;
  $("scroll").scrollTop = 0;
  handsOff = 0;
  Object.assign(side, { shape: null, bar: -1, group: null, base: 0 });
  drawTab();
  drawStrip();
  showState();
  if (left) {
    handsOff = 0;
    headRow = -1;
    // (left at its very end: from the start)
    const at = !left.range && left.t > c.length - 1 ? 0 : left.t;
    await ask("resume", { left: { ...left, t: at } });
  } else if (t > 0) go(t);
  if (mine !== opening) return;
  asKept = left ? null : "";
  settled = true;
}

/** The song you had last, as you left it. Home when it can't be opened any more. */
async function takeUp({ row, left }) {
  try {
    await openSong(row, left.part, 0, left);
  } catch (e) {
    say(`“${row.title}” couldn't be opened: ${e}`);
  }
}

async function showAudio() {
  const a = await invoke("audio");
  const fill = (select, rows, picked, none) => {
    if (select.matches(":focus")) return;
    select.replaceChildren(new Option(none, ""), ...rows.map((r) => new Option(r.label, r.index, false, r.index === picked)));
  };
  fill($("output"), a.outputs, a.output, "No sound");
  fill($("input"), a.inputs, a.input, "No input");
  const channels = a.inputs.find((r) => r.index === a.input)?.channels ?? 0;
  const rows = Array.from({ length: channels }, (_, i) => ({ index: i, label: String(i + 1) }));
  if (channels === 2) rows.push({ index: -1, label: "Both, mixed" });
  fill($("channel"), rows, channels === 1 ? 0 : a.channel, channels ? "Pick one" : "–");
  $("channel").disabled = channels < 2;
  $("audio-says").textContent = a.ready ? a.says : "Looking for devices…";
}

function pickAudio() {
  const v = (s) => (s.value === "" ? null : Number(s.value));
  const args = { input: v($("input")), output: v($("output")) };
  document.activeElement.blur();
  send("set_audio", args);
}

// -- controls ------------------------------------------------------------------------------------------------------

/** Where the play head is shown, and where the song itself is: Play head under Sound sets them apart. Whatever is
 *  chosen by its place (a phrase, a bar, a loop's ends) goes by the song. */
const here = () => song.at(map.ns(performance.now()));
const songPlace = () => here() - Number($("picture").value) / 1000;
/** ...and for the phrase: a loop's lead-in, which is in the one before, belongs to the loop. */
const phrasePlace = () => {
  const t = songPlace();
  return state.range && t >= turn - 0.05 ? Math.max(t, state.range[0]) : t;
};
let from = null; // a loop's start set, its end not yet

function loopFrom() {
  if (!chart) return;
  from = nearest(chart.beats, songPlace());
  if (state.range && state.range[1] > from + 0.2) send("set_loop", { range: [from, state.range[1]] });
  else {
    send("set_loop", { range: null });
    showState();
    say(`Loop from ${length(from)}: now set its end with ]`);
  }
}

function loopTo() {
  if (!chart) return;
  const to = nearest(chart.beats, songPlace());
  const section = chart.sections[lastAtOrBefore(chart.sections, songPlace() + 0.05, (s) => s.t)];
  const a = state.range?.[0] ?? from ?? section?.t ?? 0;
  if (to > a + 0.2) {
    $("notice").hidden = true;
    from = null;
    send("set_loop", { range: [a, to] });
  } else say("The loop's end has to come after its start");
}

function loopOff() {
  from = null;
  send("set_loop", { range: null });
  showState();
}

/** Off, or on again where it last was; with none before, the section you're in. */
let lastLoop = null;
function toggleLoop() {
  if (!chart) return;
  if (state.range) {
    lastLoop = { chart, range: state.range };
    return loopOff();
  }
  const s = strip.findLast((s) => s.from <= songPlace() + 0.05) ?? strip[0];
  const range = lastLoop?.chart === chart ? lastLoop.range : [nearest(chart.beats, s.from), nearest(chart.beats, s.to)];
  from = null;
  if (range[1] > range[0] + 0.2) send("set_loop", { range });
}

let speedTimer = null;
let speed = 100;
function showSpeed(percent) {
  speed = percent;
  $("speed-says").textContent = `${percent}%`;
}
function setSpeed(percent) {
  const v = Math.min(150, Math.max(25, percent));
  showSpeed(v);
  clearTimeout(speedTimer);
  speedTimer = setTimeout(async () => {
    await ask("set_speed", { speed: v / 100 }).catch(() => {});
    speedTimer = null;
  }, 300);
}

function toBar(step) {
  if (!layout) return;
  const i = lastAtOrBefore(layout.bars, songPlace() + 0.05, (b) => b.start) + step;
  send("seek", { t: Math.max(0, layout.bars[Math.min(layout.bars.length - 1, Math.max(0, i))].start) });
}

const go = (t) => {
  handsOff = 0;
  headRow = -1;
  send("seek", { t });
};

const toggle = () => chart && send("toggle_play");
$("back").addEventListener("click", goHome);
$("food-open").addEventListener("click", openFood);
$("food-back").addEventListener("click", leaveFood);
$("play").addEventListener("click", toggle);
$("prev").addEventListener("click", () => toBar(-1));
$("next").addEventListener("click", () => toBar(1));
$("loop-a").addEventListener("click", loopFrom);
$("loop-b").addEventListener("click", loopTo);
$("loop").addEventListener("click", toggleLoop);
$("by-note").addEventListener("click", byNote);
$("skip").addEventListener("click", () => send("skip_note"));
for (const [id, what] of Object.entries({ "phrase-easier": "down", "phrase-harder": "up" }))
  $(id).addEventListener("click", () => {
    const phrases = teacher.phrases(phrasePlace());
    if (phrases) send("teach", { ask: { what, phrases } });
  });
$("replay-bar").addEventListener("click", replayBar);
$("loop-phrase").addEventListener("click", loopPhrase);
$("slower").addEventListener("click", () => setSpeed(speed - 5));
$("faster").addEventListener("click", () => setSpeed(speed + 5));
$("speed").addEventListener("click", () => setSpeed(100));

const showPicture = (ms) => ($("picture-says").textContent = `${ms > 0 ? "+" : ""}${ms} ms`);
$("picture").addEventListener("input", (e) => showPicture(Number(e.target.value)));
$("picture").addEventListener("change", (e) => send("set_picture", { ms: Number(e.target.value) }));
$("picture-zero").addEventListener("click", () => {
  $("picture").value = 0;
  showPicture(0);
  send("set_picture", { ms: 0 });
});
$("lead").addEventListener("change", (e) => {
  lead = e.target.value;
  send("set_lead_in", { lead });
  drawRange();
  e.target.blur();
});
const volumes = document.querySelectorAll(".volume");
for (const v of volumes) {
  v.addEventListener("input", () => {
    for (const other of volumes) other.value = v.value;
    send("set_volume", { volume: v.value / 100 });
  });
}
$("output").addEventListener("change", pickAudio);
$("input").addEventListener("change", pickAudio);
$("channel").addEventListener("change", (e) => {
  if (e.target.value !== "") send("set_channel", { channel: Number(e.target.value) });
  e.target.blur();
});
$("scroll").addEventListener("wheel", () => (handsOff = performance.now() + 4000), { passive: true });

// the panels: `tools` on the left, `side` on the right; a narrow window has room for one of them
const narrow = matchMedia("(max-width: 1199px)");
const shown = { tools: true, side: true };
function showPanels() {
  shown.side = look.side;
  shown.tools = look.tools && !(narrow.matches && look.side);
  for (const id in shown) {
    document.body.classList.toggle(`no-${id}`, !shown[id]);
    $(`${id}-toggle`).setAttribute("aria-pressed", shown[id]);
  }
  Object.assign(side, { shape: null, group: null });
  showTuner();
}
function togglePanel(id) {
  look[id] = !shown[id];
  if (look[id] && narrow.matches) look[id === "tools" ? "side" : "tools"] = false;
  keep("look", look);
  showPanels();
}
for (const id in shown) $(`${id}-toggle`).addEventListener("click", () => togglePanel(id));
narrow.addEventListener("change", showPanels);

/** The session listens for a pitch only while the tuner is there to be seen. */
let tunerOn = false;
function showTuner() {
  const on = document.body.dataset.view === "song" && shown.tools && $("tuner").open;
  if (on !== tunerOn) send("set_tuner", { on });
  tunerOn = on;
}
// (what's folded stays folded the next time)
for (const d of document.querySelectorAll("aside details")) {
  d.open = !look.folded.includes(d.id);
  d.addEventListener("toggle", () => {
    look.folded = look.folded.filter((id) => id !== d.id).concat(d.open ? [] : d.id);
    keep("look", look);
  });
}
$("tuner").addEventListener("toggle", showTuner);
$("technique").addEventListener("toggle", () => technique.again());
showPanels();
for (const id of ["shapes", "notes"]) $(id).addEventListener("toggle", () => Object.assign(side, { shape: null, group: null }));
$("full").addEventListener("click", () => send("full_screen"));

// the menus: one open at a time, closed by a click elsewhere or Esc
function fold(button, open = false) {
  button.setAttribute("aria-expanded", open);
  $(button.getAttribute("aria-controls")).hidden = !open;
}
const menus = [...document.querySelectorAll(".menu > button")];
for (const b of menus) {
  b.addEventListener("click", () => {
    const open = b.getAttribute("aria-expanded") === "false";
    for (const other of menus) fold(other, open && other === b);
  });
}
document.addEventListener("pointerdown", (e) => {
  if (!e.target.closest(".menu")) for (const b of menus) fold(b);
});

// (a click in Fret Food's frame isn't seen here, only that it has the focus now)
window.addEventListener("blur", () => {
  if (document.activeElement?.matches("iframe")) for (const b of menus) fold(b);
});

// a click goes there (on a section's name, it loops that), a drag loops what it covers
let drag = null;
const place = (e) => {
  const r = $("tab").getBoundingClientRect();
  return layout.timeAt(e.clientX - r.left, e.clientY - r.top);
};
const dragged = (e) => {
  const [a, b] = [drag.t, place(e)].sort((x, y) => x - y);
  return [nearest(chart.beats, a), nearest(chart.beats, b)];
};
$("tab").addEventListener("pointerdown", (e) => {
  if (!layout || e.button !== 0) return;
  const name = e.target.closest("text.section");
  drag = { x: e.clientX, y: e.clientY, t: place(e), moved: false, section: name && sectionOn(Number(name.dataset.bar)) };
  $("tab").setPointerCapture(e.pointerId);
});
$("tab").addEventListener("pointermove", (e) => {
  if (!drag) return;
  drag.moved ||= Math.hypot(e.clientX - drag.x, e.clientY - drag.y) > 6;
  if (drag.moved) drawRange(dragged(e));
});
$("tab").addEventListener("pointerup", (e) => {
  if (!drag) return;
  const range = drag.moved ? dragged(e) : null;
  const { t, section } = drag;
  drag = null;
  if (!range && section) void loopOver([section.from, section.to]);
  else if (!range) go(t);
  else if (range[1] > range[0] + 0.2) {
    handsOff = 0; // (the session goes to the loop when the song is outside it)
    send("set_loop", { range });
  } else drawRange();
});
$("tab").addEventListener("pointercancel", () => {
  drag = null;
  drawRange();
});

const KEYS = {
  " ": toggle,
  n: () => togglePanel("tools"),
  b: () => togglePanel("side"),
  "[": loopFrom,
  "]": loopTo,
  "\\": toggleLoop,
  Home: () => go(0),
  ArrowLeft: () => toBar(-1),
  ArrowRight: () => toBar(1),
  "-": () => setSpeed(speed - 5),
  "=": () => setSpeed(speed + 5),
  w: byNote,
  z: replayBar,
  L: loopPhrase,
  Enter: () => state.waiting && send("skip_note"),
};
window.addEventListener("keydown", (e) => {
  if (e.key === "Escape") for (const b of menus) fold(b);
  if (e.key === "F11") {
    e.preventDefault();
    send("full_screen");
  }
  if (e.target.matches("input[type=search], select") || e.ctrlKey || e.altKey || e.metaKey) return;
  if (document.body.dataset.view !== "song" || ([" ", "Enter"].includes(e.key) && e.target.matches("button, summary"))) return;
  if (e.target.matches("input[type=range]") && /^(Arrow|Home)/.test(e.key)) return;
  const act = KEYS[e.key];
  if (!act) return;
  e.preventDefault();
  act();
});
// (a button clicked keeps no focus, so Space plays rather than clicking it again)
document.addEventListener("click", (e) => e.target.closest("button, summary, input[type=range]:not(#picture)")?.blur());

startHome((row, part, t) => void openSong(row, part, t).catch(() => {}));
lookMenu($, drawTab, () => food.recolour());

const last = kept("last", {});
if (last.row) showView("song");

let width = 0;
new ResizeObserver(() => {
  if ($("tab").clientWidth === width) return;
  width = $("tab").clientWidth;
  drawTab();
}).observe($("tab"));

// -- by itself -----------------------------------------------------------------------------------------------------

const wait = (s) => new Promise((r) => setTimeout(r, s * 1000));

/** `--selftest SECONDS`: the test song looped, slowed, then played from further on. */
async function selftest(seconds) {
  const must = (ok, what) => {
    if (!ok) throw new Error(what);
  };
  await openSong(songs[0]);
  must(noteEls.length > 0 && layout.rows.length > 1, "the tab wasn't drawn");
  await ask("set_loop", { range: [2, 5] });
  await ask("toggle_play");
  await wait(seconds * 0.4);
  must(state.playing && state.range && state.jump > 1, "the loop didn't go round");
  await ask("set_speed", { speed: 0.7 });
  await wait(seconds * 0.3);
  must(state.rate === 0.7, "the slowed song isn't playing");
  await ask("set_loop", { range: null });
  await ask("set_speed", { speed: 1 });
  await ask("seek", { t: 60 });
  await wait(seconds * 0.3);
  must(here() > 60 && here() < 62 + seconds * 0.3, `the seek went to ${here()}`);
  // Teacher: fewer notes from the phrase at 64 s on, everything else staying where it was
  const [bars, notes] = [layout.bars.length, chart.notes.length];
  await ask("seek", { t: 50 });
  await ask("teach", { ask: { what: "down", phrases: [3, 11] } });
  await wait(0.5);
  const easier = Math.round((100 * (3 * 2 + 9)) / 24);
  const count = (a, b) => chart.notes.filter((n) => n.t >= a && n.t < b).length;
  must(chart.notes.length < notes && count(48, 64) === 32 && count(64, 80) === 16, `the easier tab has ${chart.notes.length} notes`);
  must(layout.bars.length === bars && noteEls.every((e, i) => e.textContent === chart.notes[i].token), "the easier tab is drawn wrong");
  must($("teacher-level").textContent === `Song ${easier}%`, `the song's level says ${$("teacher-level").textContent}`);
  // the tuner, with the test signal in: an open A
  if (playing?.input === "on" && tunerOn) {
    for (let k = 0; !tuner.tuned && k < 30; k++) await wait(0.1);
    must(tuner.tuned && $("tuner-note").textContent === "A", `the tuner says ${$("tuner-note").textContent} ${$("tuner-cents").textContent}`);
  }
  // a click on a phrase picks that one, with the play head shifted too (stopped, so it stays at the phrase's start)
  const shift = $("picture").value;
  await ask("toggle_play");
  for (const ms of [-20, 20]) {
    $("picture").value = ms;
    await ask("set_picture", { ms });
    $("phrase-bars").children[5].click();
    await wait(0.4);
    must($("phrase-bars").children[5].classList.contains("here"), `with the picture at ${ms} ms, phrase 6 isn't the one picked`);
    must(state.range?.[0] === 80 && state.range[1] === 96, `phrase 6 isn't looped: ${state.range}`);
    $("phrase-bars").children[5].click();
    await wait(0.3);
    must(!state.range, "a second click didn't end the loop");
  }
  $("picture").value = shift;
  await ask("set_picture", { ms: Number(shift) });
  await ask("seek", { t: 50 });
  await ask("toggle_play");
  await wait(0.3);
  // note by note, with the test signal in: the song waits, and Skip goes on
  if (playing?.input === "on") {
    await ask("set_by_note", { on: true });
    for (let k = 0; !state.waiting && k < 60; k++) await wait(0.1);
    must(state.waiting && document.querySelector("#rows .held"), "the song didn't wait for a note");
    const t = here();
    await ask("skip_note");
    await wait(0.3);
    must(here() > t, "it didn't go on after Skip");
    await ask("set_by_note", { on: false });
    await wait(0.3);
    must(state.playing && !state.waiting, "it didn't play on without note by note");
  }
  // Fret Food opens in its frame, hears the test signal's plucks, and is gone again after
  openFood();
  for (let k = 0; !food.game && k < 50; k++) await wait(0.1);
  must(food.game, "Fret Food didn't start");
  for (let k = 0; playing?.input === "on" && !food.strums && k < 40; k++) await wait(0.1);
  must(playing?.input !== "on" || food.strums, "Fret Food heard no strum");
  must(!state.playing, "the song played on under Fret Food");
  leaveFood();
  must(!food.game, "Fret Food didn't close");
  await report();
  must(summary && summary.frames > 0, "no frames were measured");
}

async function start() {
  await showLook();
  await syncClock(15);
  const channel = new Channel();
  channel.onmessage = heard;
  await invoke("subscribe", { channel });
  const guitar = new Channel();
  guitar.onmessage = played;
  await invoke("subscribe_playing", { channel: guitar });
  requestAnimationFrame(frame);
  setInterval(showPlace, 100);
  setInterval(() => void report().catch(() => {}), 1000);
  setInterval(() => void syncClock(4).catch(() => {}), 10_000);
  setInterval(() => void showAudio().catch(() => {}), 2000);
  await showAudio();
  // (the slider where quickRS's saved volume is, so touching it doesn't jump)
  const volume = Math.round((await invoke("audio")).volume * 100);
  for (const v of volumes) v.value = volume;
  lead = $("lead").value = await invoke("lead_in");
  $("picture").value = await invoke("picture");
  showPicture(Number($("picture").value));
  const seconds = await invoke("selftest_seconds");
  if (last.row && seconds === null) void takeUp(last);
  await loadSongs();
  if (seconds !== null) {
    const problem = await selftest(seconds).then(() => null, (e) => String(e));
    await invoke("selftest_done", { problem });
  }
}
start().catch((e) => say(String(e)));
