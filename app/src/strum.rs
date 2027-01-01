//! Which chord was just strummed, with no song playing: for the Fret Food page. The page says which shapes it knows;
//! each strum is answered with the ones that fit best, and how whole each rang. The notes are read as the chord names
//! are (`qrs_analysis::chordname`), and compared by pitch class: octaves often hide in one another.

use std::collections::VecDeque;

use qrs_analysis::SampleSource;
use qrs_analysis::chordname::{self, HeardNote};
use qrs_analysis::spectrum::Spectra;
use serde::{Deserialize, Serialize};

/// Plucks this close (s) are one strum, its strings struck one after another.
const ONE_STRUM: f64 = 0.12;
/// The sound read starts this long after the pluck, past the pick's noise and the first strings.
const SKIP: f64 = 0.03;
/// A strum not heard whole is looked at once more, this much later, unless another has begun.
const AGAIN: f64 = 0.12;
/// A strum this whole needs no second look.
const WHOLE: f64 = 0.99;

/// How strong a note has to be to count as played, and as the lowest one.
const PRESENT: f64 = 0.12;
const BASS: f64 = 0.2;
/// What leaving a tone out costs, and the fifth over the lowest note, which is often not heard.
const MISSING: f64 = 0.8;
const FIFTH: f64 = 0.3;
/// What the right lowest note is worth.
const LOWEST: f64 = 0.3;
/// More than this share of the sound outside a shape, and it isn't that shape.
const OUTSIDE: f64 = 0.35;
/// How many shapes are named for a strum.
const BEST: usize = 4;

/// A shape the page knows: its name, and the pitches it plays (MIDI), lowest string first.
#[derive(Clone, Debug, Deserialize)]
pub struct Shape {
    pub name: String,
    pub midis: Vec<i32>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fit {
    pub name: String,
    /// Only to compare with another's.
    pub score: f64,
    /// 0..1: how much of the chord rang.
    pub whole: f64,
}

/// A strum: its number, and the shapes it fits, best first (none: no chord the page knows).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Strum {
    pub n: u64,
    pub fits: Vec<Fit>,
    /// The pitches heard (MIDI), lowest first.
    pub heard: Vec<i32>,
}

/// How the notes heard fit each shape, best first.
pub fn fits(heard: &[HeardNote], shapes: &[Shape]) -> Vec<Fit> {
    let mut w = [0.0f64; 12];
    for n in heard {
        let pc = n.midi.rem_euclid(12) as usize;
        w[pc] = w[pc].max(n.strength.min(1.0));
    }
    let low = heard.iter().filter(|n| n.strength >= BASS).map(|n| n.midi).min();
    let all: f64 = w.iter().sum();
    // (one note, or its octaves, is no chord)
    if w.iter().filter(|&&v| v >= PRESENT).count() < 2 {
        return vec![];
    }
    let mut out: Vec<Fit> = shapes
        .iter()
        .filter_map(|s| {
            let bass = s.midis.iter().min()?.rem_euclid(12);
            let mut tones = [false; 12];
            for m in &s.midis {
                tones[m.rem_euclid(12) as usize] = true;
            }
            let (mut score, mut rang, mut of, mut outside) = (0.0, 0.0, 0.0, 0.0);
            for pc in 0..12 {
                if !tones[pc] {
                    score -= w[pc];
                    outside += w[pc];
                    continue;
                }
                if w[pc] >= PRESENT {
                    score += w[pc];
                    rang += 1.0;
                    of += 1.0;
                } else if (pc as i32 - bass).rem_euclid(12) == 7 {
                    // (the lowest string sounds it too, so it can't be told from there being none)
                    score -= FIFTH;
                } else {
                    score -= MISSING;
                    of += 1.0;
                }
            }
            if low.is_some_and(|m| m.rem_euclid(12) == bass) {
                score += LOWEST;
            }
            (rang >= 2.0 && outside <= OUTSIDE * all).then(|| Fit {
                name: s.name.clone(),
                score,
                whole: rang / of,
            })
        })
        .collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out.truncate(BEST);
    out
}

