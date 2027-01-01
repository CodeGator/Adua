//! The MCP server's tools: a score's outline, its bars written out note by note, and what Adua
//! works out from the notes. They open a file, read it and answer in words; none changes it.

use crate::app::{aifacts, aitext, popups};
use crate::chart::transpose_chord;
use crate::model::*;
use crate::num;
use crate::{drums, keyfit};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

/// The most bars one `read_bars` answers with.
const MOST_BARS: usize = 32;
/// How many it gives when not told where to stop.
const USUAL_BARS: usize = 8;

const NAMES: [&str; 3] = ["score_overview", "read_bars", "analyse"];

/// Whether there is a tool of this name.
pub fn has(name: &str) -> bool {
    NAMES.contains(&name)
}

/// The tools, as `tools/list` describes them.
pub fn list() -> Value {
    let path = json!({ "type": "string", "description":
        "Full path of the score file (.gp, .gpx, .gp3, .gp4, .gp5, .musicxml, .mxl, .mid, .ptb, .tef or text tab)." });
    let track = json!({ "type": "integer", "minimum": 1, "description":
        "The track's number as score_overview lists it (default 1)." });
    let from =
        json!({ "type": "integer", "minimum": 1, "description": "First bar, counted from 1." });
    let to = json!({ "type": "integer", "minimum": 1, "description": "Last bar, included." });
    let tool = |name: &str, title: &str, description: &str, properties: Value| {
        json!({
            "name": name,
            "title": title,
            "description": description,
            "inputSchema": { "type": "object", "properties": properties, "required": ["path"] },
            "annotations": { "readOnlyHint": true, "openWorldHint": false },
        })
    };
    json!([
        tool(
            "score_overview",
            "Score overview",
            "A score's title, length, tempo, time and key signatures, sections, repeats, tracks (with tuning and capo) and what an older .gp5 file would lose. Start here.",
            json!({ "path": path }),
        ),
        tool(
            "read_bars",
            "Read bars",
            &format!(
                "The notes of one track, beat by beat with their lengths. At most {MOST_BARS} bars a call; without \"to\", {USUAL_BARS} bars."
            ),
            json!({ "path": path, "track": track, "from": from, "to": to }),
        ),
        tool(
            "analyse",
            "Analyse a track",
            "What Adua works out from one track's notes: notes used, the scales that fit, chords spelled in the bars given by \"from\" and \"to\", and on a guitar with chord names the capo frets with the easiest shapes.",
            json!({ "path": path, "track": track, "from": from, "to": to }),
        ),
    ])
}

/// Runs a tool: its answer, or why there is none.
pub fn call(name: &str, args: &Value) -> Result<String, String> {
    let song = load(args)?;
    match name {
        "score_overview" => Ok(overview(&song)),
        "read_bars" => read_bars(&song, args),
        "analyse" => analyse(&song, args),
        _ => Err(format!("Unknown tool: {name}")),
    }
}

pub(super) fn load(args: &Value) -> Result<Song, String> {
    let path = args["path"]
        .as_str()
        .filter(|p| !p.trim().is_empty())
        .ok_or("Give \"path\": the full path of a score file.")?;
    let path = Path::new(path);
    // Before anything touches the file: opening a network path signs in to that computer.
    if crate::setlist::network_host(path).is_some() {
        return Err(
            "Adua's server doesn't open files on network or device paths. Copy the file to this computer first."
                .into(),
        );
    }
    if !path.is_absolute() {
        return Err("Give the file's full path, not a relative one.".into());
    }
    crate::fileio::load_song(path).map_err(|e| e.to_string())
}

/// A whole number from 1 up among the arguments, if it was given.
pub(super) fn number(args: &Value, name: &str) -> Result<Option<usize>, String> {
    let value = &args[name];
    if value.is_null() {
        return Ok(None);
    }
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|s| s.trim().parse().ok()))
        .and_then(|n| usize::try_from(n).ok())
        .filter(|&n| n >= 1)
        .map(Some)
        .ok_or_else(|| format!("\"{name}\" must be a whole number, 1 or more."))
}

