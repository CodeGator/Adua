//! The MCP server's tools that change a score. Each does one narrow thing to a copy in memory,
//! refuses anything that would not be right as music, and saves the result as a new `.gp` file
//! beside the original, which is never written. Nothing is half done: a refusal leaves no file.

use super::chart;
use super::notes::{beat_of, mark_words, tuplets_whole};
use super::score::{load, note_text, number, range, track_number};
use crate::app::addtrack;
use crate::chart::{is_chart_path, transpose_chord};
use crate::chordname::split_chord;
use crate::model::*;
use crate::num;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const NAMES: [&str; 5] = [
    "set_chords",
    "transpose",
    "add_track",
    "write_bars",
    chart::NAME,
];

/// The most chord names one call sets.
const MOST_CHORDS: usize = 256;
/// The most beats one bar of a new track is given.
const MOST_BEATS: usize = 64;
/// The most notes of copies made of one file.
const MOST_COPIES: u32 = 999;

/// Whether there is a tool of this name.
pub fn has(name: &str) -> bool {
    NAMES.contains(&name)
}

/// The tools, as `tools/list` describes them.
pub fn list() -> Vec<Value> {
    let path = json!({ "type": "string", "description":
        "Full path of the score file to start from, which is not changed; or \"open\" to change the \
         score showing in Adua, which the person is asked to apply." });
    let bar = json!({ "type": "integer", "minimum": 1, "description": "Bar, counted from 1." });
    let tool = |name: &str, title: &str, description: &str, properties: Value, required: Value| {
        json!({
            "name": name,
            "title": title,
            "description": format!(
                "{description} Saves a new .gp file beside the original, which is left as it is; \
                 give that new path to change it further. With \"open\" no file is saved: Adua \
                 shows the change and makes it in the open score if the person agrees."
            ),
            "inputSchema": { "type": "object", "properties": properties, "required": required },
            "annotations": {
                "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false,
            },
        })
    };
    let instruments: Vec<&str> = offered().map(addtrack::default_name).collect();
    let note_help = format!(
        "Sounding pitches such as \"E2\" or \"F#3\" (middle C is C4); on a stringed instrument \
         also \"string:fret\"; on drums, names such as \"Kick\", \"Snare\", \"Hi-Hat (closed)\". \
         Marks may follow, as read_bars writes them: \"E2 palm mute accent\". The marks: {}. \
         None for a rest.",
        mark_words()
    );
    let bars = json!({ "type": "array", "items": { "type": "object", "properties": {
        "bar": bar,
        "beats": { "type": "array", "items": { "type": "object", "properties": {
            "length": { "type": "integer", "enum": [1, 2, 4, 8, 16, 32, 64],
                "description": "1 whole, 4 quarter, 8 eighth and so on." },
            "dotted": { "type": "boolean" },
            "double_dotted": { "type": "boolean" },
            "tuplet": { "type": "integer", "enum": [3, 5, 6],
                "description": "3 for a beat of a triplet." },
            "notes": { "type": "array", "items": { "type": "string" },
                "description": note_help },
        }, "required": ["length"] } },
    }, "required": ["bar", "beats"] } });
    let mut tools = vec![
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
             whole song. Refused if any note would not fit on its instrument. A chord chart \
             (.gcx) is moved as a whole, into a new .gcx file.",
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
                "bars": bars,
            }),
            json!(["path", "instrument", "bars"]),
        ),
        tool(
            "write_bars",
            "Write bars",
            "Replaces the notes and rhythm of bars of a track that is there already; read them \
             first with read_bars. Give every beat of each bar, with the marks the notes are to \
             keep. Chord names, lyrics and text stay where they are in time, so a beat must still \
             start there.",
            json!({
                "path": path,
                "track": { "type": "integer", "minimum": 1, "description": "Track number (default 1)." },
                "bars": bars,
            }),
            json!(["path", "bars"]),
        ),
    ];
    tools.push(chart::tool());
    tools
}

