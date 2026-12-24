//! The CAGED system: any chord can be played with the shape of five open chords (C, A, G, E and
//! D) moved up the neck, each with its open strings turned into a barre, so one chord lies in five
//! places that join end to end up the neck and begin again at the 12th fret.
//!
//! The shapes are not kept in a table. The open chord of each letter and the chord's own
//! quality ("", "m", "7", "m7"...) is searched for by `chordshape`, and moved by the distance
//! from that letter to the root asked for. In standard tuning, and in the same tuning lowered or
//! raised as a whole (half step down, whole step down), the fingers fall the same way as on a
//! standard guitar, so those are the true CAGED shapes. In any other six-string tuning (Drop D,
//! DADGAD, the open tunings) there is no such thing, so each letter's shape is that tuning's own
//! open chord of the letter, moved the same way; shapes that come out the same are kept once.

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
    pub frets: Vec<i8>,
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

/// How far `tuning` lies from standard guitar tuning, when it is a six-string one and every string
/// lies the same distance from it (0 for standard, -1 for half a step down). None for any other
/// tuning or instrument.
pub fn offset(tuning: &[i32], drone: Option<usize>) -> Option<i32> {
    if tuning.len() != 6 || drone.is_some() {
        return None;
    }
    let d = tuning[0] - STANDARD[0];
    (0..6).all(|s| tuning[s] - STANDARD[s] == d).then_some(d)
}

/// The open-position fingering of a chord in `tuning`: the one nearest the nut that uses open
/// strings, else the nearest the nut.
fn open_shape(tuning: &[i32], drone: Option<usize>, root: i32, quality: &str) -> Option<Vec<i8>> {
    let list = chordshape::voicings_n(tuning, drone, root, quality, None, 7);
    list.iter()
        .find(|f| f.contains(&0))
        .or_else(|| list.first())
        .cloned()
}

/// A fingering moved `by` frets up. The open strings become a barre at that fret. A banjo's short
/// string can't be barred with the others (it starts five frets up), so it is played open if its
/// note belongs to the chord and left out if not. None when the moved fingering has lost a note
/// the chord needs.
fn moved(
    tuning: &[i32],
    drone: Option<usize>,
    root: i32,
    quality: &str,
    open: &[i8],
    by: i8,
) -> Option<Vec<i8>> {
    let frets: Vec<i8> = (0..open.len())
        .map(|s| {
            if open[s] < 0 {
                -1
            } else if Some(s) == drone && by != 0 {
                let pc = (tuning[s] - root).rem_euclid(12);
                if chordshape::formula(quality).is_some_and(|f| f.tones.iter().any(|t| t.0 == pc)) {
                    0
                } else {
                    -1
                }
            } else {
                open[s] + by
            }
        })
        .collect();
    chordshape::complete(tuning, &frets, root, quality).then_some(frets)
}

