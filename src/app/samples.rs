//! Sample songs: a bluegrass tune, a rock tune, a classical tune, a blues tune and a pop tune.
//!
//! All five are original and written here, in a small text notation (see `bar_of`), so the music
//! can be read and changed as text. They are on the start screen's examples list, and
//! `adua --convert sample:<name> <file>` saves one as a Guitar Pro file (see `samples/README.txt`).

use crate::model::*;
use crate::num;

/// A sample song: its name on the start screen, the name `--convert` knows it by, and how to
/// make it.
pub struct Sample {
    /// The name on the start screen's examples list.
    pub label: &'static str,
    /// The name after `sample:` in `adua --convert`, and the file's name in `samples/`.
    pub key: &'static str,
    /// Makes the song.
    pub build: fn() -> Song,
}

/// Every sample song.
pub const ALL: [Sample; 5] = [
    Sample {
        label: "Hollow Road Breakdown (bluegrass)",
        key: "bluegrass",
        build: bluegrass,
    },
    Sample {
        label: "Midnight Highway (rock)",
        key: "rock",
        build: rock,
    },
    Sample {
        label: "Little Minuet (classical)",
        key: "classical",
        build: classical,
    },
    Sample {
        label: "Slow Burn Shuffle (blues)",
        key: "blues",
        build: blues,
    },
    Sample {
        label: "Golden Tonight (pop)",
        key: "pop",
        build: pop,
    },
];

/// The sample song with this `--convert` name.
pub fn by_key(key: &str) -> Option<Song> {
    ALL.iter().find(|s| s.key == key).map(|s| (s.build)())
}

/// A note's pitch from its name: a letter, an optional `#` or `b`, then the octave (C4 is middle
/// C, 60). A plain number is the pitch itself (the drum sounds).
fn pitch_of(name: &str) -> Option<u8> {
    if let Ok(n) = name.parse::<u8>() {
        return Some(n);
    }
    let mut c = name.chars();
    let base: i32 = match c.next()? {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest: String = c.collect();
    let (shift, octave) = match rest.chars().next()? {
        '#' => (1, &rest[1..]),
        'b' => (-1, &rest[1..]),
        _ => (0, &rest[..]),
    };
    let octave: i32 = octave.parse().ok()?;
    u8::try_from(12 * (octave + 1) + base + shift).ok()
}

/// Puts the pitches on a stringed track's strings, each on its own string, the lowest fret that
/// fits, working down from the highest pitch.
fn on_strings(track: &Track, pitches: &[u8]) -> Vec<Note> {
    let mut sorted = pitches.to_vec();
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    let mut used = vec![false; track.tuning.len()];
    let mut out = vec![];
    for p in sorted {
        let best = (0..track.tuning.len())
            .filter(|&s| !used[s] && track.tuning[s] <= p && p - track.tuning[s] <= track.frets)
            .min_by_key(|&s| (p - track.tuning[s], s));
        if let Some(s) = best {
            used[s] = true;
            out.push(Note::new(num::fit::<u8>(s), p - track.tuning[s]));
        }
    }
    out
}

/// One bar from text. A beat is `pitches/length`, the pitches joined by `+` (`r` for a rest), the
/// length `w`, `h`, `q`, `e` or `s` (whole to sixteenth) with a `.` after it for a dotted note,
/// and `@Name` after that puts a chord name on the beat: `D3+A3/q@D`.
fn bar_of(track: &Track, text: &str) -> Bar {
    let beats = text
        .split_whitespace()
        .map(|tok| {
            let (tok, chord) = match tok.split_once('@') {
                Some((t, c)) => (t, Some(c.to_string())),
                None => (tok, None),
            };
            let (notes, len) = tok
                .split_once('/')
                .unwrap_or_else(|| panic!("no length in {tok}"));
            let dotted = len.ends_with('.');
            let dur = match len.trim_end_matches('.') {
                "w" => Dur::Whole,
                "h" => Dur::Half,
                "q" => Dur::Quarter,
                "e" => Dur::Eighth,
                "s" => Dur::Sixteenth,
                other => panic!("no length {other} in {tok}"),
            };
            let pitches: Vec<u8> = if notes == "r" {
                vec![]
            } else {
                notes
                    .split('+')
                    .map(|n| pitch_of(n).unwrap_or_else(|| panic!("no note {n} in {tok}")))
                    .collect()
            };
            let notes = if track.has_strings() {
                on_strings(track, &pitches)
            } else {
                // Without strings a note's fret is its pitch, one string for each note.
                pitches
                    .iter()
                    .enumerate()
                    .map(|(k, &p)| Note::new(num::fit::<u8>(k), p))
                    .collect()
            };
            assert_eq!(
                notes.len(),
                pitches.len(),
                "{} has no strings for all of {tok}",
                track.name
            );
            Beat {
                notes,
                chord,
                dotted,
                ..Beat::rest(dur)
            }
        })
        .collect();
    Bar::new(beats)
}

/// A track with its instrument's usual strings and a colour from the palette.
fn part(name: &str, i: Instrument, color: usize) -> Track {
    let mut t = Track::of_instrument(i, name);
    t.color = TRACK_COLORS[color % TRACK_COLORS.len()];
    t
}

/// What a song's bars have in common apart from the music.
struct Setup {
    title: &'static str,
    subtitle: &'static str,
    tempo: u32,
    /// Sharps (positive) or flats (negative).
    key: i8,
    minor: bool,
    time: (u8, u8),
    triplet_feel: bool,
    /// Section names and the bar each starts on.
    sections: &'static [(usize, &'static str)],
    /// Bars that are repeated: the first and the last.
    repeats: &'static [(usize, usize)],
}

