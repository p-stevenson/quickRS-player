// How notes are played: the signs on the tab with their tooltips, the rhythm under strummed bars, and the Technique
// section of the left panel. What's drawn is worked out first, as plain lists, then put on the page.
import { lastAtOrBefore } from "./layout.js";
import { svg } from "./side.js";

const P = (d, more = {}) => ["path", { d, ...more }];
const T = (x, y, text, more = {}) => ["text", { x, y, class: "says", ...more }, text];
const bold = (x, text, y = 39.4) => T(x, y, text, { class: "fret" });
const string = (y = 34) => P(`M0 ${y}H84`, { class: "string" });
const fill = { class: "fill" };

/** By the names src/chart.rs gives them: the name, one line on how to play it, and its picture (84 by 52). */
export const WAYS = {
  hammer: ["Hammer-on", "Sound it with a fretting finger, no pick", [P("M27 25Q42 13 57 25"), T(42, 17, "H"), bold(24, "5"), bold(60, "7")]],
  pull: ["Pull-off", "Flick the finger off to sound the note under it", [P("M27 25Q42 13 57 25"), T(42, 17, "P"), bold(24, "7"), bold(60, "5")]],
  tap: ["Tap", "Hammer it with a picking-hand finger", [T(42, 17, "T"), bold(42, "12")]],
  mute: ["Muted note", "Touch the string without pressing: a click, no pitch", [bold(42, "x")]],
  harmonic: ["Harmonic", "Touch the string right over the fret wire, don't press", [bold(42, "<12>")]],
  pinch: ["Pinch harmonic", "Let your picking thumb graze the string just after the pick", [T(42, 17, "P.H."), bold(42, "7")]],
  bend: ["Bend", "Push the string until it sounds 2 frets higher (½: 1 fret)", [P("M36 34C48 34 50 28 50 19"), P("M46 20h8l-4 -7z", fill), T(64, 19, "full"), bold(28, "8")]],
  slide: ["Slide", "Keep pressing as you slide to the next note", [P("M33 38L51 30"), bold(24, "5"), bold(60, "7")]],
  slideoff: ["Slide off", "Slide away as the note ends, easing off the pressure", [P("M40 38L56 30"), bold(30, "3")]],
  vibrato: ["Vibrato", "Rock the string up and down a little as it rings", [P(wave(26, 15, 7)), bold(32, "7")]],
  palm: ["Palm mute", "Rest your picking palm on the strings by the bridge", [T(20, 46, "P.M."), P("M36 42H70", { class: "dashed" }), P("M70 38v8"), ...[20, 43, 66].map((x) => bold(x, "0", 25.4))], 20],
  accent: ["Accent", "Pick it harder than the notes around it", [T(42, 18, ">"), bold(42, "3")]],
  tremolo: ["Tremolo picking", "Pick fast and evenly, down-up, for its length", [P(slashes(42, 16)), bold(42, "5")]],
  slap: ["Slap", "Bounce the side of your thumb off the string", [T(42, 17, "S"), bold(42, "3")]],
  pop: ["Pop", "Hook a finger under the string and let it snap back", [T(42, 17, "P"), bold(42, "5")]],
};
const LANE = { tap: "T", pinch: "P.H.", slap: "S", pop: "P", accent: ">" };

function wave(x, y, n) {
  return `M${x} ${y}${Array.from({ length: n }, (_, i) => `q2.5 ${i % 2 ? 4 : -4} 5 0`).join("")}`;
}
function slashes(x, y) {
  return [-3.5, 0, 3.5].map((d) => `M${x - 5} ${y + d + 1.5}l10 -3`).join("");
}
const put = (parent, items) => items.forEach(([name, attrs, text]) => svg(parent, name, attrs, text));

export function picture(way) {
  const s = svg(null, "svg", { viewBox: "0 0 84 52", class: "way", "aria-hidden": "true" });
  const [, , items, y] = WAYS[way];
  put(s, [string(y), ...items]);
  return s;
}

/** A bend as tab writes it: "full" for a whole step, "½", "1½"... */
export function bendText(half) {
  const quarters = Math.round((half ?? 0) * 2);
  if (quarters === 4) return "full";
  return `${Math.floor(quarters / 4) || ""}${["", "¼", "½", "¾"][quarters % 4]}`;
}

