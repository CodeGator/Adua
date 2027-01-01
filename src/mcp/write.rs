//! The MCP server's tools that change a score. Each does one narrow thing to a copy in memory,
//! refuses anything that would not be right as music, and saves the result as a new `.gp` file
//! beside the original, which is never written. Nothing is half done: a refusal leaves no file.

use super::score::{load, number, range, track_number};
use crate::app::addtrack;
use crate::chart::transpose_chord;
use crate::chordname::split_chord;
use crate::model::*;
use crate::num;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const NAMES: [&str; 3] = ["set_chords", "transpose", "add_track"];

/// The most chord names one call sets.
const MOST_CHORDS: usize = 256;
/// The most beats one bar of a new track is given.
const MOST_BEATS: usize = 64;
/// The widest stretch between fretted notes struck together, in frets.
const MOST_SPAN: u8 = 5;
/// The most notes of copies made of one file.
const MOST_COPIES: u32 = 999;

/// Whether there is a tool of this name.
pub fn has(name: &str) -> bool {
    NAMES.contains(&name)
}

/// The tools, as `tools/list` describes them.
pub fn list() -> Vec<Value> {
    let path = json!({ "type": "string", "description":
        "Full path of the score file to start from. It is not changed." });
    let bar = json!({ "type": "integer", "minimum": 1, "description": "Bar, counted from 1." });
    let tool = |name: &str, title: &str, description: &str, properties: Value, required: Value| {
        json!({
            "name": name,
            "title": title,
            "description": format!(
                "{description} Saves a new .gp file beside the original, which is left as it is; \
                 give that new path to change it further."
            ),
            "inputSchema": { "type": "object", "properties": properties, "required": required },
            "annotations": {
                "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false,
            },
        })
    };
    let instruments: Vec<&str> = offered().map(addtrack::default_name).collect();
    vec![
        tool(
            "set_chords",
            "Set chord names",
            "Writes chord names over beats of a track, replacing any there; an empty name removes \
             one. No notes change.",
            json!({
                "path": path,
                "track": { "type": "integer", "minimum": 1, "description": "Track number (default 1)." },
                "chords": { "type": "array", "items": { "type": "object", "properties": {
                    "bar": bar,
                    "beat": { "type": "integer", "minimum": 1, "description":
                        "Which beat of the bar, as read_bars lists them (default 1)." },
                    "name": { "type": "string", "description": "Such as \"Am7\" or \"D/F#\"." },
                }, "required": ["bar", "name"] } },
            }),
            json!(["path", "chords"]),
        ),
        tool(
            "transpose",
            "Transpose",
            "Moves notes and chord names up or down by half steps. Without \"track\", every track \
             but the drums, and the key signatures with them; without \"from\" and \"to\", the \
             whole song. Refused if any note would not fit on its instrument.",
            json!({
                "path": path,
                "semitones": { "type": "integer", "minimum": -24, "maximum": 24,
                    "description": "Half steps: positive is up." },
                "track": { "type": "integer", "minimum": 1, "description": "Only this track." },
                "from": bar,
                "to": bar,
            }),
            json!(["path", "semitones"]),
        ),
        tool(
            "add_track",
            "Add a track",
            "Adds a new track, such as a bass line, leaving the others as they are. Every bar \
             given must add up to its time signature; bars not given are rests.",
            json!({
                "path": path,
                "instrument": { "type": "string", "enum": instruments },
                "name": { "type": "string", "description": "The track's name (default: the instrument's)." },
                "bars": { "type": "array", "items": { "type": "object", "properties": {
                    "bar": bar,
                    "beats": { "type": "array", "items": { "type": "object", "properties": {
                        "length": { "type": "integer", "enum": [1, 2, 4, 8, 16, 32, 64],
                            "description": "1 whole, 4 quarter, 8 eighth and so on." },
                        "dotted": { "type": "boolean" },
                        "triplet": { "type": "boolean" },
                        "notes": { "type": "array", "items": { "type": "string" }, "description":
                            "Sounding pitches such as \"E2\" or \"F#3\" (middle C is C4); on a \
                             stringed instrument also \"string:fret\". None for a rest." },
                    }, "required": ["length"] } },
                }, "required": ["bar", "beats"] } },
            }),
            json!(["path", "instrument", "bars"]),
        ),
    ]
}