/// The song: each track with its bars' text.
fn assemble(setup: Setup, parts: Vec<(Track, Vec<String>)>) -> Song {
    let bars = parts[0].1.len();
    let mut s = Song::new_blank();
    s.title = setup.title.into();
    s.subtitle = setup.subtitle.into();
    s.music_by = "Adua".into();
    s.tempo = setup.tempo;
    s.master = (0..bars)
        .map(|_| MasterBar {
            num: setup.time.0,
            den: setup.time.1,
            key: setup.key,
            key_minor: setup.minor,
            triplet_feel: setup.triplet_feel,
            ..MasterBar::default()
        })
        .collect();
    for &(at, name) in setup.sections {
        s.master[at].marker = Some(name.into());
    }
    for &(first, last) in setup.repeats {
        s.master[first].repeat_open = true;
        s.master[last].repeat_close = 2;
    }
    s.tracks = parts
        .into_iter()
        .map(|(mut t, texts)| {
            assert_eq!(
                texts.len(),
                bars,
                "{} has a different number of bars",
                t.name
            );
            t.bars = texts.iter().map(|x| bar_of(&t, x)).collect();
            t
        })
        .collect();
    s.normalize();
    s
}

/// Bars of text from chord names, one bar for each.
fn each(chords: &[&str], f: impl Fn(&str) -> String) -> Vec<String> {
    chords.iter().map(|c| f(c)).collect()
}

/// Bars written out, as owned text.
fn bars(text: &[&str]) -> Vec<String> {
    text.iter().map(|t| t.to_string()).collect()
}

/// A drum bar of eighth notes: hi-hat all the way, bass drum on 1 and 3, snare on 2 and 4. A crash
/// replaces the first hi-hat; a fill plays sixteenths on the snare and toms for the last two beats.
fn drum_bar(crash: bool, fill: bool) -> String {
    let hat = |k: usize| {
        let mut p = vec![if crash && k == 0 { "49" } else { "42" }];
        if k == 0 || k == 4 {
            p.push("36");
        }
        if k == 2 || k == 6 {
            p.push("38");
        }
        format!("{}/e", p.join("+"))
    };
    let first = if fill { 4 } else { 8 };
    let mut v: Vec<String> = (0..first).map(hat).collect();
    if fill {
        v.extend(["38", "38", "50", "50", "47", "47", "45", "45"].map(|p| format!("{p}/s")));
    }
    v.join(" ")
}