/** A note's tooltip: a line for each way it's played; null for a plain one. */
export function tip(note) {
  const line = (way) => {
    let [name, how] = WAYS[way];
    if (way === "slide") how = `Keep pressing as you slide to fret ${note.to}`;
    if (way === "bend" && note.bend) {
      const frets = Math.round(note.bend * 2) / 2;
      how = frets < 1 ? "Push the string a touch sharp" : `Push the string until it sounds ${frets} ${frets === 1 ? "fret" : "frets"} higher`;
    }
    return `${name}: ${how}`;
  };
  const lines = [...(note.tech ?? []).map(line), ...(note.group === null ? ["Not scored: the song leaves this note out of the score"] : [])];
  return lines.join("\n") || null;
}

/** A note's fret as the tab counts it (NaN for a muted one). */
const tabFret = (n) => Number.parseInt(n.token.replace("<", ""), 10);

/** For each note, the ones before and after it on its string (undefined: none). */
export function neighbours(notes) {
  const out = notes.map(() => ({}));
  const last = {};
  notes.forEach((n, k) => {
    const p = last[n.string];
    if (p !== undefined) [out[k].before, out[p].after] = [p, k];
    last[n.string] = k;
  });
  return out;
}

/** The stretches played with the palm down: the times of each one's first and last notes. */
export function palmRuns(notes) {
  const runs = [];
  let run = null;
  for (let k = 0; k < notes.length; ) {
    const t = notes[k].t;
    let palm = false;
    for (; k < notes.length && notes[k].t - t < 0.01; k++) palm ||= !!notes[k].tech?.includes("palm");
    if (!palm) run = null;
    else if (run && t - run[1] < 2) run[1] = t;
    else runs.push((run = [t, t]));
  }
  return runs;
}

/** The signs of bar `i`: [{tip, items}]. `ks`: its notes, `x` and `half`: where each of the chart's notes is and half
 * its number's width, `near`: `neighbours`, `runs`: `palmRuns`. */
