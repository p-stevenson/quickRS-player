// The strobe tuner: bars that drift right while a string is sharp, left while it's flat, and stand still in tune.
// The session hears the pitch (src/tuner.rs); which string that is, and the drawing, are here.

/** Cents off that count as in tune, and how far off it has to go again before it isn't. */
const IN = 3;
const OUT = 5;
/** Each row's bars, `per` pixels apart: the finest at the top. */
const ROWS = [14, 28, 56];

/**
 * What the pitch `midi` is to the open strings `opens` (MIDI, low to high): `string`, the one being tuned (or null),
 * `cents` from the nearest note, and `semis`, how many semitones from the string when it isn't on its note.
 * `only`: this string, however far off it is.
 */
export function reading(midi, opens, only = null) {
  const cents = (midi - Math.round(midi)) * 100;
  const nearest = (off, within) => {
    let best = null;
    opens.forEach((open, string) => {
      const by = midi - off - open;
      if (Math.abs(by) < within && (!best || Math.abs(by) < Math.abs(best.by))) best = { string, by };
    });
    return best;
  };
  // (on a string's note, or an octave over it as its 12th fret harmonic is, before near another string)
  const found = only === null ? (nearest(0, 0.5) ?? nearest(12, 0.5) ?? nearest(0, 2.5)) : { string: only, by: midi - opens[only] };
  if (!found) return { string: null, cents, semis: 0 };
  const off = Math.abs(found.by);
  return { string: found.string, cents, semis: off < 0.5 ? 0 : Math.sign(found.by) * Math.round(off) };
}

/** "Tune up", or how far off it is when that's a semitone or more. */
export function advice({ string, cents, semis }, tuned) {
  if (string === null) return "Not near a string";
  if (semis) return `${Math.abs(semis)} semitone${Math.abs(semis) === 1 ? "" : "s"} ${semis > 0 ? "sharp" : "flat"}`;
  if (tuned) return "In tune";
  return cents > 0 ? "Tune down" : "Tune up";
}

/** How fast the bars drift, in cents. */
export const drift = ({ cents, semis }) => (semis ? Math.sign(semis) * 120 : cents);

const SHARPS = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const FLATS = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];

export class Tuner {
  constructor($) {
    this.$ = $;
    this.opens = [];
    this.only = null;
    this.now = null;
    this.tuned = false;
    this.phase = 0;
    this.at = null;
    this.rows = ROWS.map((per) => {
      const row = document.createElement("span");
      row.style.setProperty("--per", `${per}px`);
      $("strobe").append(row);
      return row;
    });
  }

  /** Another song, with its strings. */
  open(chart) {
    this.opens = chart.opens.map(([midi]) => midi);
    this.names = chart.opens.some(([, name]) => name[1] === "b") ? FLATS : SHARPS;
    this.only = null;
    this.buttons = chart.opens.map(([, name], i) => {
      const b = document.createElement("button");
      b.textContent = chart.strings[i];
      b.title = `Tune only this string (${name}), or stop`;
      b.addEventListener("click", () => {
        this.only = this.only === i ? null : i;
        this.show();
      });
      return b;
    });
    this.$("tuner-strings").replaceChildren(...this.buttons);
    this.show();
  }

  /** `input` as the session says it: "none", "channel" or "on"; `pitch` is a MIDI note, or null with nothing heard. */
  hear(input, pitch) {
    if (input === this.input && pitch === this.pitch) return;
    this.input = input;
    this.pitch = pitch;
    this.show();
  }

  show() {
    const { $, input, pitch } = this;
    if (input === undefined) return;
    const on = input === "on";
    $("tuner-on").hidden = !on;
    $("tuner-off").hidden = on;
    $("tuner-off").textContent = `Pick your guitar's ${input === "none" ? "input" : "channel"} under Sound to tune.`;
    const now = pitch === null || !on ? null : reading(pitch, this.opens, this.only);
    const off = now && (now.semis || now.string === null ? Infinity : Math.abs(now.cents));
    this.tuned = !!now && off <= (this.tuned ? OUT : IN);
    this.now = now;
    const note = now && Math.round(pitch);
    $("tuner-hz").textContent = now ? `${(440 * 2 ** ((pitch - 69) / 12)).toFixed(1)} Hz` : "";
    $("tuner-note").textContent = now ? this.names[note % 12] : "–";
    $("tuner-octave").textContent = now ? Math.floor(note / 12) - 1 : "";
    const cents = now && Math.round(now.cents);
    $("tuner-cents").textContent = now ? `${cents > 0 ? "+" : cents < 0 ? "−" : ""}${Math.abs(cents)} ¢` : "";
    $("tuner-says").textContent = now ? advice(now, this.tuned) : "";
    $("strobe").classList.toggle("quiet", !now);
    $("tuner-on").classList.toggle("tuned", this.tuned);
    this.buttons?.forEach((b, i) => {
      b.classList.toggle("near", now?.string === i);
      b.setAttribute("aria-pressed", this.only === i);
    });
  }

  /** Every frame, at `ms`. */
  frame(ms) {
    const past = this.at === null ? 0 : Math.min(ms - this.at, 100) / 1000;
    this.at = ms;
    if (!this.now) return;
    this.phase += (drift(this.now) * past * 1.1) / 24;
    this.rows.forEach((row, i) => {
      const x = (((this.phase % 1) + 1) % 1) * ROWS[i];
      row.style.transform = `translate3d(${x.toFixed(2)}px, 0, 0)`;
    });
  }
}
