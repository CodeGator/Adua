//! Chord progressions in any key, for the Circle of Fifths: ready-made ones,
//! the chords borrowed from outside a key, and what often comes next.
//!
//! A progression is held as places in a key, not as chord names, so it moves
//! with the key that is chosen.

use crate::num;
use crate::theory::{self, KeyChord};

/// One chord of a progression.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    /// One of the key's own seven chords, counted from the tonic's (0).
    Own(u8),
    /// One of the `borrowed` chords of a major or minor key.
    Borrowed(u8),
}

use Step::{Borrowed, Own};

/// A chord from outside the key that songs often use.
struct Loan {
    /// Its note in the scale, from the tonic (0), and whether that is flattened.
    degree: usize,
    flat: bool,
    /// The chord as a triad and as a seventh.
    suffix: [&'static str; 2],
    numeral: &'static str,
}

const fn loan(degree: usize, flat: bool, triad: &'static str, seventh: &'static str, numeral: &'static str) -> Loan {
    Loan { degree, flat, suffix: [triad, seventh], numeral }
}

const MAJOR_LOANS: [Loan; 4] = [
    loan(2, true, "", "maj7", "\u{266D}III"),
    loan(3, false, "m", "m7", "iv"),
    loan(5, true, "", "maj7", "\u{266D}VI"),
    loan(6, true, "", "maj7", "\u{266D}VII"),
];

/// The major chords on the fourth and fifth notes of a minor key.
const MINOR_LOANS: [Loan; 2] = [loan(3, false, "", "7", "IV"), loan(4, false, "", "7", "V")];

fn loans(minor: bool) -> &'static [Loan] {
    if minor { &MINOR_LOANS } else { &MAJOR_LOANS }
}

/// The borrowed chords of a major or minor key.
pub fn borrowed(minor: bool) -> impl Iterator<Item = Step> {
    (0..num::fit::<u8>(loans(minor).len())).map(Borrowed)
}

/// The chord at a step of a key.
pub fn chord(step: Step, key: i8, minor: bool, sevenths: bool) -> KeyChord {
    match step {
        Own(d) => {
            let mut all = theory::key_chords(key, minor, sevenths).into_iter();
            all.nth(d as usize % 7).expect("a key has seven chords")
        }
        Borrowed(i) => {
            let loan = &loans(minor)[i as usize % loans(minor).len()];
            let (mut root, mut name) = theory::key_scale(key, minor)[loan.degree].clone();
            if loan.flat {
                (root, name) = flatten(root, &name);
            }
            let suffix = loan.suffix[sevenths as usize];
            let kind = theory::CHORDS.iter().position(|c| c.suffix == suffix).unwrap_or(0);
            let written = format!("{}{suffix}", theory::ascii(&name));
            KeyChord { root, kind, numeral: loan.numeral, shown: format!("{name}{suffix}"), written, name }
        }
    }
}

/// A note a half step lower, keeping its letter. A double flat is written as
/// the letter below instead, which charts and chord names can read.
fn flatten(pc: u8, name: &str) -> (u8, String) {
    let lower = (pc + 11) % 12;
    let letter = name.chars().next().unwrap_or('C');
    let name = if name.ends_with('\u{266F}') {
        letter.to_string()
    } else if name.ends_with('\u{266D}') {
        const LETTERS: &str = "ABCDEFG";
        let i = LETTERS.find(letter).unwrap_or(0);
        LETTERS[(i + 6) % 7..].chars().take(1).collect()
    } else {
        format!("{letter}\u{266D}")
    };
    (lower, name)
}

/// A ready-made progression.
pub struct Preset {
    pub name: &'static str,
    pub steps: &'static [Step],
}

const fn preset(name: &'static str, steps: &'static [Step]) -> Preset {
    Preset { name, steps }
}

const MAJOR_PRESETS: [Preset; 6] = [
    preset("Three chords", &[Own(0), Own(3), Own(4), Own(0)]),
    preset("Pop", &[Own(0), Own(4), Own(5), Own(3)]),
    preset("Fifties", &[Own(0), Own(5), Own(3), Own(4)]),
    preset("Minor start", &[Own(5), Own(3), Own(0), Own(4)]),
    preset("Jazz", &[Own(1), Own(4), Own(0)]),
    preset("Borrowed", &[Own(0), Borrowed(3), Own(3), Own(0)]),
];

const MINOR_PRESETS: [Preset; 6] = [
    preset("Three chords", &[Own(0), Own(3), Own(4), Own(0)]),
    preset("Anthem", &[Own(0), Own(5), Own(2), Own(6)]),
    preset("Rock", &[Own(0), Own(6), Own(5), Own(6)]),
    preset("Spanish", &[Own(0), Own(6), Own(5), Borrowed(1)]),
    preset("Jazz", &[Own(1), Borrowed(1), Own(0)]),
    preset("Dorian", &[Own(0), Borrowed(0), Own(0), Borrowed(0)]),
];

