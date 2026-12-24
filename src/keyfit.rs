//! Choosing a key and a capo for a song: which keys keep a melody inside a
//! singer's range, and which capo fret leaves the easiest chords to play.
//!
//! A chart's chords are the shapes played, with the capo on; the song sounds
//! higher than they are written by the capo's fret.

use crate::chart::{split_chord, transpose_chord};

/// The highest capo fret offered.
pub const MAX_CAPO: u8 = 7;

/// A capo field's fret: "None" or nothing is 0, "2" and "2nd fret" are 2.
/// None when it can't be read.
pub fn capo_fret(field: &str) -> Option<u8> {
    let f = field.trim();
    if f.is_empty() || f.eq_ignore_ascii_case("none") || f.eq_ignore_ascii_case("no") {
        return Some(0);
    }
    let digits: String = f
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok().filter(|&n| n <= 11)
}

/// Whether a chord has a common open shape on a guitar in standard tuning. A
/// chord over another bass note counts as the chord itself.
pub fn is_open(name: &str) -> bool {
    let Some((root, rest, _)) = split_chord(name) else {
        return false;
    };
    let rest = match rest.as_str() {
        "min" => "m",
        "M7" | "\u{0394}" | "\u{0394}7" => "maj7",
        "min7" => "m7",
        r => r,
    };
    // Roots as half steps above C: C 0, D 2, E 4, F 5, G 7, A 9, B 11.
    let roots: &[i32] = match rest {
        "" => &[0, 2, 4, 7, 9],
        "m" => &[2, 4, 9],
        "7" => &[0, 2, 4, 7, 9, 11],
        "m7" => &[2, 4, 9],
        "maj7" => &[0, 2, 5, 7, 9],
        "sus2" => &[2, 9],
        "sus4" => &[2, 4, 9],
        "add9" => &[0],
        _ => &[],
    };
    roots.contains(&root.rem_euclid(12))
}

/// How many of the chords are open shapes once moved by `delta` half steps, and
/// how many chords there are (words that aren't chord names don't count).
pub fn open_count(chords: &[String], delta: i32) -> (usize, usize) {
    let readable = chords.iter().filter(|c| split_chord(c).is_some());
    let (mut open, mut all) = (0, 0);
    for c in readable {
        all += 1;
        open += is_open(&transpose_chord(c, delta, false)) as usize;
    }
    (open, all)
}

/// The same move up or down, the shorter way: -5 to 6 half steps.
pub fn nearest(semis: i32) -> i32 {
    (semis + 5).rem_euclid(12) - 5
}

/// One way to play the song.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Choice {
    /// How far the song's sound moves, in half steps.
    pub shift: i32,
    pub capo: u8,
    /// How far the written chords move.
    pub delta: i32,
    pub open: usize,
    pub chords: usize,
    /// The half steps to spare below and above the melody, when fitting a voice.
    pub room: Option<(i32, i32)>,
}

fn choice(chords: &[String], now: u8, shift: i32, capo: u8) -> Choice {
    let delta = nearest(now as i32 + shift - capo as i32);
    let (open, all) = open_count(chords, delta);
    Choice {
        shift,
        capo,
        delta,
        open,
        chords: all,
        room: None,
    }
}

/// Every capo fret for the song as it sounds now, the easiest first. `now` is
/// the capo the chords are written for.
pub fn capo_choices(chords: &[String], now: u8) -> Vec<Choice> {
    let mut out: Vec<Choice> = (0..=MAX_CAPO).map(|c| choice(chords, now, 0, c)).collect();
    out.sort_by_key(|c| (std::cmp::Reverse(c.open), c.capo));
    out
}

/// The capo with the most open chords, and of those the lowest, for the song
/// moved by `shift`.
fn best_capo(chords: &[String], now: u8, shift: i32) -> Choice {
    (0..=MAX_CAPO)
        .map(|c| choice(chords, now, shift, c))
        .min_by_key(|c| (std::cmp::Reverse(c.open), c.capo))
        .expect("there is always a fret")
}

/// The half steps to spare below and above a melody moved by `shift`, sung in
/// whichever octave leaves the most at both ends. Notes are MIDI numbers, low
/// then high. None when it doesn't fit.
pub fn room(voice: (u8, u8), melody: (u8, u8), shift: i32) -> Option<(i32, i32)> {
    (-6..=6)
        .filter_map(|octave: i32| {
            let moved = shift + 12 * octave;
            let below = melody.0 as i32 + moved - voice.0 as i32;
            let above = voice.1 as i32 - melody.1 as i32 - moved;
            (below >= 0 && above >= 0).then_some((octave, below, above))
        })
        .min_by_key(|&(octave, below, above)| (std::cmp::Reverse(below.min(above)), octave.abs()))
        .map(|(_, below, above)| (below, above))
}

/// By how many half steps a melody is wider than a voice (0 or less: it fits).
pub fn too_wide(voice: (u8, u8), melody: (u8, u8)) -> i32 {
    (melody.1 as i32 - melody.0 as i32) - (voice.1 as i32 - voice.0 as i32)
}