/// An up-tempo bluegrass tune in G: fiddle on the tune, banjo rolls, the guitar's boom-chuck and
/// the bass on the beat.
fn bluegrass() -> Song {
    let chords = [
        "G", "G", "C", "G", "G", "D", "G", "G", "C", "C", "G", "G", "D", "D", "G", "G",
    ];
    let fiddle = bars(&[
        "G4/e B4/e D5/e B4/e G4/e B4/e D5/q",
        "E5/e D5/e B4/e G4/e A4/e B4/e G4/q",
        "C5/e E5/e G5/e E5/e C5/e E5/e G5/q",
        "D5/e B4/e G4/e B4/e D5/q G4/q",
        "G4/e B4/e D5/e G5/e F#5/e D5/e B4/q",
        "A4/e C5/e D5/e F#5/e A5/e F#5/e D5/q",
        "B4/e D5/e G5/e D5/e B4/e A4/e G4/q",
        "A4/e B4/e D5/q G4/h",
        "E5/e E5/e D5/e C5/e E5/q G5/q",
        "G5/e E5/e C5/e E5/e G5/h",
        "D5/e D5/e B4/e G4/e B4/q D5/q",
        "G5/e D5/e B4/e D5/e G4/h",
        "A4/e A4/e C5/e D5/e F#5/q A5/q",
        "A5/e F#5/e D5/e F#5/e A4/h",
        "B4/e D5/e G5/e B5/e A5/q G5/q",
        "D5/q B4/q G4/h",
    ]);
    let banjo = each(&chords, |c| {
        let n = match c {
            "G" => ["G4", "D4", "B3"],
            "C" => ["G4", "E4", "C4"],
            _ => ["F#4", "D4", "A3"],
        };
        [0, 2, 1, 0, 2, 1, 0, 2]
            .map(|i| format!("{}/e", n[i]))
            .join(" ")
    });
    let guitar = each(&chords, |c| {
        let (root, fifth, chord) = match c {
            "G" => ("G2", "D3", "D3+G3+B3"),
            "C" => ("C3", "G2", "E3+G3+C4"),
            _ => ("D3", "A2", "D3+A3+F#4"),
        };
        format!("{root}/q@{c} {chord}/q {fifth}/q {chord}/q")
    });
    let bass = each(&chords, |c| {
        match c {
            "G" => "G1/h D2/h",
            "C" => "C2/h G1/h",
            _ => "D2/h A1/h",
        }
        .to_string()
    });
    assemble(
        Setup {
            title: "Hollow Road Breakdown",
            subtitle: "A bluegrass tune",
            tempo: 132,
            key: 1,
            minor: false,
            time: (4, 4),
            triplet_feel: false,
            sections: &[(0, "A part"), (8, "B part")],
            repeats: &[(0, 7), (8, 15)],
        },
        vec![
            (part("Fiddle", Instrument::Violin, 0), fiddle),
            (part("Banjo", Instrument::Banjo, 2), banjo),
            (part("Guitar", Instrument::SteelGuitar, 4), guitar),
            (part("Bass", Instrument::Bass, 1), bass),
        ],
    )
}

