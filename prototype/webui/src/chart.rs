//! What the page needs to draw a part's tab, and the built-in test song.

use qrs_audio::decode::SongBuffer;
use qrs_formats::ascii_tab::{note_token, section_label};
use qrs_formats::model::{Beat, Dna, Note, Section, note_name_in, open_names, prefers_flats, spelled_label};
use qrs_formats::rhythm::{self, Piece};
use qrs_formats::{Arrangement, Ladder, LadderLevel, LadderPhrase, Techs};
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NoteView {
    pub t: f64,
    /// 0 is the lowest string.
    pub string: i32,
    /// The number, "x" for a muted note or "<12>" for a harmonic.
    pub token: String,
    /// How it's played, by the names in ui/technique.js.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tech: Vec<&'static str>,
    /// Where it slides to, as the tab counts frets.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<i32>,
    /// How far it's bent, in half steps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bend: Option<f64>,
    /// Where it's fretted, from the nut (an open string under a capo: the capo's fret).
    pub fret: i32,
    /// "Bb", in the tuning's spelling.
    pub name: &'static str,
    pub sustain: f64,
    /// The scorer's group it's judged in (notes struck together share one).
    pub group: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Bar {
    pub start: f64,
    pub end: f64,
    pub number: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Named {
    pub t: f64,
    pub name: String,
}

/// A chord shape to finger from `t` on, low string first.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Shape {
    pub t: f64,
    /// Empty when the chart gives none.
    pub name: String,
    /// Counted from the capo, as the tab is; -1: not played.
    pub frets: Vec<i32>,
    /// 1 index .. 4 pinky, 0 thumb, -1 none.
    pub fingers: Vec<i32>,
}

fn is_false(b: &bool) -> bool {
    !b
}

/// A written note value or rest, to draw under the tab. Charts have no note values: they're worked out from when the
/// notes come (`qrs_formats::rhythm`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Value {
    /// The time of the notes over it, or of its place in the bar.
    pub t: f64,
    /// Which of the song's beats it's in: a beat's short values share a beam.
    pub beat: i64,
    /// -2 whole, -1 half, 0 quarter, 1 eighth, 2 sixteenth, 3 32nd.
    pub flags: i32,
    #[serde(skip_serializing_if = "is_false")]
    pub dot: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub triplet: bool,
    /// Held on from the one before it.
    #[serde(skip_serializing_if = "is_false")]
    pub tied: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub rest: bool,
}

impl From<&Piece> for Value {
    fn from(p: &Piece) -> Value {
        Value {
            t: p.onset.unwrap_or(p.t),
            beat: p.beat(),
            flags: p.flags,
            dot: p.dots > 0,
            triplet: p.triplet,
            tied: p.tied,
            rest: p.rest,
        }
    }
}

/// The part with other levels (`teacher`): what replaces the `ChartView`'s own.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Retabbed {
    pub id: u64,
    pub chords: Vec<Named>,
    pub shapes: Vec<Shape>,
    pub notes: Vec<NoteView>,
    pub rhythm: Vec<Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ChartView {
    /// Which song opened this is (`Playing::chart`).
    pub id: u64,
    pub title: String,
    pub artist: String,
    pub part: String,
    pub tuning: String,
    pub capo: i32,
    pub length: f64,
    /// Low to high; `opens` are the notes to tune them to: MIDI, and named with the octave.
    pub strings: Vec<&'static str>,
    pub opens: Vec<(i32, String)>,
    pub beats: Vec<f64>,
    pub bars: Vec<Bar>,
    pub sections: Vec<Named>,
    pub chords: Vec<Named>,
    pub shapes: Vec<Shape>,
    pub notes: Vec<NoteView>,
    pub rhythm: Vec<Value>,
    /// The stretches to show the rhythm under, in whole bars, with every note there; and whether the part has palm
    /// mutes. The rows are as high as these need, at any level.
    pub strummed: Vec<(f64, f64)>,
    pub palm: bool,
    /// Every note the part has at its highest levels: when, on which string, and how many characters its number is.
    /// Bars are as wide as those need, so nothing moves with the levels.
    pub spacing: Vec<(f64, i32, usize)>,
    /// Where each phrase starts and its top level; empty for a chart with one level.
    pub phrases: Vec<(f64, i32)>,
    /// Said beside the title (no audio found...).
    pub warning: String,
}

