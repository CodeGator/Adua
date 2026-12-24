//! Strum patterns: a bar's worth of strokes that turn a chord's fingering into
//! the beats of a bar.
//!
//! A pattern is a list of slots that fill one bar of a time signature. Each slot
//! has a length and what is played in it: a down or an up strum, the chord's
//! bass note, or nothing.

use crate::model::{Beat, Dur, Note, Stroke};
use crate::num;

/// What is played in a slot.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    /// All the strings of the chord, low to high.
    Down,
    /// The high strings of the chord.
    Up,
    /// The chord's lowest note on its own.
    Bass,
    /// One string of the chord on its own, counting from the lowest (0), or the highest
    /// when the chord has fewer.
    Pick(u8),
    /// Nothing.
    Rest,
}

/// One stroke of a pattern, or the silence between.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Slot {
    pub dur: Dur,
    pub dotted: bool,
    pub hit: Hit,
}

impl Slot {
    /// Its length in ticks.
    pub fn ticks(&self) -> u32 {
        let t = self.dur.ticks();
        if self.dotted { t * 3 / 2 } else { t }
    }
}

const fn slot(dur: Dur, hit: Hit) -> Slot {
    Slot {
        dur,
        dotted: false,
        hit,
    }
}

const fn dotted(dur: Dur, hit: Hit) -> Slot {
    Slot {
        dur,
        dotted: true,
        hit,
    }
}

/// A named pattern for one time signature.
pub struct Pattern {
    pub name: &'static str,
    /// The time signature it fills one bar of.
    pub num: u8,
    pub den: u8,
    pub slots: &'static [Slot],
}

use Dur::{Eighth as E, Half as H, Quarter as Q};
use Hit::{Bass as B, Down as D, Pick as P, Rest as R, Up as U};

