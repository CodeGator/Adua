//! The MCP server's work on chord charts: making one, and changing or transposing one. Like the
//! score tools it checks what it is given, refuses the whole change when part of it is wrong, and
//! never writes over a file.

use super::score::file_of;
use super::write::{free_name, is_chord};
use crate::chart::{ChordChart, Kind, MapEntry, Section, Spelling, is_chart_path, split_key};
use crate::keyfit::capo_fret;
use serde_json::{Value, json};
use std::path::Path;

/// The tool that makes and changes charts.
pub const NAME: &str = "write_chart";

const MOST_SECTIONS: usize = 64;
/// The most a section's words and chords may take.
const MOST_TEXT: usize = 8000;
const MOST_ORDER: usize = 200;
const MOST_REPEAT: u64 = 16;
/// The longest title, artist or tuning note, and the longest section name.
const MOST_DETAIL: usize = 200;
const MOST_NAME: usize = 40;

/// The tool, as `tools/list` describes it.
pub fn tool() -> Value {
    let kinds: Vec<&str> = Kind::ALL.iter().map(|k| k.label()).collect();
    let text = |description: &str| json!({ "type": "string", "description": description });
    json!({
        "name": NAME,
        "title": "Write a chord chart",
        "description": "Makes a new Adua chord chart (.gcx), or changes one: its details, its \
            sections of words and chords, and the order they are played. Only what is given \
            changes. A change to a file is saved as a new file beside it; with \"open\" as the \
            path, Adua shows the change and makes it if the person agrees. Read an existing chart \
            with read_chart first.",
        "inputSchema": { "type": "object", "properties": {
            "path": text("Full path of the .gcx file to start from, which is not changed; with \
                \"new\", of the file to make, which must not exist. Or \"open\" for the chart \
                showing in Adua, or with \"new\" for a new tab there."),
            "new": { "type": "boolean", "description": "Make a new chart." },
            "title": { "type": "string" },
            "artist": { "type": "string" },
            "key": text("The key the chords are written in, such as \"G\" or \"Em\"."),
            "capo": text("The capo's fret, such as \"2\", or \"None\"."),
            "tuning": text("A note about the tuning, such as \"-1 whole step\"."),
            "time": text("Such as \"4/4\"."),
            "tempo": { "type": "integer", "minimum": 20, "maximum": 400 },
            "sections": { "type": "array", "description":
                "Sections to add, or to replace by name. A new one is played last unless \
                 \"order\" says otherwise.",
                "items": { "type": "object", "properties": {
                    "name": text("Such as \"Verse 1\" or \"Chorus\"."),
                    "kind": { "type": "string", "enum": kinds },
                    "text": text("One line for each line of the song, with each chord in \
                        [brackets] just before the syllable it falls on. A line starting with | \
                        is a line of bars, such as \"| G /// | C /// |\"."),
                }, "required": ["name"] } },
            "remove": { "type": "array", "items": { "type": "string" },
                "description": "Names of sections to take out." },
            "order": { "type": "array", "description":
                "The whole order the sections are played in.",
                "items": { "type": "object", "properties": {
                    "section": { "type": "string" },
                    "repeat": { "type": "integer", "minimum": 1, "maximum": MOST_REPEAT },
                }, "required": ["section"] } },
        }, "required": ["path"] },
        "annotations": {
            "readOnlyHint": false, "destructiveHint": false, "openWorldHint": false,
        },
    })
}

/// Whether the arguments ask for a new chart rather than a change.
pub fn wants_new(name: &str, args: &Value) -> bool {
    name == NAME && args["new"] == true
}

/// A chart to build on: no sections yet, in the style the person's new charts have.
fn blank() -> ChordChart {
    let look = crate::app::chartstyle::default_chart_style();
    ChordChart {
        sections: vec![],
        map: vec![],
        diagrams: vec![],
        look,
        ..ChordChart::new_blank()
    }
}

/// Makes a new chart: the chart, and what it holds in words.
pub fn make(args: &Value) -> Result<(ChordChart, String), String> {
    let mut chart = blank();
    if args["title"].as_str().is_none_or(|t| t.trim().is_empty()) {
        return Err("A new chart needs a \"title\".".into());
    }
    let done = edit(&mut chart, args)?;
    if chart.sections.is_empty() {
        return Err("A new chart needs \"sections\".".into());
    }
    chart.diagrams = chart.chords_used();
    Ok((chart, format!("New chord chart. {done}")))
}