/// Runs a tool: what it did and where the new file is, or why nothing was saved.
pub fn call(name: &str, args: &Value) -> Result<String, String> {
    let mut song = load(args)?;
    let (done, changed) = match name {
        "set_chords" => set_chords(&mut song, args),
        "transpose" => transpose(&mut song, args),
        "add_track" => add_track(&mut song, args),
        _ => Err(format!("Unknown tool: {name}")),
    }
    .map_err(|why| format!("{why} Nothing was saved."))?;
    // `load` has checked it.
    let source = Path::new(args["path"].as_str().unwrap_or_default());
    let saved = save_copy(&song, source, &changed)?;
    Ok(format!(
        "{done}\nSaved as a new file: {}\nThe original is unchanged. Opening a file and saving it \
         again doesn't keep everything in it, so compare the two before replacing the original.",
        saved.display()
    ))
}

/// What a tool did, in words, and the tracks it changed.
type Done = Result<(String, Vec<usize>), String>;

// ------------------------------------------------------------------ chord names

/// Whether a name reads as a chord: a root, and nothing after it but what chord names are made of.
fn is_chord(name: &str) -> bool {
    let Some((_, rest, _)) = split_chord(name) else {
        return false;
    };
    const PARTS: [&str; 20] = [
        "maj", "min", "dim", "aug", "sus", "add", "omit", "no", "alt", "m", "M", "#", "b", "+",
        "-", "(", ")", "/", "\u{00B0}", "\u{00F8}",
    ];
    let mut left = rest.as_str();
    while !left.is_empty() {
        let after = PARTS
            .iter()
            .chain(["\u{0394}", "\u{266F}", "\u{266D}"].iter())
            .find_map(|p| left.strip_prefix(p))
            .or_else(|| left.strip_prefix(|c: char| c.is_ascii_digit()));
        let Some(after) = after else { return false };
        left = after;
    }
    name.chars().count() <= 20
}

fn set_chords(song: &mut Song, args: &Value) -> Done {
    let (number_of, ti) = track_number(song, args)?;
    if song.tracks[ti].instrument == Instrument::Drums {
        return Err(format!(
            "Track {number_of} is a drum track, which has no chords."
        ));
    }
    let chords = args["chords"]
        .as_array()
        .filter(|c| !c.is_empty() && c.len() <= MOST_CHORDS)
        .ok_or_else(|| format!("Give \"chords\": from 1 to {MOST_CHORDS} of them."))?;
    let mut seen = BTreeSet::new();
    let mut said = vec![];
    for chord in chords {
        let bar = number(chord, "bar")?.ok_or("Every chord needs its \"bar\".")?;
        let beat = number(chord, "beat")?.unwrap_or(1);
        let name = chord["name"]
            .as_str()
            .ok_or("Every chord needs a \"name\" (empty to remove one).")?
            .trim();
        if !name.is_empty() && !is_chord(name) {
            return Err(format!("\"{name}\" isn't a chord name."));
        }
        if !seen.insert((bar, beat)) {
            return Err(format!("Bar {bar} beat {beat} is given twice."));
        }
        let track = &mut song.tracks[ti];
        let target = bar
            .checked_sub(1)
            .and_then(|i| track.bars.get_mut(i))
            .ok_or_else(|| format!("There is no bar {bar}."))?;
        if target.simile != Simile::None {
            return Err(format!(
                "Bar {bar} is a repeat sign, so it has no beats of its own."
            ));
        }
        let count = target.beats.len();
        let b = target
            .beats
            .get_mut(beat - 1)
            .ok_or_else(|| format!("Bar {bar} has {count} beats, so there is no beat {beat}."))?;
        let was = b.chord.take();
        b.chord = (!name.is_empty()).then(|| name.to_string());
        // A diagram drawn for the old chord would be wrong for the new one.
        if was != b.chord {
            b.chord_diagram = false;
            b.chord_frets = None;
            b.chord_look = Default::default();
            b.chord_name_hidden = false;
        }
        said.push(format!(
            "bar {bar} beat {beat}: {} is now {}",
            was.as_deref().unwrap_or("no chord"),
            b.chord.as_deref().unwrap_or("no chord")
        ));
    }
    Ok((
        format!("Track {number_of} chord names: {}.", said.join("; ")),
        vec![ti],
    ))
}

// ------------------------------------------------------------------- transpose

