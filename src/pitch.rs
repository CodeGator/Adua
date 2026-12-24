//! Pitch trainer: the questions. A note is chosen from those being practised, in one of two
//! octaves, and an answer names it whatever its octave.

use crate::ear::{Dice, FEWEST, chosen};
use crate::num;

/// The twelve notes, from C: a note's place here is its pitch (a MIDI number) modulo 12.
pub const NOTES: [&str; 12] = [
    "C",
    "C\u{266F} / D\u{266D}",
    "D",
    "D\u{266F} / E\u{266D}",
    "E",
    "F",
    "F\u{266F} / G\u{266D}",
    "G",
    "G\u{266F} / A\u{266D}",
    "A",
    "A\u{266F} / B\u{266D}",
    "B",
];

/// What is practised at first, one bit for each note: those without a sharp or flat.
pub const FIRST_NOTES: u16 = 1 | 1 << 2 | 1 << 4 | 1 << 5 | 1 << 7 | 1 << 9 | 1 << 11;

/// The lowest notes of the two octaves asked about (MIDI numbers): the C below middle C,
/// and middle C. Every note in them is on a six-string guitar.
const OCTAVES: [u8; 2] = [48, 60];

/// A note's name, without its octave.
pub fn name(pitch: u8) -> &'static str {
    NOTES[pitch as usize % 12]
}

/// A new note to guess from those in `bits`, never the last one over again. None when fewer
/// than two are chosen.
pub fn ask(bits: u16, last: Option<u8>, dice: &mut Dice) -> Option<u8> {
    let choices = chosen(bits, NOTES.len());
    if choices.len() < FEWEST as usize {
        return None;
    }
    loop {
        let pitch =
            OCTAVES[dice.below(OCTAVES.len())] + num::fit::<u8>(choices[dice.below(choices.len())]);
        if last != Some(pitch) {
            return Some(pitch);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_come_from_the_choices_in_both_octaves_and_do_not_repeat() {
        let mut dice = Dice::new(7);
        let mut last = None;
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..500 {
            let p = ask(FIRST_NOTES, last, &mut dice).unwrap();
            assert!(
                FIRST_NOTES & (1 << (p % 12)) != 0 && (48..72).contains(&p),
                "{p}"
            );
            assert_ne!(Some(p), last);
            seen.insert(p);
            last = Some(p);
        }
        // Seven notes, each in two octaves.
        assert_eq!(seen.len(), 14);
        // One note isn't enough to ask about.
        assert_eq!(ask(1, None, &mut dice), None);
    }

    #[test]
    fn a_note_has_the_same_name_in_every_octave() {
        assert_eq!((name(48), name(60), name(69)), ("C", "C", "A"));
        assert_eq!(name(61), "C\u{266F} / D\u{266D}");
    }
}