/// Runs a tool on a file: what it did and where the new file is, or why nothing was saved.
pub fn call(name: &str, args: &Value) -> Result<String, String> {
    let for_chart = args["path"]
        .as_str()
        .is_some_and(|p| is_chart_path(Path::new(p)));
    if name == chart::NAME || (name == "transpose" && for_chart) {
        return chart::call(name, args);
    }
    let mut song = load(args)?;
    let (done, changed) =
        change(&mut song, name, args).map_err(|why| format!("{why} Nothing was saved."))?;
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

/// Makes one tool's change to a song in memory. A refusal can leave the song half changed, so it
/// is given a copy.
pub fn change(song: &mut Song, name: &str, args: &Value) -> Done {
    match name {
        "set_chords" => set_chords(song, args),
        "transpose" => transpose(song, args),
        "add_track" => add_track(song, args),
        "write_bars" => write_bars(song, args),
        _ => Err(format!("Unknown tool: {name}")),
    }
}

// ------------------------------------------------------------------ chord names

/// Whether a name reads as a chord: a root, and nothing after it but what chord names are made of.
pub(super) fn is_chord(name: &str) -> bool {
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

/// The notes joined to another that isn't there: a tie that doesn't follow the same note, and a
/// hammer-on or slide with no note next on its string. Each is (bar, voice, beat, string).
fn broken_links(track: &Track) -> BTreeSet<(usize, usize, usize, u8)> {
    let mut broken = BTreeSet::new();
    for v in 0..STORED_VOICES {
        let mut before: Vec<(u8, u8)> = vec![];
        let mut onward: Vec<(usize, usize, usize, u8)> = vec![];
        for (bi, bar) in track.bars.iter().enumerate() {
            for (j, beat) in bar.voice(v).iter().enumerate() {
                broken.extend(
                    onward
                        .drain(..)
                        .filter(|from| !beat.notes.iter().any(|n| n.string == from.3)),
                );
                for n in &beat.notes {
                    if n.tie && !before.contains(&(n.string, n.fret)) {
                        broken.insert((bi, v, j, n.string));
                    }
                    if n.hammer || n.slide {
                        onward.push((bi, v, j, n.string));
                    }
                }
                before = beat.notes.iter().map(|n| (n.string, n.fret)).collect();
            }
        }
        broken.extend(onward);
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
    let broken_before = broken_links(track);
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
    if let Some((bi, ..)) = broken_links(track).difference(&broken_before).next() {
        return Err(format!(
            "A tie, hammer-on or slide in bar {} of \"{name}\" would no longer join two notes. \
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

// ------------------------------------------------------------------ whole bars

/// The instruments a track can be added for.
fn offered() -> impl Iterator<Item = Instrument> {
    InstrumentType::ALL
        .into_iter()
        .flat_map(addtrack::groups)
        .flat_map(|g| g.1)
        .map(|entry| entry.0)
}

/// The beats of one bar as asked for, checked against the bar's length. `old` is what the bar
/// holds now.
fn bar_of(
    track: &Track,
    master: &MasterBar,
    bar: usize,
    entry: &Value,
    old: &[Beat],
) -> Result<Vec<Beat>, String> {
    let specs = entry["beats"]
        .as_array()
        .filter(|b| !b.is_empty() && b.len() <= MOST_BEATS)
        .ok_or_else(|| format!("Bar {bar} needs from 1 to {MOST_BEATS} \"beats\"."))?;
    let mut beats: Vec<Beat> = vec![];
    let mut total = 0;
    for spec in specs {
        let beat = beat_of(track, spec, old, total).map_err(|why| format!("Bar {bar}: {why}"))?;
        total += beat.ticks();
        beats.push(beat);
    }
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
    if !tuplets_whole(&beats) {
        return Err(format!("Bar {bar} has a tuplet that isn't complete."));
    }
    Ok(beats)
}

/// The bars given, each with its number, none twice.
fn given_bars(args: &Value, bars: usize) -> Result<Vec<(usize, &Value)>, String> {
    let given = args["bars"]
        .as_array()
        .filter(|b| !b.is_empty() && b.len() <= bars)
        .ok_or_else(|| format!("Give \"bars\": from 1 to {bars} of them."))?;
    let mut seen = BTreeSet::new();
    let mut out = vec![];
    for entry in given {
        let bar = number(entry, "bar")?.ok_or("Every bar needs its number, \"bar\".")?;
        if bar > bars {
            return Err(format!("There is no bar {bar}: the score has {bars}."));
        }
        if !seen.insert(bar) {
            return Err(format!("Bar {bar} is given twice."));
        }
        out.push((bar, entry));
    }
    Ok(out)
}

/// The first thing written over a beat of `old` that the new beats have no place for.
fn left_out(old: &[Beat], new: &[Beat]) -> Option<(usize, &'static str)> {
    let mut starts = BTreeSet::new();
    let mut tick = 0;
    for beat in new {
        starts.insert(tick);
        tick += beat.ticks();
    }
    let mut tick = 0;
    for (j, beat) in old.iter().enumerate() {
        let what = if beat.chord.is_some() {
            Some("a chord name")
        } else if beat.lyric.is_some() {
            Some("a word of the lyrics")
        } else if beat.text.is_some() {
            Some("text")
        } else if beat.fx.mix.is_some() {
            Some("a change of volume or effects")
        } else {
            None
        };
        if let Some(what) = what.filter(|_| !starts.contains(&tick)) {
            return Some((j + 1, what));
        }
        tick += beat.ticks();
    }
    None
}

fn write_bars(song: &mut Song, args: &Value) -> Done {
    let (number_of, ti) = track_number(song, args)?;
    let track = &song.tracks[ti];
    let given = given_bars(args, song.bar_count())?;
    let mut written = vec![];
    for (bar, entry) in given {
        let target = &track.bars[bar - 1];
        if target.simile != Simile::None {
            return Err(format!(
                "Bar {bar} is a repeat sign, so it has no beats of its own."
            ));
        }
        if (1..STORED_VOICES).any(|v| target.voice_used(v)) {
            return Err(format!(
                "Bar {bar} has a second voice, which this tool can't rewrite."
            ));
        }
        let beats = bar_of(track, &song.master[bar - 1], bar, entry, &target.beats)?;
        if let Some((beat, what)) = left_out(&target.beats, &beats) {
            return Err(format!(
                "Bar {bar} has {what} on beat {beat}, so a beat must still start there."
            ));
        }
        written.push((bar, beats));
    }

    let before = broken_links(track);
    let track = &mut song.tracks[ti];
    let mut notes = 0;
    let mut bars = vec![];
    for (bar, beats) in written {
        notes += beats.iter().map(|b| b.notes.len()).sum::<usize>();
        track.bars[bar - 1].beats = beats;
        bars.push(bar);
    }
    if let Some((bi, ..)) = broken_links(track).difference(&before).next() {
        return Err(format!(
            "A tie, hammer-on or slide in bar {} would not join two notes: the note it leads from \
             or to isn't there on the same string. Write both as string:fret to say which.",
            bi + 1
        ));
    }
    let listed: Vec<String> = bars.iter().map(usize::to_string).collect();
    let mut done = format!(
        "Rewrote bar {} of track {number_of} \"{}\": {notes} notes.",
        listed.join(", "),
        track.name
    );
    let repeats: Vec<String> = (0..track.bars.len())
        .filter(|&k| {
            track.bars[k].simile != Simile::None && bars.contains(&(source_of(track, k) + 1))
        })
        .map(|k| (k + 1).to_string())
        .collect();
    if !repeats.is_empty() {
        done.push_str(&format!(
            " Bar {} repeats one of them with a sign, so it plays the new notes too.",
            repeats.join(", ")
        ));
    }
    Ok((done, vec![ti]))
}

// ------------------------------------------------------------------- new track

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

    let mut notes = 0;
    let mut filled = 0;
    for (bar, entry) in given_bars(args, bars)? {
        let beats = bar_of(&track, &song.master[bar - 1], bar, entry, &[])?;
        notes += beats.iter().map(|b| b.notes.len()).sum::<usize>();
        filled += 1;
        track.bars[bar - 1] = Bar::new(beats);
    }
    if let Some((bi, ..)) = broken_links(&track).first() {
        return Err(format!(
            "A tie, hammer-on or slide in bar {} doesn't join two notes on one string. Write both \
             as string:fret to say which.",
            bi + 1
        ));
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
            filled
        ),
        vec![ti],
    ))
}

// ---------------------------------------------------------------------- saving

/// A beat's place (bar, voice, ticks from the bar's start) and what is there: each note's pitch
/// and how it is written out, and the chord name.
type Music = BTreeMap<(usize, usize, u32), (Vec<(u8, String)>, Option<String>)>;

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
                    let mut notes: Vec<(u8, String)> = beat
                        .notes
                        .iter()
                        .map(|n| (track.pitch(n), note_text(track, n, false)))
                        .collect();
                    notes.sort_unstable();
                    out.insert((bi, v, tick), (notes, beat.chord.clone()));
                }
                tick += beat.ticks();
            }
        }
    }
    out
}