fn from_capo(capo: i32, fret: i32) -> i32 {
    if capo > 0 && fret > capo {
        fret - capo
    } else {
        fret
    }
}

/// A note's tab token, its fret counted from the capo as quickRS writes it. How it's played is `ways`' to say.
fn token(capo: i32, n: &Note, tech: Techs) -> String {
    let mut m = Note::new(n.time, n.string, from_capo(capo, n.fret));
    for t in [Techs::FRET_HAND_MUTE, Techs::HARMONIC] {
        if tech.has(t) {
            m.techniques = m.techniques | t;
        }
    }
    note_token(&m)
}

/// How a note is played, in the order its tooltip gives it.
fn ways(n: &Note, tech: Techs) -> Vec<&'static str> {
    let slides = n.slide_to >= 0;
    [
        (tech.has(Techs::HAMMER_ON), "hammer"),
        (tech.has(Techs::PULL_OFF), "pull"),
        (tech.has(Techs::TAP), "tap"),
        (tech.has(Techs::FRET_HAND_MUTE), "mute"),
        (tech.has(Techs::HARMONIC), "harmonic"),
        (tech.has(Techs::PINCH_HARMONIC), "pinch"),
        (tech.has(Techs::BEND) || n.bend > 0.0, "bend"),
        (slides, "slide"),
        (!slides && n.slide_unpitch_to >= 0, "slideoff"),
        (tech.has(Techs::VIBRATO), "vibrato"),
        (tech.has(Techs::PALM_MUTE), "palm"),
        (tech.has(Techs::ACCENT), "accent"),
        (tech.has(Techs::TREMOLO), "tremolo"),
        (tech.has(Techs::SLAP), "slap"),
        (tech.has(Techs::POP), "pop"),
    ]
    .into_iter()
    .filter_map(|(is, way)| is.then_some(way))
    .collect()
}

/// The bars that are strummed: at least half of what's struck in them is two strings or more, or the chart calls them
/// chords; never in what it calls a solo. One other bar between two of them counts too.
fn strummed(arr: &Arrangement, bars: &[Bar], notes: &[NoteView]) -> Vec<(f64, f64)> {
    let mut is: Vec<bool> = bars
        .iter()
        .map(|b| {
            let from = notes.partition_point(|n| n.t < b.start - 1e-3);
            let to = notes.partition_point(|n| n.t < b.end - 1e-3);
            let struck: Vec<usize> = notes[from..to]
                .chunk_by(|a, b| b.t - a.t < 0.01)
                .map(<[NoteView]>::len)
                .collect();
            let middle = (b.start + b.end) / 2.0;
            match arr.dna.iter().rev().find(|d| d.0 <= middle).map(|d| d.1) {
                Some(Dna::Solo) => false,
                Some(Dna::Chords) if !struck.is_empty() => true,
                _ => !struck.is_empty() && 2 * struck.iter().filter(|&&n| n > 1).count() >= struck.len(),
            }
        })
        .collect();
    for i in 1..is.len().saturating_sub(1) {
        is[i] |= is[i - 1] && is[i + 1];
    }
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (b, _) in bars.iter().zip(is).filter(|(_, is)| *is) {
        match out.last_mut() {
            Some(last) if (last.1 - b.start).abs() < 1e-6 => last.1 = b.end,
            _ => out.push((b.start, b.end)),
        }
    }
    out
}

