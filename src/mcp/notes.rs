//! A note and a beat as the MCP server's tools write and read them, such as "G2(6:3) palm mute":
//! the place or the drum, then the marks. `read_bars` writes the same words the changing tools take.

use crate::drums::{self, DrumSound};
use crate::model::*;
use crate::num;
use serde_json::Value;

/// The widest stretch between fretted notes struck together, in frets.
const MOST_SPAN: u8 = 5;
/// The largest bend, in quarter tones.
const MOST_BEND: u8 = 12;
/// The frets a natural harmonic sounds at.
const HARMONIC_FRETS: [u8; 17] = [2, 3, 4, 5, 7, 8, 9, 10, 12, 14, 15, 16, 17, 19, 21, 22, 24];
/// The ways a bend is made, by `Note::bend_kind`.
const BENDS: [&str; 4] = ["bend", "bend-release", "pre-bend", "pre-bend-release"];
/// The drum numbers to take where two sounds have one name.
const PREFERRED_DRUMS: [u8; 7] = [36, 37, 38, 51, 53, 93, 94];

/// Which notes can carry a mark.
#[derive(Clone, Copy, PartialEq)]
enum On {
    /// Only an instrument with strings.
    Fretted,
    /// Anything with a pitch.
    Pitched,
    /// Drums too.
    Any,
}

/// A mark that a note either has or hasn't.
struct Flag {
    word: &'static str,
    on: On,
    get: fn(&Note) -> bool,
    set: fn(&mut Note, bool),
}

const fn flag(
    word: &'static str,
    on: On,
    get: fn(&Note) -> bool,
    set: fn(&mut Note, bool),
) -> Flag {
    Flag { word, on, get, set }
}

/// In the order they are written; a bend goes after the first `BEFORE_BEND`.
const FLAGS: [Flag; 16] = [
    flag("tie", On::Pitched, |n| n.tie, |n, v| n.tie = v),
    flag("dead", On::Fretted, |n| n.dead, |n, v| n.dead = v),
    flag("ghost", On::Any, |n| n.ghost, |n, v| n.ghost = v),
    flag(
        "hammer-on/pull-off",
        On::Fretted,
        |n| n.hammer,
        |n, v| n.hammer = v,
    ),
    flag("slide", On::Fretted, |n| n.slide, |n, v| n.slide = v),
    flag(
        "slide-in",
        On::Fretted,
        |n| n.slide_in,
        |n, v| n.slide_in = v,
    ),
    flag(
        "slide-out",
        On::Fretted,
        |n| n.slide_out,
        |n, v| n.slide_out = v,
    ),
    flag("vibrato", On::Pitched, |n| n.vibrato, |n, v| n.vibrato = v),
    flag(
        "wide vibrato",
        On::Pitched,
        |n| n.wide_vibrato,
        |n, v| n.wide_vibrato = v,
    ),
    flag(
        "palm mute",
        On::Fretted,
        |n| n.palm_mute,
        |n, v| n.palm_mute = v,
    ),
    flag(
        "let ring",
        On::Pitched,
        |n| n.let_ring,
        |n, v| n.let_ring = v,
    ),
    flag(
        "harmonic",
        On::Fretted,
        |n| n.harmonic,
        |n, v| n.harmonic = v,
    ),
    flag(
        "pinch harmonic",
        On::Fretted,
        |n| n.pinch_harmonic,
        |n, v| n.pinch_harmonic = v,
    ),
    // A heavy accent is written on its own, whatever else the note holds.
    flag(
        "accent",
        On::Any,
        |n| n.accent && !n.heavy_accent,
        |n, v| n.accent = v,
    ),
    flag(
        "heavy accent",
        On::Any,
        |n| n.heavy_accent,
        |n, v| n.heavy_accent = v,
    ),
    flag(
        "staccato",
        On::Pitched,
        |n| n.staccato,
        |n, v| n.staccato = v,
    ),
];
const BEFORE_BEND: usize = 7;

/// The words the changing tools take after a note, for their descriptions.
pub fn mark_words() -> String {
    let words: Vec<&str> = FLAGS.iter().map(|f| f.word).collect();
    format!(
        "{}, \"bend N quarter tones\" (also bend-release, pre-bend, pre-bend-release) and \
         \"trill N\" (the fret trilled with)",
        words.join(", ")
    )
}