/// A mid-tempo rock tune in E minor: an intro riff, a verse under it and a chorus that opens up.
fn rock() -> Song {
    let verse = ["E", "G", "D", "A"];
    let chorus = ["C", "D", "E", "E"];
    let chords: Vec<&str> = verse
        .iter()
        .chain(&verse)
        .chain(&verse)
        .chain(&chorus)
        .chain(&chorus)
        .copied()
        .collect();
    let power = |c: &str| match c {
        "E" => "E2+B2+E3",
        "G" => "G2+D3+G3",
        "D" => "D3+A3+D4",
        "A" => "A2+E3+A3",
        _ => "C3+G3+C4",
    };
    let rhythm: Vec<String> = chords
        .iter()
        .map(|&c| {
            let p = power(c);
            format!("{p}/e@{c}5 {p}/e {p}/e {p}/e {p}/e {p}/e {p}/e {p}/e")
        })
        .collect();
    let lead = bars(&[
        // Intro.
        "E4/e G4/e A4/e B4/e A4/e G4/e E4/q",
        "G4/e B4/e D5/e B4/e G4/e B4/e D5/q",
        "D4/e F#4/e A4/e F#4/e D4/e F#4/e A4/q",
        "E4/e A4/e B4/e C#5/e B4/e A4/e E5/q",
        // Verse.
        "r/w",
        "r/w",
        "r/w",
        "E5/q C#5/q A4/h",
        "r/w",
        "r/w",
        "r/w",
        "E5/q C#5/q A4/h",
        // Chorus.
        "E5/q D5/q C5/h",
        "D5/q C5/q A4/h",
        "B4/q E5/q B4/h",
        "E5/h r/h",
        "E5/q D5/q C5/h",
        "D5/q C5/q A4/h",
        "B4/q E5/q B4/h",
        "E5/w",
    ]);
    let root = |c: &str| match c {
        "E" => "E1",
        "G" => "G1",
        "D" => "D2",
        "A" => "A1",
        _ => "C2",
    };
    let bass: Vec<String> = chords
        .iter()
        .enumerate()
        .map(|(i, &c)| {
            let r = root(c);
            let (n, d) = if i < 4 { (4, "q") } else { (8, "e") };
            vec![format!("{r}/{d}"); n].join(" ")
        })
        .collect();
    let drums: Vec<String> = (0..20)
        .map(|i| drum_bar(matches!(i, 0 | 4 | 12), i % 4 == 3))
        .collect();
    assemble(
        Setup {
            title: "Midnight Highway",
            subtitle: "A rock tune",
            tempo: 128,
            key: 1,
            minor: true,
            time: (4, 4),
            triplet_feel: false,
            sections: &[(0, "Intro"), (4, "Verse"), (12, "Chorus")],
            repeats: &[],
        },
        vec![
            (part("Lead Guitar", Instrument::DistortionGuitar, 0), lead),
            (
                part("Rhythm Guitar", Instrument::OverdriveGuitar, 2),
                rhythm,
            ),
            (part("Bass", Instrument::Bass, 1), bass),
            (part("Drums", Instrument::Drums, 6), drums),
        ],
    )
}

/// A little minuet in C for violin and piano: sixteen bars in three, each half played twice.
fn classical() -> Song {
    let chords = [
        "C", "G", "Am", "F", "C", "G", "G", "C", "Em", "Am", "Dm", "G", "C", "F", "G", "C",
    ];
    let violin = bars(&[
        "E5/q G5/e F5/e E5/e D5/e",
        "D5/q B4/q G4/q",
        "C5/e D5/e E5/e C5/e A4/q",
        "A4/q C5/q F5/q",
        "E5/q G5/e F5/e E5/e D5/e",
        "D5/q B4/q G4/q",
        "A4/e B4/e C5/e D5/e G4/q",
        "C5/h.",
        "G5/q E5/q B4/q",
        "C5/q E5/q A5/q",
        "A5/e G5/e F5/e E5/e D5/q",
        "D5/q B4/q G4/q",
        "E5/e F5/e G5/e A5/e G5/q",
        "F5/q A5/q C6/q",
        "D5/q G5/e F5/e E5/e D5/e",
        "C5/h.",
    ]);
    // The left hand's note, then the right hand's two notes on the other beats.
    let piano = each(&chords, |c| {
        let (low, high) = match c {
            "C" => ("C3", "E4+G4"),
            "G" => ("G2", "B3+D4"),
            "Am" => ("A2", "C4+E4"),
            "F" => ("F2", "A3+C4"),
            "Em" => ("E2", "G3+B3"),
            _ => ("D2", "A3+D4"),
        };
        format!("{low}/q {high}/q {high}/q")
    });
    assemble(
        Setup {
            title: "Little Minuet",
            subtitle: "For violin and piano",
            tempo: 108,
            key: 0,
            minor: false,
            time: (3, 4),
            triplet_feel: false,
            sections: &[(0, "A"), (8, "B")],
            repeats: &[(0, 7), (8, 15)],
        },
        vec![
            (part("Violin", Instrument::Violin, 0), violin),
            (part("Piano", Instrument::Piano, 4), piano),
        ],
    )
}

