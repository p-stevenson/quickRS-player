// Teacher in the sidebar: each phrase's level, and what moves it next.
import { lastAtOrBefore } from "./layout.js";

const NEXT = {
  one: "One level: nothing to pick here",
  locked: "Locked: it stays at this level",
  mastered: "Mastered",
  hand: "It stays where you put it",
  easing: "One more miss takes notes away",
};
/** What happens next to a phrase, in words. */
export function nextWords(p, { looping, byNote, goal }) {
  if (p.shown !== p.level) return `Level ${p.level} from its next turn`;
  if (p.next === "top" && !goal.notes) return "Every note shows";
  if (!["top", "easing", "clean", "clean2"].includes(p.next)) return NEXT[p.next];
  if (byNote) return "Levels hold in note by note";
  if (looping) return "The loop's goal decides";
  if (p.next === "easing") return NEXT.easing;
  return `${goal.target}%${p.next === "clean2" ? " twice in a row" : ""} ${p.next === "top" ? "masters it" : "adds notes"}`;
}

export const phraseAt = (phrases, t) => Math.max(0, lastAtOrBefore(phrases, t + 1e-3, (p) => p[0]));

/** A phrase's stretch, to loop: its start and the next one's. */
export const phraseSpan = (chart, i) => [Math.max(0, chart.phrases[i][0]), chart.phrases[i + 1]?.[0] ?? chart.length];

export class TeacherPanel {
  /** `go`: a phrase was picked, by its number. */
  constructor($, go) {
    Object.assign(this, { $, go, chart: null, view: null, here: -1, key: "" });
  }

  /** Another song or part. */
  open(chart) {
    Object.assign(this, { chart, view: null, here: -1, key: "" });
    const { $ } = this;
    const levels = chart.phrases.length > 0;
    $("levels").hidden = !levels;
    $("one-level").hidden = levels;
    $("teacher-level").textContent = "";
    this.bars = chart.phrases.map((_, i) => {
      const [from, to] = phraseSpan(chart, i);
      const b = document.createElement("button");
      b.style.flex = `${Math.max(0.1, to - from)} 0 0`;
      b.append(document.createElement("span"));
      b.addEventListener("click", () => this.go(i));
      return b;
    });
    $("phrase-bars").replaceChildren(...this.bars);
  }

  /** What the session said. */
  take(view) {
    this.view = view;
    const { $ } = this;
    if (view.level === null || !this.chart) return;
    const says = `${Math.round(view.level * 100)}%`;
    $("teacher-level").textContent = $("song-level").textContent = says;
    const on = view.phrases.map((p, i) => [p, this.chart.phrases[i][1]]).filter(([, top]) => top > 0);
    const mastered = on.filter(([p]) => p.mastered).length;
    $("mastered").textContent = mastered ? `${mastered} mastered` : "";
    $("mastered").title = `${mastered} of ${on.length} phrases mastered`;
    $("song-harder").disabled = on.every(([p, top]) => p.level >= top);
    $("song-easier").disabled = on.every(([p]) => p.level <= 0);
    view.phrases.forEach((p, i) => {
      const top = this.chart.phrases[i][1];
      const b = this.bars[i];
      b.firstChild.style.height = top > 0 ? `${Math.max(8, (100 * p.level) / top)}%` : "8%";
      b.classList.toggle("mastered", p.mastered);
      b.classList.toggle("locked", p.locked);
      b.title = `Phrase ${i + 1}: ${top > 0 ? `level ${p.level} of ${top}` : "one level"}. Click to loop it, or stop.`;
    });
    this.key = "";
  }

  /** The phrase at `t`, a few times a second; touches the page only when something changed. */
  show(t, how) {
    if (!this.view || !this.chart?.phrases.length) return;
    const { $ } = this;
    const i = phraseAt(this.chart.phrases, t);
    const p = this.view.phrases[i];
    const top = this.chart.phrases[i][1];
    const words = nextWords(p, { ...how, goal: this.view.goal });
    const key = JSON.stringify([i, p, words]);
    if (key === this.key) return;
    this.key = key;
    this.bars[this.here]?.classList.remove("here");
    this.bars[i].classList.add("here");
    this.here = i;
    $("phrase-level").textContent = top > 0 ? `${p.level}/${top}` : "–";
    $("phrase-easier").disabled = top <= 0 || p.level <= 0;
    $("phrase-harder").disabled = top <= 0 || p.level >= top;
    $("phrase-lock").disabled = top <= 0;
    $("phrase-lock").setAttribute("aria-pressed", p.locked);
    $("phrase-level").title = words;
    $("phrase-level").classList.toggle("quiet", p.shown !== p.level);
  }
}