export function signs({ layout, notes, i, ks, x, half, near, runs }) {
  const bar = layout.bars[i];
  const { digits } = layout.size;
  const lane = layout.top - 11;
  const right = bar.x + bar.w;
  const rowOf = (k) => layout.bars[layout.barIndex(notes[k].t)].row;
  const out = [];
  let words = { t: -1, said: new Set(), end: 0 };
  let last = { text: "", end: -Infinity };
  for (const [j, k] of ks.entries()) {
    const n = notes[k];
    if (!n.tech) continue;
    const y = layout.stringY(n.string) + 0.5;
    const items = [];
    const { before, after } = near[k];
    const has = (way) => n.tech.includes(way);
    if (words.t < 0 || n.t - words.t > 0.01) words = { t: n.t, said: new Set(), end: x[k] - 5 };
    // the first note that comes after this one, on any string
    let next = right - 6;
    for (let m = j + 1; m < ks.length; m++) {
      if (notes[ks[m]].t - n.t > 0.01) {
        next = x[ks[m]];
        break;
      }
    }

    if (has("hammer") || has("pull")) {
      const from = before !== undefined && rowOf(before) === bar.row && n.t - notes[before].t < 2.5 ? x[before] + 3 : x[k] - 18;
      const [a, b, up] = [from, x[k] - 3, y - digits * 0.6];
      items.push(P(`M${f(a)} ${f(up)}Q${f((a + b) / 2)} ${f(up - 10)} ${f(b)} ${f(up)}`), T(f((a + b) / 2), f(up - 7), has("hammer") ? "H" : "P"));
    }
    if (has("slide")) {
      const lands = after !== undefined && rowOf(after) === bar.row && tabFret(notes[after]) === n.to;
      const rise = n.to < tabFret(n) ? -4 : 4;
      const a = x[k] + half[k] + 2;
      const b = lands ? x[after] - half[after] - 2 : a + 14;
      if (b - a >= 5) items.push(P(`M${f(a)} ${f(y + rise)}L${f(b)} ${f(y - rise)}`));
      // (no room between the numbers: over them)
      else items.push(P(`M${f(x[k] + 4)} ${f(y - digits * 0.6 - 3 + rise / 2)}L${f(x[after] - 4)} ${f(y - digits * 0.6 - 3 - rise / 2)}`));
      // (where it ends, when no note there says so)
      if (!lands && (after === undefined || x[after] - x[k] > 46 || rowOf(after) !== bar.row)) items.push(T(f(b + 9), f(y + 4), String(n.to)));
    }
    if (has("slideoff")) {
      const rise = n.to < tabFret(n) ? -4 : 4;
      const a = x[k] + half[k] + 2;
      const b = after !== undefined && x[after] > x[k] ? Math.max(a + 5, Math.min(a + 16, x[after] - half[after] - 3)) : a + 16;
      items.push(P(`M${f(a)} ${f(y + rise)}L${f(b)} ${f(y - rise)}`));
    }
    if (has("bend")) {
      const a = x[k] + half[k] + 1;
      const to = a + Math.max(5, Math.min(13, next - a - 7));
      items.push(P(`M${f(a)} ${f(y)}C${f(to - 1)} ${f(y)} ${f(to)} ${f(y - 6)} ${f(to)} ${lane + 4}`), P(`M${f(to - 4)} ${lane + 5}h8l-4 -7z`, fill));
      const text = bendText(n.bend);
      if (text) items.push(T(f(to), lane - 4, text));
    }
    for (const way in LANE) {
      const text = LANE[way];
      if (!has(way) || words.said.has(text)) continue;
      words.said.add(text);
      const w = text.length * 5.5;
      const at = words.end + 5 + (words.said.size > 1 ? w / 2 : 0);
      // (the same word again right beside it says nothing more)
      if (text === last.text && at - w / 2 < last.end + 2) continue;
      items.push(T(f(at), lane, text));
      last = { text, end: at + w / 2 };
      words.end = at + w / 2;
    }
    if (has("tremolo") && !words.said.has("tr")) {
      words.said.add("tr");
      items.push(P(slashes(f(x[k]), lane - 4)));
    }
    if (has("vibrato") && !words.said.has("~")) {
      words.said.add("~");
      const a = words.said.size > 1 || has("bend") ? Math.max(words.end + 2, x[k] + (has("bend") ? half[k] + 26 : 0)) : x[k] - 6;
      const b = Math.min(next - 7, layout.xIn(bar, n.t + n.sustain));
      items.push(P(wave(f(a), lane - 3, Math.max(3, Math.min(40, Math.round((b - a) / 5))))));
    }
    if (items.length) out.push({ tip: tip(n), items });
  }
  // palm mutes, under the strings: named where they start and at each row, a dashed line as long as they last
  const y = layout.bottom + 17;
  for (const [a, b] of runs) {
    if (a >= bar.end || b < bar.start || !ks.length) continue;
    const starts = layout.barIndex(a) === i;
    const ends = layout.barIndex(b) === i;
    if (layout.barIndex(a) > i || layout.barIndex(b) < i) continue;
    const from = starts ? layout.xIn(bar, a) - 5 : bar.x;
    const named = starts || layout.rows[bar.row].first === i;
    const at = named ? (starts ? from : bar.x + 8) : from;
    const to = ends ? layout.xIn(bar, b) + 6 : right;
    const line = named ? at + 29 : at;
    const items = named ? [T(f(at), y + 4, "P.M.", { class: "says from" })] : [];
    if (to > line + 3) {
      items.push(P(`M${f(line)} ${y}H${f(to)}`, { class: "dashed" }));
      if (ends) items.push(P(`M${f(to)} ${y - 4}v8`));
    }
    out.push({ tip: `${WAYS.palm[0]}: ${WAYS.palm[1]}`, items });
  }
  return out;
}
const f = (v) => Math.round(v * 10) / 10;

// -- rhythm --------------------------------------------------------------------------------------------------------

