// Teacher in the sidebar: the phrases, the goal, and its three steps with the one going on lit.
import { lastAtOrBefore } from "./layout.js";

export const phraseAt = (phrases, t) => Math.max(0, lastAtOrBefore(phrases, t + 1e-3, (p) => p[0]));

/** A phrase's stretch, to loop: its start and the next one's. */
export const phraseSpan = (chart, i) => [Math.max(0, chart.phrases[i][0]), chart.phrases[i + 1]?.[0] ?? chart.length];

/** The levels of the phrases `[a, b]` together: how far up they are (0..1), and in words. */
export function levelOf(phrases, tops, [a, b]) {
  const sum = (of) => Array.from({ length: b - a + 1 }, (_, k) => of(a + k)).reduce((x, y) => x + y, 0);
  const [level, top] = [sum((i) => phrases[i].level), sum((i) => tops[i])];
  if (top <= 0) return { full: 1, says: "" };
  return { full: level / top, says: a === b ? `${level}/${top}` : `${Math.round((100 * level) / top)}%` };
}

/**
 * How each step looks: `on`, `now` (the one going on), `done` (on, with nothing left to raise), `controls` (shown),
 * `says` (beside its name) and `full` (its progress, 0..1; none for the last).
 * `at`: `level` as `levelOf` has it, `start` and `speed` in percent, `step` the session's word for the loop's next step,
 * `opened` the steps opened by hand.
 */
export function steps(goal, { looping, level, start, speed, step, opened }) {
  const current = looping ? speed : start;
  const look = (id, on, done, controls, says, full) => {
    const now = looping && step === id;
    done &&= on && !now;
    const shown = controls && (!looping || done || opened.has(id));
    return { on, now, done, controls: shown, says: shown && !done && !now ? "" : says(now || done), full };
  };
  const climb = goal.top > start ? Math.min(1, Math.max(0, (current - start) / (goal.top - start))) : 1;
  return {
    notes: look("notes", goal.notes, level.full >= 1, level.says !== "", () => level.says, level.full),
    speed: look("speed", goal.speed, current >= goal.top, true, (one) => (one ? `${current}%` : `${start}% → ${goal.top}%`), climb),
    next: look("next", goal.next, false, false, () => "", null),
  };
}

const STEPS = ["notes", "speed", "next"];

export class TeacherPanel {
  /** `loop`: a phrase was picked, by its number; `change`: another goal; `start`: a speed to start at (percent). */
  constructor($, { loop, change, start }) {
    Object.assign(this, { $, loop, chart: null, view: null, here: null, key: "", reached: null, opened: new Set(), range: "" });
    const fill = (id, values, words) => $(id).replaceChildren(...values.map((v) => new Option(words(v), v)));
    const percent = (v) => `${v}%`;
    const speeds = Array.from({ length: 17 }, (_, i) => 130 - i * 5);
    fill("goal-target", [100, 95, 90, 85, 80, 75, 70, 60, 50], percent);
    fill("goal-times", [1, 2, 3, 4, 5, 6], String);
    fill("goal-start", speeds, percent);
    fill("goal-top", speeds, percent);
    $("goal-start").addEventListener("change", (e) => {
      start(Number(e.target.value));
      e.target.blur();
    });
    for (const what of ["target", "times", "top"]) {
      $(`goal-${what}`).addEventListener("change", (e) => {
        change({ ...this.view.goal, [what]: Number(e.target.value) });
        e.target.blur();
      });
    }
    for (const what of STEPS) {
      $(`goal-${what}`).addEventListener("click", () => change({ ...this.view.goal, [what]: !this.view.goal[what] }));
      // (in a loop the steps are folded: a click on the name opens one)
      $(`step-${what}`)
        .querySelector(".step-name")
        .addEventListener("click", () => {
          if (!this.opened.delete(what)) this.opened.add(what);
          this.key = "";
        });
    }
  }

  /** Another song or part. */
  open(chart) {
    Object.assign(this, { chart, view: null, here: null, key: "", reached: null, range: "" });
    const { $ } = this;
    $("teacher-level").textContent = "";
    this.tops = chart.phrases.map(([, top]) => top);
    this.bars = chart.phrases.map((_, i) => {
      const [from, to] = phraseSpan(chart, i);
      const b = document.createElement("button");
      b.style.flex = `${Math.max(0.1, to - from)} 0 0`;
      b.append(document.createElement("span"));
      b.addEventListener("click", () => this.loop(i));
      return b;
    });
    $("phrase-bars").hidden = !this.bars.length;
    $("phrase-bars").replaceChildren(...this.bars);
  }