/// The track asked for (the first when none is): its number and its place.
pub(super) fn track_number(song: &Song, args: &Value) -> Result<(usize, usize), String> {
    let n = number(args, "track")?.unwrap_or(1);
    if n > song.tracks.len() {
        return Err(format!(
            "There is no track {n}: the score has {}.",
            song.tracks.len()
        ));
    }
    Ok((n, n - 1))
}

/// The track asked for, with its number.
fn track<'a>(song: &'a Song, args: &Value) -> Result<(usize, &'a Track), String> {
    track_number(song, args).map(|(n, i)| (n, &song.tracks[i]))
}

/// The bars asked for, counted from 0, both included.
pub(super) fn range(song: &Song, args: &Value, usual: usize) -> Result<(usize, usize), String> {
    let bars = song.bar_count();
    let from = number(args, "from")?.unwrap_or(1);
    if from > bars {
        return Err(format!("There is no bar {from}: the score has {bars}."));
    }
    let to = number(args, "to")?.unwrap_or_else(|| from.saturating_add(usual - 1));
    if to < from {
        return Err("\"to\" is before \"from\".".into());
    }
    Ok((from - 1, to.min(bars) - 1))
}

/// A note's name and octave (middle C is C4), spelled with flats in a flat key.
fn pitch_text(midi: u8, flats: bool) -> String {
    format!("{}{}", pitch_name(midi, flats), i32::from(midi) / 12 - 1)
}

fn overview(song: &Song) -> String {
    let mut out = format!("Title: {}\n", song.title);
    if !song.artist.is_empty() {
        out.push_str(&format!("Artist: {}\n", song.artist));
    }
    let first = &song.master[0];
    out.push_str(&format!(
        "{} bars. Tempo {} quarter notes a minute. Starts in {}/{}, key signature {}.\n",
        song.bar_count(),
        song.tempo,
        first.num,
        first.den,
        popups::key_label(first.key, first.key_minor)
    ));
    out.push_str(&format!("{}\n", aitext::outline(song)));

    let mut changes = vec![];
    let mut repeats = vec![];
    for (i, m) in song.master.iter().enumerate() {
        let bar = i + 1;
        if let Some(before) = i.checked_sub(1).map(|p| &song.master[p]) {
            if (m.num, m.den) != (before.num, before.den) {
                changes.push(format!("bar {bar}: {}/{}", m.num, m.den));
            }
            if (m.key, m.key_minor) != (before.key, before.key_minor) {
                changes.push(format!(
                    "bar {bar}: key {}",
                    popups::key_label(m.key, m.key_minor)
                ));
            }
        }
        if let Some(tempo) = m.tempo {
            changes.push(format!("bar {bar}: tempo {tempo}"));
        }
        if m.repeat_open {
            repeats.push(format!("bar {bar} starts a repeat"));
        }
        if m.repeat_close > 0 {
            repeats.push(format!(
                "bar {bar} ends one (played {} times)",
                m.repeat_close
            ));
        }
        if m.endings != 0 {
            let passes: Vec<String> = (0..8)
                .filter(|b| m.endings & (1 << b) != 0)
                .map(|b| (b + 1).to_string())
                .collect();
            repeats.push(format!("bar {bar} is ending {}", passes.join(" and ")));
        }
    }
    if !changes.is_empty() {
        out.push_str(&format!("Changes: {}.\n", changes.join("; ")));
    }
    if !repeats.is_empty() {
        out.push_str(&format!("Repeats: {}.\n", repeats.join("; ")));
    }

    out.push_str("\nTracks:\n");
    for (i, t) in song.tracks.iter().enumerate() {
        out.push_str(&format!(
            "{}. \"{}\": {}",
            i + 1,
            t.name,
            t.instrument.name()
        ));
        if t.has_strings() {
            let open: Vec<String> = t.tuning.iter().map(|&m| pitch_text(m, false)).collect();
            out.push_str(&format!(
                ", {} strings, tuning {} (string 1 first), {} frets",
                t.strings(),
                open.join(" "),
                t.frets
            ));
            if t.capo > 0 {
                out.push_str(&format!(", capo {}", t.capo));
            }
        }
        out.push('\n');
    }
    let losses = crate::fileio::gp5_losses(song);
    if !losses.is_empty() {
        out.push_str(&format!(
            "\nSaved for Guitar Pro 5 (.gp5), it would lose: {}.\n",
            losses.join(", ")
        ));
    }
    out.trim_end().to_string()
}