/// Changes a chart in memory: what was done, in words. A refusal can leave it half changed, so it
/// is given a copy.
pub fn change(chart: &mut ChordChart, name: &str, args: &Value) -> Result<String, String> {
    match name {
        NAME => {
            let done = edit(chart, args)?;
            if chart.sections.is_empty() {
                return Err("That would leave the chart with no sections.".into());
            }
            Ok(done)
        }
        "transpose" => transpose(chart, args),
        _ => Err(
            "Only write_chart and transpose change a chord chart; the other tools work on scores."
                .into(),
        ),
    }
}

fn transpose(chart: &mut ChordChart, args: &Value) -> Result<String, String> {
    if ["track", "from", "to"].iter().any(|a| !args[a].is_null()) {
        return Err("A chord chart is transposed as a whole: leave out track, from and to.".into());
    }
    let semis = args["semitones"]
        .as_i64()
        .and_then(|s| i32::try_from(s).ok())
        .filter(|s| *s != 0 && (-24..=24).contains(s))
        .ok_or("Give \"semitones\": a whole number from -24 to 24, not 0.")?;
    if chart.chords_used().is_empty() {
        return Err("The chart has no chords to move.".into());
    }
    chart.transpose(semis, Spelling::Auto, None);
    Ok(format!(
        "Transposed the chart {} half steps {}. The chords are now {}; the capo is as it was.",
        semis.abs(),
        if semis > 0 { "up" } else { "down" },
        chart.chords_used().join(" ")
    ))
}

/// A short detail, on one line.
fn detail(args: &Value, name: &str) -> Result<Option<String>, String> {
    match &args[name] {
        Value::Null => Ok(None),
        Value::String(s) if s.chars().count() <= MOST_DETAIL && !s.contains('\n') => {
            Ok(Some(s.trim().to_string()))
        }
        _ => Err(format!("\"{name}\" is a short line of text.")),
    }
}

/// Whether every chord in a section's text reads as one.
fn check_text(name: &str, text: &str) -> Result<(), String> {
    if text.len() > MOST_TEXT {
        return Err(format!("Section \"{name}\" is too long."));
    }
    let chord = |c: &str| {
        let c = c.trim();
        is_chord(c) || c.eq_ignore_ascii_case("N.C.") || c.eq_ignore_ascii_case("NC")
    };
    let wrong = |c: &str| Err(format!("\"{c}\" in section \"{name}\" isn't a chord name."));
    for line in text.lines() {
        if line.trim_start().starts_with('|') {
            for word in line.split(|c: char| c == '|' || c.is_whitespace()) {
                let word = word.trim_matches(|c| c == '[' || c == ']');
                // Only a word that starts as a chord does is taken for one: "x2" isn't.
                let looks = word.starts_with(|c| ('A'..='G').contains(&c)) && !word.contains('.');
                if looks && !chord(word) {
                    return wrong(word);
                }
            }
            continue;
        }
        let mut rest = line;
        while let Some(open) = rest.find('[') {
            let after = &rest[open + 1..];
            let Some(close) = after.find(']') else {
                return Err(format!("Section \"{name}\" has a [ with no ] after it."));
            };
            // The chart also takes "[[G]]" as one chord.
            let name = after[..close].trim_matches('[');
            if !chord(name) {
                return wrong(name);
            }
            rest = &after[close + 1..];
        }
    }
    Ok(())
}

/// The kind a section's name suggests.
fn kind_of(name: &str) -> Kind {
    let name = name.to_ascii_lowercase();
    Kind::ALL
        .into_iter()
        .find(|k| name.starts_with(&k.label().to_ascii_lowercase()))
        .unwrap_or(Kind::Other)
}

/// The place of the section with this name.
fn place(chart: &ChordChart, name: &str) -> Option<usize> {
    chart
        .sections
        .iter()
        .position(|s| s.name.trim().eq_ignore_ascii_case(name.trim()))
}

fn list<'a>(args: &'a Value, name: &str, most: usize) -> Result<&'a [Value], String> {
    match &args[name] {
        Value::Null => Ok(&[]),
        Value::Array(a) if a.len() <= most => Ok(a),
        _ => Err(format!("\"{name}\" is a list of at most {most}.")),
    }
}