struct Struck {
    at: u64,
    /// What the first look found, when it wasn't whole.
    first: Option<Strum>,
}

#[derive(Default)]
pub struct Strums {
    spectra: Spectra,
    sound: Vec<f32>,
    struck: VecDeque<Struck>,
    last: Option<u64>,
    count: u64,
}

impl Strums {
    /// The plucks found since the last look, and the strums there's an answer for by now.
    pub fn listen(
        &mut self,
        source: &impl SampleSource,
        plucks: impl IntoIterator<Item = u64>,
        shapes: &[Shape],
    ) -> Vec<Strum> {
        let rate = source.rate() as f64;
        for at in plucks {
            // (a count that went back is another input)
            let one = |last: u64| at >= last && ((at - last) as f64) < ONE_STRUM * rate;
            if !self.last.is_some_and(one) {
                self.last = Some(at);
                self.struck.push_back(Struck { at, first: None });
            }
        }
        let mut out = Vec::new();
        while let Some(s) = self.struck.front() {
            let again = s.first.is_some();
            let from = s.at + ((SKIP + if again { AGAIN } else { 0.0 }) * rate) as u64;
            let len = chordname::Listener::frame_len(source.rate());
            let next = self.struck.get(1).map(|n| n.at);
            if again && next.is_some_and(|n| n < from + len as u64) {
                out.extend(self.struck.pop_front().and_then(|s| s.first));
                continue;
            }
            if source.written() < from + len as u64 {
                // (not yet, unless the input was changed under it)
                if s.at > source.written() + source.rate() as u64 {
                    self.struck.pop_front();
                    self.last = None;
                    continue;
                }
                break;
            }
            self.sound.resize(len, 0.0);
            if !source.read(from, &mut self.sound) {
                self.struck.pop_front();
                continue;
            }
            let notes = chordname::notes(&mut self.spectra, &self.sound, source.rate(), 40);
            let mut heard: Vec<i32> = notes.iter().map(|n| n.midi).collect();
            heard.sort_unstable();
            let mut now = Strum {
                n: 0,
                fits: fits(&notes, shapes),
                heard,
            };
            let whole = |s: &Strum| s.fits.first().map_or(0.0, |f| f.whole);
            let s = self.struck.front_mut().expect("the one looked at");
            match s.first.take() {
                None if whole(&now) < WHOLE => {
                    s.first = Some(now);
                    continue;
                }
                Some(first) if whole(&first) >= whole(&now) => now = first,
                _ => {}
            }
            self.struck.pop_front();
            out.push(now);
        }
        for s in &mut out {
            self.count += 1;
            s.n = self.count;
        }
        out
    }

    pub fn clear(&mut self) {
        self.struck.clear();
        self.last = None;
    }
}

#[cfg(test)]
mod tests {
    use qrs_audio::rt::onset::OnsetDetector;
    use qrs_audio::synth::{Rng, midi_hz, string_tone};

    use super::*;

    const OPENS: [i32; 6] = [40, 45, 50, 55, 59, 64];
    /// Fret Food's shapes (ui/fretfood/src/menu.js); its two Fs are one chord to the ear.
    const SHAPES: [(&str, [i32; 6]); 28] = [
        ("C", [-1, 3, 2, 0, 1, 0]),
        ("Am", [-1, 0, 2, 2, 1, 0]),
        ("G", [3, 2, 0, 0, 0, 3]),
        ("Dm", [-1, -1, 0, 2, 3, 1]),
        ("Em", [0, 2, 2, 0, 0, 0]),
        ("D", [-1, -1, 0, 2, 3, 2]),
        ("Dsus4", [-1, -1, 0, 2, 3, 3]),
        ("A", [-1, 0, 2, 2, 2, 0]),
        ("E", [0, 2, 2, 1, 0, 0]),
        ("F", [-1, -1, 3, 2, 1, 1]),
        ("Cadd9", [-1, 3, 2, 0, 3, 3]),
        ("Gsus4", [3, 2, 0, 0, 1, 3]),
        ("Asus2", [-1, 0, 2, 2, 0, 0]),
        ("Asus4", [-1, 0, 2, 2, 3, 0]),
        ("G/B", [-1, 2, 0, 0, 0, 3]),
        ("A7", [-1, 0, 2, 0, 2, 0]),
        ("E7", [0, 2, 0, 1, 0, 0]),
        ("G7", [3, 2, 0, 0, 0, 1]),
        ("D7", [-1, -1, 0, 2, 1, 2]),
        ("B7", [-1, 2, 1, 2, 0, 2]),
        ("Bb", [-1, 1, 3, 3, 3, 1]),
        ("F", [1, 3, 3, 2, 1, 1]),
        ("Bm", [-1, 2, 4, 4, 3, 2]),
        ("F#m", [2, 4, 4, 2, 2, 2]),
        ("B", [-1, 2, 4, 4, 4, 2]),
        ("C#m", [-1, 4, 6, 6, 5, 4]),
        ("Eb", [-1, 6, 8, 8, 8, 6]),
        ("G#m", [4, 6, 6, 4, 4, 4]),
    ];