/// A note's marks in words, each with a space before it.
pub fn marks_text(n: &Note) -> String {
    let mut out = String::new();
    let mut add = |word: &str| {
        out.push(' ');
        out.push_str(word);
    };
    for (i, f) in FLAGS.iter().enumerate() {
        if i == BEFORE_BEND && n.bend > 0 {
            let how = BENDS[usize::from(n.bend_kind).min(BENDS.len() - 1)];
            add(&format!("{how} {} quarter tones", n.bend));
        }
        if (f.get)(n) {
            add(f.word);
        }
    }
    if n.trill > 0 {
        add(&format!("trill {}", n.trill));
    }
    out
}

/// The marks written after a note.
#[derive(Default)]
struct Marks {
    /// A bit for each of `FLAGS`.
    flags: u32,
    /// How the bend is made and how far, in quarter tones.
    bend: Option<(u8, u8)>,
    /// The fret trilled with.
    trill: Option<u8>,
}

impl Marks {
    fn has(&self, i: usize) -> bool {
        self.flags & (1 << i) != 0
    }

    /// Gives a note these marks and no others. What a note holds that no word says (a grace note,
    /// the shape of a bend) stays while the mark it belongs to does.
    fn put_on(&self, n: &mut Note) {
        for (i, f) in FLAGS.iter().enumerate() {
            (f.set)(n, self.has(i));
        }
        let (kind, bend) = self.bend.unwrap_or_default();
        if (n.bend, n.bend_kind) != (bend, kind) {
            // A note with only a shaped bend keeps it when no bend is written for it.
            if n.bend > 0 || bend > 0 {
                n.bend_points.clear();
            }
            n.bend = bend;
            n.bend_kind = kind;
        }
        let trill = self.trill.unwrap_or(0);
        if n.trill != trill {
            n.trill = trill;
            n.trill_period = 0;
        }
    }

    /// Whether the note, on this track, can have them.
    fn check(&self, track: &Track, n: &Note) -> Result<(), String> {
        let drums = track.instrument == Instrument::Drums;
        let fretted = track.has_strings();
        let refused = |word: &str| {
            let whose = if drums {
                "a drum note".to_string()
            } else {
                format!("a note of {}", track.instrument.name())
            };
            Err(format!("\"{word}\" isn't something {whose} can have."))
        };
        for (i, f) in FLAGS.iter().enumerate().filter(|(i, _)| self.has(*i)) {
            let fits = match f.on {
                On::Fretted => fretted,
                On::Pitched => !drums,
                On::Any => true,
            };
            if !fits {
                return refused(FLAGS[i].word);
            }
        }
        if n.harmonic && !HARMONIC_FRETS.contains(&n.fret) {
            return Err(format!("There is no natural harmonic at fret {}.", n.fret));
        }
        if self.bend.is_some() && !fretted {
            return refused("bend");
        }
        if let Some(trill) = self.trill {
            if !fretted {
                return refused("trill");
            }
            if trill == n.fret || trill > track.frets {
                return Err(format!(
                    "A note on fret {} can't trill with {trill}.",
                    n.fret
                ));
            }
        }
        Ok(())
    }
}

/// Takes the marks off the end of a note as written.
fn split_marks(text: &str) -> (&str, Marks) {
    let mut marks = Marks::default();
    let mut left = text.trim();
    loop {
        // The longest word that ends the text: "wide vibrato" before "vibrato".
        let found = FLAGS
            .iter()
            .enumerate()
            .filter_map(|(i, f)| {
                let head = left.strip_suffix(f.word)?.strip_suffix(' ')?;
                Some((i, head, f.word.len()))
            })
            .max_by_key(|f| f.2);
        if let Some((i, head, _)) = found {
            marks.flags |= 1 << i;
            left = head.trim_end();
            continue;
        }
        let Some((head, last)) = left.rsplit_once(' ') else {
            break;
        };
        // "... trill 7" and "... bend 4 quarter tones".
        if let (Some(head), Ok(fret @ 1..)) = (head.strip_suffix(" trill"), last.parse::<u8>()) {
            marks.trill = Some(fret);
            left = head.trim_end();
            continue;
        }
        let bend = left.strip_suffix(" quarter tones").and_then(|t| {
            let (head, amount) = t.rsplit_once(' ')?;
            let (head, how) = head.trim_end().rsplit_once(' ')?;
            let kind = BENDS.iter().position(|b| *b == how)?;
            let amount = amount
                .parse()
                .ok()
                .filter(|a| (1..=MOST_BEND).contains(a))?;
            Some((head, (num::fit::<u8>(kind), amount)))
        });
        let Some((head, bend)) = bend else { break };
        marks.bend = Some(bend);
        left = head.trim_end();
    }
    (left, marks)
}

