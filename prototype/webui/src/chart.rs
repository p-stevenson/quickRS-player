//! What the page needs to draw a part's tab, and the built-in test song.

use qrs_audio::decode::SongBuffer;
use qrs_formats::ascii_tab::{note_token, section_label};
use qrs_formats::model::{Beat, Note, Section, note_name_in, open_names, prefers_flats, spelled_label};
use qrs_formats::{Arrangement, Ladder, LadderLevel, LadderPhrase, Techs};
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NoteView {
    pub t: f64,
    /// 0 is the lowest string.
    pub string: i32,
    pub token: String,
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

/// The part with other levels (`teacher`): what replaces the `ChartView`'s own.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Retabbed {
    pub id: u64,
    pub chords: Vec<Named>,
    pub shapes: Vec<Shape>,
    pub notes: Vec<NoteView>,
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
    /// When the part with every note has one: bars are as wide as those need, so nothing moves with the levels.
    pub spacing: Vec<f64>,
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

/// A note's tab token, its frets counted from the capo as quickRS writes them.
fn token(capo: i32, n: &Note, extra: Techs) -> String {
    let from_capo = |f| from_capo(capo, f);
    let mut m = n.clone();
    m.techniques = n.techniques | extra;
    m.fret = from_capo(n.fret);
    m.slide_to = from_capo(n.slide_to);
    m.slide_unpitch_to = from_capo(n.slide_unpitch_to);
    note_token(&m)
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
            notes.push(NoteView {
                t: n.time,
                string: n.string,
                token: token(arr.capo, n, extra),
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
            bars: bars(arr, notes.first().map(|n| n.t), length),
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
            spacing: notes.iter().map(|n| n.t).collect(),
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
        }
    }

    /// Match the notes to the scorer's groups, by the groups' times.
    pub fn link(&mut self, groups: &[f64]) {
        for n in &mut self.notes {
            let i = groups.partition_point(|&t| t < n.t - 0.016);
            n.group = groups.get(i).filter(|&&t| t <= n.t + 0.016).map(|_| i);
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
}