/// The tied notes that don't follow the same note: (bar, voice, beat, string).
fn broken_ties(track: &Track) -> BTreeSet<(usize, usize, usize, u8)> {
    let mut broken = BTreeSet::new();
    for v in 0..STORED_VOICES {
        let mut before: Vec<(u8, u8)> = vec![];
        for (bi, bar) in track.bars.iter().enumerate() {
            for (j, beat) in bar.voice(v).iter().enumerate() {
                for n in &beat.notes {
                    if n.tie && !before.contains(&(n.string, n.fret)) {
                        broken.insert((bi, v, j, n.string));
                    }
                }
                before = beat.notes.iter().map(|n| (n.string, n.fret)).collect();
            }
        }
    }
    broken
}

/// The bar whose notes bar `bi` plays, through any repeat signs.
fn source_of(track: &Track, mut bi: usize) -> usize {
    loop {
        match track.bars[bi].simile {
            Simile::One if bi >= 1 => bi -= 1,
            Simile::Two if bi >= 2 => bi -= 2,
            _ => return bi,
        }
    }
}

/// A key signature moved by half steps, from six flats to six sharps.
fn moved_key(key: i8, semis: i32) -> i8 {
    let k = (i32::from(key) + semis * 7).rem_euclid(12);
    num::fit::<i8>(if k > 6 { k - 12 } else { k })
}

/// Moves one note, with its grace note and trill. `None` when they don't fit on the instrument.
fn move_note(open: &[i32], frets: u8, n: &Note, semis: i32, taken: &[Note]) -> Option<Note> {
    let from = *open.get(usize::from(n.string))?;
    let pitch = from + i32::from(n.fret) + semis;
    let (string, fret) = place_near(open, frets, pitch, n.string, taken)?;
    // The other frets a note names are on its own string.
    let other = |f: u8| {
        let moved = from + i32::from(f) + semis - open[usize::from(string)];
        (0..=i32::from(frets))
            .contains(&moved)
            .then(|| num::fit::<u8>(moved))
    };
    let mut m = n.clone();
    m.string = string;
    m.fret = fret;
    m.spell = 0;
    if let Some(grace) = n.grace {
        m.grace = Some(other(grace)?);
    }
    if n.trill > 0 {
        m.trill = other(n.trill).filter(|&f| f > 0)?;
    }
    Some(m)
}

/// Transposes bars `from` to `to` of one track, or says why it can't.
fn transpose_track(
    track: &mut Track,
    master: &[MasterBar],
    (from, to): (usize, usize),
    semis: i32,
    change_key: bool,
) -> Result<usize, String> {
    let name = track.name.clone();
    for bi in 0..track.bars.len() {
        if (from..=to).contains(&bi) != (from..=to).contains(&source_of(track, bi)) {
            return Err(format!(
                "Bar {} of \"{name}\" is a repeat sign for a bar on the other side of the range. \
                 Include both or neither.",
                bi + 1
            ));
        }
    }
    let broken_before = broken_ties(track);
    let open = track.open_pitches();
    let frets = track.frets;
    let mut changed = 0;
    for bi in from..=to {
        let key = if change_key {
            moved_key(master[bi].key, semis)
        } else {
            master[bi].key
        };
        for beat in track.bars[bi].all_beats_mut() {
            let mut out: Vec<Note> = vec![];
            for n in &beat.notes {
                if n.harmonic {
                    return Err(format!(
                        "Bar {} of \"{name}\" has a natural harmonic, which only sounds at certain \
                         frets.",
                        bi + 1
                    ));
                }
                let moved = move_note(&open, frets, n, semis, &out).ok_or_else(|| {
                    format!(
                        "Bar {} of \"{name}\" has a note that can't be played {} half steps {}.",
                        bi + 1,
                        semis.abs(),
                        if semis > 0 { "higher" } else { "lower" }
                    )
                })?;
                out.push(moved);
                changed += 1;
            }
            out.sort_by_key(|n| n.string);
            beat.notes = out;
            if let Some(chord) = &beat.chord {
                beat.chord = Some(transpose_chord(chord, semis, key < 0));
                beat.chord_frets = None;
                beat.chord_look = Default::default();
                changed += 1;
            }
        }
    }
    if let Some((bi, ..)) = broken_ties(track).difference(&broken_before).next() {
        return Err(format!(
            "A tied note in bar {} of \"{name}\" would no longer match the one it is tied to. \
             Include both bars in the range.",
            bi + 1
        ));
    }
    Ok(changed)
}