/// A pitch such as "E2" or "F#3" as a MIDI number (middle C, C4, is 60).
fn pitch_of(text: &str) -> Option<i32> {
    let mut chars = text.chars();
    let base = match chars.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    let (bend, octave) = if let Some(o) = rest.strip_prefix(['#', '\u{266F}']) {
        (1, o)
    } else if let Some(o) = rest.strip_prefix(['b', '\u{266D}']) {
        (-1, o)
    } else {
        (0, rest)
    };
    let octave: i32 = octave.parse().ok().filter(|o| (-1..=9).contains(o))?;
    Some((octave + 1) * 12 + base + bend)
}

/// A note as asked for: a pitch, a string and fret, or both as `read_bars` writes them.
#[derive(Clone, Copy)]
struct Asked {
    pitch: Option<i32>,
    place: Option<(usize, i32)>,
}

fn asked(text: &str) -> Option<Asked> {
    let place = |t: &str| {
        let (s, f) = t.split_once(':')?;
        Some((
            s.trim().parse::<usize>().ok()?,
            f.trim().parse::<i32>().ok()?,
        ))
    };
    let text = text.trim();
    if let Some((pitch, rest)) = text.split_once('(') {
        return Some(Asked {
            pitch: Some(pitch_of(pitch.trim())?),
            place: Some(place(rest.strip_suffix(')')?)?),
        });
    }
    match place(text) {
        Some(p) => Some(Asked {
            pitch: None,
            place: Some(p),
        }),
        None => pitch_of(text).map(|p| Asked {
            pitch: Some(p),
            place: None,
        }),
    }
}

/// The drum sound a name stands for: as `read_bars` writes it, without "(hit)", or the plain
/// word for a drum that has several sounds.
fn drum_number(name: &str) -> Option<u8> {
    let plain = [("Crash", 49), ("Ride", 51), ("Hi-Hat", 42)];
    if let Some((_, number)) = plain.iter().find(|p| p.0.eq_ignore_ascii_case(name)) {
        return Some(*number);
    }
    let is = |d: &DrumSound| {
        d.name.eq_ignore_ascii_case(name)
            || d.name
                .strip_suffix(" (hit)")
                .is_some_and(|s| s.eq_ignore_ascii_case(name))
    };
    PREFERRED_DRUMS
        .iter()
        .filter_map(|&p| drums::drum(p))
        .find(|d| is(d))
        .or_else(|| drums::SOUNDS.iter().find(|d| is(d)))
        .map(|d| d.midi)
}

/// Puts each pitch on a string of its own, lowest frets first, with the fretted notes within
/// reach of each other when `reach` says so. `tries` bounds the search.
fn fingering(
    open: &[i32],
    frets: u8,
    pitches: &[i32],
    reach: bool,
    taken: &mut Vec<(u8, u8)>,
    tries: &mut u32,
) -> bool {
    let Some((&pitch, rest)) = pitches.split_first() else {
        return !reach || within_reach(taken);
    };
    let mut strings: Vec<(i32, usize)> = (0..open.len())
        .map(|s| (pitch - open[s], s))
        .filter(|&(f, s)| {
            (0..=i32::from(frets)).contains(&f) && !taken.iter().any(|t| usize::from(t.0) == s)
        })
        .collect();
    strings.sort_unstable();
    for (fret, string) in strings {
        if *tries == 0 {
            return false;
        }
        *tries -= 1;
        taken.push((num::fit::<u8>(string), num::fit::<u8>(fret)));
        if fingering(open, frets, rest, reach, taken, tries) {
            return true;
        }
        taken.pop();
    }
    false
}

fn within_reach(places: &[(u8, u8)]) -> bool {
    let fretted = places.iter().map(|p| p.1).filter(|&f| f > 0);
    match (fretted.clone().min(), fretted.max()) {
        (Some(low), Some(high)) => high - low <= MOST_SPAN,
        _ => true,
    }
}