pub const PATTERNS: [Pattern; 22] = [
    Pattern {
        name: "Down strums",
        num: 4,
        den: 4,
        slots: &[slot(Q, D), slot(Q, D), slot(Q, D), slot(Q, D)],
    },
    Pattern {
        name: "Down-up eighths",
        num: 4,
        den: 4,
        slots: &[
            slot(E, D),
            slot(E, U),
            slot(E, D),
            slot(E, U),
            slot(E, D),
            slot(E, U),
            slot(E, D),
            slot(E, U),
        ],
    },
    Pattern {
        name: "Folk: D DU UDU",
        num: 4,
        den: 4,
        slots: &[
            slot(E, D),
            slot(E, R),
            slot(E, D),
            slot(E, U),
            slot(E, R),
            slot(E, U),
            slot(E, D),
            slot(E, U),
        ],
    },
    Pattern {
        name: "Bass and strum",
        num: 4,
        den: 4,
        slots: &[slot(Q, B), slot(Q, D), slot(Q, B), slot(Q, D)],
    },
    Pattern {
        name: "Half notes",
        num: 4,
        den: 4,
        slots: &[slot(H, D), slot(H, D)],
    },
    Pattern {
        name: "Down strums",
        num: 3,
        den: 4,
        slots: &[slot(Q, D), slot(Q, D), slot(Q, D)],
    },
    Pattern {
        name: "Waltz: bass, strum, strum",
        num: 3,
        den: 4,
        slots: &[slot(Q, B), slot(Q, D), slot(Q, D)],
    },
    Pattern {
        name: "Two big beats",
        num: 6,
        den: 8,
        slots: &[dotted(Q, D), dotted(Q, D)],
    },
    Pattern {
        name: "Rolling: D _ DU DU",
        num: 6,
        den: 8,
        slots: &[
            slot(E, D),
            slot(E, R),
            slot(E, D),
            slot(E, U),
            slot(E, D),
            slot(E, U),
        ],
    },
    Pattern {
        name: "Down eighths",
        num: 4,
        den: 4,
        slots: &[
            slot(E, D),
            slot(E, D),
            slot(E, D),
            slot(E, D),
            slot(E, D),
            slot(E, D),
            slot(E, D),
            slot(E, D),
        ],
    },
    Pattern {
        name: "Alternating bass",
        num: 4,
        den: 4,
        slots: &[slot(Q, B), slot(Q, D), slot(Q, P(1)), slot(Q, D)],
    },
    Pattern {
        name: "Arpeggio up and down",
        num: 4,
        den: 4,
        slots: &[
            slot(E, P(0)),
            slot(E, P(1)),
            slot(E, P(2)),
            slot(E, P(3)),
            slot(E, P(4)),
            slot(E, P(3)),
            slot(E, P(2)),
            slot(E, P(1)),
        ],
    },
    Pattern {
        name: "Travis picking",
        num: 4,
        den: 4,
        slots: &[
            slot(E, P(0)),
            slot(E, P(3)),
            slot(E, P(1)),
            slot(E, P(3)),
            slot(E, P(0)),
            slot(E, P(3)),
            slot(E, P(1)),
            slot(E, P(3)),
        ],
    },
    Pattern {
        name: "Reggae chops",
        num: 4,
        den: 4,
        slots: &[
            slot(E, R),
            slot(E, U),
            slot(E, R),
            slot(E, U),
            slot(E, R),
            slot(E, U),
            slot(E, R),
            slot(E, U),
        ],
    },
    Pattern {
        name: "Waltz arpeggio",
        num: 3,
        den: 4,
        slots: &[
            slot(E, P(0)),
            slot(E, P(3)),
            slot(E, P(2)),
            slot(E, P(3)),
            slot(E, P(2)),
            slot(E, P(3)),
        ],
    },
    Pattern {
        name: "Waltz: bass, up, up",
        num: 3,
        den: 4,
        slots: &[slot(Q, B), slot(Q, U), slot(Q, U)],
    },
    Pattern {
        name: "Rolling arpeggio",
        num: 6,
        den: 8,
        slots: &[
            slot(E, P(0)),
            slot(E, P(1)),
            slot(E, P(2)),
            slot(E, P(3)),
            slot(E, P(2)),
            slot(E, P(1)),
        ],
    },
    Pattern {
        name: "Down-up sixes",
        num: 6,
        den: 8,
        slots: &[
            slot(E, D),
            slot(E, U),
            slot(E, D),
            slot(E, U),
            slot(E, D),
            slot(E, U),
        ],
    },
    Pattern {
        name: "Down strums",
        num: 2,
        den: 4,
        slots: &[slot(Q, D), slot(Q, D)],
    },
    Pattern {
        name: "Boom-chick",
        num: 2,
        den: 4,
        slots: &[slot(Q, B), slot(Q, D)],
    },
    Pattern {
        name: "Down-up eighths",
        num: 2,
        den: 4,
        slots: &[slot(E, D), slot(E, U), slot(E, D), slot(E, U)],
    },
    Pattern {
        name: "Arpeggio",
        num: 2,
        den: 4,
        slots: &[slot(E, P(0)), slot(E, P(2)), slot(E, P(3)), slot(E, P(2))],
    },
];

/// The most patterns one time signature may have: that is how many the Circle's panel has room for.
pub const MOST_PER_SIGNATURE: usize = 10;

/// The places in `PATTERNS` of the patterns that fill a bar of this time signature.
pub fn patterns_for(num: u8, den: u8) -> Vec<usize> {
    (0..PATTERNS.len())
        .filter(|&i| PATTERNS[i].num == num && PATTERNS[i].den == den)
        .collect()
}

/// The slots that fall wholly between two ticks of the bar, or nothing when a
/// slot straddles one of them.
pub fn between(slots: &[Slot], from: u32, to: u32) -> Option<Vec<Slot>> {
    let (mut at, mut out) = (0, Vec::new());
    for s in slots {
        let end = at + s.ticks();
        if at < to && end > from {
            if at < from || end > to {
                return None;
            }
            out.push(*s);
        }
        at = end;
    }
    Some(out)
}

/// How long each chord of a progression lasts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Per {
    /// Two chords to a bar.
    Half,
    /// One chord to a bar.
    Bar,
    /// One chord over two bars.
    TwoBars,
}

/// The part of a bar a chord takes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Whole,
    FirstHalf,
    SecondHalf,
}