pub fn presets(minor: bool) -> &'static [Preset] {
    if minor { &MINOR_PRESETS } else { &MAJOR_PRESETS }
}

/// Chords that often follow one, in a major or minor key. A habit of popular
/// songs, not a rule.
pub fn next(after: Step, minor: bool) -> &'static [Step] {
    match (minor, after) {
        (false, Own(d)) => match d {
            0 => &[Own(3), Own(4), Own(5), Own(1)],
            1 => &[Own(4), Own(6)],
            2 => &[Own(5), Own(3)],
            3 => &[Own(4), Own(0), Own(1)],
            4 => &[Own(0), Own(5), Own(3)],
            5 => &[Own(3), Own(1), Own(4)],
            _ => &[Own(0), Own(2)],
        },
        (false, Borrowed(i)) => match i {
            0 => &[Own(3), Borrowed(2)],
            1 => &[Own(0)],
            2 => &[Borrowed(3), Own(3)],
            _ => &[Own(3), Own(0)],
        },
        (true, Own(d)) => match d {
            0 => &[Own(3), Own(6), Own(5), Borrowed(1)],
            1 => &[Borrowed(1), Own(4)],
            2 => &[Own(5), Own(3)],
            3 => &[Own(4), Borrowed(1), Own(0), Own(6)],
            4 => &[Own(5), Own(0), Own(3)],
            5 => &[Own(2), Own(6), Own(3)],
            _ => &[Own(0), Own(2)],
        },
        (true, Borrowed(i)) => match i {
            0 => &[Own(0), Own(6)],
            _ => &[Own(0), Own(5)],
        },
    }
}

/// Chords as a chart's line of bars, one to a bar: "| D | A | Bm | G |".
pub fn bar_line(steps: &[Step], key: i8, minor: bool, sevenths: bool) -> String {
    let mut out = String::from("|");
    for &s in steps {
        out.push_str(&format!(" {} |", chord(s, key, minor, sevenths).written));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(steps: &[Step], key: i8, minor: bool) -> Vec<String> {
        steps.iter().map(|&s| chord(s, key, minor, false).written).collect()
    }

    #[test]
    fn presets_are_spelled_in_the_chosen_key() {
        assert_eq!(written(presets(false)[1].steps, 2, false), ["D", "A", "Bm", "G"]);
        assert_eq!(written(presets(false)[5].steps, 2, false), ["D", "C", "G", "D"]);
        // A minor: Am G F E.
        assert_eq!(written(presets(true)[3].steps, 0, true), ["Am", "G", "F", "E"]);
        assert_eq!(bar_line(presets(false)[4].steps, 0, false, true), "| Dm7 | G7 | Cmaj7 |");
    }

    #[test]
    fn borrowed_chords_are_flattened_from_the_scale() {
        let all: Vec<Step> = borrowed(false).collect();
        assert_eq!(written(&all, 0, false), ["Eb", "Fm", "Ab", "Bb"]);
        // E major: G, Am, C, D.
        assert_eq!(written(&all, 4, false), ["G", "Am", "C", "D"]);
        // D flat major: its flattened sixth would be B double flat.
        assert_eq!(written(&all, -5, false), ["Fb", "Gbm", "A", "Cb"]);
        let minor: Vec<Step> = borrowed(true).collect();
        assert_eq!(written(&minor, 0, true), ["D", "E"]);
    }

    #[test]
    fn every_chord_in_every_key_can_be_read_and_played() {
        let tuning = [40, 45, 50, 55, 59, 64];
        for key in -7i8..=7 {
            for minor in [false, true] {
                for sevenths in [false, true] {
                    for step in (0..7).map(Own).chain(borrowed(minor)) {
                        let c = chord(step, key, minor, sevenths);
                        let (root, suffix, _) = crate::chart::split_chord(&c.written).unwrap_or_else(|| panic!("{}", c.written));
                        assert_eq!((root.rem_euclid(12), suffix.as_str()), (c.root as i32, theory::CHORDS[c.kind].suffix), "{}", c.written);
                        let shapes = crate::chordshape::voicings(&tuning, c.root as i32, theory::CHORDS[c.kind].suffix, None, 17);
                        assert!(!shapes.is_empty(), "{}", c.written);
                    }
                }
            }
        }
    }

    #[test]
    fn every_suggestion_is_a_chord_of_the_key() {
        for minor in [false, true] {
            let all: Vec<Step> = (0..7).map(Own).chain(borrowed(minor)).collect();
            for &s in &all {
                let after = next(s, minor);
                assert!(!after.is_empty() && after.iter().all(|n| all.contains(n)), "{s:?} {minor}");
            }
            assert!(presets(minor).iter().flat_map(|p| p.steps).all(|s| all.contains(s)));
        }
    }
}