/// The drums of one beat. A sound the beat `old` already had stays as it was.
fn place_drums(track: &Track, written: &[&str], old: &[Note]) -> Result<Vec<Note>, String> {
    let mut wanted: Vec<(u8, Marks)> = vec![];
    for &text in written {
        let (name, marks) = split_marks(text);
        let sound = drum_number(name).ok_or_else(|| {
            let mut names: Vec<&str> = drums::SOUNDS.iter().map(|d| d.name).collect();
            names.sort_unstable();
            names.dedup();
            format!(
                "\"{name}\" isn't a drum sound. The sounds are: {}.",
                names.join(", ")
            )
        })?;
        let same = |p: u8| drums::drum_name(p) == drums::drum_name(sound);
        if wanted.iter().any(|w| same(w.0)) {
            return Err(format!("\"{name}\" is there twice."));
        }
        wanted.push((sound, marks));
    }
    let had = |sound: u8| {
        old.iter()
            .find(|o| drums::drum_name(track.pitch(o)) == drums::drum_name(sound))
    };
    let mut used: Vec<u8> = wanted
        .iter()
        .filter_map(|w| had(w.0).map(|o| o.string))
        .collect();
    let mut notes = vec![];
    for (sound, marks) in wanted {
        let mut note = match had(sound) {
            Some(o) => o.clone(),
            None => {
                let string = (0..num::fit::<u8>(track.strings()))
                    .find(|s| !used.contains(s))
                    .ok_or("Too many drums are struck at once.")?;
                used.push(string);
                let open = track.tuning[usize::from(string)];
                Note::new(string, sound.saturating_sub(open))
            }
        };
        marks.put_on(&mut note);
        marks.check(track, &note)?;
        notes.push(note);
    }
    notes.sort_by_key(|n| n.string);
    Ok(notes)
}

/// The notes of one beat, placed on the track's strings. A note that `old` (the beat there now)
/// had in the same place keeps what no word says about it.
fn place_beat(track: &Track, written: &[&str], old: &[Note]) -> Result<Vec<Note>, String> {
    if track.instrument == Instrument::Drums {
        return place_drums(track, written, old);
    }
    let open = track.open_pitches();
    let frets = track.frets;
    let stringed = track.has_strings();
    let mut places: Vec<(u8, u8)> = vec![];
    let mut marks: Vec<Marks> = vec![];
    let mut loose: Vec<(i32, Marks)> = vec![];
    for &text in written {
        let (name, its) = split_marks(text);
        let a = asked(name)
            .ok_or_else(|| format!("\"{text}\" isn't a note (write a pitch such as \"E2\")."))?;
        match a.place.filter(|_| stringed) {
            Some((string, fret)) => {
                let s = string
                    .checked_sub(1)
                    .filter(|&s| s < open.len() && (0..=i32::from(frets)).contains(&fret))
                    .ok_or_else(|| format!("There is no string {string} fret {fret}."))?;
                if a.pitch.is_some_and(|p| p != open[s] + fret) {
                    return Err(format!(
                        "\"{name}\": that string and fret sound another pitch."
                    ));
                }
                if places.iter().any(|p| usize::from(p.0) == s) {
                    return Err(format!("Two notes are on string {string} at once."));
                }
                places.push((num::fit::<u8>(s), num::fit::<u8>(fret)));
                marks.push(its);
            }
            None => loose.push((
                a.pitch.ok_or_else(|| {
                    format!("\"{name}\": give a pitch, as this instrument has no frets.")
                })?,
                its,
            )),
        }
    }
    // A pitch the beat already has stays on its string.
    let mut unplaced = vec![];
    for (pitch, its) in loose {
        let there = old.iter().find(|o| {
            i32::from(track.pitch(o)) == pitch && !places.iter().any(|p| p.0 == o.string)
        });
        match there {
            Some(o) => {
                places.push((o.string, o.fret));
                marks.push(its);
            }
            None => unplaced.push((pitch, its)),
        }
    }
    unplaced.sort_by_key(|u| std::cmp::Reverse(u.0));
    let (pitches, their_marks): (Vec<i32>, Vec<Marks>) = unplaced.into_iter().unzip();
    marks.extend(their_marks);
    let mut tries = 10_000;
    if written.len() > open.len()
        || !fingering(&open, frets, &pitches, stringed, &mut places, &mut tries)
        || (stringed && !within_reach(&places))
    {
        return Err(format!(
            "{} can't be played together on this instrument.",
            written.join(" + ")
        ));
    }
    let mut notes = vec![];
    for ((string, fret), marks) in places.into_iter().zip(marks) {
        let mut note = old
            .iter()
            .find(|o| (o.string, o.fret) == (string, fret))
            .cloned()
            .unwrap_or_else(|| Note::new(string, fret));
        marks.put_on(&mut note);
        marks.check(track, &note)?;
        notes.push(note);
    }
    notes.sort_by_key(|n| n.string);
    Ok(notes)
}