/// A twelve-bar blues in A, played twice with a shuffle feel: guitar trading licks over a
/// shuffling rhythm guitar, a walking bass and drums.
fn blues() -> Song {
    let one: [&str; 12] = [
        "A7", "A7", "A7", "A7", "D7", "D7", "A7", "A7", "E7", "D7", "A7", "E7",
    ];
    let chords: Vec<&str> = one.iter().chain(&one).copied().collect();
    let lead = bars(&[
        // First chorus.
        "A4/q C5/e D5/e r/e A4/e C5/q",
        "E5/q C5/q A4/h",
        "A4/q C5/e D5/e r/e A4/e C5/q",
        "E5/e D5/e C5/e A4/e G4/h",
        "D5/q F5/e D5/e r/e C5/e D5/q",
        "A4/q D5/q F5/h",
        "C5/e A4/e G4/e A4/e E4/h",
        "A4/q C5/q E5/h",
        "B4/q D5/e B4/e r/e A4/e B4/q",
        "A4/q F5/q D5/h",
        "A4/e C5/e E5/e C5/e A4/h",
        "E4/q G4/e A4/e r/h",
        // Second chorus.
        "E5/q E5/e D5/e C5/e A4/e G4/q",
        "A4/q C5/q E5/h",
        "E5/q E5/e D5/e C5/e A4/e G4/q",
        "A4/h r/h",
        "F5/q F5/e D5/e C5/e A4/e F4/q",
        "D5/h F5/h",
        "E5/e C5/e A4/e C5/e E5/h",
        "A4/h. r/q",
        "G#4/q B4/q E5/h",
        "D5/q C5/q A4/q F4/q",
        "A4/q C5/q E5/q A5/q",
        "A5/h E5/h",
    ]);
    let rhythm = each(&chords, |c| {
        let (low, high) = match c {
            "A7" => ("A2+E3", "A2+F#3"),
            "D7" => ("D3+A3", "D3+B3"),
            _ => ("E2+B2", "E2+C#3"),
        };
        format!("{low}/e@{c} {high}/e {low}/e {high}/e {low}/e {high}/e {low}/e {high}/e")
    });
    let bass = each(&chords, |c| {
        match c {
            "A7" => "A1/q C#2/q E2/q F#2/q",
            "D7" => "D2/q F#2/q A2/q B2/q",
            _ => "E2/q G#2/q B2/q C#3/q",
        }
        .to_string()
    });
    let drums = (0..24)
        .map(|i| drum_bar(i % 12 == 0, i % 12 == 11))
        .collect();
    assemble(
        Setup {
            title: "Slow Burn Shuffle",
            subtitle: "A twelve-bar blues",
            tempo: 96,
            key: 3,
            minor: false,
            time: (4, 4),
            triplet_feel: true,
            sections: &[(0, "First chorus"), (12, "Second chorus")],
            repeats: &[],
        },
        vec![
            (part("Lead Guitar", Instrument::OverdriveGuitar, 0), lead),
            (part("Rhythm Guitar", Instrument::CleanGuitar, 2), rhythm),
            (part("Bass", Instrument::Bass, 1), bass),
            (part("Drums", Instrument::Drums, 6), drums),
        ],
    )
}