/// Every key the voice can sing the melody in, each with its easiest capo: the
/// most open chords first, then the most room, then the smallest move.
pub fn key_choices(chords: &[String], now: u8, voice: (u8, u8), melody: (u8, u8)) -> Vec<Choice> {
    let mut out: Vec<Choice> = (-5..=6)
        .filter_map(|shift| {
            let room = room(voice, melody, shift)?;
            Some(Choice {
                room: Some(room),
                ..best_capo(chords, now, shift)
            })
        })
        .collect();
    out.sort_by_key(|c| {
        let spare = c.room.map(|r| r.0.min(r.1)).unwrap_or(0);
        (
            std::cmp::Reverse(c.open),
            std::cmp::Reverse(spare),
            c.shift.abs(),
            c.shift,
        )
    });
    out
}

/// A key's usual name, as a chart writes it: "F#", "Ebm".
pub fn key_name(root: i32, minor: bool) -> String {
    const MAJOR: [&str; 12] = [
        "C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
    ];
    const MINOR: [&str; 12] = [
        "C", "C#", "D", "Eb", "E", "F", "F#", "G", "G#", "A", "Bb", "B",
    ];
    let i = root.rem_euclid(12) as usize;
    if minor {
        format!("{}m", MINOR[i])
    } else {
        MAJOR[i].to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song() -> Vec<String> {
        ["G", "C", "D", "Em"].map(String::from).to_vec()
    }

    #[test]
    fn a_capo_field_is_read() {
        for (field, fret) in [
            ("None", 0),
            ("", 0),
            ("none", 0),
            ("2", 2),
            (" 4th fret", 4),
            ("Capo 3", 3),
        ] {
            assert_eq!(capo_fret(field), Some(fret), "{field}");
        }
        assert_eq!(capo_fret("III"), None);
        assert_eq!(capo_fret("40"), None);
    }

    #[test]
    fn open_shapes_are_told_from_barred_ones() {
        for c in [
            "C", "A", "G", "E", "D", "Am", "Em", "Dm", "B7", "Fmaj7", "Dsus4", "Cadd9", "D/F#",
            "Emin",
        ] {
            assert!(is_open(c), "{c}");
        }
        for c in ["F", "B", "Bm", "F#m", "C#m7", "Bb", "Eb7", "N.C."] {
            assert!(!is_open(c), "{c}");
        }
        assert_eq!(open_count(&song(), 0), (4, 4));
    }

    #[test]
    fn the_easiest_capo_keeps_the_sound() {
        // B flat, E flat, F and G minor: with a capo on 3 they are G, C, D and Em.
        let chords = ["Bb", "Eb", "F", "Gm"].map(String::from).to_vec();
        let all = capo_choices(&chords, 0);
        assert_eq!(
            (all[0].capo, all[0].delta, all[0].open, all[0].shift),
            (3, -3, 4, 0)
        );
        assert_eq!(all.len(), MAX_CAPO as usize + 1);
        // Written for that capo already, no capo means writing them as they sound.
        let from_three = capo_choices(&song(), 3);
        let bare = from_three.iter().find(|c| c.capo == 0).unwrap();
        assert_eq!(bare.delta, 3);
    }

    #[test]
    fn a_voice_gets_the_keys_it_can_sing() {
        // The melody runs from B3 to E5; the voice from A2 to E4.
        let (melody, voice) = ((59, 76), (45, 64));
        let keys = key_choices(&song(), 0, voice, melody);
        let got: Vec<_> = keys
            .iter()
            .map(|c| (c.shift, c.capo, c.open, c.room.unwrap()))
            .collect();
        // G as it is, an octave down; then F sharp with room at both ends; then F.
        assert_eq!(
            got,
            [(0, 0, 4, (2, 0)), (-1, 4, 3, (1, 1)), (-2, 3, 3, (0, 2))]
        );
        assert!(too_wide(voice, melody) <= 0);
        // A narrower voice can't sing it in any key.
        assert_eq!(too_wide((45, 57), melody), 5);
        assert!(key_choices(&song(), 0, (45, 57), melody).is_empty());
    }

    #[test]
    fn a_melody_that_fits_has_a_key() {
        // Exactly as wide as the voice: one key and no room.
        let keys = key_choices(&song(), 0, (50, 62), (65, 77));
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0].room, Some((0, 0)));
        // Up three half steps, an octave and more apart.
        assert_eq!(keys[0].shift, -3);
    }

    #[test]
    fn keys_are_named_as_charts_write_them() {
        assert_eq!(key_name(6, false), "F#");
        assert_eq!(key_name(-2, false), "Bb");
        assert_eq!(key_name(3, true), "Ebm");
        assert_eq!(key_name(13, true), "C#m");
        assert_eq!(nearest(7), -5);
        assert_eq!(nearest(-6), 6);
    }
}