/// Bars from the downbeats (2-second blocks when the chart has none); notes before the first get a bar of their own.
fn bars(arr: &Arrangement, first_note: Option<f64>, length: f64) -> Vec<Bar> {
    let downs: Vec<&Beat> = arr.beats.iter().filter(|b| b.is_downbeat()).collect();
    if downs.is_empty() {
        return (0..((length / 2.0) as i32 + 1))
            .map(|i| Bar {
                start: i as f64 * 2.0,
                end: (i + 1) as f64 * 2.0,
                number: i + 1,
            })
            .collect();
    }
    let mut out: Vec<Bar> = Vec::with_capacity(downs.len() + 1);
    if let Some(first) = first_note.filter(|&f| f < downs[0].time) {
        out.push(Bar {
            start: (first - 0.2).min(downs[0].time - 0.5),
            end: downs[0].time,
            number: 0,
        });
    }
    for (i, d) in downs.iter().enumerate() {
        let end = downs.get(i + 1).map_or(length.min(d.time + 2.0), |n| n.time);
        out.push(Bar {
            start: d.time,
            end: end.max(d.time + 0.1),
            number: d.measure,
        });
    }
    out
}

/// The part's chords, and the shapes held through its arpeggios, each only where it changes.
fn shapes(arr: &Arrangement) -> Vec<Shape> {
    let chords = arr.chords.iter().map(|c| (c.time, &c.name, &c.frets, &c.fingers));
    let held = arr.handshapes.iter().filter(|h| h.arpeggio);
    let held = held.map(|h| (h.start, &h.name, &h.frets, &h.fingers));
    let mut out: Vec<Shape> = chords
        .chain(held)
        .filter(|(_, _, frets, _)| frets.iter().filter(|&&f| f >= 0).count() > 1)
        .map(|(t, name, frets, fingers)| Shape {
            t,
            name: name.trim().to_string(),
            frets: frets.iter().map(|&f| from_capo(arr.capo, f)).collect(),
            fingers: fingers.clone(),
        })
        .collect();
    out.sort_by(|a, b| a.t.total_cmp(&b.t));
    out.dedup_by(|next, kept| next.name == kept.name && next.frets == kept.frets);
    out
}

impl ChartView {
    pub fn new(arr: &Arrangement, title: &str, artist: &str, part: &str, audio_len: f64) -> ChartView {
        let mut notes: Vec<NoteView> = Vec::new();
        let opens = arr.open_string_midi();
        let flats = prefers_flats(&opens);
        let mut add = |n: &Note, sustain: f64, extra: Techs| {
            let fret = arr.sounding_fret(n.fret);
            let open = usize::try_from(n.string).ok().and_then(|i| opens.get(i));
            let tech = n.techniques | extra;
            let to = [n.slide_to, n.slide_unpitch_to].into_iter().find(|&f| f >= 0);
            notes.push(NoteView {
                t: n.time,
                string: n.string,
                token: token(arr.capo, n, tech),
                tech: ways(n, tech),
                to: to.map(|f| from_capo(arr.capo, f)),
                bend: (n.bend > 0.0).then_some(n.bend),
                fret,
                name: open.map_or("", |o| note_name_in(o + fret, flats)),
                sustain,
                group: None,
            });
        };
        for n in &arr.notes {
            add(n, n.sustain, Techs::default());
        }
        for c in &arr.chords {
            for n in &c.notes {
                add(n, n.sustain.max(c.sustain), c.techniques);
            }
        }
        notes.sort_by(|a, b| a.t.total_cmp(&b.t).then(a.string.cmp(&b.string)));
        let last = notes.last().map_or(0.0, |n| n.t + 2.0);
        let length = arr.song_length.max(audio_len).max(last);
        let bars = bars(arr, notes.first().map(|n| n.t), length);
        let rhythm = rhythm::for_arrangement(arr, rhythm::Options::default());
        ChartView {
            id: 0,
            title: title.into(),
            artist: artist.into(),
            part: part.into(),
            tuning: arr.tuning_name(),
            capo: arr.capo,
            length,
            strings: arr.string_labels(),
            opens: opens
                .iter()
                .zip(open_names(&opens))
                .map(|(&m, name)| (m, spelled_label(name, m)))
                .collect(),
            beats: arr.beats.iter().map(|b| b.time).collect(),
            strummed: strummed(arr, &bars, &notes),
            palm: notes.iter().any(|n| n.tech.contains(&"palm")),
            rhythm: rhythm.pieces.iter().map(Value::from).collect(),
            bars,
            sections: arr
                .sections
                .iter()
                .map(|s| Named {
                    t: s.start,
                    name: section_label(s),
                })
                .collect(),
            chords: arr
                .chords
                .iter()
                .filter(|c| !c.name.trim().is_empty())
                .map(|c| Named {
                    t: c.time,
                    name: c.name.clone(),
                })
                .collect(),
            shapes: shapes(arr),
            spacing: notes.iter().map(|n| (n.t, n.string, n.token.len())).collect(),
            phrases: Vec::new(),
            notes,
            warning: String::new(),
        }
    }