  /** What the session said. */
  take(view) {
    this.view = view;
    this.key = "";
    if (view.level === null || !this.chart) return;
    this.$("teacher-level").textContent = `Song ${Math.round(view.level * 100)}%`;
    view.phrases.forEach((p, i) => {
      const top = this.tops[i];
      const b = this.bars[i];
      b.firstChild.style.height = top > 0 ? `${Math.max(8, (100 * p.level) / top)}%` : "8%";
      b.classList.toggle("mastered", p.mastered);
      b.title = `Phrase ${i + 1}, ${top > 0 ? `level ${p.level} of ${top}` : "one level"}. Click to loop it, or stop.`;
    });
  }

  /** The phrases the level's buttons are for: the loop's, or the one at `t`. */
  phrases(t) {
    if (!this.view || !this.chart?.phrases.length) return null;
    const i = phraseAt(this.chart.phrases, t);
    return this.view.looping?.phrases ?? [i, i];
  }

  /**
   * A few times a second; touches the page only when something changed. `t`: where the song is, `name`: what's there,
   * `range`: the loop, `start` and `speed`: in percent.
   */
  show({ t, name, range, start, speed, byNote }) {
    const { $, view } = this;
    if (!view) return;
    const key = JSON.stringify([this.phrases(t), name, range, start, speed, byNote]);
    if (key === this.key) return;
    this.key = key;
    if (this.range !== JSON.stringify(range)) this.opened.clear();
    this.range = JSON.stringify(range);
    const { goal, streak, reached, last } = view;
    const looping = !!range;
    const here = this.phrases(t);
    this.bars.forEach((b, i) => {
      const inside = !!here && i >= here[0] && i <= here[1];
      b.classList.toggle("here", inside);
      b.classList.toggle("looped", inside && looping);
    });
    $("teacher-name").textContent = name;
    $("teacher-looping").hidden = !looping;
    $("loop-phrase").hidden = looping;
    $("loop-says").textContent = `Loop ${name.replace(/^(Phrase|Bar)/, (w) => w.toLowerCase())}`;

    const choose = (id, v) => {
      // (one set by hand has its own line)
      if (![...$(id).options].some((o) => o.value === String(v))) $(id).append(new Option(id === "goal-times" ? v : `${v}%`, v));
      $(id).value = v;
    };
    choose("goal-target", goal.target);
    choose("goal-times", goal.times);
    choose("goal-start", start);
    choose("goal-top", goal.top);

    const level = here ? levelOf(view.phrases, this.tops, here) : { full: 1, says: "" };
    const looks = steps(goal, { looping, level, start, speed, step: view.looping?.step, opened: this.opened });
    for (const what of STEPS) {
      const { on, now, done, controls, says, full } = looks[what];
      const el = $(`step-${what}`);
      for (const [cls, yes] of Object.entries({ off: !on, now, done })) el.classList.toggle(cls, yes);
      $(`goal-${what}`).setAttribute("aria-checked", on);
      el.querySelector(".says").textContent = says;
      const c = el.querySelector(".controls");
      if (c) c.hidden = !controls;
      const button = el.querySelector(".step-name");
      button.disabled = !c || !looping || done || (what === "notes" && !level.says);
      if (c) button.setAttribute("aria-expanded", controls);
      if (now) {
        el.querySelector(".step-body").append($("goal-now"));
        $("goal-bar").hidden = full === null;
        $("goal-bar").firstChild.style.width = `${100 * (full ?? 0)}%`;
      }
    }
    $("goal-now").hidden = !STEPS.some((what) => looks[what].now);
    $("goal-notes").disabled = view.level === null;
    $("goal-notes").title =
      view.level === null
        ? "This part has one level, so every note shows"
        : "More notes each time you reach the goal, in a loop or playing straight through";
    $("phrase-level").textContent = level.says;
    const waits = !!here && view.phrases.slice(here[0], here[1] + 1).some((p) => p.shown !== p.level);
    $("phrase-level").classList.toggle("quiet", waits);
    $("phrase-level").title = waits ? "Shows from its next turn" : "";
    $("phrase-easier").disabled = !here || view.phrases.slice(here[0], here[1] + 1).every((p) => p.level <= 0);
    $("phrase-harder").disabled = level.full >= 1;

    const box = (i) => {
      const e = document.createElement("span");
      e.className = i < streak ? "got" : "";
      return e;
    };
    $("goal-dots").replaceChildren(...Array.from({ length: goal.times }, (_, i) => box(i)));
    $("goal-count").textContent = `${streak} of ${goal.times}`;
    const count = `${streak} of ${goal.times} good passes in a row${byNote ? ", counting notes right first time" : ""}`;
    $("goal-dots").setAttribute("aria-label", count);
    $("goal-dots").title = last === null ? count : `${count}. Last pass: ${last}%`;
    if (this.reached !== null && reached > this.reached) {
      $("goal-dots").classList.remove("won");
      void $("goal-dots").offsetWidth; // (so it plays again)
      $("goal-dots").classList.add("won");
    }
    this.reached = reached;
  }
}
