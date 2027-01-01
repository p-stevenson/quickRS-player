//! ignored_notes KEYS SONG PART: the part's slides and ignored notes, each with the notes beside it.
//! ignored_notes KEYS FOLDER: how many notes the charts flag "ignore", by kind (lead and rhythm parts, every note).
use qrs_formats::{Package, Techs, load_keys, model::Note};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

fn show(n: &Note) -> String {
    format!(
        "{:.3} s{} f{} sus {:.3} to {}/{} {:?}",
        n.time,
        n.string,
        n.fret,
        n.sustain,
        n.slide_to,
        n.slide_unpitch_to,
        n.techniques.names()
    )
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let keys = load_keys(Some(Path::new(&a[0])), &[]).unwrap();
    if let Some(part) = a.get(2) {
        let mut p = Package::open(&a[1], &keys, None).unwrap();
        println!(
            "parts: {:?}",
            p.arrangements
                .iter()
                .map(|i| (&i.key, &i.name))
                .collect::<Vec<_>>()
        );
        let (arr, _) = p.load_ladder(Some(part), 1.0).unwrap();
        println!(
            "sections: {:?}",
            arr.sections
                .iter()
                .map(|s| (&s.name, s.number, s.start))
                .collect::<Vec<_>>()
        );
        let mut n = arr.notes.clone();
        n.sort_by(|a, b| a.time.total_cmp(&b.time));
        println!(
            "{} single notes, {} chords ({} ignored)",
            n.len(),
            arr.chords.len(),
            arr.chords
                .iter()
                .filter(|c| c.techniques.has(Techs::IGNORE))
                .count()
        );
        let marked = |x: &Note| x.slide_to >= 0 || x.slide_unpitch_to >= 0 || x.techniques.has(Techs::IGNORE);
        for i in 0..n.len() {
            if (i.saturating_sub(1)..(i + 2).min(n.len())).any(|j| marked(&n[j])) {
                println!("{}{}", if marked(&n[i]) { "* " } else { "  " }, show(&n[i]));
            }
        }
        return;
    }
    let (mut kinds, mut folders) = (BTreeMap::<String, usize>::new(), vec![PathBuf::from(&a[1])]);
    let (mut parts, mut with, mut notes, mut chords) = (0, 0, 0, 0);
    while let Some(d) = folders.pop() {
        for f in std::fs::read_dir(d).unwrap().flatten().map(|f| f.path()) {
            if f.is_dir() {
                folders.push(f);
                continue;
            }
            let Ok(mut p) = Package::open(&f, &keys, None) else {
                continue;
            };
            for q in ["lead", "rhythm"] {
                let Ok((arr, _)) = p.load_ladder(Some(q), 1.0) else {
                    continue;
                };
                parts += 1;
                notes += arr.notes.len();
                chords += arr
                    .chords
                    .iter()
                    .filter(|c| c.techniques.has(Techs::IGNORE))
                    .count();
                let mut n: Vec<&Note> = arr.notes.iter().collect();
                n.sort_by(|a, b| a.time.total_cmp(&b.time));
                let mut any = false;
                for (i, x) in n
                    .iter()
                    .enumerate()
                    .filter(|(_, x)| x.techniques.has(Techs::IGNORE))
                {
                    any = true;
                    let same = |y: &&&Note| y.string == x.string;
                    let next = n[i + 1..].iter().find(same).filter(|y| y.time - x.time < 2.0);
                    let before = n[..i].iter().rev().find(same).filter(|y| x.time - y.time < 2.0);
                    let t = x.techniques;
                    let kind = if x.slide_to >= 0 {
                        if next.is_some_and(|y| y.fret == x.slide_to) {
                            "slide start, its end follows"
                        } else {
                            "slide, end not a note"
                        }
                    } else if before.is_some_and(|y| y.slide_to == x.fret) {
                        "slide end"
                    } else if x.slide_unpitch_to >= 0 {
                        "unpitched slide"
                    } else if t.has(Techs::HAMMER_ON) || t.has(Techs::PULL_OFF) {
                        "hammer-on or pull-off"
                    } else if before.is_some_and(|y| y.techniques.has(Techs::LINK_NEXT)) {
                        "linked from the one before"
                    } else if t.has(Techs::FRET_HAND_MUTE) {
                        "muted"
                    } else if t.has(Techs::HARMONIC) || t.has(Techs::PINCH_HARMONIC) {
                        "harmonic"
                    } else if t.has(Techs::BEND) {
                        "bend"
                    } else if t.has(Techs::TREMOLO) {
                        "tremolo"
                    } else {
                        "plain"
                    };
                    let gap = next.map_or("far", |y| {
                        if y.time - x.time < 0.08 {
                            "under 80 ms"
                        } else if y.time - x.time < 0.2 {
                            "under 200 ms"
                        } else {
                            "far"
                        }
                    });
                    *kinds
                        .entry(format!("{kind}, next on the string {gap}"))
                        .or_default() += 1;
                }
                with += any as usize;
            }
        }
    }
    println!(
        "{parts} parts, {with} with ignored single notes; {notes} single notes; {chords} ignored chords"
    );
    let mut k: Vec<_> = kinds.into_iter().collect();
    k.sort_by_key(|x| std::cmp::Reverse(x.1));
    for (k, n) in k {
        println!("{n:7} {k}");
    }
}