    /// This part's tab with other levels.
    pub fn retabbed(arr: &Arrangement, id: u64, groups: &[f64]) -> Retabbed {
        let mut v = ChartView::new(arr, "", "", "", 0.0);
        v.link(groups);
        Retabbed {
            id,
            chords: v.chords,
            shapes: v.shapes,
            notes: v.notes,
            rhythm: v.rhythm,
        }
    }

    /// Match the notes to the scorer's groups, by the groups' times.
    pub fn link(&mut self, groups: &[f64]) {
        for n in &mut self.notes {
            let i = groups.partition_point(|&t| t < n.t - 0.016);
            n.group = groups.get(i).filter(|&&t| t <= n.t + 0.016).map(|_| i);
        }
        // a slide's start that the chart leaves out of the score takes the colours of the note it slides to
        for i in 0..self.notes.len() {
            let n = &self.notes[i];
            let Some(to) = n.to.filter(|_| n.group.is_none() && n.tech.contains(&"slide")) else {
                continue;
            };
            let end = self.notes[i + 1..]
                .iter()
                .take_while(|e| e.t - n.t < 2.0)
                .find(|e| e.string == n.string)
                .filter(|e| e.token == to.to_string());
            self.notes[i].group = end.and_then(|e| e.group);
        }
    }
}

// -- the test song ------------------------------------------------------------------------------------------------

pub const TEST_TITLE: &str = "Timing test (built in)";
const TEST_BARS: usize = 96;
/// 120 beats a minute.
const TEST_BEAT: f64 = 0.5;

/// 96 bars at 120 with a note on every beat: with `test_audio`'s click, the play head should reach each number as
/// it clicks.
pub fn test_song() -> Arrangement {
    let mut a = Arrangement::new("Lead");
    let end = (TEST_BARS * 4) as f64 * TEST_BEAT;
    a.song_length = end;
    a.beats = (0..=TEST_BARS * 4)
        .map(|i| Beat {
            time: i as f64 * TEST_BEAT,
            measure: if i % 4 == 0 { (i / 4) as i32 + 1 } else { -1 },
        })
        .collect();
    for i in 0..TEST_BARS * 4 {
        let fret = [0, 3, 5, 7, 5, 3, 2, 3][i % 8];
        a.notes
            .push(Note::new(i as f64 * TEST_BEAT, 1 + (i / 8 % 4) as i32, fret));
    }
    a.sections = (0..TEST_BARS / 8)
        .map(|k| Section {
            name: if k % 2 == 0 { "verse" } else { "chorus" }.into(),
            number: k as i32 / 2 + 1,
            start: (k * 32) as f64 * TEST_BEAT,
            end: ((k + 1) * 32) as f64 * TEST_BEAT,
        })
        .collect();
    a
}

/// Levels for the test song, to try Teacher on: phrases of eight bars, with each bar's first beat, then its first
/// and third, then all four.
pub fn test_ladder(arr: &Arrangement) -> Ladder {
    let phrases = arr.sections.iter().map(|s| {
        let some = |every: usize| LadderLevel {
            notes: arr
                .notes
                .iter()
                .filter(|n| n.time >= s.start - 1e-6 && n.time < s.end - 1e-6)
                .step_by(every)
                .cloned()
                .collect(),
            ..Default::default()
        };
        LadderPhrase {
            start: s.start,
            end: s.end,
            phrase: -1,
            top: 2,
            levels: vec![some(4), some(2), some(1)],
            hero: [0, 1, 2],
            ..Default::default()
        }
    });
    let mut l = Ladder {
        phrases: phrases.collect(),
    };
    for (i, p) in l.phrases.iter_mut().enumerate() {
        (p.phrase, p.group) = (i as i32, i);
    }
    l
}

