/*
 * THE GUITAR, THROUGH quickRS. Added for quickRS, 2027-01-01; not part of the original Fret Food.
 *
 * quickRS finds each strum and says which of this game's shapes it fits, best first (src/strum.rs). What a strum means
 * to the counter is decided here, by the original adapter's rules (src/input/engine.js in the plugin): the shape the
 * hand already holds, strummed again with nobody wanting it, is nothing new; no hand changes shape in a quarter of a
 * second; a strum that can't be named is dropped, not charged.
 *
 * `host` is { listen(shapes or null), input() }: the page this one is in (see ../../index.html).
 */
import { SHAPES, CHORDS, label } from '../menu.js';

const OPENS = [40, 45, 50, 55, 59, 64];
const MIN_CHANGE_MS = 250;
/* How much worse a wanted shape may fit than the best one and still be taken for it. */
const CLOSE = 0.25;
const LOG = 4;
const NOTES = ['C', 'C#', 'D', 'Eb', 'E', 'F', 'F#', 'G', 'Ab', 'A', 'Bb', 'B'];

/** Every shape the game knows, with the pitches it plays. */
export const known = () => CHORDS.map((name) => ({
  name,
  midis: SHAPES[name].frets.flatMap((f, s) => (f < 0 ? [] : [OPENS[s] + f])),
}));

/** The shape a strum is taken for: the one it fits best, unless one somebody wants fits about as well. Two fingerings
 *  of one chord sound alike, so either is the one wanted. */
export function choose(fits, wanted) {
  if (!fits.length) return null;
  const top = fits[0];
  for (const f of fits) {
    if (top.score - f.score > CLOSE) break;
    const ticket = wanted.find((w) => w === f.name) || wanted.find((w) => label(w) === label(f.name));
    if (ticket) return { chord: ticket, quality: f.whole };
  }
  return { chord: top.name, quality: top.whole };
}

export function createQuickrsAdapter(port, host, now = () => performance.now()) {
  let running = false;
  let ready = null;
  let timer = null;
  let last = null; // the chord the hand is on, and when it was last heard
  const stats = { onsets: 0, named: 0, unknown: 0, ring: 0, quick: 0, ear: 'quickRS', road: 'notes', why: '', last: [] };

  function logged(why, best, heard) {
    stats.last.unshift({ why, air: heard.map((m) => NOTES[m % 12] + (Math.floor(m / 12) - 1)), chord: best?.chord ?? null, fit: best?.quality ?? 0 });
    stats.last.length = Math.min(stats.last.length, LOG);
  }

  /* The input can be picked, or go, while the game is open. */
  function look() {
    const on = host.input() === 'on';
    if (on === ready) return;
    ready = on;
    port.emit('status', { ready, source: port.source, reason: on ? 'guitar' : 'no input' });
  }

  return {
    kind: 'quickrs',
    get stats() { return stats; },
    start() {
      running = true;
      host.listen(known());
      look();
      timer = setInterval(look, 500);
    },
    stop() {
      if (!running) return;
      running = false;
      clearInterval(timer);
      host.listen(null);
    },
    /** A strum, as quickRS tells it: { fits: [{ name, score, whole }], heard: [midi] }. */
    heard({ fits, heard }) {
      if (!running) return;
      stats.onsets++;
      const wanted = port.candidates;
      const best = choose(fits, wanted);
      const at = now();
      const wants = !!best && wanted.includes(best.chord);
      if (!best) {
        stats.unknown++;
        logged('no chord', null, heard);
        return;
      }
      const same = last && label(last.chord) === label(best.chord);
      if (same && !wants) {
        stats.ring++;
        last.at = at;
        logged('held', best, heard);
        return;
      }
      if (last && !same && at - last.at < MIN_CHANGE_MS) {
        stats.quick++;
        logged('too quick', best, heard);
        return;
      }
      last = { chord: best.chord, at };
      if (!wants) {
        stats.unknown++;
        logged('nobody wants', best, heard);
        return;
      }
      stats.named++;
      logged('named', best, heard);
      port.emit('strum', { chord: best.chord, quality: best.quality, at, heardAt: at, source: port.source });
    },
  };
}
