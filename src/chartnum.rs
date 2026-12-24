//! Number charts: a chord chart's chords written by their place in the key, as Nashville
//! numbers (1, 4, 5, 6m) or Roman numerals (I, IV, V, vi), so that players can follow in
//! any key. Only what is printed changes: the chart keeps its chord names.

use crate::chart::{split_chord, split_key};
use crate::num;
use serde::{Deserialize, Serialize};

/// How a chart's chords are written on its pages.
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq, Default)]
pub enum ChordsAs {
    #[default]
    Names,
    Numbers,
    Roman,
}

impl ChordsAs {
    pub const ALL: [ChordsAs; 3] = [ChordsAs::Names, ChordsAs::Numbers, ChordsAs::Roman];

    pub fn label(self) -> &'static str {
        match self {
            ChordsAs::Names => "Chord names",
            ChordsAs::Numbers => "Nashville numbers",
            ChordsAs::Roman => "Roman numerals",
        }
    }
}

/// Half steps from the tonic to each degree.
const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
const MINOR: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];
const ROMAN: [&str; 7] = ["I", "II", "III", "IV", "V", "VI", "VII"];

/// A note letter's place from C: C 0, D 1 ... B 6.
fn letter(name: &str) -> Option<i32> {
    "CDEFGAB"
        .find(name.trim().chars().next()?)
        .map(num::fit::<i32>)
}

/// The key that degrees are counted from.
struct Tonic {
    letter: i32,
    pitch: i32,
    scale: [i32; 7],
}

impl Tonic {
    /// Nashville numbers count a minor key from its relative major (A minor's own chord
    /// is 6m); Roman numerals count from the minor key's tonic (it is i).
    fn of(key: &str, how: ChordsAs) -> Option<Tonic> {
        let (pitch, minor) = split_key(key)?;
        let letter = letter(key)?;
        Some(match (minor, how) {
            (true, ChordsAs::Numbers) => Tonic {
                letter: (letter + 2) % 7,
                pitch: (pitch + 3) % 12,
                scale: MAJOR,
            },
            (true, _) => Tonic {
                letter,
                pitch,
                scale: MINOR,
            },
            (false, _) => Tonic {
                letter,
                pitch,
                scale: MAJOR,
            },
        })
    }

    /// A note as a degree (0 to 6) and the sharps or flats that put it off the scale. The
    /// note's letter picks the degree, so F# and Gb are told apart.
    fn degree(&self, note_letter: i32, pitch: i32) -> Option<(usize, &'static str)> {
        let step = (note_letter - self.letter).rem_euclid(7) as usize;
        let off = (pitch - self.pitch - self.scale[step] + 6).rem_euclid(12) - 6;
        let sign = match off {
            0 => "",
            1 => "#",
            -1 => "b",
            2 => "##",
            -2 => "bb",
            _ => return None,
        };
        Some((step, sign))
    }
}

/// A numeral and what follows it: lower case for minor and diminished chords.
fn roman(numeral: &str, rest: &str) -> String {
    let small = numeral.to_ascii_lowercase();
    if let Some(r) = rest.strip_prefix("m7b5") {
        return format!("{small}\u{00F8}7{r}");
    }
    if let Some(r) = rest.strip_prefix("dim") {
        return format!("{small}\u{00B0}{r}");
    }
    if rest.starts_with(['\u{00B0}', '\u{00F8}']) {
        return format!("{small}{rest}");
    }
    if let Some(r) = rest.strip_prefix('o') {
        return format!("{small}\u{00B0}{r}");
    }
    if let Some(r) = rest.strip_prefix("aug") {
        return format!("{numeral}+{r}");
    }
    let minor = rest
        .strip_prefix("min")
        .or_else(|| rest.strip_prefix('-'))
        .or_else(|| rest.strip_prefix('m').filter(|_| !rest.starts_with("maj")));
    match minor {
        // A minor chord with a major seventh.
        Some(r) if r.to_ascii_lowercase().starts_with("maj") => {
            format!("{small}({})", r.to_ascii_lowercase())
        }
        Some(r) => format!("{small}{r}"),
        None => format!("{numeral}{rest}"),
    }
}