/// A chord's place in a bar, counted from the first bar written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Place {
    pub chord: usize,
    pub bar: usize,
    pub part: Part,
    /// Its name goes here (a chord held over two bars is named in the first).
    pub named: bool,
}

/// Where each of `count` chords goes.
pub fn places(count: usize, per: Per) -> Vec<Place> {
    let at = |chord, bar, part, named| Place {
        chord,
        bar,
        part,
        named,
    };
    (0..count)
        .flat_map(|i| match per {
            Per::Half => vec![at(
                i,
                i / 2,
                if i % 2 == 0 {
                    Part::FirstHalf
                } else {
                    Part::SecondHalf
                },
                true,
            )],
            Per::Bar => vec![at(i, i, Part::Whole, true)],
            Per::TwoBars => vec![
                at(i, i * 2, Part::Whole, true),
                at(i, i * 2 + 1, Part::Whole, false),
            ],
        })
        .collect()
}

/// The beats a chord's fingering makes in these slots. `frets` run from the
/// lowest string, -1 for one that is not played; `None` makes a rest of each
/// slot. `chord` is written over the first beat.
pub fn beats(slots: &[Slot], frets: Option<[i8; 6]>, chord: Option<&str>) -> Vec<Beat> {
    // The played strings from the lowest, as the notes they are in a beat
    // (string 0 is the highest-pitched one).
    let played: Vec<Note> = frets
        .map(|f| {
            (0..6)
                .filter(|&s| f[s] >= 0)
                .map(|s| Note::new(num::fit::<u8>(5 - s), f[s] as u8))
                .collect()
        })
        .unwrap_or_default();
    let mut out: Vec<Beat> = slots
        .iter()
        .map(|s| {
            let mut beat = Beat::rest(s.dur);
            beat.dotted = s.dotted;
            let notes: Vec<Note> = match s.hit {
                Hit::Rest => vec![],
                Hit::Bass => played.iter().take(1).cloned().collect(),
                Hit::Pick(n) => played
                    .get(n as usize)
                    .or(played.last())
                    .cloned()
                    .into_iter()
                    .collect(),
                Hit::Down => played.clone(),
                // The three highest strings, or all of a smaller chord.
                Hit::Up => played
                    .iter()
                    .skip(played.len().saturating_sub(3))
                    .cloned()
                    .collect(),
            };
            beat.stroke = match s.hit {
                Hit::Down if notes.len() > 1 => Stroke::Down,
                Hit::Up if notes.len() > 1 => Stroke::Up,
                _ => Stroke::None,
            };
            beat.notes = notes;
            // The string order a beat is kept in: highest-pitched first.
            beat.notes.sort_by_key(|n| n.string);
            beat
        })
        .collect();
    if let (Some(first), Some(name)) = (out.first_mut(), chord) {
        first.chord = Some(name.to_string());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::QUARTER;

    fn ticks(slots: &[Slot]) -> u32 {
        slots.iter().map(Slot::ticks).sum()
    }

    const C: [i8; 6] = [-1, 3, 2, 0, 1, 0];

    #[test]
    fn every_pattern_fills_exactly_one_bar() {
        for p in &PATTERNS {
            assert_eq!(
                ticks(p.slots),
                p.num as u32 * (QUARTER * 4 / p.den as u32),
                "{}",
                p.name
            );
        }
    }

    #[test]
    fn patterns_are_found_by_time_signature() {
        assert_eq!(patterns_for(4, 4).len(), 10);
        assert_eq!(patterns_for(3, 4).len(), 4);
        assert_eq!(patterns_for(6, 8).len(), 4);
        assert_eq!(patterns_for(2, 4).len(), 4);
        assert!(patterns_for(7, 8).is_empty());
        for p in &PATTERNS {
            assert!(
                patterns_for(p.num, p.den).len() <= MOST_PER_SIGNATURE,
                "{}/{}",
                p.num,
                p.den
            );
            assert!(
                p.name.chars().count() <= 26,
                "{} would not fit its button",
                p.name
            );
        }
    }

    #[test]
    fn a_down_strum_takes_every_played_string_and_an_up_strum_the_top_three() {
        let b = beats(&[slot(Q, D), slot(Q, U)], Some(C), Some("C"));
        // x32010: five strings, the highest-pitched string is 0.
        assert_eq!(
            b[0].notes
                .iter()
                .map(|n| (n.string, n.fret))
                .collect::<Vec<_>>(),
            vec![(0, 0), (1, 1), (2, 0), (3, 2), (4, 3)]
        );
        assert_eq!(b[0].stroke, Stroke::Down);
        assert_eq!(
            b[1].notes.iter().map(|n| n.string).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
        assert_eq!(b[1].stroke, Stroke::Up);
        assert_eq!(b[0].chord.as_deref(), Some("C"));
        assert_eq!(b[1].chord, None);
    }

    #[test]
    fn a_bass_note_is_the_lowest_played_string_alone() {
        let b = beats(&[slot(Q, B)], Some(C), None);
        assert_eq!(
            b[0].notes
                .iter()
                .map(|n| (n.string, n.fret))
                .collect::<Vec<_>>(),
            vec![(4, 3)]
        );
        assert_eq!(b[0].stroke, Stroke::None);
    }

    #[test]
    fn a_picked_string_is_counted_from_the_lowest_and_stops_at_the_highest() {
        // x32010: the strings from the lowest are 3rd fret, 2nd, open, 1st, open.
        let b = beats(
            &[slot(E, P(0)), slot(E, P(2)), slot(E, P(9))],
            Some(C),
            None,
        );
        let notes = |i: usize| {
            b[i].notes
                .iter()
                .map(|n| (n.string, n.fret))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            (notes(0), notes(1), notes(2)),
            (vec![(4, 3)], vec![(2, 0)], vec![(0, 0)])
        );
        assert!(b.iter().all(|b| b.stroke == Stroke::None));
        // A chord with no fingering is silent.
        assert!(beats(&[slot(E, P(0))], None, None)[0].is_rest());
    }

    #[test]
    fn a_rest_and_a_chord_without_a_fingering_are_rests() {
        let b = beats(&[slot(E, R), dotted(Q, D)], Some(C), Some("C"));
        assert!(b[0].is_rest() && !b[1].is_rest());
        assert!(b[1].dotted);
        assert_eq!(
            b[0].chord.as_deref(),
            Some("C"),
            "the name goes on the first beat, even a rest"
        );
        let none = beats(&[slot(Q, D)], None, None);
        assert!(none[0].is_rest());
    }

    #[test]
    fn chords_are_placed_by_how_long_each_lasts() {
        let bars = |per| {
            places(3, per)
                .iter()
                .map(|p| (p.chord, p.bar, p.part, p.named))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            bars(Per::Bar),
            vec![
                (0, 0, Part::Whole, true),
                (1, 1, Part::Whole, true),
                (2, 2, Part::Whole, true)
            ]
        );
        assert_eq!(
            bars(Per::Half),
            vec![
                (0, 0, Part::FirstHalf, true),
                (1, 0, Part::SecondHalf, true),
                (2, 1, Part::FirstHalf, true)
            ]
        );
        let two = places(2, Per::TwoBars);
        assert_eq!(
            two.iter().map(|p| (p.bar, p.named)).collect::<Vec<_>>(),
            vec![(0, true), (1, false), (2, true), (3, false)]
        );
    }

    #[test]
    fn a_bar_splits_in_halves_where_slots_allow_it() {
        let bar = QUARTER * 4;
        for p in patterns_for(4, 4).into_iter().map(|i| &PATTERNS[i]) {
            let (a, b) = (between(p.slots, 0, bar / 2), between(p.slots, bar / 2, bar));
            let (a, b) = (a.expect(p.name), b.expect(p.name));
            assert_eq!(ticks(&a) + ticks(&b), bar, "{}", p.name);
            assert_eq!(ticks(&a), bar / 2, "{}", p.name);
        }
        // A dotted-quarter pattern in 6/8 has a slot across 3 eighths: no half at 2.
        assert_eq!(
            between(PATTERNS[7].slots, 0, QUARTER * 3 / 2),
            Some(vec![PATTERNS[7].slots[0]])
        );
        assert_eq!(between(PATTERNS[7].slots, 0, QUARTER), None);
    }
}