/// A pop tune in C with a sung melody: a verse and a chorus on the four chords every pop song
/// seems to use.
fn pop() -> Song {
    let chords = [
        "C", "G", "Am", "F", "C", "G", "Am", "F", "F", "C", "G", "Am", "F", "C", "G", "C",
    ];
    let mut voice = part("Lead Vocals", Instrument::LeadVocals, 5);
    voice.lyrics = "Wake up to the o-pen road Noth-ing to hold us Cit-y lights a-way be-hind \
        Sing it now loud We are shin-ing all night Dance a-long with me \
        We are shin-ing all night Hold on to the light"
        .into();
    let tune = bars(&[
        "E5/q E5/q G5/q E5/q",
        "D5/q D5/q B4/h",
        "C5/q C5/q E5/q C5/q",
        "A4/h. r/q",
        "E5/q E5/q G5/q E5/q",
        "D5/q D5/q B4/h",
        "C5/q E5/q A5/h",
        "G5/w",
        "A5/q A5/q G5/q F5/q",
        "E5/h G5/h",
        "D5/q D5/q E5/q D5/q",
        "C5/h. r/q",
        "A5/q A5/q G5/q F5/q",
        "E5/h G5/h",
        "D5/q E5/q D5/q B4/q",
        "C5/w",
    ]);
    let piano = each(&chords, |c| {
        let (low, high) = match c {
            "C" => ("C3", "E4+G4+C5"),
            "G" => ("G2", "D4+G4+B4"),
            "Am" => ("A2", "E4+A4+C5"),
            _ => ("F2", "F4+A4+C5"),
        };
        format!("{low}+{high}/h {high}/h")
    });
    let guitar = each(&chords, |c| {
        let chord = match c {
            "C" => "E3+G3+C4",
            "G" => "D3+G3+B3",
            "Am" => "E3+A3+C4",
            _ => "F3+A3+C4",
        };
        format!("{chord}/q@{c} {chord}/e {chord}/e {chord}/q {chord}/e {chord}/e")
    });
    let bass = each(&chords, |c| {
        let r = match c {
            "C" => "C2",
            "G" => "G1",
            "Am" => "A1",
            _ => "F1",
        };
        format!("{r}/q {r}/e {r}/e {r}/q {r}/e {r}/e")
    });
    let drums = (0..16).map(|i| drum_bar(i % 8 == 0, i % 8 == 7)).collect();
    assemble(
        Setup {
            title: "Golden Tonight",
            subtitle: "A pop tune",
            tempo: 112,
            key: 0,
            minor: false,
            time: (4, 4),
            triplet_feel: false,
            sections: &[(0, "Verse"), (8, "Chorus")],
            repeats: &[],
        },
        vec![
            (voice, tune),
            (part("Piano", Instrument::Piano, 4), piano),
            (part("Guitar", Instrument::SteelGuitar, 2), guitar),
            (part("Bass", Instrument::Bass, 1), bass),
            (part("Drums", Instrument::Drums, 6), drums),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_names_give_midi_pitches() {
        assert_eq!(pitch_of("C4"), Some(60));
        assert_eq!(pitch_of("F#5"), Some(78));
        assert_eq!(pitch_of("Bb3"), Some(58));
        assert_eq!(pitch_of("A1"), Some(33));
        assert_eq!(pitch_of("42"), Some(42));
        assert_eq!(pitch_of("H4"), None);
    }

    #[test]
    fn a_chord_goes_on_separate_strings() {
        let t = part("Guitar", Instrument::SteelGuitar, 0);
        let b = bar_of(&t, "D3+G3+B3/q@G");
        assert_eq!(b.beats[0].chord.as_deref(), Some("G"));
        let strings: Vec<u8> = b.beats[0].notes.iter().map(|n| n.string).collect();
        assert_eq!(strings, vec![1, 2, 3], "open B, G and D strings");
        assert!(b.beats[0].notes.iter().all(|n| n.fret == 0));
    }

    #[test]
    fn every_bar_of_every_sample_is_full_and_every_note_is_kept() {
        for s in &ALL {
            let song = (s.build)();
            assert!(!song.master.is_empty(), "{}", s.key);
            for t in &song.tracks {
                assert_eq!(t.bars.len(), song.master.len(), "{} {}", s.key, t.name);
                for (i, b) in t.bars.iter().enumerate() {
                    assert_eq!(
                        b.ticks(),
                        song.master[i].ticks(),
                        "{}: {} bar {} isn't a full bar",
                        s.key,
                        t.name,
                        i + 1
                    );
                }
            }
        }
    }

    #[test]
    fn they_play_and_every_track_has_notes() {
        for s in &ALL {
            let song = (s.build)();
            for t in &song.tracks {
                let any = t
                    .bars
                    .iter()
                    .any(|b| b.beats.iter().any(|x| !x.notes.is_empty()));
                assert!(any, "{} {} has no notes", s.key, t.name);
            }
            assert!(song.play_order().len() >= song.master.len());
        }
    }

    #[test]
    fn the_pop_tune_has_a_syllable_for_every_sung_note() {
        let song = pop();
        let notes: usize = song.tracks[0]
            .bars
            .iter()
            .flat_map(|b| &b.beats)
            .filter(|b| !b.notes.is_empty())
            .count();
        let syllables = song.tracks[0]
            .lyrics
            .split(|c: char| c.is_whitespace() || c == '-')
            .count();
        assert_eq!(notes, syllables);
    }

    #[test]
    fn convert_names_find_the_songs() {
        for s in &ALL {
            assert!(by_key(s.key).is_some());
        }
        assert!(by_key("polka").is_none());
    }
}
