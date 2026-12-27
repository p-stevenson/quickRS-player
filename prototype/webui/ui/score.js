// What the session says of your playing: each note's mark on the tab, and the score in the sidebar.

const MARKS = ["", "hit", "off", "off", "missed"];
/** The quietest level the meter shows (dB). */
const FLOOR = -60;

/** 0..1 along the meter for a peak of 0..1. */
export function along(peak) {
  return peak > 0 ? Math.min(1, Math.max(0, 1 - (20 * Math.log10(peak)) / FLOOR)) : 0;
}

export const percent = (f) => (f === null || f === undefined ? "–" : `${Math.round(f * 100)}%`);

export class Marks {
  constructor() {
    this.open([]);
  }

  /** Another chart's notes, not yet marked. */
  open(notes) {
    this.marks = [];
    this.notes = new Map();
    notes.forEach((n, i) => {
      if (n.group === null) return;
      if (!this.notes.has(n.group)) this.notes.set(n.group, []);
      this.notes.get(n.group).push(i);
    });
  }

  /** `changed`: [group, mark] pairs. */
  take(changed, els) {
    for (const [group, mark] of changed) {
      this.show(group, this.marks[group] ?? 0, mark, els);
      this.marks[group] = mark;
    }
  }

  /** The tab was drawn again. */
  redraw(els) {
    this.marks.forEach((mark, group) => this.show(group, 0, mark, els));
  }

  show(group, was, mark, els) {
    if (MARKS[was] === MARKS[mark]) return;
    for (const i of this.notes.get(group) ?? []) {
      if (MARKS[was]) els[i]?.classList.remove(MARKS[was]);
      if (MARKS[mark]) els[i]?.classList.add(MARKS[mark]);
    }
  }
}

let shown = {};
/** The score, touching only what changed. */
export function showScore($, u, looping) {
  const set = (id, text) => {
    if (shown[id] === text) return;
    shown[id] = text;
    $(id).textContent = text;
  };
  const on = u.input === "on";
  $("score-on").hidden = !on;
  $("score-off").hidden = on;
  set("score-off", u.input === "none" ? "Pick your guitar's input under Sound to be scored." : "Pick your guitar's channel under Sound to be scored.");
  set("score-best", u.best === null ? "" : `best ${percent(u.best)}`);
  const { hit, off, missed, streak } = u.tally;
  set("accuracy", percent(u.accuracy));
  set("streak", String(streak));
  set("n-hit", String(hit));
  set("n-off", String(off));
  set("n-missed", String(missed));
  [hit, off, missed].forEach((n, i) => ($("score-bar").children[i].style.flexGrow = n));
  $("last-pass").hidden = !looping;
  set("last-pass", u.last_pass === null ? "Last time round: –" : `Last time round: ${percent(u.last_pass)}`);
}

export function showLevel($, peak) {
  const meter = $("input-level").querySelector(".meter");
  meter.firstElementChild.style.transform = `scaleX(${along(peak).toFixed(3)})`;
  meter.classList.toggle("loud", peak >= 0.99);
}