/// The test song's sound: a short click on every beat, higher on each bar's first.
pub fn test_audio(rate: u32) -> SongBuffer {
    let r = rate as f64;
    let mut buf = vec![0i16; 2 * ((TEST_BARS * 4) as f64 * TEST_BEAT * r) as usize];
    for beat in 0..TEST_BARS * 4 {
        let from = (beat as f64 * TEST_BEAT * r) as usize;
        let hz = if beat % 4 == 0 { 1600.0 } else { 1000.0 };
        for i in 0..(0.03 * r) as usize {
            let t = i as f64 / r;
            let v = (std::f64::consts::TAU * hz * t).sin() * (-t * 150.0).exp() * 14_000.0;
            for ch in 0..2 {
                if let Some(s) = buf.get_mut((from + i) * 2 + ch) {
                    *s = v as i16;
                }
            }
        }
    }
    SongBuffer {
        rate,
        samples: std::sync::Arc::new(buf),
    }
}

#[cfg(test)]
mod tests {
    use qrs_formats::model::Chord;

    use super::*;

    #[test]
    fn the_test_song_has_its_bars_and_clicks_on_the_beat() {
        let v = ChartView::new(&test_song(), "t", "", "Lead", 0.0);
        assert_eq!((v.opens.len(), &v.opens[0]), (6, &(40, "E2".to_string())));
        assert_eq!(v.notes.len(), TEST_BARS * 4);
        assert_eq!(v.bars[1].start, 2.0);
        assert_eq!(v.strings.len(), 6);
        let a = test_audio(48_000);
        // silent just before the second beat, sounding just after it
        assert!(a.samples[2 * 23_900..2 * 24_000].iter().all(|&s| s.abs() < 200));
        assert!(a.samples[2 * 24_000..2 * 24_100].iter().any(|&s| s > 5_000));
    }

    #[test]
    fn a_pickup_gets_a_bar_and_frets_count_from_the_capo() {
        let mut a = test_song();
        for b in &mut a.beats {
            b.time += 3.0;
        }
        a.capo = 2;
        a.notes = vec![Note::new(2.0, 0, 5)];
        let v = ChartView::new(&a, "t", "", "Lead", 0.0);
        assert_eq!((v.bars[0].number, v.bars[0].end), (0, 3.0));
        assert!(v.bars[0].start < 2.0);
        assert_eq!(v.notes[0].token, "3");
    }

    #[test]
    fn notes_have_names_and_shapes_change_once() {
        let mut a = test_song();
        a.capo = 2;
        a.notes = vec![Note::new(1.0, 0, 0), Note::new(2.0, 1, 3)];
        let chord = |t: f64, name: &str, frets: [i32; 6]| Chord {
            time: t,
            chord_id: 0,
            name: name.into(),
            notes: Vec::new(),
            techniques: Techs::default(),
            sustain: 0.0,
            frets: frets.to_vec(),
            fingers: vec![-1; 6],
            high_density: false,
        };
        a.chords = vec![
            chord(4.0, "E", [0, 4, 4, 3, 0, 0]),
            chord(5.0, "E", [0, 4, 4, 3, 0, 0]),
            chord(6.0, "", [-1, -1, -1, -1, -1, 5]),
            chord(7.0, "A", [-1, 0, 4, 4, 4, 0]),
        ];
        let v = ChartView::new(&a, "t", "", "Lead", 0.0);
        // the open string sounds the capo's fret
        assert_eq!((v.notes[0].fret, v.notes[0].name), (2, "F#"));
        assert_eq!((v.notes[1].fret, v.notes[1].name), (3, "C"));
        let got: Vec<(f64, &str)> = v.shapes.iter().map(|s| (s.t, s.name.as_str())).collect();
        assert_eq!(got, [(4.0, "E"), (7.0, "A")]);
        assert_eq!(v.shapes[0].frets, [0, 2, 2, 1, 0, 0]);
    }