fn edit(chart: &mut ChordChart, args: &Value) -> Result<String, String> {
    let before = chart.chords_used();
    let mut said = vec![];

    for (name, what) in [
        ("title", "title"),
        ("artist", "artist"),
        ("tuning", "tuning note"),
    ] {
        let Some(value) = detail(args, name)? else {
            continue;
        };
        said.push(format!("The {what} is \"{value}\"."));
        match name {
            "title" => chart.title = value,
            "artist" => chart.artist = value,
            _ => chart.tuning = value,
        }
    }
    if let Some(key) = detail(args, "key")? {
        if !key.is_empty() && split_key(&key).is_none() {
            return Err(format!(
                "\"{key}\" isn't a key (write one such as \"G\" or \"Em\")."
            ));
        }
        said.push(format!("The key is {key}."));
        chart.key = key;
    }
    let capo = match &args["capo"] {
        Value::Number(n) => Some(n.to_string()),
        _ => detail(args, "capo")?,
    };
    if let Some(capo) = capo {
        let fret = capo_fret(&capo).ok_or("\"capo\" is a fret from 0 to 11, or \"None\".")?;
        chart.capo = if fret == 0 { "None".into() } else { capo };
        said.push(format!("The capo is {}.", chart.capo));
    }
    if let Some(time) = detail(args, "time")? {
        let fits = time.split_once('/').is_some_and(|(n, d)| {
            n.parse::<u8>().is_ok_and(|n| (1..=32).contains(&n))
                && ["1", "2", "4", "8", "16", "32"].contains(&d)
        });
        if !fits {
            return Err("\"time\" is a time signature such as \"4/4\".".into());
        }
        said.push(format!("The time is {time}."));
        chart.time = time;
    }
    if !args["tempo"].is_null() {
        let tempo = args["tempo"]
            .as_u64()
            .and_then(|t| u32::try_from(t).ok())
            .filter(|t| (20..=400).contains(t))
            .ok_or("\"tempo\" is from 20 to 400.")?;
        said.push(format!("The tempo is {tempo}."));
        chart.bpm = tempo;
    }

    for name in list(args, "remove", MOST_SECTIONS)? {
        let name = name
            .as_str()
            .ok_or("\"remove\" is a list of section names.")?;
        let at = place(chart, name).ok_or_else(|| format!("There is no section \"{name}\"."))?;
        let gone = chart.sections.remove(at);
        chart.map.retain(|e| e.section != gone.id);
        said.push(format!("Removed {}.", gone.name));
    }

    let ordered = !args["order"].is_null();
    for section in list(args, "sections", MOST_SECTIONS)? {
        let name = section["name"]
            .as_str()
            .map(str::trim)
            .filter(|n| !n.is_empty() && n.chars().count() <= MOST_NAME && !n.contains('\n'))
            .ok_or_else(|| {
                format!("Every section needs a \"name\" of up to {MOST_NAME} letters.")
            })?;
        let text = section["text"].as_str();
        if let Some(text) = text {
            check_text(name, text)?;
        }
        let kind = match section["kind"].as_str() {
            None => None,
            Some(k) => Some(
                Kind::ALL
                    .into_iter()
                    .find(|x| x.label().eq_ignore_ascii_case(k))
                    .ok_or_else(|| format!("\"{k}\" isn't a kind of section."))?,
            ),
        };
        match place(chart, name) {
            Some(at) => {
                if let Some(kind) = kind {
                    chart.sections[at].kind = kind;
                    chart.sections[at].color = chart.look.kind_color(kind);
                }
                if let Some(text) = text {
                    chart.sections[at].text = text.trim_end().to_string();
                }
                said.push(format!("Changed {name}."));
            }
            None => {
                let text = text.ok_or_else(|| format!("New section \"{name}\" needs \"text\"."))?;
                let kind = kind.unwrap_or_else(|| kind_of(name));
                let id = chart.next_id();
                if chart.sections.len() >= MOST_SECTIONS {
                    return Err("The chart has no room for another section.".into());
                }
                chart.sections.push(Section {
                    id,
                    name: name.to_string(),
                    kind,
                    text: text.trim_end().to_string(),
                    color: chart.look.kind_color(kind),
                    new_column: false,
                });
                if !ordered {
                    chart.map.push(MapEntry::new(id, 1));
                }
                said.push(format!("Added {name}."));
            }
        }
    }

    if ordered {
        let wanted = list(args, "order", MOST_ORDER)?;
        if wanted.is_empty() {
            return Err("\"order\" needs at least one section.".into());
        }
        let mut old = chart.map.clone();
        let mut map = vec![];
        for entry in wanted {
            let name = entry
                .as_str()
                .or_else(|| entry["section"].as_str())
                .ok_or("Every entry of \"order\" names a \"section\".")?;
            let at =
                place(chart, name).ok_or_else(|| format!("There is no section \"{name}\"."))?;
            let id = chart.sections[at].id;
            let repeat = match &entry["repeat"] {
                Value::Null => None,
                r => Some(
                    r.as_u64()
                        .filter(|r| (1..=MOST_REPEAT).contains(r))
                        .and_then(|r| u8::try_from(r).ok())
                        .ok_or_else(|| format!("\"repeat\" is from 1 to {MOST_REPEAT}."))?,
                ),
            };
            // The place that section had keeps its heading, colour and tempo.
            let mut next = match old.iter().position(|e| e.section == id) {
                Some(i) => old.remove(i),
                None => MapEntry::new(id, 1),
            };
            next.repeat = repeat.unwrap_or(next.repeat);
            map.push(next);
        }
        chart.map = map;
        let names: Vec<String> = chart
            .map
            .iter()
            .filter_map(|e| {
                let name = &chart.section(e.section)?.name;
                Some(if e.repeat > 1 {
                    format!("{name} (x{})", e.repeat)
                } else {
                    name.clone()
                })
            })
            .collect();
        said.push(format!("Played in this order: {}.", names.join(", ")));
    }
    if said.is_empty() {
        return Err("Give something to change.".into());
    }
    if chart.map.len() > MOST_ORDER {
        return Err("The order would be too long.".into());
    }
    if let Some(first) = chart.map.first_mut() {
        // The first place starts at the chart's own tempo.
        first.tempo = None;
    }
    chart.sync_sections();

    // The diagrams follow the chords: none for a chord that has gone, and one for each new chord
    // where every chord had one.
    let after = chart.chords_used();
    let all_had = !chart.diagrams.is_empty() && before.iter().all(|c| chart.diagrams.contains(c));
    chart
        .diagrams
        .retain(|d| after.contains(d) || !before.contains(d));
    if all_had {
        for chord in after {
            if !chart.diagrams.contains(&chord) {
                chart.diagrams.push(chord);
            }
        }
    }
    Ok(said.join(" "))
}