/// A new beat of `track` that starts at `tick` of a bar holding `old`. What is written over the
/// beat that started there (its chord name, words and marks) stays with it; a rest keeps only
/// what a rest can have.
pub fn beat_of(track: &Track, spec: &Value, old: &[Beat], tick: u32) -> Result<Beat, String> {
    let dur = match spec["length"].as_u64() {
        Some(1) => Dur::Whole,
        Some(2) => Dur::Half,
        Some(4) => Dur::Quarter,
        Some(8) => Dur::Eighth,
        Some(16) => Dur::Sixteenth,
        Some(32) => Dur::ThirtySecond,
        Some(64) => Dur::SixtyFourth,
        _ => return Err("Every beat needs a \"length\": 1, 2, 4, 8, 16, 32 or 64.".into()),
    };
    let tuplet = match spec["tuplet"].as_u64() {
        None if spec["triplet"].as_bool() == Some(true) => 3,
        None => 0,
        Some(n @ (3 | 5 | 6)) => num::fit::<u8>(n),
        Some(_) => return Err("A \"tuplet\" is 3, 5 or 6.".into()),
    };
    let names: Vec<&str> = match &spec["notes"] {
        Value::Null => vec![],
        notes => notes
            .as_array()
            .and_then(|a| a.iter().map(Value::as_str).collect())
            .ok_or("\"notes\" is a list of pitches, such as [\"E2\"].")?,
    };

    // The beat that starts here now, and how loud the music is by this point.
    let mut at = 0;
    let mut there = None;
    let mut dynamic = None;
    for beat in old {
        if at > tick {
            break;
        }
        dynamic = Some(beat.dynamic);
        if at == tick {
            there = Some(beat);
        }
        at += beat.ticks();
    }

    let notes = place_beat(track, &names, there.map_or(&[], |b| &b.notes))?;
    let mut beat = match there {
        Some(b) if !notes.is_empty() => b.clone(),
        Some(b) => Beat {
            chord: b.chord.clone(),
            chord_diagram: b.chord_diagram,
            chord_frets: b.chord_frets,
            chord_look: b.chord_look.clone(),
            chord_name_hidden: b.chord_name_hidden,
            lyric: b.lyric.clone(),
            text: b.text.clone(),
            dynamic: b.dynamic,
            fermata: b.fermata,
            fermata_len: b.fermata_len,
            fx: BeatFx {
                mix: b.fx.mix,
                ..Default::default()
            },
            ..Beat::rest(dur)
        },
        None => Beat {
            dynamic: dynamic.unwrap_or(Beat::rest(dur).dynamic),
            ..Beat::rest(dur)
        },
    };
    beat.dur = dur;
    beat.dotted = spec["dotted"].as_bool().unwrap_or(false);
    beat.double_dot = spec["double_dotted"].as_bool().unwrap_or(false);
    beat.tuplet = tuplet;
    beat.notes = notes;
    Ok(beat)
}

/// Whether every run of tuplet beats is complete, such as three eighths of a triplet.
pub fn tuplets_whole(beats: &[Beat]) -> bool {
    beats
        .chunk_by(|a, b| a.tuplet == b.tuplet)
        .filter(|run| run[0].tuplet > 0)
        .all(|run| {
            let total: u32 = run.iter().map(Beat::ticks).sum();
            run.iter()
                .map(|b| b.dur.ticks())
                .min()
                .is_none_or(|shortest| total.is_multiple_of(tuplet_time(run[0].tuplet) * shortest))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_are_read_as_they_are_written() {
        let mut note = Note::new(2, 5);
        note.tie = true;
        note.wide_vibrato = true;
        note.pinch_harmonic = true;
        note.heavy_accent = true;
        note.bend = 4;
        note.bend_kind = 2;
        note.trill = 7;
        let written = format!("G3(3:5){}", marks_text(&note));
        assert_eq!(
            written,
            "G3(3:5) tie pre-bend 4 quarter tones wide vibrato pinch harmonic heavy accent trill 7"
        );
        let (name, marks) = split_marks(&written);
        assert_eq!(name, "G3(3:5)");
        let mut back = Note::new(2, 5);
        marks.put_on(&mut back);
        assert_eq!(back, note);
        // A drum's name has spaces and brackets of its own.
        let (name, marks) = split_marks("Snare (side stick) ghost accent");
        assert_eq!(name, "Snare (side stick)");
        let mut drum = Note::new(0, 37);
        marks.put_on(&mut drum);
        assert!(drum.ghost && drum.accent);
    }
}
