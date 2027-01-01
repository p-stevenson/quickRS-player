// The Home page: what you played last, and every song.
import { keep, kept } from "./look.js";

const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);
const PAGE = 200; // rows added at a time

export const length = (s) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
const make = (name, cls, ...inside) => {
  const e = document.createElement(name);
  if (cls) e.className = cls;
  e.append(...inside);
  return e;
};
const idOf = (s) => `${s.path}|${s.song_key}`;
export const mainPart = (s) => (s.parts.find(([, name]) => /lead/i.test(name)) ?? s.parts[0])?.[0] ?? "";

// -- covers: asked for as they come into view, two at a time ---------------------------------------------------------

const covers = new Map();
const waiting = [];
let asking = 0;
function nextCover() {
  while (asking < 2 && waiting.length) {
    const { box, song } = waiting.pop();
    if (!box.isConnected) continue;
    asking++;
    invoke("art", { path: song.path, songKey: song.song_key })
      .catch(() => null)
      .then((url) => {
        covers.set(idOf(song), url);
        showCover(box, url);
        asking--;
        nextCover();
      });
  }
}
function showCover(box, url) {
  if (!url) return;
  const img = make("img");
  img.src = url;
  img.alt = "";
  box.replaceChildren(img);
}
const seen = new IntersectionObserver((entries) => {
  for (const e of entries) {
    if (!e.isIntersecting) continue;
    seen.unobserve(e.target);
    waiting.push({ box: e.target, song: e.target.song });
  }
  nextCover();
});
function cover(song) {
  const box = make("span", "cover", (song.title[0] ?? "").toUpperCase());
  box.setAttribute("aria-hidden", "true");
  if (covers.has(idOf(song))) showCover(box, covers.get(idOf(song)));
  else if (song.path) {
    box.song = song;
    seen.observe(box);
  }
  return box;
}

// -- played lately ---------------------------------------------------------------------------------------------------

const played = kept("played", { songs: [] });
/** The song's place, kept for Carry on. */
export function remember(song, part, t) {
  const row = { path: song.path, song_key: song.song_key, title: song.title, artist: song.artist, part, t, at: Date.now() };
  const all = [row, ...played.songs.filter((s) => idOf(s) !== idOf(song))];
  played.songs = all.slice(0, 400);
  keep("played", played);
}
function ago(at) {
  const day = (d) => new Date(d).setHours(0, 0, 0, 0);
  const days = Math.round((day(Date.now()) - day(at)) / 86_400_000);
  return days <= 0 ? "Today" : days === 1 ? "Yesterday" : `${days} days ago`;
}

// -- the page --------------------------------------------------------------------------------------------------------

let songs = [];
let open = () => {};
const sort = kept("sort", { by: "artist", dir: 1 });
const KEYS = {
  title: (s) => s.title.toLowerCase(),
  artist: (s) => s.artist.toLowerCase(),
  tuning: (s) => s.tuning,
  parts: (s) => s.parts.map(([, name]) => name).join(", "),
  level: (s) => s.level ?? 99,
  played: (s) => -(s.at ?? 0),
  length: (s) => s.length,
};

function hits() {
  const words = $("search").value.toLowerCase().split(/\s+/).filter(Boolean);
  const [tuning, level] = [$("tuning").value, $("level").value];
  const [lo, hi] = level ? level.split("-").map(Number) : [];
  const key = KEYS[sort.by] ?? KEYS.artist;
  const order = (a, b) => (typeof a === "number" ? a - b : a.localeCompare(b));
  return songs
    .filter((s) => {
      const text = `${s.title} ${s.artist}`.toLowerCase();
      if (!words.every((w) => text.includes(w))) return false;
      return (!tuning || s.tuning === tuning) && (!level || (s.level >= lo && s.level <= hi));
    })
    .sort((a, b) => !!a.path - !!b.path || sort.dir * order(key(a), key(b)) || order(KEYS.title(a), KEYS.title(b)));
}

function songRow(s) {
  const title = make("button", "song-title", s.title);
  const level = make("span", "level");
  if (s.level) {
    const bar = make("span", "level-bar", make("span"));
    bar.firstChild.style.width = `${s.level * 10}%`;
    level.append(make("span", "mono", s.level), bar);
  }
  const cells = [
    make("span", "song-name", cover(s), title),
    s.artist,
    s.tuning,
    s.parts.map(([, name]) => name).join(", "),
    level,
    s.at ? ago(s.at) : "–",
    make("span", "mono", s.length > 0 ? length(s.length) : "–"),
  ];
  const tr = make("tr", "", ...cells.map((c) => make("td", "", c)));
  tr.addEventListener("click", () => open(s));
  return tr;
}