fn transpose(song: &mut Song, args: &Value) -> Done {
    let semis = args["semitones"]
        .as_i64()
        .and_then(|s| i32::try_from(s).ok())
        .filter(|s| *s != 0 && (-24..=24).contains(s))
        .ok_or("Give \"semitones\": a whole number from -24 to 24, not 0.")?;
    let one = number(args, "track")?;
    let tracks: Vec<usize> = match one {
        Some(_) => {
            let (number_of, ti) = track_number(song, args)?;
            if song.tracks[ti].instrument == Instrument::Drums {
                return Err(format!(
                    "Track {number_of} is a drum track, which has no pitch."
                ));
            }
            vec![ti]
        }
        None => (0..song.tracks.len())
            .filter(|&i| song.tracks[i].instrument != Instrument::Drums)
            .collect(),
    };
    let (from, to) = range(song, args, usize::MAX)?;
    // One part moved against the others doesn't move the song's key.
    let change_key = one.is_none();
    let mut changed = 0;
    for &ti in &tracks {
        changed += transpose_track(
            &mut song.tracks[ti],
            &song.master,
            (from, to),
            semis,
            change_key,
        )?;
    }
    if changed == 0 {
        return Err("There are no notes or chord names there to move.".into());
    }
    if change_key {
        for m in &mut song.master[from..=to] {
            m.key = moved_key(m.key, semis);
        }
    }
    let names: Vec<String> = tracks
        .iter()
        .map(|&i| format!("\"{}\"", song.tracks[i].name))
        .collect();
    Ok((
        format!(
            "Transposed bars {} to {} of {} {} half steps {}{}.",
            from + 1,
            to + 1,
            names.join(" and "),
            semis.abs(),
            if semis > 0 { "up" } else { "down" },
            if change_key {
                ", key signatures too"
            } else {
                "; the key signatures are as they were"
            }
        ),
        tracks,
    ))
}

// ------------------------------------------------------------------- new track

/// The instruments a track can be added for.
fn offered() -> impl Iterator<Item = Instrument> {
    InstrumentType::ALL
        .into_iter()
        .filter(|k| *k != InstrumentType::Drums)
        .flat_map(addtrack::groups)
        .flat_map(|g| g.1)
        .map(|entry| entry.0)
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

/// The notes of one beat of a new track, placed on its strings.
fn place_beat(track: &Track, names: &[&str]) -> Result<Vec<Note>, String> {
    let open = track.open_pitches();
    let frets = track.frets;
    let stringed = track.has_strings();
    let mut places: Vec<(u8, u8)> = vec![];
    let mut loose = vec![];
    for &name in names {
        let a = asked(name)
            .ok_or_else(|| format!("\"{name}\" isn't a note (write a pitch such as \"E2\")."))?;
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
            }
            None => loose.push(a.pitch.ok_or_else(|| {
                format!("\"{name}\": give a pitch, as this instrument has no frets.")
            })?),
        }
    }
    loose.sort_unstable_by(|a, b| b.cmp(a));
    let mut tries = 10_000;
    if names.len() > open.len()
        || !fingering(&open, frets, &loose, stringed, &mut places, &mut tries)
        || (stringed && !within_reach(&places))
    {
        return Err(format!(
            "{} can't be played together on this instrument.",
            names.join(" + ")
        ));
    }
    let mut notes: Vec<Note> = places.into_iter().map(|(s, f)| Note::new(s, f)).collect();
    notes.sort_by_key(|n| n.string);
    Ok(notes)
}

fn beat_of(track: &Track, spec: &Value) -> Result<Beat, String> {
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
    let mut beat = Beat::rest(dur);
    beat.dotted = spec["dotted"].as_bool().unwrap_or(false);
    if spec["triplet"].as_bool().unwrap_or(false) {
        beat.tuplet = 3;
    }
    let names: Vec<&str> = match &spec["notes"] {
        Value::Null => vec![],
        notes => notes
            .as_array()
            .and_then(|a| a.iter().map(Value::as_str).collect())
            .ok_or("\"notes\" is a list of pitches, such as [\"E2\"].")?,
    };
    beat.notes = place_beat(track, &names)?;
    Ok(beat)
}