/** The note values under bar `i`, as what to draw. `values`: the bar's, `before`: the one just before them. */
export function rhythm({ layout, i, values, before }) {
  if (!values.length) return [];
  const bar = layout.bars[i];
  const top = layout.rhythmY;
  const end = top + 15;
  const mid = top + 8;
  const x = values.map((v) => layout.xIn(bar, v.t));
  let stems = "";
  let beams = "";
  let ties = "";
  const items = [];
  // a beat's short values share a beam; a rest breaks it
  const runs = [];
  values.forEach((v, k) => {
    if (v.rest || v.flags < 1) return;
    const run = runs.at(-1);
    if (run && run.at(-1) === k - 1 && values[k - 1].beat === v.beat) run.push(k);
    else runs.push([k]);
  });
  for (const run of runs) {
    if (run.length === 1) {
      const [k] = run;
      for (let l = 0; l < values[k].flags; l++) stems += `M${f(x[k])} ${end - l * 4}q1 -4 6 -5`;
      continue;
    }
    for (let l = 1; l <= 3; l++) {
      const y = end - 1.2 - (l - 1) * 4;
      run.forEach((k, j) => {
        if (values[k].flags < l) return;
        const [p, n] = [run[j - 1], run[j + 1]];
        const reach = (o) => o !== undefined && values[o].flags >= l;
        if (reach(n)) beams += `M${f(x[k] - 0.6)} ${f(y)}H${f(x[n] + 0.6)}`;
        else if (!reach(p)) beams += n !== undefined ? `M${f(x[k])} ${f(y)}h6` : `M${f(x[k])} ${f(y)}h-6`;
      });
    }
  }
  values.forEach((v, k) => {
    const at = f(x[k]);
    if (v.rest) items.push(...rest(at, mid, v.flags));
    else if (v.flags === -2) items.push(["ellipse", { cx: at, cy: mid, rx: 4.5, ry: 3 }]);
    else stems += `M${at} ${top}V${v.flags === -1 ? mid : end}`;
    if (v.dot) items.push(["circle", { cx: f(at + 5), cy: v.rest ? mid - 2 : top + 5, r: 1.4, class: "fill" }]);
    if (v.tied) {
      const from = k ? x[k - 1] : before && layout.barAt(before.t).row === bar.row ? layout.xIn(layout.barAt(before.t), before.t) : x[k] - 16;
      ties += `M${f(from + 1)} ${end + 2}Q${f((from + x[k]) / 2)} ${end + 8} ${f(x[k] - 1)} ${end + 2}`;
    }
    // a "3" under each beat of triplets
    if (v.triplet && !(values[k - 1]?.triplet && values[k - 1].beat === v.beat)) {
      let to = k;
      while (values[to + 1]?.triplet && values[to + 1].beat === v.beat) to++;
      items.push(T(f((x[k] + x[to]) / 2), end + 10, "3"));
    }
  });
  if (stems) items.push(P(stems));
  if (beams) items.push(P(beams, { class: "beam" }));
  if (ties) items.push(P(ties));
  return items;
}

function rest(x, y, flags) {
  if (flags < 0) return [P(`M${f(x - 6)} ${y}h12`), P(`M${f(x - 3.5)} ${flags === -2 ? y : y - 3.5}h7v3.5h-7z`, fill)];
  if (flags === 0) return [P(`M${f(x - 2)} ${y - 7}l4 4.500q-4 3 .5 6.500q-5 -1.500 -2.500 3.500`)];
  const out = [P(`M${f(x + 3)} ${y - 5}l-4 ${8 + flags * 2}`)];
  for (let l = 0; l < flags; l++) {
    const at = [x - 3 - l, y - 4 + l * 4];
    out.push(["circle", { cx: f(at[0]), cy: f(at[1]), r: 1.5, class: "fill" }], P(`M${f(at[0])} ${f(at[1])}q3 2 ${f(5.6)} 0`));
  }
  return out;
}

/** Puts signs or values on the page, in `parent`. */
export function draw(parent, cls, items, says) {
  const g = svg(parent, "g", { class: cls });
  if (says) svg(g, "title", {}, says);
  // (a wider, unseen line to point at)
  if (says) for (const [name, attrs] of items) if (name === "path") svg(g, "path", { d: attrs.d, class: "reach" });
  put(g, items);
}

// -- the Technique section -----------------------------------------------------------------------------------------