/// Takes the first free name for a changed copy of `source`, and makes the empty file.
pub(super) fn free_name(source: &Path, extension: &str) -> Result<PathBuf, String> {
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
            format!("{stem} (edited).{extension}")
        } else {
            format!("{stem} (edited {n}).{extension}")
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
    let path = free_name(source, "gp")?;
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
        music(song, ti)
            .into_values()
            .flat_map(|m| m.0)
            .map(|n| n.0)
            .collect()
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
        assert!(why.contains("in bar 2"), "{why}");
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

    /// A whole bar of quarters, each with one note as written.
    fn quarters(bar: usize, notes: [&str; 4]) -> Value {
        let beats: Vec<Value> = notes
            .iter()
            .map(|n| json!({ "length": 4, "notes": [n] }))
            .collect();
        json!({ "bar": bar, "beats": beats })
    }

    #[test]
    fn bars_are_rewritten_and_keep_what_is_written_over_them() {
        let (folder, path) = saved("rewrite", |song| {
            let mut first = Beat::rest(Dur::Half);
            first.notes = vec![Note::new(2, 2)];
            first.notes[0].grace = Some(0);
            first.chord = Some("Am".into());
            first.dynamic = Dynamic::Ff;
            let mut second = Beat::rest(Dur::Half);
            second.notes = vec![Note::new(2, 4)];
            second.lyric = Some("walk".into());
            song.tracks[0].bars[0] = Bar::new(vec![first, second]);
        });
        let args = json!({ "path": path, "bars": [quarters(1,
            ["A3(3:2) accent", "3:4 hammer-on/pull-off", "3:5", "C4 let ring"])] });
        let said = call("write_bars", &args).unwrap();
        assert!(said.contains("Rewrote bar 1 of track 1"), "{said}");
        let back = crate::fileio::load_song(&folder.join("Song (edited).gp")).unwrap();
        let beats = &back.tracks[0].bars[0].beats;
        // The note that stayed put kept its grace note; the marks are as given.
        assert_eq!(beats[0].notes[0].grace, Some(0));
        assert!(beats[0].notes[0].accent && beats[1].notes[0].hammer);
        assert!(beats[3].notes[0].let_ring);
        assert_eq!(beats[0].chord.as_deref(), Some("Am"));
        assert_eq!(beats[2].lyric.as_deref(), Some("walk"));
        // A beat takes the loudness the bar had at that point.
        let loud: Vec<Dynamic> = beats.iter().map(|b| b.dynamic).collect();
        assert_eq!(loud, [Dynamic::Ff, Dynamic::Ff, Dynamic::Mf, Dynamic::Mf]);

        let one = json!({ "length": 1, "notes": ["3:2"] });
        for (bars, says) in [
            (
                json!([{ "bar": 1, "beats": [one] }]),
                "a word of the lyrics on beat 2",
            ),
            (
                json!([quarters(2, ["3:2", "3:4", "3:5 slide", "2:5"])]),
                "would not join",
            ),
            (
                json!([quarters(2, ["3:2", "3:4", "3:5", "3:7 tie"])]),
                "would not join",
            ),
            (
                json!([quarters(2, ["3:1 harmonic", "3:4", "3:5", "3:7"])]),
                "no natural harmonic at fret 1",
            ),
        ] {
            let why = call("write_bars", &json!({ "path": path, "bars": bars })).unwrap_err();
            assert!(why.contains(says), "{why}");
        }
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_drum_track_is_added_and_rewritten() {
        let (folder, path) = saved("drums", |_| {});
        let beat = |notes: Value| json!({ "length": 4, "notes": notes });
        let groove = json!([{ "bar": 1, "beats": [
            beat(json!(["Kick", "Hi-Hat (closed)"])),
            beat(json!(["Snare accent", "Hi-Hat (closed)"])),
            beat(json!(["Kick (hit)", "Hi-Hat (open)"])),
            beat(json!(["Snare (side stick) ghost", "Crash"])),
        ] }]);
        let args = json!({ "path": path, "instrument": "Drums", "bars": groove });
        call("add_track", &args).unwrap();
        let copy = folder.join("Song (edited).gp");
        let back = crate::fileio::load_song(&copy).unwrap();
        assert_eq!(back.tracks[2].instrument, Instrument::Drums);
        let mut struck = pitches(&back, 2);
        struck.sort_unstable();
        assert_eq!(struck, [36, 36, 37, 38, 42, 42, 46, 49]);

        let args = json!({ "path": copy, "track": 3, "bars": [{ "bar": 1,
            "beats": [{ "length": 1, "notes": ["Kick", "Ride (bell)"] }] }] });
        call("write_bars", &args).unwrap();
        let back = crate::fileio::load_song(&folder.join("Song (edited 2).gp")).unwrap();
        let mut struck = pitches(&back, 2);
        struck.sort_unstable();
        assert_eq!(struck, [36, 53]);
        for (notes, says) in [
            (json!(["Cowbell"]), "isn't a drum sound"),
            (json!(["Kick", "Kick"]), "twice"),
            (json!(["Kick palm mute"]), "isn't something a drum note"),
        ] {
            let args = json!({ "path": copy, "track": 3,
                "bars": [{ "bar": 1, "beats": [{ "length": 1, "notes": notes }] }] });
            let why = call("write_bars", &args).unwrap_err();
            assert!(why.contains(says), "{why}");
        }
        let _ = std::fs::remove_dir_all(folder);
    }
}