/// Whether every run of triplet beats fills a whole number of its shortest value's pairs, as a
/// complete triplet does.
fn triplets_whole(beats: &[Beat]) -> bool {
    beats.split(|b| b.tuplet != 3).all(|run| {
        let total: u32 = run.iter().map(Beat::ticks).sum();
        run.iter()
            .map(|b| b.dur.ticks())
            .min()
            .is_none_or(|shortest| total.is_multiple_of(2 * shortest))
    })
}

fn add_track(song: &mut Song, args: &Value) -> Done {
    let wanted = args["instrument"].as_str().unwrap_or_default().trim();
    let instrument = offered()
        .find(|&i| {
            addtrack::default_name(i).eq_ignore_ascii_case(wanted)
                || i.name().eq_ignore_ascii_case(wanted)
        })
        .ok_or_else(|| {
            let all: Vec<&str> = offered().map(addtrack::default_name).collect();
            format!("\"instrument\" is one of: {}.", all.join(", "))
        })?;
    let name = args["name"]
        .as_str()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| addtrack::default_name(instrument));
    if name.chars().count() > 60 {
        return Err("The track's name is too long.".into());
    }
    let bars = song.bar_count();
    if bars.saturating_mul(song.tracks.len() + 1) > crate::limits::MAX_TRACK_BARS
        || song.tracks.len() >= 64
    {
        return Err("The score has no room for another track.".into());
    }
    let mut track = Track::of_instrument(instrument, name);
    track.short_name = addtrack::short_name(name);
    track.color = TRACK_COLORS[song.tracks.len() % TRACK_COLORS.len()];
    track.bars = (0..bars).map(|_| Bar::empty()).collect();

    let given = args["bars"]
        .as_array()
        .filter(|b| !b.is_empty() && b.len() <= bars)
        .ok_or_else(|| format!("Give \"bars\": from 1 to {bars} of them."))?;
    let mut seen = BTreeSet::new();
    let mut notes = 0;
    for entry in given {
        let bar = number(entry, "bar")?.ok_or("Every bar needs its number, \"bar\".")?;
        if bar > bars {
            return Err(format!("There is no bar {bar}: the score has {bars}."));
        }
        if !seen.insert(bar) {
            return Err(format!("Bar {bar} is given twice."));
        }
        let beats = entry["beats"]
            .as_array()
            .filter(|b| !b.is_empty() && b.len() <= MOST_BEATS)
            .ok_or_else(|| format!("Bar {bar} needs from 1 to {MOST_BEATS} \"beats\"."))?;
        let beats: Vec<Beat> = beats
            .iter()
            .map(|b| beat_of(&track, b))
            .collect::<Result<_, _>>()
            .map_err(|why| format!("Bar {bar}: {why}"))?;
        let master = &song.master[bar - 1];
        let total: u32 = beats.iter().map(Beat::ticks).sum();
        // A pickup bar may be short.
        let fits = total == master.ticks() || (master.pickup && total < master.ticks());
        if !fits {
            return Err(format!(
                "Bar {bar} is in {}/{}, but its beats are {} that.",
                master.num,
                master.den,
                if total > master.ticks() {
                    "longer than"
                } else {
                    "shorter than"
                }
            ));
        }
        if !triplets_whole(&beats) {
            return Err(format!("Bar {bar} has a triplet that isn't complete."));
        }
        notes += beats.iter().map(|b| b.notes.len()).sum::<usize>();
        track.bars[bar - 1] = Bar::new(beats);
    }
    if notes == 0 {
        return Err("The new track would have no notes.".into());
    }
    song.tracks.push(track);
    song.normalize();
    let ti = song.tracks.len() - 1;
    Ok((
        format!(
            "Added track {} \"{name}\" ({}), {notes} notes in {} bars.",
            ti + 1,
            instrument.name(),
            seen.len()
        ),
        vec![ti],
    ))
}

// ---------------------------------------------------------------------- saving

/// A beat's place (bar, voice, ticks from the bar's start) and what is there (pitches, chord name).
type Music = BTreeMap<(usize, usize, u32), (Vec<u8>, Option<String>)>;

/// What of a track must be in the saved file: each beat with notes or a chord name.
fn music(song: &Song, ti: usize) -> Music {
    let mut out = BTreeMap::new();
    let Some(track) = song.tracks.get(ti) else {
        return out;
    };
    for (bi, bar) in track.bars.iter().enumerate() {
        for v in 0..STORED_VOICES {
            let mut tick = 0;
            for beat in bar.voice(v) {
                if !beat.notes.is_empty() || beat.chord.is_some() {
                    let mut pitches: Vec<u8> = beat.notes.iter().map(|n| track.pitch(n)).collect();
                    pitches.sort_unstable();
                    out.insert((bi, v, tick), (pitches, beat.chord.clone()));
                }
                tick += beat.ticks();
            }
        }
    }
    out
}

