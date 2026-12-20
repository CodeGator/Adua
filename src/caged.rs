//! The CAGED system: any chord can be played with the shape of five open chords (C, A, G, E and
//! D) moved up the neck, each with its open strings turned into a barre, so one chord lies in five
//! places that join end to end up the neck and begin again at the 12th fret.
//!
//! The shapes are not kept in a table. The open chord of each letter and the chord's own
//! quality ("", "m", "7", "m7"...) is searched for by `chordshape`, and moved by the distance
//! from that letter to the root asked for. This holds for standard tuning and for the same tuning
//! lowered or raised as a whole (half step down, whole step down), where the fingers fall the
//! same way. Another tuning (Drop D, DADGAD) has no CAGED shapes: [`shapes`] says so with `None`.

use crate::chordshape;
use crate::num;

/// Standard tuning, low string to high, as MIDI notes.
pub const STANDARD: [i32; 6] = [40, 45, 50, 55, 59, 64];
/// The highest fret a shape may reach (the same as the Chords & Scales neck).
pub const LAST_FRET: i8 = 22;

/// The letters in the order that gives the name: each chord's shape sits above the one before it
/// up the neck (for a C chord, C at the nut, A at the 3rd fret, G at the 5th, E at the 8th and D at
/// the 10th), with the pitch class of the open chord it comes from.
pub const LETTERS: [(char, i32); 5] = [('C', 0), ('A', 9), ('G', 7), ('E', 4), ('D', 2)];

/// One place a chord can be played, by the shape of one open chord.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shape {
    /// The open chord this shape comes from: 'C', 'A', 'G', 'E' or 'D'.
    pub letter: char,
    /// The fret on each string, low string first: -1 not played, 0 open.
    pub frets: [i8; 6],
    /// This is the shape one octave up (12 frets on), where the neck is long enough to hold it.
    pub octave: bool,
}

impl Shape {
    /// The lowest fretted fret, or 0 when only open strings are played.
    pub fn lowest(&self) -> i8 {
        chordshape::lowest_fret(&self.frets)
    }

    /// The highest fret played.
    pub fn highest(&self) -> i8 {
        self.frets.iter().copied().max().unwrap_or(0)
    }
}

/// How far `tuning` lies from standard tuning, when every string lies the same distance from it
/// (0 for standard, -1 for half a step down). None for any other tuning.
pub fn offset(tuning: &[i32; 6]) -> Option<i32> {
    let d = tuning[0] - STANDARD[0];
    (0..6).all(|s| tuning[s] - STANDARD[s] == d).then_some(d)
}

/// The open-position fingering of a chord in standard tuning: the one nearest the nut that uses
/// open strings, else the nearest the nut.
fn open_shape(root: i32, quality: &str) -> Option<[i8; 6]> {
    let list = chordshape::voicings(&STANDARD, root, quality, None, 7);
    list.iter().copied().find(|f| f.contains(&0)).or_else(|| list.first().copied())
}