/// A chord name as a number in the key. None when the name or the key can't be read.
pub fn chord_number(name: &str, key: &str, how: ChordsAs) -> Option<String> {
    if how == ChordsAs::Names {
        return None;
    }
    let tonic = Tonic::of(key, how)?;
    let name = name.trim();
    let (root, rest, bass) = split_chord(name)?;
    let (step, sign) = tonic.degree(letter(name)?, root)?;
    let mut out = match how {
        ChordsAs::Roman => format!("{sign}{}", roman(ROMAN[step], &rest)),
        // "5(7)": without the brackets, G7 in C would read as fifty-seven.
        _ if rest.starts_with(|c: char| c.is_ascii_digit()) => {
            format!("{sign}{}({rest})", step + 1)
        }
        _ => format!("{sign}{}{rest}", step + 1),
    };
    if let Some(bass) = bass {
        let bass_name = &name[name.rfind('/')? + 1..];
        let (step, sign) = tonic.degree(letter(bass_name)?, bass)?;
        out.push_str(&format!("/{sign}{}", step + 1));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(names: &[&str], key: &str, how: ChordsAs) -> Vec<String> {
        names
            .iter()
            .map(|n| chord_number(n, key, how).unwrap_or_else(|| n.to_string()))
            .collect()
    }

    #[test]
    fn numbers_in_a_major_key() {
        let chords = [
            "C", "Dm", "Em7", "F", "G7", "Am", "Bdim", "Cmaj7", "Gsus4", "G/B",
        ];
        assert_eq!(
            all(&chords, "C", ChordsAs::Numbers),
            [
                "1", "2m", "3m7", "4", "5(7)", "6m", "7dim", "1maj7", "5sus4", "5/7"
            ]
        );
        assert_eq!(
            all(&chords, "C", ChordsAs::Roman),
            [
                "I",
                "ii",
                "iii7",
                "IV",
                "V7",
                "vi",
                "vii\u{00B0}",
                "Imaj7",
                "Vsus4",
                "V/7"
            ]
        );
    }

    #[test]
    fn the_numbers_are_the_same_in_every_key() {
        assert_eq!(
            all(&["E", "B", "C#m", "A"], "E", ChordsAs::Numbers),
            ["1", "5", "6m", "4"]
        );
        assert_eq!(
            all(&["Eb", "Bb", "Cm", "Ab/C"], "Eb major", ChordsAs::Numbers),
            ["1", "5", "6m", "4/6"]
        );
    }

    #[test]
    fn chords_outside_the_key_keep_their_spelling() {
        assert_eq!(
            all(&["Bb", "F#", "Gb", "D/F#", "Ab"], "C", ChordsAs::Numbers),
            ["b7", "#4", "b5", "2/#4", "b6"]
        );
        assert_eq!(
            all(&["Bb", "F#m7b5"], "C", ChordsAs::Roman),
            ["bVII", "#iv\u{00F8}7"]
        );
    }

    #[test]
    fn a_minor_key() {
        let chords = ["Am", "C", "Dm", "E7", "G", "G#dim"];
        // Numbers count from the relative major, numerals from the minor tonic.
        assert_eq!(
            all(&chords, "Am", ChordsAs::Numbers),
            ["6m", "1", "2m", "3(7)", "5", "#5dim"]
        );
        assert_eq!(
            all(&chords, "Am", ChordsAs::Roman),
            ["i", "III", "iv", "V7", "VII", "#vii\u{00B0}"]
        );
    }

    #[test]
    fn the_pages_show_numbers_and_the_chart_keeps_its_names() {
        use crate::chart::{ChordChart, Item, layout, rough_measure};
        let mut chart = ChordChart::sample();
        chart.chords_as = ChordsAs::Numbers;
        let before = chart.clone();
        let items: Vec<Item> = layout(&chart, &rough_measure)
            .into_iter()
            .flatten()
            .map(|p| p.item)
            .collect();
        // The intro's bars, "| E /// | B //// | ...", and the first line of words.
        assert!(items.iter().any(|i| matches!(i, Item::Bars { text, .. } if text.starts_with("| 1 /// | 5 //// | 6m /// |"))));
        assert!(
            items
                .iter()
                .any(|i| matches!(i, Item::Chords { chords, .. } if chords[0].1 == "1"))
        );
        assert!(!items.iter().any(
            |i| matches!(i, Item::Chords { chords, .. } if chords.iter().any(|c| c.1 == "E"))
        ));
        assert_eq!(chart, before);
        // The choice is saved with the chart; older files have none and show names.
        let saved = serde_json::to_string(&chart).unwrap();
        assert_eq!(
            serde_json::from_str::<ChordChart>(&saved)
                .unwrap()
                .chords_as,
            ChordsAs::Numbers
        );
        assert_eq!(
            serde_json::from_str::<ChordChart>("{}").unwrap().chords_as,
            ChordsAs::Names
        );
    }

    #[test]
    fn what_cannot_be_numbered_stays() {
        assert_eq!(chord_number("N.C.", "C", ChordsAs::Numbers), None);
        assert_eq!(chord_number("C", "", ChordsAs::Numbers), None);
        assert_eq!(chord_number("C", "C", ChordsAs::Names), None);
        assert_eq!(
            all(&["Cm(maj7)", "Caug", "Cmmaj7"], "C", ChordsAs::Roman),
            ["i(maj7)", "I+", "i(maj7)"]
        );
    }
}