    struct Tape(Vec<f32>, usize, u32);
    impl SampleSource for Tape {
        fn rate(&self) -> u32 {
            self.2
        }
        fn written(&self) -> u64 {
            self.1 as u64
        }
        fn read(&self, start: u64, out: &mut [f32]) -> bool {
            let a = start as usize;
            a + out.len() <= self.1 && {
                out.copy_from_slice(&self.0[a..a + out.len()]);
                true
            }
        }
        fn latest(&self, out: &mut [f32]) -> bool {
            self.1 >= out.len() && self.read((self.1 - out.len()) as u64, out)
        }
    }

    fn shapes() -> Vec<Shape> {
        SHAPES
            .iter()
            .map(|(name, frets)| Shape {
                name: name.to_string(),
                midis: pitches(frets),
            })
            .collect()
    }

    fn pitches(frets: &[i32; 6]) -> Vec<i32> {
        (0..6)
            .filter(|&s| frets[s] >= 0)
            .map(|s| OPENS[s] + frets[s])
            .collect()
    }

    /// Strums `gap` seconds apart, each over 10-50 ms and a little uneven and out of tune; a string rings until it's
    /// struck again or its finger lifts. `drive` over 0 clips it, as an overdriven amp does.
    fn play(order: &[usize], gap: f64, rate: u32, drive: f32, seed: u64) -> Tape {
        let mut r = Rng::new(seed);
        let sr = rate as f64;
        let mut x = vec![0.0f32; ((order.len() as f64 * gap + 2.0) * sr) as usize];
        for (i, &k) in order.iter().enumerate() {
            let frets = SHAPES[k].1;
            let spread = 0.01 + 0.04 * r.uniform();
            for s in 0..6 {
                if frets[s] < 0 {
                    continue;
                }
                let at = 0.5 + i as f64 * gap + spread * s as f64 / 5.0;
                let mut ends = at + 3.0;
                for (j, &o) in order.iter().enumerate().skip(i + 1) {
                    let t = 0.5 + j as f64 * gap;
                    if SHAPES[o].1[s] >= 0 || frets[s] > 0 {
                        ends = ends.min(
                            t - if frets[s] > 0 && SHAPES[o].1[s] != frets[s] {
                                0.03
                            } else {
                                0.0
                            },
                        );
                        break;
                    }
                }
                let midi = (OPENS[s] + frets[s]) as f64 + 0.2 * (r.uniform() - 0.5);
                let amp = 0.1 * 10f64.powf((r.uniform() - 0.5) * 8.0 / 20.0);
                let bright = 0.45 + 0.3 * r.uniform();
                let tone = string_tone(
                    midi_hz(midi),
                    (ends - at).max(0.02),
                    rate,
                    None,
                    3.5 - 0.3 * s as f64,
                    bright,
                    &mut r,
                );
                let fade = (0.006 * sr) as usize;
                let n = tone.len();
                for (j, v) in tone.iter().enumerate() {
                    if let Some(o) = x.get_mut((at * sr) as usize + j) {
                        *o += (amp * v * ((n - j) as f64 / fade as f64).min(1.0)) as f32;
                    }
                }
            }
        }
        let peak = x.iter().fold(1e-6f32, |m, v| m.max(v.abs()));
        for v in &mut x {
            *v += (3e-4 * (r.uniform() - 0.5)) as f32;
            if drive > 0.0 {
                *v = (*v * drive / peak).tanh() * 0.7;
            }
        }
        let n = x.len();
        Tape(x, n, rate)
    }

