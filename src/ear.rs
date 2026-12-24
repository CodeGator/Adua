//! Ear training: the questions. An interval or a chord is chosen from those being practised,
//! on a note that keeps it within a guitar's reach, and an answer is checked against it.

/// The intervals, from a half step to an octave: the one `i` places along is `i + 1` half steps.
use crate::num;
pub const INTERVALS: [&str; 12] = [
    "Minor 2nd",
    "Major 2nd",
    "Minor 3rd",
    "Major 3rd",
    "Perfect 4th",
    "Tritone",
    "Perfect 5th",
    "Minor 6th",
    "Major 6th",
    "Minor 7th",
    "Major 7th",
    "Octave",
];

/// The chords: name and half steps above the root.
pub const CHORDS: [(&str, &[u8]); 11] = [
    ("Major", &[0, 4, 7]),
    ("Minor", &[0, 3, 7]),
    ("Diminished", &[0, 3, 6]),
    ("Augmented", &[0, 4, 8]),
    ("Sus 2", &[0, 2, 7]),
    ("Sus 4", &[0, 5, 7]),
    ("Dominant 7th", &[0, 4, 7, 10]),
    ("Major 7th", &[0, 4, 7, 11]),
    ("Minor 7th", &[0, 3, 7, 10]),
    ("Half-diminished", &[0, 3, 6, 10]),
    ("Diminished 7th", &[0, 3, 6, 9]),
];

/// What is practised at first, one bit for each choice: thirds, fourth, fifth and octave;
/// major and minor chords.
pub const FIRST_INTERVALS: u16 = 1 << 2 | 1 << 3 | 1 << 4 | 1 << 6 | 1 << 11;
pub const FIRST_CHORDS: u16 = 1 << 0 | 1 << 1;
/// The fewest choices a question can be made from.
pub const FEWEST: u32 = 2;

/// The lowest notes a question is built on (MIDI numbers): high enough to go down an
/// octave, and low enough to go up one, on a six-string guitar.
const ROOTS: std::ops::RangeInclusive<u8> = 52..=64;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    #[default]
    Intervals,
    Chords,
}

/// How an interval's two notes are played.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    Up,
    Down,
    Together,
}

impl Direction {
    pub const ALL: [Direction; 3] = [Direction::Up, Direction::Down, Direction::Together];

    pub fn label(self) -> &'static str {
        match self {
            Direction::Up => "Going up",
            Direction::Down => "Going down",
            Direction::Together => "Together",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Question {
    pub kind: Kind,
    /// The first note of an interval, or the root of a chord.
    pub root: u8,
    /// The right answer: a place in `INTERVALS` or `CHORDS`.
    pub answer: usize,
    pub direction: Direction,
}

/// A small random number generator (xorshift): good enough to shuffle questions.
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(seed | 1)
    }

    /// A number below `n` (which isn't 0).
    pub fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
}

/// The places chosen in a set of bits, of the first `n`.
pub fn chosen(bits: u16, n: usize) -> Vec<usize> {
    (0..n).filter(|&i| bits & (1 << i) != 0).collect()
}

/// A new question from the choices in `bits`, never the last one over again. None when
/// fewer than two are chosen.
pub fn ask(
    kind: Kind,
    bits: u16,
    direction: Direction,
    last: Option<Question>,
    dice: &mut Dice,
) -> Option<Question> {
    let n = match kind {
        Kind::Intervals => INTERVALS.len(),
        Kind::Chords => CHORDS.len(),
    };
    let choices = chosen(bits, n);
    if choices.len() < FEWEST as usize {
        return None;
    }
    loop {
        let q = Question {
            kind,
            root: *ROOTS.start() + num::fit::<u8>(dice.below(ROOTS.len())),
            answer: choices[dice.below(choices.len())],
            direction,
        };
        if !last.is_some_and(|l| (l.kind, l.root, l.answer) == (q.kind, q.root, q.answer)) {
            return Some(q);
        }
    }
}

impl Question {
    /// An interval's second note.
    pub fn second(&self) -> u8 {
        let steps = num::fit::<u8>(self.answer) + 1;
        match self.direction {
            Direction::Down => self.root - steps,
            _ => self.root + steps,
        }
    }

    /// The notes, in the order they sound.
    pub fn pitches(&self) -> Vec<u8> {
        match self.kind {
            Kind::Intervals => vec![self.root, self.second()],
            Kind::Chords => CHORDS[self.answer]
                .1
                .iter()
                .map(|s| self.root + s)
                .collect(),
        }
    }

    /// What to play: (when in seconds, how long, pitch). `apart` plays a chord's notes one
    /// by one.
    pub fn notes(&self, apart: bool) -> Vec<(f32, f32, u8)> {
        let pitches = self.pitches();
        let together = match self.kind {
            Kind::Intervals => self.direction == Direction::Together,
            Kind::Chords => !apart,
        };
        let last = pitches.len() - 1;
        pitches
            .into_iter()
            .enumerate()
            .map(|(i, p)| match together {
                // A chord is rolled very slightly, so that it doesn't sound as one blow.
                true => (i as f32 * 0.012, 1.8, p),
                false => (i as f32 * 0.75, if i == last { 1.4 } else { 0.7 }, p),
            })
            .collect()
    }

    pub fn name(&self) -> &'static str {
        choice_name(self.kind, self.answer)
    }
}

pub fn choice_name(kind: Kind, i: usize) -> &'static str {
    match kind {
        Kind::Intervals => INTERVALS[i],
        Kind::Chords => CHORDS[i].0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn questions_come_from_the_choices_and_do_not_repeat() {
        let mut dice = Dice::new(7);
        let mut last = None;
        let mut seen = [false; 12];
        for _ in 0..500 {
            let q = ask(
                Kind::Intervals,
                FIRST_INTERVALS,
                Direction::Down,
                last,
                &mut dice,
            )
            .unwrap();
            assert!(FIRST_INTERVALS & (1 << q.answer) != 0 && ROOTS.contains(&q.root));
            assert_ne!(
                Some((q.root, q.answer)),
                last.map(|l: Question| (l.root, l.answer))
            );
            // Within a six-string guitar: the low E to the 24th fret of the high one.
            assert!(q.pitches().iter().all(|p| (40..=88).contains(p)), "{q:?}");
            seen[q.answer] = true;
            last = Some(q);
        }
        assert_eq!(
            chosen(FIRST_INTERVALS, 12),
            (0..12).filter(|&i| seen[i]).collect::<Vec<_>>()
        );
        assert_eq!(ask(Kind::Chords, 1, Direction::Up, None, &mut dice), None);
    }

    #[test]
    fn the_notes_are_those_of_the_answer() {
        let mut q = Question {
            kind: Kind::Intervals,
            root: 60,
            answer: 3,
            direction: Direction::Up,
        };
        assert_eq!((q.pitches(), q.name()), (vec![60, 64], "Major 3rd"));
        // One after the other, or at once.
        assert!(q.notes(false)[1].0 >= q.notes(false)[0].1);
        q.direction = Direction::Down;
        assert_eq!(q.pitches(), [60, 56]);
        q.direction = Direction::Together;
        assert!(q.notes(false)[1].0 < 0.1);
        let c = Question {
            kind: Kind::Chords,
            root: 57,
            answer: 8,
            direction: Direction::Up,
        };
        assert_eq!((c.pitches(), c.name()), (vec![57, 60, 64, 67], "Minor 7th"));
        assert!(c.notes(false).iter().all(|n| n.0 < 0.1));
        assert!(c.notes(true).windows(2).all(|w| w[1].0 - w[0].0 > 0.5));
    }
}