/// The CAGED shapes of the chord `root` (a pitch class) with `quality`, for `tuning` (low string
/// first; `drone` is a banjo's short string), lowest on the neck first. A shape that has no
/// playable open chord for this quality is left out, so there may be fewer than five. Each shape
/// also appears 12 frets higher when the neck reaches that far.
pub fn shapes(tuning: &[i32], drone: Option<usize>, root: i32, quality: &str) -> Vec<Shape> {
    // In standard tuning moved as a whole the open chords are searched for in standard tuning and
    // sound `off` lower or higher; in another tuning they are searched for in that tuning itself.
    let off = offset(tuning, drone);
    let search_in: &[i32] = if off.is_some() { &STANDARD } else { tuning };
    let off = off.unwrap_or(0);
    // The shape of each letter, then the copies 12 frets up: a fingering that is already there
    // (another letter's shape, or its copy) is not added again.
    let mut places: Vec<(char, Vec<i8>, Option<Vec<i8>>)> = vec![];
    for (letter, pc) in LETTERS {
        let Some(open) = open_shape(search_in, drone, pc, quality) else {
            continue;
        };
        // The open chord sounds `pc` in the tuning it was found in, `pc + off` once moved.
        let k = num::fit::<i8>((root - pc - off).rem_euclid(12));
        let Some(base) = moved(tuning, drone, root, quality, &open, k) else {
            continue;
        };
        places.push((
            letter,
            base,
            moved(tuning, drone, root, quality, &open, k + 12),
        ));
    }
    let mut out: Vec<Shape> = vec![];
    for (letter, frets, _) in &places {
        if !out.iter().any(|s| s.frets == *frets) {
            out.push(Shape {
                letter: *letter,
                frets: frets.clone(),
                octave: false,
            });
        }
    }
    for (letter, _, up) in &places {
        let Some(up) = up else { continue };
        let shape = Shape {
            letter: *letter,
            frets: up.clone(),
            octave: true,
        };
        if shape.highest() <= LAST_FRET && !out.iter().any(|s| s.frets == *up) {
            out.push(shape);
        }
    }
    out.sort_by_key(|s| (s.lowest(), s.octave));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(shapes: &[Shape]) -> Vec<(char, Vec<i8>)> {
        let mut v: Vec<&Shape> = shapes.iter().filter(|s| !s.octave).collect();
        v.sort_by_key(|s| s.letter);
        v.iter().map(|s| (s.letter, s.frets.clone())).collect()
    }

    /// The pitch classes a fingering sounds.
    fn notes(tuning: &[i32], frets: &[i8]) -> Vec<i32> {
        let mut v: Vec<i32> = (0..tuning.len())
            .filter(|&s| frets[s] >= 0)
            .map(|s| (tuning[s] + frets[s] as i32).rem_euclid(12))
            .collect();
        v.sort();
        v.dedup();
        v
    }

    #[test]
    fn c_major_has_the_five_open_shapes_in_order_up_the_neck() {
        let all = shapes(&STANDARD, None, 0, "");
        let at: Vec<(char, i8)> = all
            .iter()
            .filter(|s| !s.octave)
            .map(|s| (s.letter, s.lowest()))
            .collect();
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
        let all = shapes(&STANDARD, None, 0, "");
        let c = base(&all);
        // C major's own C shape is x32010; its A shape is the barre at the 3rd fret.
        assert_eq!(
            c.iter().find(|s| s.0 == 'C').unwrap().1,
            [-1, 3, 2, 0, 1, 0]
        );
        assert_eq!(
            c.iter().find(|s| s.0 == 'A').unwrap().1,
            [-1, 3, 5, 5, 5, 3]
        );
        let e = base(&shapes(&STANDARD, None, 4, ""));
        assert_eq!(e.iter().find(|s| s.0 == 'E').unwrap().1, [0, 2, 2, 1, 0, 0]);
    }

    #[test]
    fn every_shape_sounds_the_chord_it_stands_for() {
        // Major, minor, 7th and minor 7th, on every root, in standard tuning and a half step down:
        // each shape sounds only the chord's notes, and all of them.
        for off in [0, -1, -2] {
            let tuning: [i32; 6] = std::array::from_fn(|s| STANDARD[s] + off);
            for (quality, tones) in [
                ("", vec![0, 4, 7]),
                ("m", vec![0, 3, 7]),
                ("7", vec![0, 4, 7, 10]),
                ("m7", vec![0, 3, 7, 10]),
            ] {
                for root in 0..12 {
                    let all = shapes(&tuning, None, root, quality);
                    assert!(
                        all.iter().filter(|s| !s.octave).count() >= 3,
                        "{root}{quality}: too few shapes"
                    );
                    let mut want: Vec<i32> = tones.iter().map(|t| (root + t) % 12).collect();
                    want.sort();
                    for s in &all {
                        let got = notes(&tuning, &s.frets);
                        assert!(
                            got.iter().all(|n| want.contains(n)),
                            "{root}{quality} {} {:?} has a wrong note",
                            s.letter,
                            s.frets
                        );
                        // The shape has the root and the third, so it is that chord and not another.
                        assert!(
                            got.contains(&root.rem_euclid(12))
                                && got.contains(&((root + tones[1]) % 12)),
                            "{root}{quality} {}",
                            s.letter
                        );
                        assert!(s.highest() <= LAST_FRET && s.frets.iter().all(|&f| f >= -1));
                    }
                }
            }
        }
    }

    #[test]
    fn the_shapes_are_sorted_and_the_octave_copies_are_twelve_frets_up() {
        let all = shapes(&STANDARD, None, 0, "");
        assert!(all.windows(2).all(|w| w[0].lowest() <= w[1].lowest()));
        let a = all.iter().find(|s| s.letter == 'A' && !s.octave).unwrap();
        let up = all.iter().find(|s| s.letter == 'A' && s.octave).unwrap();
        for s in 0..6 {
            assert_eq!(
                up.frets[s],
                if a.frets[s] < 0 { -1 } else { a.frets[s] + 12 }
            );
        }
        // A shape that would run off the end of the neck has no copy.
        assert!(
            all.iter()
                .filter(|s| s.octave)
                .all(|s| s.highest() <= LAST_FRET)
        );
        let f = shapes(&STANDARD, None, 5, "");
        assert!(f.iter().filter(|s| s.octave).count() < f.iter().filter(|s| !s.octave).count());
    }

    #[test]
    fn standard_tuning_moved_as_a_whole_is_told_from_the_others() {
        assert_eq!(offset(&STANDARD, None), Some(0));
        assert_eq!(offset(&[39, 44, 49, 54, 58, 63], None), Some(-1));
        assert_eq!(offset(&[38, 45, 50, 55, 59, 64], None), None, "drop D");
        assert_eq!(offset(&[38, 45, 50, 55, 57, 62], None), None, "DADGAD");
        assert_eq!(offset(&[55, 62, 69, 76], None), None, "mandolin");
    }

    #[test]
    fn other_tunings_get_their_own_shapes_that_sound_the_chord() {
        // Drop D, DADGAD and the open tunings of the Chords & Scales window.
        let tunings: [[i32; 6]; 5] = [
            [38, 45, 50, 55, 59, 64],
            [38, 45, 50, 55, 57, 62],
            [38, 43, 50, 55, 59, 62],
            [38, 45, 50, 54, 57, 62],
            [40, 47, 52, 56, 59, 64],
        ];
        for tuning in tunings {
            for (quality, tones) in [
                ("", vec![0, 4, 7]),
                ("m", vec![0, 3, 7]),
                ("7", vec![0, 4, 7, 10]),
            ] {
                for root in 0..12 {
                    let all = shapes(&tuning, None, root, quality);
                    assert!(!all.is_empty(), "{tuning:?} {root}{quality}: no shapes");
                    let want: Vec<i32> = tones.iter().map(|t| (root + t) % 12).collect();
                    for s in &all {
                        let got = notes(&tuning, &s.frets);
                        assert!(
                            got.iter().all(|n| want.contains(n)),
                            "{tuning:?} {root}{quality} {} {:?}",
                            s.letter,
                            s.frets
                        );
                        assert!(
                            got.contains(&root),
                            "{tuning:?} {root}{quality} {} {:?} lacks the root",
                            s.letter,
                            s.frets
                        );
                        assert!(s.highest() <= LAST_FRET);
                    }
                    // No two of the shapes are the same fingering.
                    let mut seen: Vec<Vec<i8>> = all.iter().map(|s| s.frets.clone()).collect();
                    seen.sort();
                    seen.dedup();
                    assert_eq!(
                        seen.len(),
                        all.len(),
                        "{tuning:?} {root}{quality}: a shape is there twice"
                    );
                }
            }
        }
    }

    #[test]
    fn an_open_tuning_merges_shapes_that_come_out_the_same() {
        // Open G: the open G chord is every string open, so moved it is one barre; the other
        // letters' chords must not add copies of it.
        let g = shapes(&[38, 43, 50, 55, 59, 62], None, 7, "");
        let barres = g.iter().filter(|s| !s.octave && s.frets == [0; 6]).count();
        assert!(barres <= 1);
    }

    #[test]
    fn a_chord_nobody_can_name_has_no_shapes() {
        assert!(shapes(&STANDARD, None, 0, "not-a-chord").is_empty());
    }

    /// The tunings the Chords & Scales window offers that have CAGED shapes to check.
    fn all_instruments() -> Vec<(&'static str, Vec<i32>, Option<usize>)> {
        vec![
            ("guitar", STANDARD.to_vec(), None),
            ("half step down", vec![39, 44, 49, 54, 58, 63], None),
            ("drop D", vec![38, 45, 50, 55, 59, 64], None),
            ("DADGAD", vec![38, 45, 50, 55, 57, 62], None),
            ("open G", vec![38, 43, 50, 55, 59, 62], None),
            ("7-string", vec![35, 40, 45, 50, 55, 59, 64], None),
            ("mandolin", vec![55, 62, 69, 76], None),
            ("banjo", vec![67, 50, 55, 59, 62], Some(0)),
            ("ukulele", vec![67, 60, 64, 69], None),
            ("bass", vec![28, 33, 38, 43], None),
        ]
    }

    /// Every chord type, on every root and instrument: each shape sounds all the notes the chord
    /// needs and no others, and has no copy.
    #[test]
    fn every_shape_of_every_chord_type_is_that_chord() {
        for (name, tuning, drone) in all_instruments() {
            for kind in crate::theory::CHORDS.iter() {
                let f = chordshape::formula(kind.suffix).unwrap();
                for root in 0..12 {
                    let all = shapes(&tuning, drone, root, kind.suffix);
                    for s in &all {
                        assert_eq!(s.frets.len(), tuning.len());
                        assert!(
                            chordshape::complete(&tuning, &s.frets, root, kind.suffix),
                            "{name} {root}{} {} {:?}",
                            kind.suffix,
                            s.letter,
                            s.frets
                        );
                        for st in (0..tuning.len()).filter(|&st| s.frets[st] >= 0) {
                            let pc = (tuning[st] + s.frets[st] as i32 - root).rem_euclid(12);
                            assert!(
                                f.tones.iter().any(|t| t.0 == pc),
                                "{name} {root}{} {} {:?} has a foreign note",
                                kind.suffix,
                                s.letter,
                                s.frets
                            );
                        }
                        if let Some(d) = drone {
                            assert!(s.frets[d] <= 0, "{name} {:?}", s.frets);
                        }
                        assert!(s.highest() <= LAST_FRET);
                    }
                    let mut seen: Vec<&Vec<i8>> = all.iter().map(|s| &s.frets).collect();
                    seen.sort();
                    seen.dedup();
                    assert_eq!(
                        seen.len(),
                        all.len(),
                        "{name} {root}{}: a shape is there twice",
                        kind.suffix
                    );
                }
            }
        }
    }

    /// How many shapes each chord type gets (cargo test shape_counts -- --ignored --nocapture).
    #[test]
    #[ignore]
    fn shape_counts() {
        for (name, tuning, drone) in all_instruments() {
            let mut few: Vec<String> = vec![];
            for kind in crate::theory::CHORDS.iter() {
                let counts: Vec<usize> = (0..12)
                    .map(|r| {
                        shapes(&tuning, drone, r, kind.suffix)
                            .iter()
                            .filter(|s| !s.octave)
                            .count()
                    })
                    .collect();
                let (lo, hi) = (counts.iter().min().unwrap(), counts.iter().max().unwrap());
                if *lo < 3 {
                    few.push(format!(
                        "{}:{lo}-{hi}",
                        if kind.suffix.is_empty() {
                            "maj"
                        } else {
                            kind.suffix
                        }
                    ));
                }
            }
            println!(
                "{name}: fewer than 3 shapes on some root: {}",
                few.join(" ")
            );
        }
    }
}