let list = [];
let shown = 0;
function more() {
  const rows = list.slice(shown, shown + PAGE).map(songRow);
  shown += rows.length;
  $("songs").append(...rows);
}
export function showSongs() {
  list = hits();
  shown = 0;
  $("songs").replaceChildren();
  $("list").scrollTop = 0;
  more();
  const real = list.filter((s) => s.path).length;
  $("count").textContent = `${real} ${real === 1 ? "song" : "songs"}${scanning ? ", still reading your folders…" : ""}`;
  for (const th of document.querySelectorAll("#home th")) {
    const mine = th.dataset.by === sort.by;
    th.ariaSort = mine ? (sort.dir > 0 ? "ascending" : "descending") : "none";
  }
}

export function showHome() {
  const known = new Map(songs.map((s) => [idOf(s), s]));
  for (const s of songs) s.at = undefined;
  const recent = [];
  for (const p of played.songs) {
    const s = known.get(idOf(p));
    if (!s) continue;
    s.at = p.at;
    if (recent.length < 7) recent.push([s, p]);
  }
  $("cards").hidden = recent.length === 0;
  if (recent.length) {
    const [s, p] = recent[0];
    const name = (key) => s.parts.find(([k]) => k === key)?.[1] ?? "";
    const from = p.t > 5 && p.t < s.length - 10 ? p.t : 0;
    const act = (text, cls, part, t) => {
      const b = make("button", cls, text);
      b.addEventListener("click", () => open(s, part, t));
      return b;
    };
    const buttons = [act(from ? `Carry on at ${length(from)}` : `Open ${name(p.part)}`, "main", p.part, from)];
    if (from) buttons.push(act("From the start", "", p.part, 0));
    for (const [k, n] of s.parts) if (k !== p.part && buttons.length < 5) buttons.push(act(n, "", k, 0));
    $("carry").replaceChildren(
      cover(s),
      make(
        "div",
        "carry-text",
        make("div", "carry-title", s.title),
        make("div", "quiet", [s.artist, name(p.part), `played ${ago(p.at).toLowerCase()}`].filter(Boolean).join(" · ")),
        make("div", "carry-buttons", ...buttons),
      ),
    );
    $("recent").replaceChildren(
      ...recent.slice(1).map(([r, q]) => {
        const text = make("span", "recent-text", make("span", "recent-title", r.title), make("span", "quiet small", r.artist));
        const b = make("button", "recent-song", cover(r), text, make("span", "quiet small", ago(q.at)));
        b.addEventListener("click", () => open(r, q.part));
        return b;
      }),
    );
    $("recent-card").hidden = recent.length < 2;
  }
  showSongs();
}

let scanning = false;
/** Takes the session's songs. */
export function setSongs(rows, stillReading) {
  const same = rows.length === songs.length && scanning === stillReading;
  scanning = stillReading;
  if (same) return;
  const top = $("list").scrollTop;
  songs = rows;
  const tuning = $("tuning").value;
  const names = [...new Set(songs.map((s) => s.tuning).filter(Boolean))].sort();
  $("tuning").replaceChildren(new Option("Any tuning", ""), ...names.map((n) => new Option(n)));
  $("tuning").value = names.includes(tuning) ? tuning : "";
  showHome();
  $("list").scrollTop = top;
}

export function startHome(openSong) {
  open = openSong;
  for (const id of ["search", "tuning", "level"]) $(id).addEventListener("input", showSongs);
  $("random").addEventListener("click", () => {
    const some = hits().filter((s) => s.path);
    if (some.length) open(some[Math.floor(Math.random() * some.length)]);
  });
  for (const th of document.querySelectorAll("#home th")) {
    th.firstElementChild.addEventListener("click", () => {
      const by = th.dataset.by;
      sort.dir = sort.by === by ? -sort.dir : 1;
      sort.by = by;
      keep("sort", sort);
      showSongs();
    });
  }
  $("list").addEventListener("scroll", () => {
    const l = $("list");
    if (shown < list.length && l.scrollTop + l.clientHeight > l.scrollHeight - 600) more();
  });
}