/** The goal in the same section: what it is, and in a loop the passes in a row so far and the last passes. */
export class GoalPanel {
  /** `change` takes another goal, `start` the speed to start at (percent). */
  constructor($, change, start) {
    this.$ = $;
    this.key = "";
    this.reached = null;
    const fill = (id, values, words) => $(id).replaceChildren(...values.map((v) => new Option(words(v), v)));
    fill("goal-target", [100, 95, 90, 85, 80, 75, 70, 60, 50], (v) => `${v}%`);
    fill("goal-times", [1, 2, 3, 4, 5, 6], String);
    const speeds = Array.from({ length: 17 }, (_, i) => 130 - i * 5);
    fill("goal-start", speeds, (v) => `${v}%`);
    fill("goal-top", speeds, (v) => `${v}%`);
    $("goal-start").addEventListener("change", (e) => {
      start(Number(e.target.value));
      e.target.blur();
    });
    for (const what of ["target", "times", "top"]) {
      $(`goal-${what}`).addEventListener("change", (e) => {
        change({ ...this.goal, [what]: Number(e.target.value) });
        e.target.blur();
      });
    }
    for (const what of ["speed", "notes", "next"]) {
      $(`goal-${what}`).addEventListener("click", () => change({ ...this.goal, [what]: !this.goal[what] }));
    }
  }

  /** `level` is null for a part with one level: it can't get harder. */
  show({ goal, streak, reached, passes, level }, start, looping, byNote) {
    this.goal = goal;
    const key = JSON.stringify([goal, streak, reached, passes, level === null, start, looping, byNote]);
    if (key === this.key) return;
    this.key = key;
    const { $ } = this;
    const choose = (id, v) => {
      // (one set by hand in config.json has its own line)
      if (![...$(id).options].some((o) => o.value === String(v))) $(id).append(new Option(id === "goal-times" ? v : `${v}%`, v));
      $(id).value = v;
    };
    choose("goal-target", goal.target);
    choose("goal-times", goal.times);
    choose("goal-top", goal.top);
    choose("goal-start", start);
    for (const what of ["speed", "notes", "next"]) $(`goal-${what}`).setAttribute("aria-pressed", goal[what]);
    $("goal-notes").disabled = level === null;
    $("goal-notes").title = level === null ? "This part has one level, so every note shows" : "First: more notes each time, until every note shows";
    // (these can be chosen before there's a loop)
    for (const id of ["goal-times-says", "goal-speed", "goal-next"]) $(id).classList.toggle("idle", !looping);
    $("goal-top-says").classList.toggle("idle", !looping || !goal.speed);
    $("goal-now").hidden = !looping;
    const box = (cls) => {
      const e = document.createElement("span");
      e.className = cls;
      return e;
    };
    $("goal-dots").replaceChildren(...Array.from({ length: goal.times }, (_, i) => box(i < streak ? "got" : "")));
    const count = `${streak} of ${goal.times} in a row${reached ? `, goal reached ${reached === 1 ? "once" : `${reached} times`}` : ""}`;
    $("goal-dots").setAttribute("aria-label", count);
    $("goal-dots").title = count;
    $("goal-passes").replaceChildren(
      ...passes.map(([percent, good]) => {
        const e = box(good ? "good" : "");
        e.style.height = `${Math.max(6, percent)}%`;
        e.title = `${percent}%`;
        return e;
      }),
    );
    $("goal-passes").setAttribute("aria-label", `Last passes: ${passes.map(([p]) => `${p}%`).join(", ") || "none"}`);
    $("goal-passes").title = `The last passes, against your goal${byNote ? ". Counts notes right first time" : ""}`;
    $("goal-passes").style.setProperty("--target", `${goal.target}%`);
    if (this.reached !== null && reached > this.reached) {
      $("goal-dots").classList.remove("won");
      void $("goal-dots").offsetWidth; // (so it plays again)
      $("goal-dots").classList.add("won");
    }
    this.reached = reached;
  }

  /** Another song: its count starts again. */
  open() {
    this.reached = null;
    this.key = "";
  }
}