/// Takes the first free name for a changed copy of `source`, and makes the empty file.
fn free_name(source: &Path) -> Result<PathBuf, String> {
    let stem = source
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Score".into());
    // A copy of a copy is numbered on, not "(edited) (edited)".
    let stem = match stem.rfind(" (edited") {
        Some(at) if stem.ends_with(')') => stem[..at].to_string(),
        _ => stem,
    };
    for n in 1..=MOST_COPIES {
        let name = if n == 1 {
            format!("{stem} (edited).gp")
        } else {
            format!("{stem} (edited {n}).gp")
        };
        let path = source.with_file_name(name);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(_) => return Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => {
                return Err(format!(
                    "The new file couldn't be made: {e}. Nothing was saved."
                ));
            }
        }
    }
    Err("There are too many edited copies beside that file. Nothing was saved.".into())
}

/// Saves the changed song beside `source`, then reads it back: a file that doesn't hold the
/// changed tracks as they were meant is removed again.
fn save_copy(song: &Song, source: &Path, changed: &[usize]) -> Result<PathBuf, String> {
    let path = free_name(source)?;
    let checked = crate::fileio::save_song(song, &path)
        .and_then(|()| crate::fileio::load_song(&path))
        .map_err(|e| format!("The new file couldn't be saved: {e}. Nothing was saved."))
        .and_then(|back| {
            let same = back.bar_count() == song.bar_count()
                && back.tracks.len() == song.tracks.len()
                && changed
                    .iter()
                    .all(|&ti| music(&back, ti) == music(song, ti));
            if same {
                Ok(())
            } else {
                Err("The saved file didn't read back as meant, so it was removed.".to_string())
            }
        });
    match checked {
        Ok(()) => Ok(path),
        Err(why) => {
            let _ = std::fs::remove_file(&path);
            Err(why)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The demo song, changed by `with`, saved in a folder of its own.
    fn saved(name: &str, with: impl FnOnce(&mut Song)) -> (PathBuf, String) {
        let mut song = Song::demo();
        with(&mut song);
        let folder =
            std::env::temp_dir().join(format!("adua-mcp-write-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("Song.gp");
        crate::fileio::export_song(&song, &path).unwrap();
        let path_text = path.to_string_lossy().into_owned();
        (folder, path_text)
    }

    fn files(folder: &Path) -> Vec<String> {
        let mut out: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        out.sort();
        out
    }

    fn pitches(song: &Song, ti: usize) -> Vec<u8> {
        music(song, ti).into_values().flat_map(|m| m.0).collect()
    }

    #[test]
    fn chords_are_set_in_a_copy_and_the_original_stays() {
        let (folder, path) = saved("chords", |_| {});
        let original = std::fs::read(&path).unwrap();
        let args = json!({ "path": path, "chords": [{ "bar": 5, "name": "Am7" }] });
        let said = call("set_chords", &args).unwrap();
        assert!(said.contains("G is now Am7"), "{said}");
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert_eq!(files(&folder), ["Song (edited).gp", "Song.gp"]);
        let copy = folder.join("Song (edited).gp");
        let back = crate::fileio::load_song(&copy).unwrap();
        assert_eq!(
            back.tracks[0].bars[4].beats[0].chord.as_deref(),
            Some("Am7")
        );
        // A copy of the copy is numbered on.
        let args = json!({ "path": copy, "chords": [{ "bar": 5, "name": "" }] });
        call("set_chords", &args).unwrap();
        assert!(folder.join("Song (edited 2).gp").exists());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn transposing_moves_notes_chords_and_key() {
        let (folder, path) = saved("transpose", |_| {});
        let before = crate::fileio::load_song(Path::new(&path)).unwrap();
        let said = call("transpose", &json!({ "path": path, "semitones": 2 })).unwrap();
        assert!(
            said.contains("2 half steps up, key signatures too"),
            "{said}"
        );
        let back = crate::fileio::load_song(&folder.join("Song (edited).gp")).unwrap();
        for ti in 0..2 {
            let mut want: Vec<u8> = pitches(&before, ti).iter().map(|p| p + 2).collect();
            let mut got = pitches(&back, ti);
            want.sort_unstable();
            got.sort_unstable();
            assert_eq!(got, want);
        }
        assert_eq!(back.tracks[0].bars[4].beats[0].chord.as_deref(), Some("A"));
        assert_eq!((before.master[0].key, back.master[0].key), (1, 3));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_note_that_would_not_fit_refuses_the_whole_change() {
        let (folder, path) = saved("range", |_| {});
        let why = call("transpose", &json!({ "path": path, "semitones": -12 })).unwrap_err();
        assert!(why.contains("can't be played 12 half steps lower"), "{why}");
        assert!(why.contains("Nothing was saved"), "{why}");
        assert_eq!(files(&folder), ["Song.gp"]);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_tie_over_the_edge_of_the_range_is_refused() {
        let (folder, path) = saved("tie", |song| {
            let mut first = Beat::rest(Dur::Whole);
            first.notes = vec![Note::new(2, 2)];
            let mut second = first.clone();
            second.notes[0].tie = true;
            song.tracks[0].bars[0] = Bar::new(vec![first]);
            song.tracks[0].bars[1] = Bar::new(vec![second]);
        });
        let args = json!({ "path": path, "semitones": 2, "track": 1, "from": 2, "to": 2 });
        let why = call("transpose", &args).unwrap_err();
        assert!(why.contains("tied note in bar 2"), "{why}");
        let args = json!({ "path": path, "semitones": 2, "track": 1, "from": 1, "to": 2 });
        call("transpose", &args).unwrap();
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_bass_line_is_added_as_a_new_track() {
        let (folder, path) = saved("add", |_| {});
        let quarter = |note: &str| json!({ "length": 4, "notes": [note] });
        let args = json!({ "path": path, "instrument": "Electric Bass", "name": "Walking Bass",
            "bars": [{ "bar": 5, "beats": [quarter("G1"), quarter("B1"), quarter("D2(3:5)"),
                { "length": 8, "triplet": true, "notes": ["3:2"] },
                { "length": 8, "triplet": true }, { "length": 8, "triplet": true }] }] });
        let said = call("add_track", &args).unwrap();
        assert!(said.contains("Added track 3 \"Walking Bass\""), "{said}");
        let back = crate::fileio::load_song(&folder.join("Song (edited).gp")).unwrap();
        assert_eq!(back.tracks.len(), 3);
        assert_eq!(pitches(&back, 2), [31, 35, 38, 35]);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn wrong_changes_are_refused_and_save_nothing() {
        let (folder, path) = saved("wrong", |_| {});
        let bass = |beats: Value| {
            (
                "add_track",
                json!({ "path": path, "instrument": "Electric Bass",
                    "bars": [{ "bar": 1, "beats": beats }] }),
            )
        };
        let chord = |c: Value| ("set_chords", json!({ "path": path, "chords": [c] }));
        for ((name, args), says) in [
            (
                chord(json!({ "bar": 1, "name": "Dog" })),
                "isn't a chord name",
            ),
            (chord(json!({ "bar": 99, "name": "C" })), "no bar 99"),
            (
                chord(json!({ "bar": 1, "beat": 40, "name": "C" })),
                "no beat 40",
            ),
            (
                bass(json!([{ "length": 2, "notes": ["G1"] }])),
                "shorter than",
            ),
            (
                bass(json!([{ "length": 1 }, { "length": 4 }])),
                "longer than",
            ),
            (
                bass(json!([{ "length": 1, "notes": ["C0"] }])),
                "can't be played",
            ),
            (
                bass(json!([{ "length": 1, "notes": ["1:0", "1:2"] }])),
                "string 1",
            ),
            (
                bass(json!([{ "length": 1, "notes": ["4:1", "3:12"] }])),
                "can't be played",
            ),
            (
                bass(json!([{ "length": 1, "notes": ["C2(4:1)"] }])),
                "another pitch",
            ),
            (bass(json!([{ "length": 1 }])), "no notes"),
            (
                ("transpose", json!({ "path": path, "semitones": 0 })),
                "not 0",
            ),
        ] {
            let why = call(name, &args).unwrap_err();
            assert!(why.contains(says), "{why}");
        }
        assert_eq!(files(&folder), ["Song.gp"]);
        let _ = std::fs::remove_dir_all(folder);
    }
}
