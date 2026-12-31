//! ChordPro, the plain-text format many song books and apps use for words with chords:
//! `{title: ...}` and other directives in braces, `[chords]` in the words, and sections
//! between `{start_of_chorus}` and `{end_of_chorus}` (and the like). Chord charts are
//! read from it and written to it. It holds no stylesheet, colours, tempo changes or
//! sections left out of the playing order, so those stay in `.gcx` files only.

use crate::chart::{ChartLook, ChordChart, Kind, MapEntry, Section};
use crate::num;
use adua_formats::FormatError;
use std::path::Path;

/// The file endings in use for ChordPro, the one written first.
pub const EXTS: [&str; 5] = ["cho", "chordpro", "chopro", "crd", "pro"];

/// Whether a file is ChordPro (by its ending).
pub fn is_chordpro_path(p: &Path) -> bool {
    p.extension()
        .is_some_and(|e| EXTS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// Reads a ChordPro file as a chord chart with this stylesheet, titled after the file if it
/// names no title.
pub fn load(path: &Path, look: ChartLook) -> Result<ChordChart, FormatError> {
    let data = crate::limits::read_file(path, crate::limits::MAX_UNPACKED)?;
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Untitled".into());
    import(&decode(data), &stem, look)
}

/// UTF-8, or else Latin-1, which older song files use.
fn decode(data: Vec<u8>) -> String {
    match String::from_utf8(data) {
        Ok(s) => s.trim_start_matches('\u{FEFF}').to_string(),
        Err(e) => e.into_bytes().into_iter().map(char::from).collect(),
    }
}

/// A `{name: value}` line as its name (lower case) and value.
fn directive(line: &str) -> Option<(String, &str)> {
    let inner = line.trim().strip_prefix('{')?.strip_suffix('}')?.trim();
    let cut = inner
        .find(|c: char| c == ':' || c.is_whitespace())
        .unwrap_or(inner.len());
    let (name, rest) = inner.split_at(cut);
    let value = rest.trim_start();
    let value = value.strip_prefix(':').unwrap_or(value).trim();
    Some((name.to_ascii_lowercase(), value))
}

/// A section's label, written plainly or as `label="..."`.
fn label(value: &str) -> &str {
    match value.split_once("label=\"") {
        Some((_, rest)) => rest.split('"').next().unwrap_or(""),
        None => value,
    }
    .trim()
}

/// The kind of section a heading such as "Verse 2", "Refrain:" or "pre-chorus" names.
fn kind_named(text: &str) -> Option<Kind> {
    let word: String = text
        .trim()
        .trim_end_matches(|c: char| c.is_ascii_digit() || c.is_whitespace() || ":.#".contains(c))
        .chars()
        .filter(|c| c.is_alphabetic())
        .collect::<String>()
        .to_ascii_lowercase();
    Some(match word.as_str() {
        "intro" | "introduction" => Kind::Intro,
        "verse" => Kind::Verse,
        "prechorus" => Kind::PreChorus,
        "chorus" | "refrain" => Kind::Chorus,
        "bridge" => Kind::Bridge,
        "interlude" => Kind::Interlude,
        "instrumental" => Kind::Instrumental,
        "solo" => Kind::Solo,
        "outro" | "ending" | "coda" => Kind::Outro,
        "tag" => Kind::Tag,
        _ => return None,
    })
}

/// The section being read.
struct Open {
    kind: Kind,
    /// The name the file gave it (empty: named after its kind).
    name: String,
    lines: Vec<String>,
    /// Begun by a `start_of_...` directive, so blank lines belong to it.
    marked: bool,
}

impl Open {
    fn new(kind: Kind, name: &str, marked: bool) -> Open {
        Open {
            kind,
            name: name.to_string(),
            lines: vec![],
            marked,
        }
    }
}

/// Adds a section to the playing order. One that reads like an earlier section is that
/// section played again.
fn finish(chart: &mut ChordChart, open: Option<Open>, new_column: &mut bool) {
    let Some(mut open) = open else { return };
    while open.lines.last().is_some_and(|l| l.trim().is_empty()) {
        open.lines.pop();
    }
    let first = open.lines.iter().position(|l| !l.trim().is_empty());
    let Some(first) = first else { return };
    let text = open.lines[first..].join("\n");
    let same = chart.sections.iter().find(|s| {
        s.kind == open.kind && s.text == text && (open.name.is_empty() || s.name == open.name)
    });
    let id = match same {
        Some(s) => s.id,
        None => {
            let id = chart.next_id();
            let name = if open.name.is_empty() {
                chart.new_name(open.kind)
            } else {
                open.name
            };
            chart.sections.push(Section {
                id,
                name,
                kind: open.kind,
                text,
                color: chart.look.kind_color(open.kind),
                new_column: std::mem::take(new_column),
            });
            id
        }
    };
    play(chart, id);
}

/// Plays a section next: the same one twice running is one entry played twice.
fn play(chart: &mut ChordChart, id: u32) {
    match chart.map.last_mut() {
        Some(e) if e.section == id && e.repeat < u8::MAX => e.repeat += 1,
        _ => chart.map.push(MapEntry::new(id, 1)),
    }
}

/// A chord chart from ChordPro text. Of a file with several songs, the first is read.
pub fn import(
    text: &str,
    fallback_title: &str,
    look: ChartLook,
) -> Result<ChordChart, FormatError> {
    let mut chart = ChordChart {
        look,
        ..ChordChart::new_blank()
    };
    chart.sections.clear();
    chart.map.clear();
    chart.title.clear();
    chart.capo = "None".into();
    let mut subtitle = String::new();
    let mut composer = String::new();
    let mut open: Option<Open> = None;
    let mut new_column = false;
    // Inside a tab section, which a chord chart has no place for.
    let mut in_tab = false;
    let mut in_grid = false;
    for raw in text.lines() {
        let line = raw.trim_end();
        if line.starts_with('#') {
            continue;
        }
        if let Some((name, value)) = directive(line) {
            // "{meta: key G}" says the same as "{key: G}".
            let (name, value) = match (name.as_str(), value.split_once(char::is_whitespace)) {
                ("meta", Some((n, v))) => (n.to_ascii_lowercase(), v.trim()),
                _ => (name, value),
            };
            if in_tab {
                in_tab = !matches!(name.as_str(), "end_of_tab" | "eot");
                continue;
            }
            match name.as_str() {
                "title" | "t" => chart.title = value.into(),
                "subtitle" | "st" => subtitle = value.into(),
                "artist" => chart.artist = value.into(),
                "composer" => composer = value.into(),
                "key" if chart.key.is_empty() => chart.key = value.into(),
                "capo" if !value.is_empty() && value != "0" => chart.capo = value.into(),
                "time" if !value.is_empty() => chart.time = value.into(),
                "tempo" => {
                    if let Some(t) = value
                        .split_whitespace()
                        .next()
                        .and_then(|t| t.parse::<f32>().ok())
                        .filter(|t| (10.0..=400.0).contains(t))
                    {
                        chart.bpm = num::whole::<u32>(t.round());
                    }
                }
                "copyright" => chart.copyright = value.into(),
                "columns" | "col" => {
                    if let Ok(n) = value.parse::<u8>() {
                        chart.look.columns = n.clamp(1, crate::chart::MAX_COLUMNS);
                    }
                }
                "column_break" | "colb" => new_column = true,
                "new_song" | "ns" if !chart.sections.is_empty() || open.is_some() => break,
                "start_of_tab" | "sot" => in_tab = true,
                "chorus" => {
                    finish(&mut chart, open.take(), &mut new_column);
                    let wanted = label(value);
                    let chorus = chart
                        .sections
                        .iter()
                        .rev()
                        .filter(|s| s.kind == Kind::Chorus);
                    let found = chorus
                        .clone()
                        .find(|s| s.name == wanted)
                        .or_else(|| chorus.clone().next())
                        .map(|s| s.id);
                    if let Some(id) = found {
                        play(&mut chart, id);
                    }
                }
                "comment" | "c" | "comment_italic" | "ci" | "comment_box" | "cb" | "highlight" => {
                    if let Some(tuning) = value.strip_prefix("Tuned:") {
                        chart.tuning = tuning.trim().into();
                    } else if let Some(kind) =
                        kind_named(value).filter(|_| !open.as_ref().is_some_and(|o| o.marked))
                    {
                        // Many files head their sections with comments.
                        finish(&mut chart, open.take(), &mut new_column);
                        open = Some(Open::new(kind, value.trim_end_matches(':'), false));
                    } else if !value.is_empty() {
                        open.get_or_insert_with(|| Open::new(Kind::Verse, "", false))
                            .lines
                            .push(format!("({value})"));
                    }
                }
                _ => {
                    let started = match name.as_str() {
                        "soc" => Some("chorus"),
                        "sov" => Some("verse"),
                        "sob" => Some("bridge"),
                        "sog" => Some("grid"),
                        n => n.strip_prefix("start_of_"),
                    };
                    if let Some(env) = started {
                        finish(&mut chart, open.take(), &mut new_column);
                        let given = label(value);
                        // A grid's value can describe its shape ("4x4") instead of naming it.
                        in_grid = env == "grid";
                        let given = if in_grid && !value.contains("label=") {
                            ""
                        } else {
                            given
                        };
                        // The label says more than a general "verse": "Intro", "Solo".
                        let kind = match kind_named(env) {
                            Some(Kind::Verse) | None => kind_named(given)
                                .or_else(|| kind_named(env))
                                .unwrap_or(if in_grid {
                                    Kind::Instrumental
                                } else {
                                    Kind::Other
                                }),
                            Some(k) => k,
                        };
                        open = Some(Open::new(kind, given, true));
                    } else if matches!(name.as_str(), "eoc" | "eov" | "eob" | "eog")
                        || name.starts_with("end_of_")
                    {
                        in_grid = false;
                        finish(&mut chart, open.take(), &mut new_column);
                    }
                    // Anything else (fonts, chord definitions, page breaks) is left out.
                }
            }
            continue;
        }
        if in_tab {
            continue;
        }
        if line.trim().is_empty() {
            match &mut open {
                Some(o) if o.marked => o.lines.push(String::new()),
                // A heading comment with a blank line under it still heads what follows.
                Some(o) if o.lines.is_empty() => {}
                _ => finish(&mut chart, open.take(), &mut new_column),
            }
            continue;
        }
        let line = match line.find('|') {
            // A grid's bars are a chart's lines of bars; "." is a beat there.
            Some(at) if in_grid => line[at..].replace('.', "/"),
            _ => line.to_string(),
        };
        open.get_or_insert_with(|| Open::new(Kind::Verse, "", false))
            .lines
            .push(line);
    }
    finish(&mut chart, open.take(), &mut new_column);
    if chart.sections.is_empty() {
        return Err(FormatError::Empty(
            "The file has no words or chords.".into(),
        ));
    }
    if chart.title.is_empty() {
        chart.title = fallback_title.into();
    }
    if chart.artist.is_empty() {
        chart.artist = if subtitle.is_empty() {
            composer
        } else {
            subtitle
        };
    }
    chart.diagrams = chart.chords_used();
    Ok(chart)
}

/// A value for a directive: one line, with nothing that would end it early.
fn value(s: &str) -> String {
    s.replace(['{', '}'], "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The chart as ChordPro text, its sections in playing order.
pub fn export(chart: &ChordChart) -> String {
    let mut out = String::new();
    let mut meta = |name: &str, v: &str| {
        let v = value(v);
        if !v.is_empty() {
            out.push_str(&format!("{{{name}: {v}}}\n"));
        }
    };
    meta("title", &chart.title);
    meta("artist", &chart.artist);
    meta("key", &chart.key);
    if !chart.capo.eq_ignore_ascii_case("none") {
        meta("capo", &chart.capo);
    }
    meta("tempo", &chart.bpm.to_string());
    meta("time", &chart.time);
    meta("copyright", &chart.copyright);
    if !chart.tuning.trim().is_empty() {
        meta("comment", &format!("Tuned: {}", chart.tuning));
    }
    // The chorus written last, which "{chorus}" stands for.
    let mut chorus = None;
    for entry in &chart.map {
        let Some(s) = chart.section(entry.section) else {
            continue;
        };
        for _ in 0..entry.repeat.max(1) {
            out.push('\n');
            if s.kind == Kind::Chorus && chorus == Some(s.id) {
                out.push_str("{chorus}\n");
                continue;
            }
            // Chorus and bridge have their own directives. Others are written as verses,
            // which every reader knows, unless the name wouldn't tell their kind.
            let env = match s.kind {
                Kind::Chorus => "chorus".to_string(),
                Kind::Bridge => "bridge".to_string(),
                k if k == Kind::Verse || kind_named(&s.name) == Some(k) => "verse".to_string(),
                k => k.label().to_ascii_lowercase().replace('-', ""),
            };
            out.push_str(&format!("{{start_of_{env}: {}}}\n", value(&s.name)));
            for line in s.text.lines() {
                // A "#" at the start would make the line a remark.
                if line.starts_with('#') {
                    out.push(' ');
                }
                out.push_str(line.trim_end());
                out.push('\n');
            }
            out.push_str(&format!("{{end_of_{env}}}\n"));
            if s.kind == Kind::Chorus {
                chorus = Some(s.id);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str, title: &str) -> Result<ChordChart, FormatError> {
        import(text, title, ChartLook::standard())
    }

    /// The sections in playing order: kind, name, text and times played.
    fn played(c: &ChordChart) -> Vec<(Kind, String, String, u8)> {
        c.map
            .iter()
            .map(|e| {
                c.section(e.section)
                    .map(|s| (s.kind, s.name.clone(), s.text.clone(), e.repeat))
                    .unwrap()
            })
            .collect()
    }

    #[test]
    fn a_chart_written_and_read_again_is_the_same_song() {
        let chart = ChordChart::sample();
        let text = export(&chart);
        assert!(
            text.starts_with("{title: Morning Walk}\n{artist: Adua demo}\n{key: E}\n"),
            "{text}"
        );
        assert!(
            text.contains("{start_of_chorus: Chorus}\nAnd the [A]sun")
                && text.contains("\n{chorus}\n")
        );
        let back = read(&text, "x").unwrap();
        assert_eq!(
            (back.title.as_str(), back.artist.as_str(), back.key.as_str()),
            ("Morning Walk", "Adua demo", "E")
        );
        assert_eq!(
            (back.bpm, back.time.as_str(), back.capo.as_str()),
            (63, "4/4", "None")
        );
        assert_eq!(
            (back.tuning.as_str(), back.copyright.as_str()),
            (chart.tuning.as_str(), chart.copyright.as_str())
        );
        assert_eq!(played(&back), played(&chart));
        // Repeated sections are one section again, not copies.
        assert_eq!(back.sections.len(), chart.sections.len());
        assert_eq!(export(&back), text);
    }

    #[test]
    fn a_kind_the_name_does_not_tell_is_kept() {
        let mut chart = ChordChart::new_blank();
        chart.sections[0].kind = Kind::Solo;
        chart.sections[0].name = "Break".into();
        chart.sections[1].kind = Kind::PreChorus;
        chart.sections[1].name = "Lift".into();
        let text = export(&chart);
        assert!(
            text.contains("{start_of_solo: Break}") && text.contains("{start_of_prechorus: Lift}"),
            "{text}"
        );
        assert_eq!(played(&read(&text, "x").unwrap()), played(&chart));
    }

    #[test]
    fn reads_a_file_with_short_directives_and_blank_line_sections() {
        let text = "# from a song book\r\n{t:Old Song}\r\n{st:Somebody}\r\n{capo: 2}\r\n{meta: key G}\r\n{tempo: 100}\r\n\r\n\
            [G]First line\r\n[C]Second line\r\n\r\n{soc}\r\n[D]Sing\r\n\r\n[G]along\r\n{eoc}\r\n\r\n[G]Third [C]line\r\n\r\n{chorus}\r\n{chorus}\r\n";
        let c = read(text, "file").unwrap();
        assert_eq!(
            (
                c.title.as_str(),
                c.artist.as_str(),
                c.capo.as_str(),
                c.key.as_str(),
                c.bpm
            ),
            ("Old Song", "Somebody", "2", "G", 100)
        );
        let p = played(&c);
        assert_eq!(
            p.iter().map(|s| (s.1.as_str(), s.3)).collect::<Vec<_>>(),
            [("Verse 1", 1), ("Chorus", 1), ("Verse 2", 1), ("Chorus", 2)]
        );
        // A blank line inside a marked section stays in it.
        assert_eq!(p[1].2, "[D]Sing\n\n[G]along");
        assert_eq!(c.diagrams, ["G", "C", "D"]);
    }

    #[test]
    fn comments_head_sections_or_stay_as_notes() {
        let c = read("{c: Intro}\n| G /// | C /// |\n\n{comment: Verse 2:}\n\n[G]Words\n{c: softly}\n[D]More", "My File").unwrap();
        assert_eq!(c.title, "My File");
        let p = played(&c);
        assert_eq!((p[0].0, p[0].1.as_str()), (Kind::Intro, "Intro"));
        assert_eq!(
            (p[1].0, p[1].1.as_str(), p[1].2.as_str()),
            (Kind::Verse, "Verse 2", "[G]Words\n(softly)\n[D]More")
        );
    }

    #[test]
    fn tabs_are_left_out_and_grids_become_bars() {
        let text = "{start_of_tab}\ne|---3---|\n{end_of_tab}\n{start_of_grid: 4x4}\nA | G . . . | C . . . |\n{end_of_grid}\n{define: G base-fret 1}\n[G]la\n{new_song}\n[C]another song";
        let c = read(text, "x").unwrap();
        let p = played(&c);
        assert_eq!(p.len(), 2, "{p:?}");
        assert_eq!(
            (p[0].0, p[0].2.as_str()),
            (Kind::Instrumental, "| G / / / | C / / / |")
        );
        assert_eq!(p[1].2, "[G]la");
    }

    #[test]
    fn older_encodings_and_empty_files() {
        assert_eq!(decode(b"caf\xe9".to_vec()), "caf\u{e9}");
        assert_eq!(decode("\u{FEFF}{t: x}".as_bytes().to_vec()), "{t: x}");
        assert!(read("{title: Nothing}\n\n# only this", "x").is_err());
        assert!(is_chordpro_path(Path::new("a.CHO")) && !is_chordpro_path(Path::new("a.gcx")));
    }
}