    /// The strums of a tape, heard as it's recorded, each with the time its answer came.
    fn hear(mut tape: Tape) -> Vec<(f64, Strum)> {
        let (known, rate) = (shapes(), tape.2);
        let mut plucks = OnsetDetector::new(rate);
        let mut strums = Strums::default();
        let mut out = Vec::new();
        let (all, step) = (tape.1, rate as usize / 125);
        for a in (0..all - step).step_by(step) {
            let mut found = Vec::new();
            plucks.feed(&tape.0[a..a + step], a as u64, |i, _| found.push(i));
            tape.1 = a + step;
            let t = tape.1 as f64 / rate as f64;
            out.extend(strums.listen(&tape, found, &known).into_iter().map(|s| (t, s)));
        }
        out
    }

    /// Of the strums played: (right, named wrong, whole and right).
    fn judge(gap: f64, rate: u32, drive: f32, seed: u64, say: bool) -> (usize, usize, usize, usize) {
        let mut r = Rng::new(seed + 100);
        let mut order: Vec<usize> = (0..SHAPES.len() * 2).map(|i| i % SHAPES.len()).collect();
        for i in (1..order.len()).rev() {
            order.swap(i, (r.uniform() * (i + 1) as f64) as usize);
        }
        let got = hear(play(&order, gap, rate, drive, seed));
        let (mut right, mut wrong, mut whole) = (0, 0, 0);
        for (i, &k) in order.iter().enumerate() {
            let t = 0.5 + i as f64 * gap;
            let mine: Vec<_> = got
                .iter()
                .filter(|(at, _)| *at > t + 0.1 && *at <= t + gap + 0.1)
                .collect();
            let best = mine
                .iter()
                .filter_map(|(_, s)| s.fits.first())
                .collect::<Vec<_>>();
            right += best.iter().any(|f| f.name == SHAPES[k].0) as usize;
            whole += best.iter().any(|f| f.name == SHAPES[k].0 && f.whole >= 0.8) as usize;
            wrong += best.iter().any(|f| f.name != SHAPES[k].0) as usize;
            if say && !best.iter().any(|f| f.name == SHAPES[k].0 && f.whole >= 0.8) {
                println!("   {} -> {:?}", SHAPES[k].0, mine);
            }
        }
        (order.len(), right, wrong, whole)
    }

    #[test]
    fn strummed_chords_are_told_apart() {
        for (what, gap, rate, drive, at_least) in [
            ("clean", 1.0, 96_000, 0.0, 0.9),
            ("clean, quick", 0.5, 96_000, 0.0, 0.85),
            ("overdriven", 1.0, 96_000, 6.0, 0.7),
            ("clean at 48 kHz", 1.0, 48_000, 0.0, 0.9),
        ] {
            let (n, right, wrong, whole) = judge(gap, rate, drive, 1, true);
            println!("{what}: {n} strums, {right} right ({whole} whole), {wrong} named wrong");
            assert!(whole as f64 >= at_least * n as f64, "{what}: {whole} of {n}");
        }
    }

    #[test]
    fn one_string_is_no_chord() {
        let mut r = Rng::new(3);
        let mut x = vec![0.0f32; 48_000];
        for (i, v) in string_tone(midi_hz(45.0), 2.0, 96_000, None, 3.0, 0.6, &mut r)
            .iter()
            .enumerate()
        {
            x.resize(x.len().max(48_001 + i), 0.0);
            x[48_000 + i] = 0.2 * *v as f32;
        }
        let n = x.len();
        let got = hear(Tape(x, n, 96_000));
        assert!(!got.is_empty(), "the pluck was heard");
        assert!(got.iter().all(|(_, s)| s.fits.is_empty()), "{got:?}");
    }
}