/// A note value as a number: 4 is a quarter note.
fn value_number(dur: Dur) -> u32 {
    Dur::Whole.ticks() / dur.ticks()
}

/// One note as `read_bars` writes it.
fn note_text(track: &Track, n: &Note, flats: bool) -> String {
    let pitch = track.pitch(n);
    let mut out = if track.instrument == Instrument::Drums {
        drums::drum_name(pitch).to_string()
    } else if track.has_strings() {
        format!("{}({}:{})", pitch_text(pitch, flats), n.string + 1, n.fret)
    } else {
        pitch_text(pitch, flats)
    };
    let mut mark = |on: bool, word: &str| {
        if on {
            out.push(' ');
            out.push_str(word);
        }
    };
    mark(n.tie, "tie");
    mark(n.dead, "dead");
    mark(n.ghost, "ghost");
    mark(n.hammer, "hammer-on/pull-off");
    mark(n.slide, "slide");
    mark(n.slide_in, "slide-in");
    mark(n.slide_out, "slide-out");
    mark(n.bend > 0, &format!("bend {} quarter tones", n.bend));
    mark(n.vibrato, "vibrato");
    mark(n.wide_vibrato, "wide vibrato");
    mark(n.palm_mute, "palm mute");
    mark(n.let_ring, "let ring");
    mark(n.harmonic, "harmonic");
    mark(n.pinch_harmonic, "pinch harmonic");
    mark(n.accent || n.heavy_accent, "accent");
    mark(n.staccato, "staccato");
    mark(n.trill > 0, "trill");
    out
}

/// One beat: its length, then its notes.
fn beat_text(track: &Track, beat: &Beat, flats: bool) -> String {
    let mut out = value_number(beat.dur).to_string();
    if beat.double_dot {
        out.push_str("..");
    } else if beat.dotted {
        out.push('.');
    }
    if beat.tuplet > 0 {
        out.push_str(&format!("t{}", beat.tuplet));
    }
    if let Some(chord) = &beat.chord {
        out.push_str(&format!(" [{chord}]"));
    }
    if beat.notes.is_empty() {
        out.push_str(" rest");
    } else {
        let mut notes: Vec<&Note> = beat.notes.iter().collect();
        notes.sort_by_key(|n| n.string);
        let notes: Vec<String> = notes.iter().map(|n| note_text(track, n, flats)).collect();
        out.push(' ');
        out.push_str(&notes.join(" + "));
    }
    if let Some(text) = &beat.text {
        out.push_str(&format!(" text \"{text}\""));
    }
    if let Some(lyric) = &beat.lyric {
        out.push_str(&format!(" lyric \"{lyric}\""));
    }
    out
}

fn read_bars(song: &Song, args: &Value) -> Result<String, String> {
    let (number, track) = track(song, args)?;
    let (from, to) = range(song, args, USUAL_BARS)?;
    let last = to.min(from + MOST_BARS - 1);
    let mut out = format!(
        "Track {number} \"{}\", bars {} to {} of {}.\n\
         Each beat is a length, then its notes; beats are separated by \"|\". Lengths: 1 whole, \
         2 half, 4 quarter, 8 eighth and so on; \".\" dotted; \"t3\" in a triplet. ",
        track.name,
        from + 1,
        last + 1,
        song.bar_count()
    );
    if track.instrument == Instrument::Drums {
        out.push_str("Notes are the drums struck.\n");
    } else if track.has_strings() {
        out.push_str(
            "A note is its sounding pitch (string:fret); string 1 is the highest, and frets \
             count from the capo.\n",
        );
    } else {
        out.push_str("A note is its sounding pitch.\n");
    }
    for bi in from..=last {
        let master = &song.master[bi];
        let flats = master.key < 0;
        out.push_str(&format!("\nBar {} [{}/{}", bi + 1, master.num, master.den));
        if let Some(name) = &master.marker {
            out.push_str(&format!(", section \"{name}\""));
        }
        if track.bars[bi].simile != Simile::None {
            out.push_str(", a repeat sign: the notes are those of an earlier bar");
        }
        out.push_str("]\n");
        let bar = track.played_bar(bi);
        for v in 0..STORED_VOICES {
            if v > 0 && !bar.voice_used(v) {
                continue;
            }
            let beats: Vec<String> = bar
                .voice(v)
                .iter()
                .map(|b| beat_text(track, b, flats))
                .collect();
            if v > 0 {
                out.push_str(&format!("  voice {}:", v + 1));
            }
            out.push_str(&format!("  {}\n", beats.join(" | ")));
        }
    }
    if last < to {
        out.push_str(&format!(
            "\nStopped after {MOST_BARS} bars. Ask again from bar {}.",
            last + 2
        ));
    }
    Ok(out.trim_end().to_string())
}

