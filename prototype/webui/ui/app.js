// The page: it draws the tab and the play head and sends commands. Loops, the song's end and the slowed version are
// the session's (src/session.rs).
import { ClockMap, SongClock } from "./clock.js";
import { GAP, LEFT, Layout, lastAtOrBefore, nearest, TOP } from "./layout.js";

const { invoke, Channel } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);
const el = Object.fromEntries(
  ["songs", "search", "output", "input", "audio-says", "title", "about", "part", "scroll", "tab", "range", "rows", "head",
    "restart", "play", "time", "where", "loop-a", "loop-b", "loop-off", "speed", "speed-says", "volume", "steady", "notice"]
    .map((id) => [id, $(id)]),
);

const map = new ClockMap();
const song = new SongClock();
let chart = null;
let layout = null;
let state = { playing: false, buffering: false, speed: 1, range: null, stretch: null };
let current = null; // the song's row in the list
let noteEls = [];

function say(text) {
  el.notice.textContent = text;
  el.notice.hidden = false;
  clearTimeout(say.timer);
  say.timer = setTimeout(() => (el.notice.hidden = true), 6000);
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

const clockText = (s) => {
  const whole = Math.max(0, Math.floor(s));
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
};

// -- the tab -------------------------------------------------------------------------------------------------------

const SVG = "http://www.w3.org/2000/svg";
function svg(parent, name, attrs, text) {
  const e = document.createElementNS(SVG, name);
  for (const k in attrs) e.setAttribute(k, attrs[k]);
  if (text !== undefined) e.textContent = text;
  parent.append(e);
  return e;
}

function drawTab() {
  if (!chart) return;
  layout = new Layout(chart, el.tab.clientWidth);
  const { rowH } = layout;
  const bottom = layout.stringY(0);
  const rows = layout.rows.map((r) => {
    const s = document.createElementNS(SVG, "svg");
    s.setAttribute("width", el.tab.clientWidth);
    s.setAttribute("height", rowH);
    for (let i = 0; i < chart.strings.length; i++) {
      const y = layout.stringY(i);
      svg(s, "line", { x1: LEFT, x2: r.right, y1: y, y2: y });
      svg(s, "text", { x: LEFT / 2, y, class: "quiet" }, chart.strings[i]);
    }
    svg(s, "line", { x1: LEFT, x2: LEFT, y1: TOP, y2: bottom });
    for (const b of layout.bars.slice(r.first, r.first + r.count)) {
      svg(s, "line", { x1: b.x + b.w, x2: b.x + b.w, y1: TOP, y2: bottom });
      svg(s, "text", { x: b.x + 8, y: TOP - 14, class: "quiet" }, b.number);
    }
    return s;
  });
  const put = (t, draw) => {
    const b = layout.barAt(t);
    return draw(rows[b.row], layout.xIn(b, t));
  };
  for (const c of chart.sections) put(c.t, (s, x) => svg(s, "text", { x, y: 10, class: "section" }, c.name));
  let named = { name: "", row: null };
  for (const c of chart.chords) {
    put(c.t, (s, x) => {
      if (c.name === named.name && s === named.row) return;
      named = { name: c.name, row: s };
      svg(s, "text", { x, y: TOP - 16, class: "chord" }, c.name);
    });
  }
  noteEls = chart.notes.map((n) =>
    put(n.t, (s, x) => {
      const y = layout.stringY(n.string);
      svg(s, "text", { x, y, class: "bg", "aria-hidden": "true" }, n.token);
      return svg(s, "text", { x, y }, n.token);
    }),
  );
  el.rows.replaceChildren(...rows);
  el.head.style.height = `${GAP * (chart.strings.length - 1) + 16}px`;
  el.head.hidden = false;
  lit = { from: 0, to: 0 };
  headRow = -1;
  drawRange();
}

function drawRange(range = state.range) {
  const spans = layout && range ? layout.spans(...range) : [];
  el.range.replaceChildren(
    ...spans.map((s) => {
      const d = document.createElement("div");
      d.style.cssText = `left:${s.x}px;width:${s.w}px;top:${s.row * layout.rowH + TOP - 12}px;height:${GAP * (chart.strings.length - 1) + 24}px`;
      return d;
    }),
  );
}

// -- every frame ---------------------------------------------------------------------------------------------------

let lit = { from: 0, to: 0 };
let headRow = -1;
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

function follow(row) {
  if (row === headRow) return;
  const far = Math.abs(row - headRow) > 1;
  headRow = row;
  if (performance.now() < handsOff) return;
  const top = Math.max(0, row * layout.rowH - Math.min(layout.rowH * 0.4, el.scroll.clientHeight * 0.15));
  el.scroll.scrollTo({ top, behavior: far ? "instant" : "smooth" });
}

function frame(stamp) {
  requestAnimationFrame(frame);
  const start = performance.now();
  if (!layout || !song.base) return;
  const ns = map.ns(start);
  const t = song.at(ns);
  const bar = layout.barAt(t);
  el.head.style.transform = `translate3d(${layout.xIn(bar, t)}px, ${bar.row * layout.rowH + TOP - 8}px, 0)`;
  light(t);
  follow(bar.row);
  const moving = song.moving && document.visibilityState === "visible";
  if (moving) {
    frames.drawn.push([ns, t, song.jump]);
    if (lastFrame !== null) frames.gaps_ms.push(stamp - lastFrame);
    frames.work_ms = Math.max(frames.work_ms, performance.now() - start);
  }
  lastFrame = moving ? stamp : null;
}

/** The slow parts of the page, a few times a second. */
function showPlace() {
  if (!chart || !song.base) return;
  const t = song.at(map.ns(performance.now()));
  el.time.textContent = `${clockText(t)} / ${clockText(chart.length)}`;
  if (!el.where.matches(":active")) el.where.value = t;
}

function showState() {
  el.play.textContent = state.playing ? (state.buffering ? "Wait…" : "Pause") : "Play";
  el["loop-off"].disabled = !state.range;
  if (!speedTimer) {
    el.speed.value = Math.round(state.speed * 100);
    el["speed-says"].textContent = `${el.speed.value}%`;
  }
}

function heard(u) {
  const ranged = JSON.stringify(u.range) !== JSON.stringify(state.range);
  song.update(u);
  state = u;
  if (ranged) drawRange();
  showState();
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
  el.steady.textContent =
    `Play head: ${s.fps.toFixed(0)} frames a second · ${s.dropped} dropped (${s.dropped_percent.toFixed(2)}%) · ` +
    `longest gap ${s.longest_gap_ms.toFixed(0)} ms · off by ${s.off_p95_ms.toFixed(1)} ms or less (95% of frames), ` +
    `worst ${s.off_max_ms.toFixed(1)} ms · measured for ${clockText(s.seconds)}`;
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
function showSongs() {
  const words = el.search.value.toLowerCase().split(/\s+/).filter(Boolean);
  const hits = songs.filter((s) => {
    const text = `${s.title} ${s.artist}`.toLowerCase();
    return words.every((w) => text.includes(w));
  });
  el.songs.replaceChildren(
    ...hits.slice(0, 300).map((s) => {
      const li = document.createElement("li");
      const b = document.createElement("button");
      b.append(s.title);
      const small = document.createElement("small");
      small.textContent = s.artist;
      b.append(small);
      if (current && s.path === current.path && s.song_key === current.song_key) b.setAttribute("aria-current", "true");
      b.addEventListener("click", () => void openSong(s).catch(() => {}));
      li.append(b);
      return li;
    }),
  );
}

async function loadSongs() {
  const [list, scanning] = await ask("songs");
  if (list.length !== songs.length) {
    songs = list;
    showSongs();
  }
  if (scanning) setTimeout(() => void loadSongs().catch(() => {}), 1000);
}

let opening = 0;
async function openSong(s, part) {
  const mine = ++opening;
  const key = part ?? (s.parts.find(([, name]) => /lead/i.test(name)) ?? s.parts[0])?.[0] ?? "";
  el.title.textContent = s.title;
  el.about.textContent = "Opening…";
  let c;
  try {
    c = await ask("open_song", { path: s.path, songKey: s.song_key, part: key });
  } catch (e) {
    if (mine === opening) el.about.textContent = "It couldn't be opened";
    throw e;
  }
  if (mine !== opening) return;
  chart = c;
  current = s;
  el.about.textContent = [c.artist, c.part, c.tuning, c.capo ? `capo ${c.capo}` : "", c.warning].filter(Boolean).join(" · ");
  el.part.replaceChildren(...s.parts.map(([k, name]) => new Option(name, k, false, k === key)));
  el.part.hidden = s.parts.length < 2;
  el.where.max = c.length;
  el.scroll.scrollTop = 0;
  handsOff = 0;
  drawTab();
  showSongs();
}

async function showAudio() {
  const a = await invoke("audio");
  const fill = (select, rows, picked, none) => {
    if (select.matches(":focus")) return;
    select.replaceChildren(new Option(none, ""), ...rows.map((r) => new Option(r.label, r.index, false, r.index === picked)));
  };
  fill(el.output, a.outputs, a.output, "No sound");
  fill(el.input, a.inputs, a.input, "No input");
  el["audio-says"].textContent = a.ready ? a.says : "Looking for devices…";
}

function pickAudio() {
  const v = (s) => (s.value === "" ? null : Number(s.value));
  const args = { input: v(el.input), output: v(el.output) };
  document.activeElement.blur();
  send("set_audio", args);
}

// -- controls ------------------------------------------------------------------------------------------------------

const here = () => song.at(map.ns(performance.now()));
let from = null; // a loop's start set, its end not yet

function loopFrom() {
  if (!chart) return;
  from = nearest(chart.beats, here());
  if (state.range && state.range[1] > from + 0.2) send("set_loop", { range: [from, state.range[1]] });
  else {
    send("set_loop", { range: null });
    say(`Loop from ${clockText(from)}: now set its end`);
  }
}

function loopTo() {
  if (!chart) return;
  const to = nearest(chart.beats, here());
  const section = chart.sections[lastAtOrBefore(chart.sections, here(), (s) => s.t)];
  const a = state.range?.[0] ?? from ?? section?.t ?? 0;
  if (to > a + 0.2) send("set_loop", { range: [a, to] });
  else say("The loop's end has to come after its start");
}

function loopOff() {
  from = null;
  send("set_loop", { range: null });
}

let speedTimer = null;
function setSpeed(percent) {
  const v = Math.min(150, Math.max(25, percent));
  el.speed.value = v;
  el["speed-says"].textContent = `${v}%`;
  clearTimeout(speedTimer);
  speedTimer = setTimeout(async () => {
    await ask("set_speed", { speed: v / 100 }).catch(() => {});
    speedTimer = null;
  }, 300);
}

function toBar(step) {
  if (!layout) return;
  const i = lastAtOrBefore(layout.bars, here() + 0.05, (b) => b.start) + step;
  send("seek", { t: Math.max(0, layout.bars[Math.min(layout.bars.length - 1, Math.max(0, i))].start) });
}

const go = (t) => {
  handsOff = 0;
  headRow = -1;
  send("seek", { t });
};

const foldList = () => document.body.classList.toggle("folded");
$("list").addEventListener("click", foldList);
el.play.addEventListener("click", () => chart && send("toggle_play"));
el.restart.addEventListener("click", () => go(0));
el.where.addEventListener("change", () => go(Number(el.where.value)));
el["loop-a"].addEventListener("click", loopFrom);
el["loop-b"].addEventListener("click", loopTo);
el["loop-off"].addEventListener("click", loopOff);
el.speed.addEventListener("input", () => setSpeed(Number(el.speed.value)));
const showPicture = (ms) => ($("picture-says").textContent = `${ms > 0 ? "+" : ""}${ms} ms`);
$("picture").addEventListener("input", (e) => showPicture(Number(e.target.value)));
$("picture").addEventListener("change", (e) => send("set_picture", { ms: Number(e.target.value) }));
$("lead").addEventListener("change", (e) => {
  send("set_lead_in", { lead: e.target.value });
  e.target.blur();
});
el.volume.addEventListener("input", () => send("set_volume", { volume: el.volume.value / 100 }));
el.search.addEventListener("input", showSongs);
el.part.addEventListener("change", () => void openSong(current, el.part.value).catch(() => {}));
el.output.addEventListener("change", pickAudio);
el.input.addEventListener("change", pickAudio);
el.scroll.addEventListener("wheel", () => (handsOff = performance.now() + 4000), { passive: true });

// a click goes there, a drag loops what it covers
let drag = null;
const place = (e) => {
  const r = el.tab.getBoundingClientRect();
  return layout.timeAt(e.clientX - r.left, e.clientY - r.top);
};
const dragged = (e) => {
  const [a, b] = [drag.t, place(e)].sort((x, y) => x - y);
  return [nearest(chart.beats, a), nearest(chart.beats, b)];
};
el.tab.addEventListener("pointerdown", (e) => {
  if (!layout || e.button !== 0) return;
  drag = { x: e.clientX, y: e.clientY, t: place(e), moved: false };
  el.tab.setPointerCapture(e.pointerId);
});
el.tab.addEventListener("pointermove", (e) => {
  if (!drag) return;
  drag.moved ||= Math.hypot(e.clientX - drag.x, e.clientY - drag.y) > 6;
  if (drag.moved) drawRange(dragged(e));
});
el.tab.addEventListener("pointerup", (e) => {
  if (!drag) return;
  const range = drag.moved ? dragged(e) : null;
  const t = drag.t;
  drag = null;
  if (!range) go(t);
  else if (range[1] > range[0] + 0.2) {
    handsOff = 0; // (the session goes to the loop when the song is outside it)
    send("set_loop", { range });
  } else drawRange();
});
el.tab.addEventListener("pointercancel", () => {
  drag = null;
  drawRange();
});

const KEYS = {
  " ": () => chart && send("toggle_play"),
  Tab: foldList,
  "[": loopFrom,
  "]": loopTo,
  "\\": loopOff,
  Home: () => go(0),
  ArrowLeft: () => toBar(-1),
  ArrowRight: () => toBar(1),
  "-": () => setSpeed(Number(el.speed.value) - 5),
  "=": () => setSpeed(Number(el.speed.value) + 5),
};
window.addEventListener("keydown", (e) => {
  if (e.target.matches("input[type=search], select") || e.ctrlKey || e.altKey || e.metaKey) return;
  const act = KEYS[e.key];
  if (!act) return;
  e.preventDefault();
  act();
});
// (a button clicked keeps no focus, so Space plays rather than clicking it again)
document.addEventListener("click", (e) => e.target.closest("button, input[type=range]")?.blur());

let width = 0;
new ResizeObserver(() => {
  if (el.tab.clientWidth === width) return;
  width = el.tab.clientWidth;
  drawTab();
}).observe(el.tab);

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
  await ask("toggle_play");
  await report();
  must(summary && summary.frames > 0, "no frames were measured");
}

async function start() {
  await syncClock(15);
  const channel = new Channel();
  channel.onmessage = heard;
  await invoke("subscribe", { channel });
  requestAnimationFrame(frame);
  setInterval(showPlace, 100);
  setInterval(() => void report().catch(() => {}), 1000);
  setInterval(() => void syncClock(4).catch(() => {}), 10_000);
  setInterval(() => void showAudio().catch(() => {}), 2000);
  await showAudio();
  // (the slider where quickRS's saved volume is, so touching it doesn't jump)
  el.volume.value = Math.round((await invoke("audio")).volume * 100);
  $("lead").value = await invoke("lead_in");
  $("picture").value = await invoke("picture");
  showPicture(Number($("picture").value));
  await loadSongs();
  const seconds = await invoke("selftest_seconds");
  if (seconds !== null) {
    const problem = await selftest(seconds).then(() => null, (e) => String(e));
    await invoke("selftest_done", { problem });
  }
}
start().catch((e) => say(String(e)));