/** What's used from `a` to `b`: [[way, how many times]], in the order they come (strings struck together count once). */
export function waysIn(notes, a, b) {
  const seen = new Map();
  for (let k = lastAtOrBefore(notes, a - 0.02, (n) => n.t) + 1; k < notes.length && notes[k].t < b - 0.02; k++) {
    for (const way of notes[k].tech ?? []) {
      const had = seen.get(way);
      if (!had) seen.set(way, { count: 1, t: notes[k].t });
      else if (notes[k].t - had.t > 0.01) Object.assign(had, { count: had.count + 1, t: notes[k].t });
    }
  }
  return [...seen].map(([way, { count }]) => [way, count]);
}

/** The section: a phrase's techniques, which stay put while it plays, with the one being played lit. Its card is the
 * one at the play head while the song is stopped; or one you click, until the phrase changes or you move. */
export class TechniquePanel {
  constructor($) {
    this.$ = $;
    this.again();
  }

  /** Everything is drawn again the next time. */
  again() {
    this.key = this.at = this.card = this.picked = null;
    this.list = [];
  }

  /** `span`: the phrase or the loop, `now`: the notes at the play head, from and to, `bar`: the one it's in. */
  show({ chart, layout, span, looped, now, playing, bar }) {
    const key = `${chart.id} ${span}`;
    if (key !== this.key) {
      this.key = key;
      this.list = waysIn(chart.notes, ...span);
      this.picked = null;
      this.drawChips(looped ? "in this loop" : "in this phrase");
      this.at = null;
    }
    const at = `${now.from} ${now.to} ${playing} ${bar}`;
    if (at === this.at) return;
    if (!playing && this.stopped && this.stopped !== `${now.to}`) this.picked = null;
    this.stopped = playing ? null : `${now.to}`;
    this.at = at;
    const played = new Set(chart.notes.slice(now.from, now.to).flatMap((n) => n.tech ?? []));
    for (const [way] of this.list) this.chips.get(way).classList.toggle("now", played.has(way));
    const has = (way) => this.list.some(([w]) => w === way);
    let card = this.picked ?? (playing && has(this.card) ? this.card : null);
    if (!card && !playing) card = [...played].find(has) ?? this.coming(chart.notes, now.to, span[1]);
    this.show1(card ?? this.list[0]?.[0] ?? null);
    this.$("technique-next").textContent = this.nextNew(chart.notes, layout, span[1], bar);
  }

  coming(notes, from, end) {
    for (let k = from; k < notes.length && notes[k].t < end - 0.02; k++) if (notes[k].tech) return notes[k].tech[0];
    return null;
  }

  /** The next technique this phrase doesn't have: "Bend in 3 bars". */
  nextNew(notes, layout, end, bar) {
    for (let k = lastAtOrBefore(notes, end - 0.02, (n) => n.t) + 1; k < notes.length; k++) {
      const way = notes[k].tech?.find((w) => !this.list.some(([x]) => x === w));
      if (!way) continue;
      const n = layout.barIndex(notes[k].t + 1e-3) - bar;
      return n > 0 ? `${WAYS[way][0]} in ${n} ${n === 1 ? "bar" : "bars"}` : "";
    }
    return "";
  }

  show1(way) {
    if (way === this.card && way) return;
    this.card = way;
    this.$("technique-card").hidden = !way;
    if (!way) return;
    this.$("technique-picture").replaceChildren(picture(way));
    this.$("technique-name").textContent = WAYS[way][0];
    this.$("technique-how").textContent = WAYS[way][1];
    for (const [w, b] of this.chips) b.setAttribute("aria-pressed", w === way);
  }

  drawChips(where) {
    this.card = null;
    this.chips = new Map(
      this.list.map(([way, count]) => {
        const b = document.createElement("button");
        b.className = "chip";
        b.append(`${WAYS[way][0]} `, document.createElement("span"));
        b.lastChild.textContent = count;
        b.title = `${count === 1 ? "Once" : `${count} times`} ${where}`;
        b.addEventListener("click", () => {
          this.picked = way;
          this.show1(way);
        });
        return [way, b];
      }),
    );
    this.$("technique-none").hidden = this.list.length > 0;
    this.$("technique-none").textContent = `No techniques ${where}.`;
    this.$("technique-chips").replaceChildren(...this.chips.values());
  }
}