/// The pitches that start together in bars `from` to `to`, from every voice.
fn sounding(track: &Track, from: usize, to: usize) -> Vec<aifacts::BeatNotes> {
    let mut out = vec![];
    for bi in from..=to {
        let bar = track.played_bar(bi);
        let mut onsets: BTreeMap<u32, Vec<u8>> = BTreeMap::new();
        for v in 0..STORED_VOICES {
            let mut tick = 0;
            for beat in bar.voice(v) {
                let pitches = beat
                    .notes
                    .iter()
                    .filter(|n| !n.dead)
                    .map(|n| track.pitch(n));
                onsets.entry(tick).or_default().extend(pitches);
                tick += beat.ticks();
            }
        }
        out.extend(
            onsets
                .into_values()
                .enumerate()
                .map(|(i, pitches)| aifacts::BeatNotes {
                    bar: bi + 1,
                    beat: i + 1,
                    pitches,
                }),
        );
    }
    out
}

/// The capo frets that leave the easiest chord shapes, for a guitar in standard tuning with
/// chord names written over it.
fn capo_facts(track: &Track) -> Option<String> {
    if track.tuning != STANDARD_GUITAR {
        return None;
    }
    let mut chords: Vec<String> = vec![];
    for bar in &track.bars {
        for name in bar.beats.iter().filter_map(|b| b.chord.as_ref()) {
            if !chords.contains(name) {
                chords.push(name.clone());
            }
        }
    }
    let choices = keyfit::capo_choices(&chords, track.capo);
    if choices.first()?.chords == 0 {
        return None;
    }
    let mut out = format!(
        "Capo frets with the easiest shapes for the chord names written on this track \
         (now capo {}). The song sounds the same with every one of these: only the shapes \
         fingered change, so a capo here never changes the key.",
        track.capo
    );
    for c in choices.iter().take(3) {
        let shapes: Vec<String> = chords
            .iter()
            .map(|name| transpose_chord(name, c.delta, false))
            .collect();
        out.push_str(&format!(
            "\ncapo {}: {} of {} are open shapes ({})",
            num::fit::<u32>(c.capo),
            c.open,
            c.chords,
            shapes.join(" ")
        ));
    }
    Some(out)
}