/// The CAGED shapes of the chord `root` (a pitch class) with `quality`, for `tuning`, lowest on
/// the neck first. A shape that has no playable open chord for this quality is left out, so there
/// may be fewer than five. Each shape also appears 12 frets higher when the neck reaches that far.
/// None when `tuning` isn't standard tuning moved as a whole.
pub fn shapes(tuning: &[i32; 6], root: i32, quality: &str) -> Option<Vec<Shape>> {
    let off = offset(tuning)?;
    let mut out: Vec<Shape> = vec![];
    for (letter, pc) in LETTERS {
        let Some(open) = open_shape(pc, quality) else { continue };
        // The open chord sounds `pc` in standard tuning, `pc + off` in this one.
        let k = num::fit::<i8>((root - pc - off).rem_euclid(12));
        let moved = |by: i8| -> [i8; 6] { std::array::from_fn(|s| if open[s] < 0 { -1 } else { open[s] + by }) };
        out.push(Shape { letter, frets: moved(k), octave: false });
        let up = Shape { letter, frets: moved(k + 12), octave: true };
        if up.highest() <= LAST_FRET {
            out.push(up);
        }
    }
    out.sort_by_key(|s| (s.lowest(), s.octave));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(shapes: &[Shape]) -> Vec<(char, [i8; 6])> {
        let mut v: Vec<&Shape> = shapes.iter().filter(|s| !s.octave).collect();
        v.sort_by_key(|s| s.letter);
        v.iter().map(|s| (s.letter, s.frets)).collect()
    }

    /// The pitch classes a fingering sounds.
    fn notes(tuning: &[i32; 6], frets: &[i8; 6]) -> Vec<i32> {
        let mut v: Vec<i32> = (0..6).filter(|&s| frets[s] >= 0).map(|s| (tuning[s] + frets[s] as i32).rem_euclid(12)).collect();
        v.sort();
        v.dedup();
        v
    }

    #[test]
    fn c_major_has_the_five_open_shapes_in_order_up_the_neck() {
        let all = shapes(&STANDARD, 0, "").expect("standard tuning");
        let at: Vec<(char, i8)> = all.iter().filter(|s| !s.octave).map(|s| (s.letter, s.lowest())).collect();
        // C at the nut (its lowest fretted note is the 1st fret), A on the 3rd, G on the 5th,
        // E on the 8th and D on the 10th.
        assert_eq!(at.iter().map(|a| a.0).collect::<String>(), "CAGED");
        assert_eq!(at[0], ('C', 1));
        assert_eq!(at[1], ('A', 3));
        assert_eq!(at[2].1, 5);
        assert_eq!(at[3].1, 8);
        assert_eq!(at[4].1, 10);
    }

    #[test]
    fn the_open_shapes_are_the_open_chords() {
        let all = shapes(&STANDARD, 0, "").unwrap();
        let c = base(&all);
        // C major's own C shape is x32010; its A shape is the barre at the 3rd fret.
        assert_eq!(c.iter().find(|s| s.0 == 'C').unwrap().1, [-1, 3, 2, 0, 1, 0]);
        assert_eq!(c.iter().find(|s| s.0 == 'A').unwrap().1, [-1, 3, 5, 5, 5, 3]);
        let e = base(&shapes(&STANDARD, 4, "").unwrap());
        assert_eq!(e.iter().find(|s| s.0 == 'E').unwrap().1, [0, 2, 2, 1, 0, 0]);
    }

    #[test]
    fn every_shape_sounds_the_chord_it_stands_for() {
        // Major, minor, 7th and minor 7th, on every root, in standard tuning and a half step down:
        // each shape sounds only the chord's notes, and all of them.
        for off in [0, -1, -2] {
            let tuning: [i32; 6] = std::array::from_fn(|s| STANDARD[s] + off);
            for (quality, tones) in [("", vec![0, 4, 7]), ("m", vec![0, 3, 7]), ("7", vec![0, 4, 7, 10]), ("m7", vec![0, 3, 7, 10])] {
                for root in 0..12 {
                    let all = shapes(&tuning, root, quality).unwrap();
                    assert!(all.iter().filter(|s| !s.octave).count() >= 3, "{root}{quality}: too few shapes");
                    let mut want: Vec<i32> = tones.iter().map(|t| (root + t) % 12).collect();
                    want.sort();
                    for s in &all {
                        let got = notes(&tuning, &s.frets);
                        assert!(got.iter().all(|n| want.contains(n)), "{root}{quality} {} {:?} has a wrong note", s.letter, s.frets);
                        // The shape has the root and the third, so it is that chord and not another.
                        assert!(got.contains(&root.rem_euclid(12)) && got.contains(&((root + tones[1]) % 12)), "{root}{quality} {}", s.letter);
                        assert!(s.highest() <= LAST_FRET && s.frets.iter().all(|&f| f >= -1));
                    }
                }
            }
        }
    }

    #[test]
    fn the_shapes_are_sorted_and_the_octave_copies_are_twelve_frets_up() {
        let all = shapes(&STANDARD, 0, "").unwrap();
        assert!(all.windows(2).all(|w| w[0].lowest() <= w[1].lowest()));
        let a = all.iter().find(|s| s.letter == 'A' && !s.octave).unwrap();
        let up = all.iter().find(|s| s.letter == 'A' && s.octave).unwrap();
        for s in 0..6 {
            assert_eq!(up.frets[s], if a.frets[s] < 0 { -1 } else { a.frets[s] + 12 });
        }
        // A shape that would run off the end of the neck has no copy.
        assert!(all.iter().filter(|s| s.octave).all(|s| s.highest() <= LAST_FRET));
        let f = shapes(&STANDARD, 5, "").unwrap();
        assert!(f.iter().filter(|s| s.octave).count() < f.iter().filter(|s| !s.octave).count());
    }

    #[test]
    fn a_tuning_that_is_not_standard_moved_as_a_whole_has_no_shapes() {
        assert_eq!(offset(&STANDARD), Some(0));
        assert_eq!(offset(&[39, 44, 49, 54, 58, 63]), Some(-1));
        assert_eq!(offset(&[38, 45, 50, 55, 59, 64]), None, "drop D");
        assert!(shapes(&[38, 45, 50, 55, 57, 62], 2, "").is_none(), "DADGAD");
    }

    #[test]
    fn a_chord_nobody_can_name_has_no_shapes() {
        assert!(shapes(&STANDARD, 0, "not-a-chord").unwrap().is_empty());
    }
}