    #[test]
    fn a_note_says_how_its_played_beside_its_number() {
        let mut a = test_song();
        a.capo = 2;
        let note = |t: f64, tech: Techs, change: fn(&mut Note)| {
            let mut n = Note::new(t, 2, 7);
            n.techniques = tech;
            change(&mut n);
            n
        };
        a.notes = vec![
            note(1.0, Techs::HAMMER_ON, |_| ()),
            note(2.0, Techs::SLIDE | Techs::VIBRATO, |n| n.slide_to = 9),
            note(3.0, Techs::BEND, |n| n.bend = 2.0),
            note(4.0, Techs::HARMONIC, |_| ()),
            note(5.0, Techs::UNPITCHED_SLIDE, |n| n.slide_unpitch_to = 3),
            note(6.0, Techs::default(), |_| ()),
        ];
        let v = ChartView::new(&a, "t", "", "Lead", 0.0);
        let got: Vec<(&str, &[&str])> = v.notes.iter().map(|n| (n.token.as_str(), &n.tech[..])).collect();
        assert_eq!(
            got,
            [
                ("5", &["hammer"][..]),
                ("5", &["slide", "vibrato"]),
                ("5", &["bend"]),
                ("<5>", &["harmonic"]),
                ("5", &["slideoff"]),
                ("5", &[]),
            ]
        );
        assert_eq!(
            (v.notes[1].to, v.notes[4].to, v.notes[2].bend),
            (Some(7), Some(1), Some(2.0))
        );
        assert!(!v.palm);
    }

    #[test]
    fn an_unscored_slides_start_is_coloured_with_its_end() {
        let mut a = test_song();
        a.notes = vec![Note::new(1.0, 2, 7), Note::new(1.2, 2, 9), Note::new(2.0, 2, 7)];
        a.notes[0].techniques = Techs::SLIDE | Techs::LINK_NEXT | Techs::IGNORE;
        a.notes[0].slide_to = 9;
        a.notes[2].techniques = Techs::IGNORE;
        let mut v = ChartView::new(&a, "t", "", "Lead", 0.0);
        v.link(&[1.2]);
        let groups = |v: &ChartView| v.notes.iter().map(|n| n.group).collect::<Vec<_>>();
        assert_eq!(groups(&v), [Some(0), Some(0), None]);
        v.link(&[1.0, 1.2, 2.0]); // (note by note)
        assert_eq!(groups(&v), [Some(0), Some(1), Some(2)]);
    }

    #[test]
    fn strummed_bars_are_found_and_have_their_rhythm() {
        let mut a = test_song();
        // bars 2 and 4 are strummed in eighths, bar 3 is not, bar 6 is but in a solo
        a.notes
            .retain(|n| n.time < 2.0 || (4.0..6.0).contains(&n.time) || n.time >= 12.0);
        for t in [1, 3, 5]
            .into_iter()
            .flat_map(|b| (0..8).map(move |i| (b * 8 + i) as f64 / 4.0))
        {
            a.notes.extend([Note::new(t, 0, 3), Note::new(t, 1, 5)]);
        }
        a.dna = vec![(0.0, Dna::Riff), (9.5, Dna::Solo)];
        let v = ChartView::new(&a, "t", "", "Rhythm", 0.0);
        assert_eq!(v.strummed, [(2.0, 8.0)]);
        let second: Vec<(i64, i32)> = v
            .rhythm
            .iter()
            .filter(|p| (2.0..4.0).contains(&p.t))
            .map(|p| (p.beat, p.flags))
            .collect();
        assert_eq!(second, [4, 4, 5, 5, 6, 6, 7, 7].map(|beat| (beat, 1)));
        assert!(
            ChartView::new(&test_song(), "t", "", "Lead", 0.0)
                .strummed
                .is_empty()
        );
    }
}