fn analyse(song: &Song, args: &Value) -> Result<String, String> {
    let (number, track) = track(song, args)?;
    if track.instrument == Instrument::Drums {
        return Err(format!(
            "Track {number} is a drum track, which has no notes or keys to analyse."
        ));
    }
    let mut parts = vec![format!("Track {number} \"{}\".", track.name)];
    let all = sounding(track, 0, song.bar_count() - 1);
    let whole = aifacts::track_facts(&all, song.bar_count());
    if whole.is_empty() {
        parts.push("It has no notes.".into());
    } else {
        parts.push(whole);
    }
    if !args["from"].is_null() || !args["to"].is_null() {
        let (from, to) = range(song, args, USUAL_BARS)?;
        let facts = aifacts::passage_facts(&sounding(track, from, to));
        parts.push(format!(
            "Bars {} to {}:\n{}",
            from + 1,
            to + 1,
            if facts.is_empty() {
                "no notes."
            } else {
                &facts
            }
        ));
    }
    let first = &song.master[0];
    parts.push(format!(
        "The key signature at the start is {}.",
        popups::key_label(first.key, first.key_minor)
    ));
    if track
        .bars
        .iter()
        .any(|b| b.beats.iter().any(|x| x.chord.is_some()))
    {
        parts.push(
            "Chord names are written on this track (read_bars shows them in [brackets]). Take \
             those as the song's chords: a chord worked out from the notes is only what sounds \
             together on one beat, often just part of the written one."
                .into(),
        );
    }
    parts.extend(capo_facts(track));
    Ok(parts.join("\n\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The demo song, changed by `with`, saved as a file of its own.
    fn saved(name: &str, with: impl FnOnce(&mut Song)) -> String {
        let mut song = Song::demo();
        with(&mut song);
        let path = std::env::temp_dir().join(format!("adua-mcp-{name}-{}.gp", std::process::id()));
        crate::fileio::export_song(&song, &path).unwrap();
        path.to_string_lossy().into_owned()
    }

    #[test]
    fn the_overview_names_the_tracks_and_sections() {
        let path = saved("overview", |_| {});
        let text = call("score_overview", &json!({ "path": path })).unwrap();
        assert!(text.contains("12 bars"), "{text}");
        assert!(text.contains("1. \"Steel Guitar\""), "{text}");
        assert!(text.contains("2. \"Electric Bass\""), "{text}");
        assert!(text.contains("\"Verse\" (bars 5-8)"), "{text}");
        assert!(text.contains("tuning E4 B3 G3 D3 A2 E2"), "{text}");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn bars_are_written_out_with_lengths_strings_and_frets() {
        let path = saved("bars", |song| {
            let mut first = Beat::rest(Dur::Quarter);
            first.notes = vec![Note::new(5, 3)];
            first.chord = Some("G".into());
            let mut second = Beat::rest(Dur::Half);
            second.dotted = true;
            song.tracks[0].bars[0] = Bar::new(vec![first, second]);
        });
        let text = call("read_bars", &json!({ "path": path, "from": 1, "to": 1 })).unwrap();
        assert!(text.contains("bars 1 to 1 of 12"), "{text}");
        assert!(text.contains("  4 [G] G2(6:3) | 2. rest"), "{text}");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn analysis_gives_scales_and_the_capo_for_written_chords() {
        let path = saved("analyse", |song| {
            // Only these three chords: the demo has names of its own on later bars.
            song.tracks[0].bars.fill(Bar::empty());
            for (bar, name) in ["Bb", "Eb", "F"].into_iter().enumerate() {
                let mut beat = Beat::rest(Dur::Whole);
                beat.notes = vec![Note::new(5, num::fit::<u8>(bar))];
                beat.chord = Some(name.into());
                song.tracks[0].bars[bar] = Bar::new(vec![beat]);
            }
        });
        let text = call("analyse", &json!({ "path": path, "from": 1, "to": 2 })).unwrap();
        assert!(text.contains("Scales that fit best"), "{text}");
        assert!(text.contains("Bars 1 to 2:"), "{text}");
        assert!(text.contains("Take those as the song's chords"), "{text}");
        assert!(
            text.contains("capo 3: 3 of 3 are open shapes (G C D)"),
            "{text}"
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn wrong_requests_say_what_is_wrong() {
        let path = saved("wrong", |_| {});
        for (name, args, says) in [
            ("score_overview", json!({}), "Give \"path\""),
            ("score_overview", json!({ "path": "song.gp" }), "full path"),
            (
                "score_overview",
                json!({ "path": "\\\\elsewhere\\share\\song.gp" }),
                "network",
            ),
            (
                "read_bars",
                json!({ "path": path, "track": 9 }),
                "no track 9",
            ),
            (
                "read_bars",
                json!({ "path": path, "from": 99 }),
                "no bar 99",
            ),
            (
                "read_bars",
                json!({ "path": path, "from": 3, "to": 2 }),
                "before",
            ),
            (
                "read_bars",
                json!({ "path": path, "from": 0 }),
                "whole number",
            ),
        ] {
            let error = call(name, &args).unwrap_err();
            assert!(error.contains(says), "{error}");
        }
        let _ = std::fs::remove_file(path);
    }
}