/// Saves a chart in a file already taken for it, and reads it back.
fn save_checked(chart: &ChordChart, path: &Path) -> Result<(), String> {
    let checked = chart
        .save(path)
        .and_then(|()| ChordChart::load(path))
        .map_err(|e| format!("The new file couldn't be saved: {e}. Nothing was saved."))
        .and_then(|back| {
            let same = (&back.title, &back.sections, &back.map)
                == (&chart.title, &chart.sections, &chart.map);
            if same {
                Ok(())
            } else {
                Err("The saved file didn't read back as meant, so it was removed.".to_string())
            }
        });
    if checked.is_err() {
        let _ = std::fs::remove_file(path);
    }
    checked
}

/// Runs a tool on chart files: what it did and where the new file is.
pub fn call(name: &str, args: &Value) -> Result<String, String> {
    let path = file_of(args)?;
    if !is_chart_path(path) {
        return Err("A chord chart's file name ends in .gcx. Nothing was saved.".into());
    }
    if wants_new(name, args) {
        let (chart, done) = make(args).map_err(|why| format!("{why} Nothing was saved."))?;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| format!("The new file couldn't be made: {e}. Nothing was saved."))?;
        save_checked(&chart, path)?;
        return Ok(format!("{done}\nSaved as {}", path.display()));
    }
    let mut chart = ChordChart::load(path).map_err(|e| e.to_string())?;
    let done = change(&mut chart, name, args).map_err(|why| format!("{why} Nothing was saved."))?;
    let copy = free_name(path, crate::chart::EXT)?;
    save_checked(&chart, &copy)?;
    Ok(format!(
        "{done}\nSaved as a new file: {}\nThe original is unchanged.",
        copy.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty folder of its own.
    fn folder(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("adua-mcp-chart-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn new_chart(path: &Path) -> Value {
        json!({ "path": path, "new": true, "title": "River Road", "key": "G", "capo": 2,
            "sections": [
                { "name": "Verse 1", "text": "[G]Down by the [C]river\n[D]Where willows [G]go" },
                { "name": "Chorus", "text": "| C /// | G /// x2" },
            ],
            "order": [{ "section": "Verse 1", "repeat": 2 }, { "section": "chorus" }] })
    }

    #[test]
    fn a_chart_is_made_and_never_over_another_file() {
        let dir = folder("new");
        let path = dir.join("River.gcx");
        let said = call(NAME, &new_chart(&path)).unwrap();
        assert!(said.contains("New chord chart"), "{said}");
        let chart = ChordChart::load(&path).unwrap();
        assert_eq!((chart.capo.as_str(), chart.map[0].repeat), ("2", 2));
        assert_eq!(chart.sections[1].kind, Kind::Chorus);
        assert_eq!(chart.diagrams, ["G", "C", "D"]);
        let held = std::fs::read(&path).unwrap();
        let why = call(NAME, &new_chart(&path)).unwrap_err();
        assert!(why.contains("couldn't be made"), "{why}");
        assert_eq!(std::fs::read(&path).unwrap(), held);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_change_is_saved_beside_the_chart() {
        let dir = folder("change");
        let path = dir.join("River.gcx");
        call(NAME, &new_chart(&path)).unwrap();
        let held = std::fs::read(&path).unwrap();
        let args = json!({ "path": path, "tempo": 84, "remove": ["Chorus"], "sections": [
            { "name": "verse 1", "text": "[Em]Down by the [C]river" },
            { "name": "Bridge", "text": "[Am]Over [Em]the hill" },
        ] });
        call(NAME, &args).unwrap();
        let chart = ChordChart::load(&dir.join("River (edited).gcx")).unwrap();
        let names: Vec<&str> = chart.sections.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Verse 1", "Bridge"]);
        // The order keeps its repeat, the new section is played last, and the diagrams follow.
        assert_eq!(
            (chart.map[0].repeat, chart.map.len(), chart.bpm),
            (2, 2, 84)
        );
        assert_eq!(chart.diagrams, ["C", "Em", "Am"]);
        assert_eq!(std::fs::read(&path).unwrap(), held);

        // A chord in two brackets moves too.
        assert_eq!(
            crate::chart::transpose_text("[[G]]go [C]on", 2, false),
            "[[A]]go [D]on"
        );
        let said = call("transpose", &json!({ "path": path, "semitones": 2 })).unwrap();
        assert!(said.contains("2 half steps up"), "{said}");
        let chart = ChordChart::load(&dir.join("River (edited 2).gcx")).unwrap();
        assert_eq!(chart.key, "A");
        assert!(chart.sections[0].text.starts_with("[A]Down"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_wrong_chart_change_saves_nothing() {
        let dir = folder("wrong");
        let path = dir.join("River.gcx");
        call(NAME, &new_chart(&path)).unwrap();
        let section =
            |text: &str| json!({ "path": path, "sections": [{ "name": "Verse 1", "text": text }] });
        for (args, says) in [
            (section("[Dog]one"), "isn't a chord name"),
            (section("[G one"), "with no ]"),
            (section("| Cat /// |"), "isn't a chord name"),
            (json!({ "path": path }), "Give something"),
            (json!({ "path": path, "remove": ["Solo"] }), "no section"),
            (
                json!({ "path": path, "remove": ["Verse 1", "Chorus"] }),
                "no sections",
            ),
            (json!({ "path": path, "key": "H" }), "isn't a key"),
            (json!({ "path": path, "order": [] }), "at least one"),
        ] {
            let why = call(NAME, &args).unwrap_err();
            assert!(why.contains(says), "{why}");
        }
        let why = call(NAME, &new_chart(&dir.join("River.txt"))).unwrap_err();
        assert!(why.contains(".gcx"), "{why}");
        let files = std::fs::read_dir(&dir).unwrap().count();
        assert_eq!(files, 1);
        let _ = std::fs::remove_dir_all(dir);
    }
}
