//! Writes songs as Guitar Pro files of the newer kind (.gp): a zip archive
//! holding the score as XML ("Content/score.gpif"), following the
//! community-documented layout that the reader in gpif.rs also uses.
//! Everything is stored the standard way, including each track's volume, pan,
//! mute and solo, so Guitar Pro and this app read the same file.

use crate::drums::drum;
use crate::error::FormatError;
use crate::gpkit::{KIT, NOTATION, NOTATION_SOUNDS};
use crate::model::*;
use crate::num;
use std::fmt::Write as _;
use std::io::Write as _;

fn cdata(s: &str) -> String {
    format!("<![CDATA[{}]]>", s.replace("]]>", "]]]]><![CDATA[>"))
}

fn note_value(d: Dur) -> &'static str {
    match d {
        Dur::Whole => "Whole",
        Dur::Half => "Half",
        Dur::Quarter => "Quarter",
        Dur::Eighth => "Eighth",
        Dur::Sixteenth => "16th",
        Dur::ThirtySecond => "32nd",
        _ => "64th",
    }
}

fn dyn_name(d: Dynamic) -> &'static str {
    match d {
        Dynamic::Ppp => "PPP",
        Dynamic::Pp => "PP",
        Dynamic::P => "P",
        Dynamic::Mp => "MP",
        Dynamic::Mf => "MF",
        Dynamic::F => "F",
        Dynamic::Ff => "FF",
        Dynamic::Fff => "FFF",
    }
}

/// An instrument's type and name as a Guitar Pro file gives them.
pub fn inst_type(i: Instrument) -> (&'static str, &'static str) {
    use Instrument::*;
    match i {
        SteelGuitar => ("steelGuitar", "Steel Guitar"),
        NylonGuitar => ("nylonGuitar", "Classical Guitar"),
        CleanGuitar | OverdriveGuitar | DistortionGuitar => ("electricGuitar", "Electric Guitar"),
        Bass => ("electricBass", "Electric Bass"),
        Ukulele => ("ukulele", "Ukulele"),
        Banjo => ("banjo", "Banjo"),
        // No file from Guitar Pro has shown us its name for a mandolin, and Guitar Pro 8 has
        // crashed on a type it didn't know: a steel guitar's, with our own sound name and the
        // mandolin icon, by which `gpif.rs` knows it again.
        Mandolin => ("steelGuitar", "Steel Guitar"),
        // The others are the names in a file Guitar Pro 8 saved (see `gpinstr.rs`).
        Piano | ElectricPiano | Organ | Synth | LeadVocals | Choir | Violin | Cello | Strings
        | Trumpet | Saxophone | Flute => crate::gpinstr::pitched(i)
            .map(|g| (g.kind, g.set))
            .unwrap_or(("steelGuitar", "Steel Guitar")),
        Drums => ("drumKit", "Drum Kit"),
    }
}

/// Pitch as step letter, accidental and octave, numbered as in a Guitar Pro file, where middle
/// C is C5: an octave higher than the usual C4.
fn pitch_parts(p: i32) -> (&'static str, &'static str, i32) {
    const N: [(&str, &str); 12] = [
        ("C", ""),
        ("C", "#"),
        ("D", ""),
        ("D", "#"),
        ("E", ""),
        ("F", ""),
        ("F", "#"),
        ("G", ""),
        ("G", "#"),
        ("A", ""),
        ("A", "#"),
        ("B", ""),
    ];
    let (s, a) = N[p.rem_euclid(12) as usize];
    (s, a, p.div_euclid(12))
}

/// Like `pitch_parts`, but spelled as the note asks (`Note::spell`: 1 sharp, 2 flat, 3 double flat,
/// 4 double sharp). A spelling that doesn't land on a natural note, or none, gives `pitch_parts`.
fn spelled_parts(p: i32, spell: u8) -> (&'static str, &'static str, i32) {
    const LETTERS: [Option<&str>; 12] = [
        Some("C"),
        None,
        Some("D"),
        None,
        Some("E"),
        Some("F"),
        None,
        Some("G"),
        None,
        Some("A"),
        None,
        Some("B"),
    ];
    let (acc, from) = match spell {
        1 => ("#", -1),
        2 => ("b", 1),
        3 => ("bb", 2),
        4 => ("x", -2),
        _ => return pitch_parts(p),
    };
    let q = p + from;
    match LETTERS[q.rem_euclid(12) as usize] {
        Some(step) => (step, acc, q.div_euclid(12)),
        None => pitch_parts(p),
    }
}

/// A kept list of sounds with the first one's program, bank and label as they are now.
fn with_sound(element: &str, patch: &Patch) -> String {
    let mut out = element.to_string();
    // Only inside the first sound, which ends where its own element does.
    let end = out.find("</Sound>").unwrap_or(out.len());
    let mut set = |tag: &str, value: String, end: &mut usize| {
        let (open, close, empty) = (
            format!("<{tag}>"),
            format!("</{tag}>"),
            format!("<{tag} />"),
        );
        let span = match out[..*end].find(&open) {
            Some(a) => out[a..*end].find(&close).map(|b| (a, a + b + close.len())),
            None => out[..*end].find(&empty).map(|a| (a, a + empty.len())),
        };
        if let Some((a, b)) = span {
            let new = format!("{open}{value}{close}");
            *end = *end + new.len() - (b - a);
            out.replace_range(a..b, &new);
        }
    };
    let mut end = end;
    set("Label", cdata(&patch.label), &mut end);
    set("Program", patch.program.to_string(), &mut end);
    set("MSB", patch.msb.to_string(), &mut end);
    set("LSB", patch.lsb.to_string(), &mut end);
    out
}

/// A change of sound at the start of bar `bar`, to the sound named "path;name;role".
pub fn sound_change(bar: usize, sound: &str) -> String {
    sound_change_at(bar, 0, sound)
}

/// A change of sound `ticks` into bar `bar`. Guitar Pro counts the place in quarter notes.
pub fn sound_change_at(bar: usize, ticks: u32, sound: &str) -> String {
    let place = f64::from(ticks) / f64::from(QUARTER);
    format!(
        "<Automation>\n<Type>Sound</Type>\n<Linear>false</Linear>\n<Bar>{bar}</Bar>\n<Position>{place}</Position>\n<Visible>true</Visible>\n<Value>{}</Value>\n</Automation>\n",
        cdata(sound)
    )
}

/// A change of sound to write: the bar, how many ticks into it, and the sound's name.
pub type SoundAt = (usize, u32, String);

/// A sound's element with the name it is told by changed.
fn renamed(element: &str, name: &str) -> String {
    let (Some(a), Some(b)) = (element.find("<Name>"), element.find("</Name>")) else {
        return element.to_string();
    };
    format!(
        "{}<Name>{}</Name>{}",
        &element[..a],
        cdata(name),
        &element[b + "</Name>".len()..]
    )
}

/// A track's `<Sounds>` with its further sounds: `first` as it would be written alone (or as
/// the file had it, with all its sounds), followed by the track's others. A further sound
/// the file had is written as it was; one chosen here is given a name of its own. Returns
/// the element and how a change names each sound.
fn with_further_sounds(first: &str, t: &Track) -> (String, Vec<String>) {
    let Ok(doc) = roxmltree::Document::parse(first) else {
        return (first.to_string(), vec![]);
    };
    let had: Vec<(String, &str)> = doc
        .root_element()
        .children()
        .filter(|c| c.has_tag_name("Sound"))
        .map(|c| (crate::gpsounds::identity(c), &first[c.range()]))
        .collect();
    let Some((first_name, first_sound)) = had.first() else {
        return (first.to_string(), vec![]);
    };
    let mut names = vec![first_name.clone()];
    let mut out = format!("<Sounds>\n{first_sound}");
    for s in &t.sounds {
        let mine = (!s.path.is_empty()).then(|| format!("{};{};{}", s.path, s.name, s.role));
        let theirs = mine
            .as_ref()
            .and_then(|m| had.iter().skip(1).find(|(n, _)| n == m));
        // A copy made here is the original's element under a name of its own.
        let source = s.copy_of.as_ref().and_then(|c| {
            if c.is_empty() {
                had.first()
            } else {
                had.iter().find(|(n, _)| n == c)
            }
        });
        match theirs {
            Some((name, element)) if !names.contains(name) => {
                out.push('\n');
                out.push_str(&with_sound(element, &s.patch));
                names.push(name.clone());
            }
            None if source.is_some() && !s.name.is_empty() => {
                let (original, element) = source.cloned().unwrap_or_default();
                let (path, role) = (
                    original.split(';').next().unwrap_or_default().to_string(),
                    original.rsplit(';').next().unwrap_or_default().to_string(),
                );
                let mut name = s.name.clone();
                let mut n = 1;
                while names.contains(&format!("{path};{name};{role}")) {
                    n += 1;
                    name = format!("{}({n})", s.name);
                }
                out.push('\n');
                out.push_str(&with_sound(&renamed(element, &name), &s.patch));
                names.push(format!("{path};{name};{role}"));
            }
            _ => {
                let gm = crate::gm::name(s.patch.program);
                let (path, role) = match &mine {
                    Some(_) => (s.path.clone(), s.role.clone()),
                    None => (format!("Midi/{gm}"), "User".to_string()),
                };
                // Two sounds of one name couldn't be told apart.
                let wanted = if mine.is_some() {
                    s.name.clone()
                } else {
                    gm.to_string()
                };
                let mut name = wanted.clone();
                let mut n = 2;
                while names.contains(&format!("{path};{name};{role}")) {
                    name = format!("{wanted} {n}");
                    n += 1;
                }
                let label = if s.patch.label.is_empty() {
                    gm
                } else {
                    &s.patch.label
                };
                let _ = write!(
                    out,
                    "\n<Sound>\n<Name>{}</Name>\n<Label>{}</Label>\n<Path>{path}</Path>\n<Role>{role}</Role>\n<MIDI>\n<LSB>{}</LSB>\n<MSB>{}</MSB>\n<Program>{}</Program>\n</MIDI>\n</Sound>",
                    cdata(&name),
                    cdata(label),
                    s.patch.lsb,
                    s.patch.msb,
                    s.patch.program
                );
                names.push(format!("{path};{name};{role}"));
            }
        }
    }
    out.push_str("\n</Sounds>");
    (with_effects(&out, t), names)
}

/// A track's `<Sounds>` with the effect pedals each sound has now.
fn with_effects(sounds: &str, t: &Track) -> String {
    let Ok(doc) = roxmltree::Document::parse(sounds) else {
        return sounds.to_string();
    };
    let mut out = sounds.to_string();
    let each = doc
        .root_element()
        .children()
        .filter(|c| c.has_tag_name("Sound"));
    // From the last, so that the places of those before stay.
    for (k, sound) in each.enumerate().collect::<Vec<_>>().into_iter().rev() {
        let range = sound.range();
        let effects = t.sound_effects(k);
        let new = crate::gpeffects::write(&sounds[range.clone()], effects);
        out.replace_range(range, &new);
    }
    out
}

/// A track's `<Sounds>` for Guitar Pro's own sound engine: those of ours it has a sound for are
/// named as it knows them, in `names` too.
fn in_guitar_pros_names(sounds: &str, names: &mut [String]) -> String {
    let Ok(doc) = roxmltree::Document::parse(sounds) else {
        return sounds.to_string();
    };
    let mut out = sounds.to_string();
    let each = doc
        .root_element()
        .children()
        .filter(|c| c.has_tag_name("Sound"));
    // From the last, so that the places of those before stay.
    for (k, sound) in each.enumerate().collect::<Vec<_>>().into_iter().rev() {
        let range = sound.range();
        if let Some((new, path)) = crate::gpeffects::as_guitar_pros(&sounds[range.clone()]) {
            if let Some(name) = names.get_mut(k)
                && let Some((_, rest)) = name.split_once(';')
            {
                *name = format!("{path};{rest}");
            }
            out.replace_range(range, &new);
        }
    }
    out
}

/// Guitar Pro's name for its drum kit sound.
const DRUM_SOUND: &str = "Drums/Drums/Drumkit";

/// Whether a note of this pitch is written on a staff: on a grand staff the lower one takes the
/// notes below middle C. `low` is None for a single staff.
fn on_staff(pitch: u8, low: Option<bool>) -> bool {
    match low {
        None => true,
        Some(l) => (pitch < 60) == l,
    }
}

/// The voice to write in each of a staff's voice places (None: the place is empty). A single
/// staff keeps each voice in its place: the first, and the others that have notes. On a grand
/// staff each staff takes the voices that have notes on it, from the first place on, as Guitar
/// Pro lays out a part for two hands; the upper staff always has the first voice, which carries
/// the chord names and texts.
fn staff_voices(t: &Track, bar: &Bar, low: Option<bool>) -> [Option<usize>; VOICES] {
    let mut out = [None; VOICES];
    if low.is_none() {
        for (v, place) in out.iter_mut().enumerate() {
            *place = (v == 0 || bar.voice_used(v)).then_some(v);
        }
        // Voices past the places (of a part that had two staves) go into the empty ones.
        let mut past = (VOICES..STORED_VOICES).filter(|&v| bar.voice_used(v));
        for place in out.iter_mut().filter(|p| p.is_none()) {
            *place = past.next();
        }
        return out;
    }
    let here = |v: usize| {
        bar.voice(v)
            .iter()
            .any(|b| b.notes.iter().any(|n| on_staff(t.pitch(n), low)))
    };
    let mut used: Vec<usize> = (0..STORED_VOICES)
        .filter(|&v| (v == 0 && low == Some(false)) || here(v))
        .collect();
    if used.is_empty() {
        used.push(0);
    }
    for (place, v) in out.iter_mut().zip(used) {
        *place = Some(v);
    }
    out
}

/// For an instrument that Guitar Pro tunes and this app doesn't, the tuning of each staff, with
/// room for all its notes. Empty for other tracks.
fn staff_tunings(t: &Track) -> Vec<Vec<u8>> {
    let Some(g) = crate::gpinstr::pitched(t.instrument) else {
        return vec![];
    };
    let staves: &[(Option<bool>, &[u8])] = if t.grand() {
        &[
            (Some(false), g.tuning),
            (Some(true), crate::gpinstr::LOWER_TUNING),
        ]
    } else {
        &[(None, g.tuning)]
    };
    staves
        .iter()
        .enumerate()
        .map(|(staff, &(low, usual))| {
            let usual = crate::gpkeep::of_track(t)
                .and_then(|k| k.tuning(t, staff))
                .unwrap_or(usual);
            let mut chords = vec![];
            for beat in t
                .bars
                .iter()
                .flat_map(|b| (0..STORED_VOICES).flat_map(move |v| b.voice(v).iter()))
            {
                let here = || beat.notes.iter().filter(move |n| on_staff(t.pitch(n), low));
                chords.push(here().map(|n| t.pitch(n)).collect::<Vec<u8>>());
                chords.push(
                    here()
                        .filter_map(|n| Some(t.pitch(&Note::new(n.string, n.grace?))))
                        .collect(),
                );
            }
            crate::gpinstr::tuning_for(usual, &chords)
        })
        .collect()
}

/// The channel strip: sixteen numbers from 0 to 1, with the equalizer, pan and volume among
/// them.
pub(crate) fn strip_values(t: &Track) -> [f32; 16] {
    let mut strip = [0.5f32; 16];
    for (k, &gi) in EQ_GPIF_INDEX.iter().enumerate() {
        strip[gi] = t.equalizer.knobs[k].clamp(0.0, 1.0);
    }
    strip[9] = if t.equalizer.on { 1.0 } else { 0.0 };
    strip[11] = (t.pan.clamp(-1.0, 1.0) + 1.0) * 0.5;
    strip[12] = t.volume.clamp(0.0, 1.0);
    strip
}

/// Index of a drum sound among all the drum kit's articulations, in writing order. A number
/// the kit doesn't have becomes the first snare.
fn drum_articulation(p: u8) -> usize {
    KIT.iter()
        .flat_map(|e| e.articulations)
        .position(|a| a.midi == p)
        .unwrap_or(0)
}

/// A drum track's instrument set and notation, as Guitar Pro writes them.
fn write_drum_kit(x: &mut String) {
    x.push_str(
        "<InstrumentSet><Name>Drums</Name><Type>drumKit</Type><LineCount>5</LineCount><Elements>",
    );
    for e in KIT {
        let _ = write!(
            x,
            "<Element><Name>{}</Name><Type>{}</Type><SoundbankName>{}</SoundbankName><Articulations>",
            e.name, e.kind, e.soundbank
        );
        for a in e.articulations {
            // Every sound of the kit is in the table of sounds.
            let (line, output) = drum(a.midi)
                .map(|d| (8 - d.pos as i32, d.gm))
                .unwrap_or((3, a.midi));
            let _ = write!(
                x,
                "<Articulation><Name>{}</Name><StaffLine>{line}</StaffLine><Noteheads>{}</Noteheads><TechniquePlacement>{}</TechniquePlacement><TechniqueSymbol>{}</TechniqueSymbol><InputMidiNumbers>{}</InputMidiNumbers><OutputRSESound>{}</OutputRSESound><OutputMidiNumber>{output}</OutputMidiNumber></Articulation>",
                a.name,
                a.heads,
                a.place,
                a.symbol,
                crate::drums::file_number(a.midi),
                a.rse
            );
        }
        x.push_str("</Articulations></Element>");
    }
    x.push_str("</Elements></InstrumentSet>");
    let _ = write!(
        x,
        "<NotationPatch><Name>{NOTATION}</Name><LineCount>5</LineCount><Elements>"
    );
    for (element, sounds) in NOTATION_SOUNDS {
        let _ = write!(x, "<Element><Name>{element}</Name><Articulations>");
        for &m in *sounds {
            if let Some(e) = KIT.iter().find(|e| e.name == *element)
                && let Some(a) = e.articulations.iter().find(|a| a.midi == m)
                && let Some(d) = drum(m)
            {
                let _ = write!(
                    x,
                    "<Articulation><Name>{}</Name><StaffLine>{}</StaffLine></Articulation>",
                    a.name,
                    8 - d.pos as i32
                );
            }
        }
        x.push_str("</Articulations></Element>");
    }
    x.push_str("</Elements></NotationPatch>");
}

/// A drum kit's sounds in order: a drum note names its sound by its place in them.
type Kit = Vec<Option<u8>>;

struct Ids {
    /// The sound (0: the first) playing the beats being written.
    variation: usize,
    beats: String,
    notes: String,
    rhythms: Vec<(Dur, bool, bool, u8)>,
    voices: String,
    bars: String,
    nbeats: usize,
    nnotes: usize,
    nvoices: usize,
    nbars: usize,
    /// The beat about to be written is slurred from the one before it (legato).
    legato_dest: bool,
    /// The strings whose notes on the beat about to be written are tied to the next beat.
    tie_origins: Vec<u8>,
    /// Seconds from the start of the song to the beat about to be written (for timers).
    beat_secs: u32,
    /// The track being written has a kit kept from its file: its sounds in order.
    kit: Option<Kit>,
}

impl Ids {
    fn rhythm(&mut self, b: &Beat) -> usize {
        let key = (b.dur, b.dotted, b.double_dot, b.tuplet);
        if let Some(i) = self.rhythms.iter().position(|r| *r == key) {
            return i;
        }
        self.rhythms.push(key);
        self.rhythms.len() - 1
    }
}

/// One entry of a track's diagram collection: a chord's name and the beat whose diagram it
/// shows. A name has an entry for each different diagram it is used with.
pub(crate) struct Chord<'a> {
    name: &'a str,
    beat: Option<&'a Beat>,
}

impl Chord<'_> {
    pub(crate) fn name(&self) -> &str {
        self.name
    }
}

/// What a beat's diagram holds, the strings counted from the lowest.
fn diagram_frets(t: &Track, beat: &Beat) -> Vec<(usize, u8)> {
    let n = t.strings().max(1);
    let mut out: Vec<(usize, u8)> = beat
        .diagram_frets(n)
        .iter()
        .enumerate()
        .filter_map(|(s, f)| f.map(|f| (n - 1 - s, f)))
        .collect();
    out.sort_unstable();
    out
}

/// Whether a beat says what its chord's diagram is: it shows one, or has frets chosen for it.
fn own_diagram(t: &Track, beat: &Beat) -> bool {
    beat.has_diagram() || (t.strings() == 6 && beat.chord_frets.is_some())
}

/// The entries of a track's collection, by name; their positions are the ids beats refer to.
pub(crate) fn track_chords(t: &Track) -> Vec<Chord<'_>> {
    let beats = || t.bars.iter().flat_map(|b| b.beats.iter());
    let mut names: Vec<&str> = beats().filter_map(|b| b.chord.as_deref()).collect();
    names.sort_unstable();
    names.dedup();
    let mut out = vec![];
    for name in names {
        let named = || beats().filter(|b| b.chord.as_deref() == Some(name));
        let mut seen: Vec<Vec<(usize, u8)>> = vec![];
        for beat in named().filter(|b| own_diagram(t, b)) {
            let frets = diagram_frets(t, beat);
            if !seen.contains(&frets) {
                seen.push(frets);
                out.push(Chord {
                    name,
                    beat: Some(beat),
                });
            }
        }
        if seen.is_empty() {
            // No beat says: the notes of the first one that has any.
            let beat = named().find(|b| !b.is_rest() || b.chord_frets.is_some());
            out.push(Chord { name, beat });
        }
    }
    out
}

/// The entry a beat with a chord refers to: the one with its diagram, or the name's first.
fn chord_id(t: &Track, chords: &[Chord], beat: &Beat) -> Option<usize> {
    let name = beat.chord.as_deref()?;
    let same = |c: &Chord| {
        c.beat
            .is_some_and(|b| diagram_frets(t, b) == diagram_frets(t, beat))
    };
    let exact = chords
        .iter()
        .position(|c| c.name == name && own_diagram(t, beat) && same(c));
    exact.or_else(|| chords.iter().position(|c| c.name == name))
}

/// The frets part of an entry's diagram, as XML.
pub(crate) fn diagram_shape(t: &Track, chord: &Chord) -> String {
    let x = diagram_xml(t, chord);
    x.split("<Property").next().unwrap_or_default().to_string()
}

/// A file's `<Item>` with one of its yes-or-no properties set.
fn set_shown(xml: &mut String, property: &str, value: bool) {
    let Some(at) = xml.find(&format!("name=\"{property}\"")) else {
        return;
    };
    let Some(from) = xml[at..]
        .find("value=\"")
        .map(|i| at + i + "value=\"".len())
    else {
        return;
    };
    let Some(to) = xml[from..].find('"').map(|i| from + i) else {
        return;
    };
    xml.replace_range(from..to, if value { "true" } else { "false" });
}

/// What a chord's `<Item>` holds. A file's own, with its fingering, is written back while the
/// diagram's frets are as they were; its description of the chord as long as the name is used.
fn chord_item(t: &Track, chord: &Chord) -> String {
    let kept = crate::gpkeep::of_track(t);
    let frets = chord.beat.map(|b| diagram_frets(t, b)).unwrap_or_default();
    let ours = diagram_xml(t, chord);
    match kept.and_then(|k| k.chord(chord.name, &frets, &diagram_shape(t, chord))) {
        Some(k) => {
            let mut x = k.inner.clone();
            for property in ["ShowName", "ShowDiagram"] {
                set_shown(
                    &mut x,
                    property,
                    ours.contains(&format!("name=\"{property}\" type=\"bool\" value=\"true\"")),
                );
            }
            x
        }
        None => {
            let description = kept.and_then(|k| k.description(chord.name));
            ours + &description.map_or_else(|| chord_description(chord.name), String::from)
        }
    }
}

/// Parts of the file that can be left out: chord names (written without chord
/// diagrams) and the score layout views (needed only to keep tracks hidden).
#[derive(Clone, Copy)]
pub struct GpOptions {
    /// Write chord names.
    pub chords: bool,
    /// Write the score layout views.
    pub views: bool,
}

impl GpOptions {
    /// What a normal save writes: chord names (Guitar Pro 8 opens them), and
    /// layout views only when they have something to hold: a hidden track, or bar widths or
    /// beat places from Design mode.
    pub fn safe(song: &Song) -> GpOptions {
        GpOptions {
            chords: true,
            views: song.tracks.iter().any(|t| !t.visible)
                || song
                    .master
                    .iter()
                    .any(|m| m.width_mm > 0.0 || !m.beat_pos.is_empty())
                || (0..song.tracks.len()).any(|k| song.has_own_layout(k)),
        }
    }
}

/// An entry's chord diagram (strings counted from the lowest, frets from the diagram's first
/// fret).
fn diagram_xml(t: &Track, chord: &Chord) -> String {
    let n = t.strings().max(1);
    let beat = chord.beat;
    // Strings counted from the lowest.
    let notes: Vec<(usize, u8)> = beat.map(|b| diagram_frets(t, b)).unwrap_or_default();
    let fretted: Vec<u8> = notes.iter().map(|x| x.1).filter(|&f| f > 0).collect();
    let max = fretted.iter().copied().max().unwrap_or(0);
    let lowest = fretted.iter().copied().min().unwrap_or(1);
    let first = beat.map_or(0, |b| b.chord_look.first_fret);
    // As the diagram had it when the frets fit under it, else worked out.
    let base = if first > 1 && lowest >= first && max < first + 5 {
        first - 1
    } else if max <= 5 {
        0
    } else {
        lowest.saturating_sub(1)
    };
    let show = beat.map(|b| b.chord_diagram).unwrap_or(false);
    let name_shown = !beat.map(|b| b.chord_name_hidden).unwrap_or(false);
    let mut x = format!(
        "<Diagram stringCount=\"{n}\" fretCount=\"5\" baseFret=\"{base}\" barsStates=\"{}\">",
        vec!["1"; n].join(" ")
    );
    for (s, f) in &notes {
        let _ = write!(
            x,
            "<Fret string=\"{s}\" fret=\"{}\"/>",
            f.saturating_sub(base)
        );
    }
    // The fingers, with a barre as one finger on two strings at a fret (as Guitar Pro 7 draws it).
    let look = beat.map(|b| &b.chord_look);
    let fingered = look.is_some_and(|l| n == 6 && (!l.fingers.is_empty() || !l.barres.is_empty()));
    if let Some(look) = look.filter(|_| fingered) {
        x.push_str("<Fingering>");
        for s in 0..n {
            let fret = notes.iter().find(|p| p.0 == s).map(|p| p.1);
            // Index on a barre's two ends when the finger isn't known; the thumb has no name we know.
            let barre_end = look.barres.iter().any(|b| {
                fret == Some(b.fret) && (usize::from(b.from) == s || usize::from(b.to) == s)
            });
            let finger = match look.fingers.get(s).copied().unwrap_or(-1) {
                1 => "Index",
                2 => "Middle",
                3 => "Ring",
                4 => "Pinky",
                _ if barre_end => "Index",
                _ => "None",
            };
            let shown = match fret {
                None => 4_294_967_295,
                Some(f) => u64::from(f.saturating_sub(base)),
            };
            let _ = write!(
                x,
                "<Position finger=\"{finger}\" fret=\"{shown}\" string=\"{s}\"/>"
            );
        }
        x.push_str("</Fingering>");
    }
    let show_fingers = look.is_some_and(|l| fingered && l.show_fingers);
    let _ = write!(
        x,
        "<Property name=\"ShowName\" type=\"bool\" value=\"{name_shown}\"/><Property name=\"ShowDiagram\" type=\"bool\" value=\"{show}\"/><Property name=\"ShowFingering\" type=\"bool\" value=\"{show_fingers}\"/></Diagram>"
    );
    x
}

/// What a chord is made of, as Guitar Pro 8 describes it after the diagram. Its Transpose renames
/// only chords described so. Empty for a name we can't describe the way Guitar Pro would: only
/// kinds of chord built from parts seen in its files are here.
fn chord_description(name: &str) -> String {
    let name = name.trim();
    let Some((_, kind, bass)) = crate::chordname::split_chord(name) else {
        return String::new();
    };
    let (third, fifth, seventh) = match kind.replace('♭', "b").as_str() {
        "" | "maj" => ("Major", "Perfect", None),
        "m" | "min" | "-" => ("Minor", "Perfect", None),
        "dim" => ("Minor", "Diminished", None),
        "7" => ("Major", "Perfect", Some("Minor")),
        "maj7" | "M7" | "7M" => ("Major", "Perfect", Some("Major")),
        "m7" | "min7" | "-7" => ("Minor", "Perfect", Some("Minor")),
        "m(maj7)" | "mMaj7" | "mmaj7" => ("Minor", "Perfect", Some("Major")),
        "m7b5" => ("Minor", "Diminished", Some("Minor")),
        "7b5" => ("Major", "Diminished", Some("Minor")),
        _ => return String::new(),
    };
    // A note's letter and accidental, as spelled in the name.
    let note = |tag: &str, spelled: &str| {
        let mut letters = spelled.chars();
        let step = letters.next().unwrap_or('C');
        let accidental = match letters.next() {
            Some('#' | '♯') => "Sharp",
            Some('b' | '♭') => "Flat",
            _ => "Natural",
        };
        format!("<{tag} step=\"{step}\" accidental=\"{accidental}\"/>")
    };
    let low = match bass {
        Some(_) => name.rsplit('/').next().unwrap_or(name),
        None => name,
    };
    let degree = |interval: &str, alteration: &str| {
        format!("<Degree interval=\"{interval}\" alteration=\"{alteration}\" omitted=\"false\"/>")
    };
    format!(
        "<Chord>{}{}{}{}{}</Chord>",
        note("KeyNote", name),
        note("BassNote", low),
        degree("Third", third),
        degree("Fifth", fifth),
        seventh.map(|a| degree("Seventh", a)).unwrap_or_default()
    )
}

/// The chords written for a track: none when chord names are left out.
fn chords_written(t: &Track, o: GpOptions) -> Vec<Chord<'_>> {
    if o.chords { track_chords(t) } else { vec![] }
}

/// The score as Guitar Pro XML.
#[cfg(test)]
pub fn gpif_xml(song: &Song) -> String {
    gpif_xml_with(song, GpOptions::safe(song))
}

/// The song with each track's lyrics (the editor's text) set on the beats they fall on, where a beat
/// has no syllable of its own.
fn lyrics_on_beats(song: &Song) -> Song {
    let mut out = song.clone();
    for ti in 0..out.tracks.len() {
        for ((bi, bj), syllable) in song.lyric_map(ti) {
            if let Some(beat) = out.tracks[ti]
                .bars
                .get_mut(bi)
                .and_then(|b| b.beats.get_mut(bj))
                && beat.lyric.is_none()
            {
                beat.lyric = Some(syllable);
            }
        }
    }
    out
}

/// The score of a .gp file as XML, written as the options say.
pub fn gpif_xml_with(song: &Song, o: GpOptions) -> String {
    // Lyrics typed in the editor go on the beats too, as Guitar Pro 7 writes them.
    let spread;
    let song = if song.tracks.iter().any(|t| !t.lyrics.trim().is_empty()) {
        spread = lyrics_on_beats(song);
        &spread
    } else {
        song
    };
    let mut x = String::with_capacity(256 * 1024);
    // Guitar Pro 8 shows numbered notation only in a file that requires revision 12026, and chord
    // names only in one that requires 12024 (with an older number it opens the file and ignores
    // them).
    let revision = if song.tracks.iter().any(crate::notation::has_numbered) {
        "<GPRevision required=\"12026\" recommended=\"12026\">12026</GPRevision>"
    } else if song.tracks.iter().any(|t| !chords_written(t, o).is_empty()) {
        "<GPRevision required=\"12024\" recommended=\"12024\">12025</GPRevision>"
    } else {
        "<GPRevision required=\"12021\" recommended=\"12023\">12025</GPRevision>"
    };
    let _ = write!(
        x,
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<GPIF>\n<GPVersion>7.0</GPVersion>\n{revision}\n<Encoding><EncodingDescription>GP7</EncodingDescription></Encoding>\n"
    );
    write_head(&mut x, song);

    // The string tuning of each staff of the instruments without strings.
    let tunings: Vec<Vec<Vec<u8>>> = song.tracks.iter().map(staff_tunings).collect();

    // Tracks.
    let connections = crate::midi::connections(&song.tracks);
    for (k, t) in song.tracks.iter().enumerate() {
        // What was read with the track goes back in its place (see `gpkeep.rs`).
        let kept = crate::gpkeep::of_track(t);
        // "Stringed", which only stringed instruments show here; others keep what their file had.
        let lines = if song.has_own_layout(k) {
            crate::gpkeep::changed_track_lines(song, k)
        } else {
            lines_to_write(song)
        };
        write_track_look(&mut x, k, t, kept, lines.as_deref());
        let pitched = crate::gpinstr::pitched(t.instrument);
        let sound_changes = write_sounds(&mut x, t, kept, &pitched);
        write_playback(&mut x, t, connections[k]);
        write_staves(&mut x, t, o, &pitched, &tunings[k]);
        write_automations(&mut x, t, kept, sound_changes);
    }
    x.push_str("</Tracks>\n");

    // Bars, voices, beats and notes.
    let mut ids = Ids {
        variation: 0,
        beats: String::new(),
        notes: String::new(),
        rhythms: vec![],
        voices: String::new(),
        bars: String::new(),
        nbeats: 0,
        nnotes: 0,
        nvoices: 0,
        nbars: 0,
        legato_dest: false,
        tie_origins: vec![],
        kit: None,
        beat_secs: 0,
    };
    let mut master = String::from("<MasterBars>\n");
    let track_chords: Vec<Vec<Chord>> = song.tracks.iter().map(|t| chords_written(t, o)).collect();
    // For each track, the drum kit kept from its file.
    let from_file: Vec<Option<Kit>> = song
        .tracks
        .iter()
        .map(|t| {
            let kept = crate::gpkeep::of_track(t);
            kept.and_then(|k| k.kit(t)).map(<[_]>::to_vec)
        })
        .collect();
    for bi in 0..song.master.len() {
        let mut bar_ids = vec![];
        write_track_bars(
            &mut ids,
            &mut bar_ids,
            song,
            bi,
            &from_file,
            &track_chords,
            &tunings,
        );
        write_master_bar(&mut master, song, bi, &bar_ids);
    }
    master.push_str("</MasterBars>\n");
    x.push_str(&master);
    write_pools(&mut x, &ids);
    write_tail(&mut x, song, o);
    x.push_str("</GPIF>\n");
    x
}

/// The numbers of bars on each line, as Guitar Pro lists them.
fn counts(lines: &[usize]) -> String {
    lines
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The lines of music to write in place of what the opened file had (or the app's usual): the
/// song's own, once they have been pinned (Design mode, or a file's) and aren't the file's.
fn lines_to_write(song: &Song) -> Option<Vec<usize>> {
    match crate::gpkeep::of_song(song) {
        Some(k) => k.changed_lines(song),
        None => song.explicit_lines(),
    }
}

fn write_head(x: &mut String, song: &Song) {
    // Song information. What was kept from an opened file goes back in its place.
    let kept = crate::gpkeep::of_song(song);
    let page_text = |tag: &str| match kept.and_then(|k| k.page_text(tag, song)) {
        Some(element) => element.to_string(),
        None => format!("<{tag}>{}</{tag}>", cdata("")),
    };
    let bars_per_line = match lines_to_write(song) {
        Some(l) => format!("<ScoreSystemsDefaultLayout>4</ScoreSystemsDefaultLayout><ScoreSystemsLayout>{}</ScoreSystemsLayout>", counts(&l)),
        None => kept
            .and_then(|k| k.bars_per_line(song))
            .unwrap_or("<ScoreSystemsDefaultLayout>4</ScoreSystemsDefaultLayout><ScoreSystemsLayout>4</ScoreSystemsLayout>")
            .to_string(),
    };
    let zoom = kept
        .and_then(|k| k.zoom())
        .unwrap_or("<ScoreZoomPolicy>Value</ScoreZoomPolicy><ScoreZoom>1</ScoreZoom>");
    let multi_voice = kept
        .and_then(|k| k.multi_voice())
        .unwrap_or("<MultiVoice>0</MultiVoice>");
    let _ = writeln!(
        x,
        "<Score><Title>{}</Title><SubTitle>{}</SubTitle><Artist>{}</Artist><Album>{}</Album><Words>{}</Words><Music>{}</Music><WordsAndMusic>{}</WordsAndMusic><Copyright>{}</Copyright><Tabber>{}</Tabber><Instructions>{}</Instructions><Notices>{}</Notices>{}{}{}{}{bars_per_line}{zoom}{multi_voice}</Score>",
        cdata(kept.map_or(song.title.as_str(), |k| k.title(song))),
        cdata(&song.subtitle),
        cdata(&song.artist),
        cdata(&song.album),
        cdata(&song.words),
        cdata(&song.music_by),
        cdata(""),
        cdata(&song.copyright),
        cdata(&song.tabbed_by),
        cdata(&song.instructions),
        cdata(&song.notice),
        page_text("FirstPageHeader"),
        page_text("FirstPageFooter"),
        page_text("PageHeader"),
        page_text("PageFooter"),
    );
    // Tempo changes.
    let ids: Vec<String> = (0..song.tracks.len()).map(|k| k.to_string()).collect();
    let _ = write!(
        x,
        "<MasterTrack>{}<Tracks>{}</Tracks><Automations>",
        if song.master.first().is_some_and(|m| m.pickup) {
            "<Anacrusis />"
        } else {
            ""
        },
        ids.join(" ")
    );
    let mut points = vec![(
        0usize,
        song.tempo,
        song.master.first().map(|m| m.tempo_ramp).unwrap_or(false),
    )];
    for (bi, mb) in song.master.iter().enumerate().skip(1) {
        if let Some(t) = mb.tempo {
            points.push((bi, t, mb.tempo_ramp));
        }
    }
    for (bi, t, ramp) in points {
        let _ = write!(
            x,
            "<Automation><Type>Tempo</Type><Linear>{ramp}</Linear><Bar>{bi}</Bar><Position>0</Position><Visible>true</Visible><Value>{t} 2</Value></Automation>"
        );
    }
    x.push_str("</Automations>");
    if let Some(effects) = kept.and_then(|k| k.master_effects(song)) {
        x.push_str(&effects);
    }
    x.push_str("</MasterTrack>\n<Tracks>\n");
}

fn write_track_look(
    x: &mut String,
    k: usize,
    t: &Track,
    kept: Option<&crate::gpkeep::KeptTrack>,
    lines: Option<&[usize]>,
) {
    let (ty, label) = inst_type(t.instrument);
    let drum = t.instrument == Instrument::Drums;
    let stringed = match t.has_strings() {
        true if t.stringed => "<UseOneChannelPerString />",
        true => "",
        false => kept.and_then(|k| k.one_channel(t)).unwrap_or(""),
    };
    // Each view has its own lines in Guitar Pro; a track without lines of its own gets the song's.
    let track_lines = match lines {
        Some(l) => format!(
            "<SystemsDefautLayout>3</SystemsDefautLayout><SystemsLayout>{}</SystemsLayout>",
            counts(l)
        ),
        None => kept
            .and_then(|k| k.bars_per_line(t))
            .unwrap_or(
                "<SystemsDefautLayout>3</SystemsDefautLayout><SystemsLayout>1</SystemsLayout>",
            )
            .to_string(),
    };
    let _ = write!(
        x,
        "<Track id=\"{k}\"><Name>{}</Name><ShortName>{}</ShortName><Color>{} {} {}</Color>{track_lines}<PalmMute>{}</PalmMute>{}{}{}<PlayingStyle>{}</PlayingStyle>{stringed}<IconId>{}</IconId>",
        cdata(&t.name),
        cdata(&t.short_name),
        t.color[0],
        t.color[1],
        t.color[2],
        t.palm_mute,
        // Guitar Pro leaves it out when it is 0, on every kind of track.
        if t.accentuation > 0.0 {
            format!("<AutoAccentuation>{}</AutoAccentuation>", t.accentuation)
        } else {
            String::new()
        },
        if t.auto_let_ring {
            "<LetRingThroughout />"
        } else {
            ""
        },
        if t.auto_brush { "<AutoBrush />" } else { "" },
        // Only the style names seen in Guitar Pro's own files; the others are written as Default.
        match t.playing_style {
            1 | 2 => PLAYING_STYLES[t.playing_style as usize].1,
            _ => "Default",
        },
        crate::trackicon::icon_of(t)
    );
    // The instrument: its family and how notes are shown.
    if let Some(set) = kept.and_then(|k| k.instrument_set(t)) {
        x.push_str(set);
    } else if drum {
        write_drum_kit(x);
    } else {
        let _ = write!(
            x,
            "<InstrumentSet><Name>{label}</Name><Type>{ty}</Type><LineCount>5</LineCount><Elements>"
        );
        x.push_str("<Element><Name>Pitched</Name><Type>pitched</Type><SoundbankName/><Articulations><Articulation><Name/><StaffLine>0</StaffLine><Noteheads>noteheadBlack noteheadHalf noteheadWhole</Noteheads><TechniquePlacement>outside</TechniquePlacement><TechniqueSymbol></TechniqueSymbol><InputMidiNumbers/><OutputRSESound/><OutputMidiNumber>0</OutputMidiNumber></Articulation></Articulations></Element>");
        x.push_str("</Elements></InstrumentSet>");
    }
    // Whole octaves and the rest, as Guitar Pro 8 splits them (both rounding to zero).
    let semitones = t.transposition() as i32;
    let _ = write!(
        x,
        "<Transpose><Chromatic>{}</Chromatic><Octave>{}</Octave></Transpose>",
        semitones % 12,
        semitones / 12
    );
    match kept.and_then(|k| k.mixer(t)) {
        Some(element) => x.push_str(&element),
        None => {
            let params: Vec<String> = strip_values(t).iter().map(|v| format!("{v:.6}")).collect();
            let _ = write!(
                x,
                "<RSE><ChannelStrip version=\"E56\"><Parameters>{}</Parameters></ChannelStrip></RSE>",
                params.join(" ")
            );
        }
    }
    x.push_str(
        kept.and_then(|k| k.forced_sound(t))
            .unwrap_or("<ForcedSound>-1</ForcedSound>"),
    );
}

/// A track's `<Sounds>` as it is saved, how a change names each sound, and the name of the
/// first should there be none.
pub(crate) fn sounds_element(
    t: &Track,
    kept: Option<&crate::gpkeep::KeptTrack>,
    pitched: &Option<crate::gpinstr::GpInstrument>,
) -> (String, Vec<String>, String) {
    let (_, label) = inst_type(t.instrument);
    let drum = t.instrument == Instrument::Drums;
    // Keyboards, voices and orchestra take Guitar Pro's sounds too; Guitar Pro 8 finds the
    // right one for a stringed instrument from our name.
    let (sound, sound_name, patch) = match &pitched {
        _ if drum => (DRUM_SOUND.to_string(), label, "Drumkit-Master"),
        Some(g) => (g.path.to_string(), g.sound, g.patch),
        None if t.instrument == Instrument::Mandolin => {
            ("Midi/Mandolin".to_string(), "Mandolin", "")
        }
        None => (format!("Midi/{label}"), label, ""),
    };
    let patch = if patch.is_empty() {
        String::new()
    } else {
        format!(
            "<RSE><SoundbankPatch>{patch}</SoundbankPatch><Pickups><OverloudPosition>0</OverloudPosition><Volumes>1 1</Volumes><Tones>1 1</Tones></Pickups></RSE>"
        )
    };
    let element = match kept.and_then(|k| k.sounds(t)) {
        Some(element) => with_sound(element, &t.patch()),
        None => {
            let chosen = t.patch();
            let program = if drum { 0 } else { chosen.program };
            let shown = if chosen.label.is_empty() && sound.starts_with("Midi/") {
                sound_name.to_string()
            } else {
                chosen.label.clone()
            };
            let (msb, lsb, shown) = (chosen.msb, chosen.lsb, cdata(&shown));
            format!(
                "<Sounds><Sound><Name>{}</Name><Label>{shown}</Label><Path>{sound}</Path><Role>Factory</Role><MIDI><LSB>{lsb}</LSB><MSB>{msb}</MSB><Program>{program}</Program></MIDI>{patch}</Sound></Sounds>",
                cdata(sound_name)
            )
        }
    };
    let (element, names) = with_further_sounds(&element, t);
    (element, names, format!("{sound};{sound_name};Factory"))
}

fn write_sounds(
    x: &mut String,
    t: &Track,
    kept: Option<&crate::gpkeep::KeptTrack>,
    pitched: &Option<crate::gpinstr::GpInstrument>,
) -> (Vec<SoundAt>, Vec<String>) {
    let (mut element, mut names, unnamed) = sounds_element(t, kept, pitched);
    if !t.plays_midi {
        element = in_guitar_pros_names(&element, &mut names);
    }
    x.push_str(&element);
    // How the changes name the sounds: at the start, then on the bars that change.
    let first_name = names.first().cloned().unwrap_or(unnamed);
    let name_of = |k: usize| names.get(k).cloned().unwrap_or_else(|| first_name.clone());
    let mut wanted = vec![(0, 0, name_of(t.first_sound()))];
    wanted.extend(t.bars.iter().enumerate().skip(1).filter_map(|(i, b)| {
        b.sound
            .map(usize::from)
            .filter(|&k| k < names.len())
            .map(|k| (i, 0, name_of(k)))
    }));
    // Those within a bar, on a beat after its first or inside one.
    for i in 0..t.bars.len() {
        for (tick, k) in t.changes_in_bar(i) {
            if k < names.len() {
                wanted.push((i, tick, name_of(k)));
            }
        }
    }
    (wanted, names)
}

fn write_playback(x: &mut String, t: &Track, m: crate::model::MidiSetup) {
    let _ = write!(
        x,
        "<MidiConnection><Port>{}</Port><PrimaryChannel>{}</PrimaryChannel><SecondaryChannel>{}</SecondaryChannel><ForeOneChannelPerString>{}</ForeOneChannelPerString></MidiConnection>",
        m.port, m.channel, m.effects, m.per_string
    );
    let state = if t.solo {
        "Solo"
    } else if t.mute {
        "Mute"
    } else {
        "Default"
    };
    // Which of Guitar Pro's two engines plays the track: its own sounds, with their pedals
    // ("RSE"), or a MIDI device.
    let engine = if t.plays_midi {
        "<AudioEngineState>MIDI</AudioEngineState>"
    } else {
        "<AudioEngineState>RSE</AudioEngineState>"
    };
    let _ = write!(x, "<PlaybackState>{state}</PlaybackState>{engine}");
    // Lyrics: the first of five lines.
    x.push_str("<Lyrics dispatched=\"true\">");
    for line in 0..5 {
        let (text, from) = if line == 0 {
            (t.lyrics.as_str(), t.lyrics_bar)
        } else {
            ("", 0)
        };
        let _ = write!(
            x,
            "<Line><Text>{}</Text><Offset>{from}</Offset></Line>",
            cdata(text)
        );
    }
    x.push_str("</Lyrics><Staves>");
}

fn write_staves(
    x: &mut String,
    t: &Track,
    o: GpOptions,
    pitched: &Option<crate::gpinstr::GpInstrument>,
    tunings: &[Vec<u8>],
) {
    let staves = if t.grand() { 2 } else { 1 };
    for staff in 0..staves {
        x.push_str("<Staff><Properties>");
        if let (Some(g), Some(tuning)) = (&pitched, tunings.get(staff)) {
            let pitches: Vec<String> = tuning.iter().map(|p| p.to_string()).collect();
            let _ = write!(
                x,
                "<Property name=\"CapoFret\"><Fret>0</Fret></Property><Property name=\"FretCount\"><Number>{}</Number></Property><Property name=\"PartialCapoFret\"><Fret>0</Fret></Property><Property name=\"PartialCapoStringFlags\"><Bitset>{}</Bitset></Property><Property name=\"Tuning\"><Pitches>{}</Pitches><Flat></Flat><Instrument>{}</Instrument><Label></Label><LabelVisible>true</LabelVisible></Property>",
                crate::gpinstr::FRETS,
                "0".repeat(tuning.len()),
                pitches.join(" "),
                if staff == 1 { "Bass" } else { g.tuned_as },
            );
        }
        if t.instrument == Instrument::Drums {
            // As Guitar Pro 8 writes a drum track's staff: six "strings" for the lines of the drum tab.
            x.push_str("<Property name=\"CapoFret\"><Fret>0</Fret></Property><Property name=\"FretCount\"><Number>24</Number></Property><Property name=\"PartialCapoFret\"><Fret>0</Fret></Property><Property name=\"PartialCapoStringFlags\"><Bitset></Bitset></Property><Property name=\"Tuning\"><Pitches>0 0 0 0 0 0</Pitches><Instrument>Undefined</Instrument><Label><![CDATA[]]></Label><LabelVisible>true</LabelVisible></Property>");
        }
        if t.has_strings() {
            let pitches: Vec<String> = t.tuning.iter().rev().map(|p| p.to_string()).collect();
            let _ = write!(
                x,
                "<Property name=\"CapoFret\"><Fret>{}</Fret></Property><Property name=\"FretCount\"><Number>{}</Number></Property><Property name=\"PartialCapoFret\"><Fret>{}</Fret></Property><Property name=\"PartialCapoStringFlags\"><Bitset>{}</Bitset></Property><Property name=\"Tuning\"><Pitches>{}</Pitches>{}<Instrument>{}</Instrument><Label>{}</Label><LabelVisible>{}</LabelVisible></Property>",
                t.capo,
                t.frets,
                t.partial_capo,
                // One digit per string, the lowest string first.
                (0..t.strings())
                    .rev()
                    .map(|k| if t.partial_capo_strings & (1 << k) != 0 {
                        '1'
                    } else {
                        '0'
                    })
                    .collect::<String>(),
                pitches.join(" "),
                if t.tuning_flat { "<Flat></Flat>" } else { "" },
                if t.instrument == Instrument::Bass {
                    "Bass"
                } else {
                    "Guitar"
                },
                cdata(&t.tuning_label),
                t.tuning_label_visible
            );
        }
        // Chord names used by the track. Guitar Pro 8 shows them only if they are listed in
        // the working set too (there without ids).
        let diagrams: Vec<(String, String)> = chords_written(t, o)
            .iter()
            .map(|c| (c.name.to_string(), chord_item(t, c)))
            .collect();
        let escaped = |n: &str| {
            n.replace('&', "&amp;")
                .replace('"', "&quot;")
                .replace('<', "&lt;")
        };
        x.push_str("<Property name=\"ChordCollection\"><Items/></Property><Property name=\"ChordWorkingSet\"><Items/></Property><Property name=\"DiagramCollection\"><Items>");
        for (i, (name, diagram)) in diagrams.iter().enumerate() {
            let _ = write!(
                x,
                "<Item id=\"{i}\" name=\"{}\">{diagram}</Item>",
                escaped(name)
            );
        }
        x.push_str("</Items></Property><Property name=\"DiagramWorkingSet\"><Items>");
        let kept = crate::gpkeep::of_track(t).filter(|_| !diagrams.is_empty());
        let working: Vec<(String, String)> = match kept {
            Some(k) => k.working_set(&diagrams),
            None => diagrams.clone(),
        };
        for (name, diagram) in &working {
            let _ = write!(x, "<Item name=\"{}\">{diagram}</Item>", escaped(name));
        }
        x.push_str("</Items></Property>");
        if pitched.is_some() {
            let _ = write!(
                x,
                "<Property name=\"TuningFlat\"><Enable /></Property><Name>{}</Name>",
                cdata("Standard")
            );
        }
        if t.instrument == Instrument::Drums {
            x.push_str("<Name><![CDATA[]]></Name>");
        }
        if t.has_strings() {
            if t.tuning_flat {
                x.push_str("<Property name=\"TuningFlat\"><Enable /></Property>");
            }
            let _ = write!(
                x,
                "<Name>{}</Name>",
                cdata(if tuning_name(&t.tuning).contains('(') {
                    "Standard"
                } else {
                    ""
                })
            );
        }
        x.push_str("</Properties></Staff>");
    }
}

fn write_automations(
    x: &mut String,
    t: &Track,
    kept: Option<&crate::gpkeep::KeptTrack>,
    sound_changes: (Vec<SoundAt>, Vec<String>),
) {
    let (mut wanted, names) = sound_changes;
    // A file that listed no changes is given none, until the song has some.
    if kept.is_some_and(|k| k.sounds(t).is_some() && !k.has_automations()) && !t.switches() {
        wanted.clear();
    }
    let has = |sound: &str| names.is_empty() || names.iter().any(|n| n == sound);
    let mut list = match kept {
        Some(k) => k.automations(t, &wanted, has),
        None => wanted
            .iter()
            .map(|(bar, ticks, sound)| (*bar, sound_change_at(*bar, *ticks, sound)))
            .collect(),
    };
    list.sort_by_key(|c| c.0);
    let automations = if list.is_empty() {
        String::new()
    } else {
        format!(
            "<Automations>\n{}</Automations>",
            list.into_iter().map(|c| c.1).collect::<String>()
        )
    };
    let _ = writeln!(x, "</Staves>{automations}</Track>");
}

#[allow(clippy::too_many_arguments)]
fn write_track_bars(
    ids: &mut Ids,
    bar_ids: &mut Vec<String>,
    song: &Song,
    bi: usize,
    from_file: &[Option<Kit>],
    track_chords: &[Vec<Chord>],
    tunings: &[Vec<Vec<u8>>],
) {
    let mb = &song.master[bi];
    for (ti, ((t, chords), tunings)) in song
        .tracks
        .iter()
        .zip(track_chords)
        .zip(tunings)
        .enumerate()
    {
        let key = mb.key;
        let staves: Vec<(Option<bool>, &str)> = if t.grand() {
            vec![(Some(false), "G2"), (Some(true), "F4")]
        } else {
            let clef = match t.clef() {
                Clef::Percussion => "Neutral",
                c if c.is_bass() => "F4",
                _ => "G2",
            };
            vec![(None, clef)]
        };
        ids.kit = from_file[ti].clone();
        // Guitar Pro also notes on every beat which of the track's sounds plays it.
        ids.variation = t.sound_at(bi);
        for (low, clef) in staves {
            let strings = tunings.get((low == Some(true)) as usize).map(Vec::as_slice);
            let bar = &t.bars[bi];
            // A repeat sign: two-bar repeats come in pairs, a first and a second.
            let paired = || {
                t.bars[..bi]
                    .iter()
                    .rev()
                    .take_while(|b| b.simile == Simile::Two)
                    .count()
                    % 2
                    == 1
            };
            let simile = match bar.simile {
                Simile::None => "",
                Simile::One => "<SimileMark>Simple</SimileMark>",
                _ if paired() => "<SimileMark>SecondOfDouble</SimileMark>",
                _ => "<SimileMark>FirstOfDouble</SimileMark>",
            };
            // Guitar Pro writes no voices under a repeat sign. Anything hidden under one
            // here is still written, so that it isn't lost.
            let plain = (0..STORED_VOICES).all(|v| {
                bar.voice(v).iter().all(|b| {
                    b.is_rest() && b.chord.is_none() && b.text.is_none() && b.lyric.is_none()
                })
            });
            // A bar that had no beats in its file, and still holds only its one rest, is written as it was.
            let blank = crate::gpkeep::of_bar(bar).is_some_and(|k| k.blank())
                && bar.beats.len() == 1
                && !t.grand();
            let bare = plain && (bar.simile != Simile::None || blank);
            let mut vids = vec![];
            for v in staff_voices(t, bar, low) {
                let Some(v) = v.filter(|_| !bare) else {
                    vids.push("-1".to_string());
                    continue;
                };
                let mut beat_ids = vec![];
                let mut tick = 0;
                // A voice holding one rest is a placeholder for a silent bar, of whatever length
                // Guitar Pro 5 gave it; Guitar Pro 8 has no such thing, so the rest is written
                // as long as the bar.
                let own = bar.voice(v);
                let filled: Vec<Beat>;
                let beats: &[Beat] = match own.as_slice() {
                    [only]
                        if only.is_rest()
                            && only.tuplet == 0
                            && only.ticks() != song.master[bi].ticks() =>
                    {
                        filled = split_ticks(song.master[bi].ticks())
                            .into_iter()
                            .enumerate()
                            .map(|(k, (dur, dotted))| {
                                let first = Beat {
                                    dur,
                                    dotted,
                                    double_dot: false,
                                    ..only.clone()
                                };
                                if k == 0 {
                                    first
                                } else {
                                    Beat {
                                        dotted,
                                        ..Beat::rest(dur)
                                    }
                                }
                            })
                            .collect();
                        &filled
                    }
                    _ => own.as_slice(),
                };
                for (j, beat) in beats.iter().enumerate() {
                    // The sound that plays this beat: a change within the bar takes effect on its beat.
                    if t.instrument != Instrument::Drums {
                        ids.variation = t.sound_at_tick(bi, tick);
                    }
                    tick += beat.ticks();
                    // On a grand staff each staff keeps the notes on its side of middle C.
                    let mut notes: Vec<&Note> = beat
                        .notes
                        .iter()
                        .filter(|n| on_staff(t.pitch(n), low))
                        .collect();
                    // Low string first, as Guitar Pro 8 lists a chord (it shows the first one in the numbered lane).
                    notes.sort_by_key(|n| std::cmp::Reverse(n.string));
                    let graced: Vec<Note> = notes
                        .iter()
                        .filter_map(|n| {
                            let g = n.grace?;
                            let mut m = Note::new(n.string, g);
                            m.tie = false;
                            m.dead = n.fx.grace_dead;
                            // How it moves into the note is written on the grace note itself, as
                            // Guitar Pro 7 does: a legato slide, a hammer-on, or a bend up to the
                            // note's pitch (in quarter tones).
                            match n.fx.grace_move {
                                1 => m.slide = true,
                                2 => {
                                    m.bend =
                                        num::fit::<u8>(u32::from(n.fret.abs_diff(g).min(12)) * 2)
                                }
                                3 => m.hammer = true,
                                _ => {}
                            }
                            Some(m)
                        })
                        .collect();
                    if !graced.is_empty() {
                        // How the first grace note is played says how the beat's are: its length
                        // (a sixteenth or else a thirty-second), its own dynamic, and whether it
                        // falls on the beat.
                        let first = notes.iter().find(|n| n.grace.is_some());
                        let (len, dyn_n) =
                            first.map_or((0, 0), |n| (n.fx.grace_len, n.fx.grace_dyn));
                        let dynamic = Dynamic::ALL
                            .get(usize::from(dyn_n).wrapping_sub(1))
                            .copied()
                            .unwrap_or(beat.dynamic);
                        let mut gb = Beat {
                            notes: graced.clone(),
                            dynamic,
                            ..Beat::rest(if len == 3 {
                                Dur::Sixteenth
                            } else {
                                Dur::ThirtySecond
                            })
                        };
                        gb.fx.grace_on_beat = beat.fx.grace_on_beat;
                        let refs: Vec<&Note> = graced.iter().collect();
                        beat_ids.push(write_beat_ex(
                            ids, t, &gb, &refs, chords, key, false, true, strings,
                        ));
                    }
                    // Legato from the previous beat of this voice (maybe in the previous bar).
                    let prev = if j > 0 {
                        bar.voice(v).get(j - 1)
                    } else if bi > 0 {
                        t.bars[bi - 1].voice(v).last()
                    } else {
                        None
                    };
                    ids.legato_dest = prev
                        .map(|p| p.notes.iter().any(|n| n.fx.legato))
                        .unwrap_or(false);
                    if beat.fx.timer {
                        let before = bar.beat_start(v, j);
                        ids.beat_secs = seconds_at(song, bi, before);
                    }
                    // The strings tied on from this beat: Guitar Pro marks both ends of a tie.
                    let next = bar
                        .voice(v)
                        .get(j + 1)
                        .or_else(|| t.bars.get(bi + 1).and_then(|b| b.voice(v).first()));
                    ids.tie_origins = next
                        .map(|b| b.notes.iter().filter(|n| n.tie).map(|n| n.string).collect())
                        .unwrap_or_default();
                    beat_ids.push(write_beat_ex(
                        ids,
                        t,
                        beat,
                        &notes,
                        chords,
                        key,
                        v == 0 && low != Some(true),
                        false,
                        strings,
                    ));
                    ids.tie_origins.clear();
                }
                let vid = ids.nvoices;
                ids.nvoices += 1;
                let list: Vec<String> = beat_ids.iter().map(|b| b.to_string()).collect();
                let _ = writeln!(
                    ids.voices,
                    "<Voice id=\"{vid}\"><Beats>{}</Beats></Voice>",
                    list.join(" ")
                );
                vids.push(vid.to_string());
            }
            let settings = crate::gpkeep::of_bar(bar)
                .and_then(|k| k.settings((low == Some(true)) as usize))
                .unwrap_or("");
            let id = ids.nbars;
            ids.nbars += 1;
            // The bar's own clef and its octave sign (drums keep theirs).
            let own = bar
                .clef
                .filter(|_| low.is_none() && t.clef() != Clef::Percussion);
            let clef = own.map_or(clef, |c| c.sign.name());
            let ottavia = match own.map_or(0, |c| c.ottava) {
                1 => "<Ottavia>8va</Ottavia>",
                2 => "<Ottavia>15ma</Ottavia>",
                -1 => "<Ottavia>8vb</Ottavia>",
                -2 => "<Ottavia>15mb</Ottavia>",
                _ => "",
            };
            // A grand staff's clefs are the file's, kept: a bar without one of its own carries on.
            let kept = t.grand().then(|| {
                let staff = (low == Some(true)) as usize;
                t.bars[..=bi]
                    .iter()
                    .rev()
                    .find_map(|b| crate::gpkeep::of_bar(b).and_then(|k| k.clef(staff)))
            });
            let clefs = kept
                .flatten()
                .map_or_else(|| format!("<Clef>{clef}</Clef>{ottavia}"), String::from);
            let _ = writeln!(
                ids.bars,
                "<Bar id=\"{id}\">{clefs}{simile}<Voices>{}</Voices>{settings}</Bar>",
                vids.join(" ")
            );
            bar_ids.push(id.to_string());
        }
    }
}

fn write_master_bar(master: &mut String, song: &Song, bi: usize, bar_ids: &[String]) {
    let mb = &song.master[bi];
    // The bar's settings shared by all tracks.
    let spelling = crate::gpkeep::of_master_bar(mb)
        .and_then(|k| k.transpose_as(mb))
        .map(String::from)
        .unwrap_or_else(|| {
            format!(
                "<TransposeAs>{}</TransposeAs>",
                if mb.key < 0 { "Flats" } else { "Sharps" }
            )
        });
    let _ = write!(
        master,
        "<MasterBar><Key><AccidentalCount>{}</AccidentalCount><Mode>{}</Mode>{spelling}</Key><Time>{}/{}</Time>",
        mb.key,
        if mb.key_minor { "Minor" } else { "Major" },
        mb.num,
        mb.den
    );
    if mb.double_bar {
        master.push_str("<DoubleBar/>");
    }
    if let Some(m) = &mb.marker {
        let _ = write!(
            master,
            "<Section><Letter>{}</Letter><Text>{}</Text></Section>",
            cdata(""),
            cdata(m)
        );
    }
    if mb.repeat_open || mb.repeat_close > 0 {
        let _ = write!(
            master,
            "<Repeat start=\"{}\" end=\"{}\" count=\"{}\"/>",
            mb.repeat_open,
            mb.repeat_close > 0,
            mb.repeat_close.max(if mb.repeat_close > 0 { 2 } else { 0 })
        );
    }
    if mb.endings != 0 {
        let list: Vec<String> = (0..8)
            .filter(|k| mb.endings & (1 << k) != 0)
            .map(|k| (k + 1).to_string())
            .collect();
        let _ = write!(
            master,
            "<AlternateEndings>{}</AlternateEndings>",
            list.join(" ")
        );
    }
    if mb.direction_target != DirTarget::None || mb.direction_jump != DirJump::None {
        master.push_str("<Directions>");
        if let Some(t) = direction_target_name(mb.direction_target) {
            let _ = write!(master, "<Target>{t}</Target>");
        }
        if let Some(j) = direction_jump_name(mb.direction_jump) {
            let _ = write!(master, "<Jump>{j}</Jump>");
        }
        master.push_str("</Directions>");
    }
    if mb.triplet_feel {
        master.push_str("<TripletFeel>Triplet8th</TripletFeel>");
    }
    let _ = write!(master, "<Bars>{}</Bars>", bar_ids.join(" "));
    // Fermatas over the beats of the first track that has them.
    let fermatas: Vec<(u32, f32)> = song
        .tracks
        .first()
        .map(|t| {
            let mut tick = 0;
            let mut v = vec![];
            for b in &t.bars[bi].beats {
                if b.fermata {
                    v.push((tick, b.fermata_len));
                }
                tick += b.ticks();
            }
            v
        })
        .unwrap_or_default();
    if !fermatas.is_empty() {
        master.push_str("<Fermatas>");
        for (tk, len) in fermatas {
            // The offset counts quarter notes from the bar's start, as a fraction in lowest terms
            // (`0/1`, `1/2`, `2/1`), as Guitar Pro writes it.
            let g = crate::gpsv::gcd(tk, QUARTER).max(1);
            let _ = write!(
                master,
                // Guitar Pro 8 writes the type Medium for all of them; the length tells them apart.
                "<Fermata><Type>Medium</Type><Offset>{}/{}</Offset><Length>{}</Length></Fermata>",
                tk / g,
                QUARTER / g,
                len.clamp(0.0, 1.0)
            );
        }
        master.push_str("</Fermatas>");
    }
    master.push_str("</MasterBar>\n");
}

fn write_pools(x: &mut String, ids: &Ids) {
    let _ = write!(
        x,
        "<Bars>\n{}</Bars>\n<Voices>\n{}</Voices>\n<Beats>\n{}</Beats>\n<Notes>\n{}</Notes>\n<Rhythms>\n",
        ids.bars, ids.voices, ids.beats, ids.notes
    );
    for (i, (d, dot, dd, tup)) in ids.rhythms.iter().enumerate() {
        let _ = write!(
            x,
            "<Rhythm id=\"{i}\"><NoteValue>{}</NoteValue>",
            note_value(*d)
        );
        if *dd {
            x.push_str("<AugmentationDot count=\"2\"/>");
        } else if *dot {
            x.push_str("<AugmentationDot count=\"1\"/>");
        }
        if *tup > 0 {
            let den = crate::model::tuplet_time(*tup);
            let _ = write!(x, "<PrimaryTuplet num=\"{tup}\" den=\"{den}\"/>");
        }
        x.push_str("</Rhythm>\n");
    }
    x.push_str("</Rhythms>\n");
}

fn write_tail(x: &mut String, song: &Song, o: GpOptions) {
    if let Some(element) = crate::gpkeep::of_song(song).and_then(|k| k.views_element(song)) {
        x.push_str(element);
    } else if o.views {
        x.push_str("<ScoreViews>");
        for k in 0..=song.tracks.len() {
            let _ = write!(x, "<ScoreView id=\"{k}\"/>");
        }
        x.push_str("</ScoreViews>\n");
    }
    // This app's stylesheet rides along as an XML comment inside the score, so
    // the file holds nothing other programs don't expect. Left out when standard.
    if song.style != crate::style::Stylesheet::standard()
        && let Ok(json) = serde_json::to_string(&song.style)
    {
        let _ = writeln!(x, "<!--{STYLE_MARK}{}-->", hex(json.as_bytes()));
    }
    // Marks only this app keeps, also as a hidden note.
    if let Some(c) = crate::extras::comment(song) {
        x.push_str(&c);
    }
}

/// Marks the stylesheet comment in score.gpif; the JSON follows in hexadecimal
/// (which can never contain "--", the one thing a comment may not hold).
pub const STYLE_MARK: &str = "AduaStylesheet:";
/// The mark in files saved under the app's old name.
const OLD_STYLE_MARK: &str = "GuitarCraftStylesheet:";

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Reads the stylesheet comment back from a score's XML, if there is one.
pub fn style_from_xml(xml: &str) -> Option<crate::style::Stylesheet> {
    let start = [STYLE_MARK, OLD_STYLE_MARK]
        .iter()
        .find_map(|m| Some(xml.find(m)? + m.len()))?;
    let end = start + xml[start..].find("-->")?;
    let digits = xml[start..end].trim().as_bytes();
    let bytes: Option<Vec<u8>> = digits
        .chunks(2)
        .map(|c| {
            std::str::from_utf8(c)
                .ok()
                .and_then(|t| u8::from_str_radix(t, 16).ok())
        })
        .collect();
    let st: crate::style::Stylesheet = serde_json::from_slice(&bytes?).ok()?;
    Some(st.fixed())
}

/// A direction target's name in a Guitar Pro file.
pub fn direction_target_name(t: DirTarget) -> Option<&'static str> {
    match t {
        DirTarget::Segno => Some("Segno"),
        DirTarget::SegnoSegno => Some("SegnoSegno"),
        DirTarget::Coda => Some("Coda"),
        DirTarget::DoubleCoda => Some("DoubleCoda"),
        DirTarget::Fine => Some("Fine"),
        _ => None,
    }
}

/// A direction jump's name in a Guitar Pro file.
pub fn direction_jump_name(j: DirJump) -> Option<&'static str> {
    match j {
        DirJump::DaCapo => Some("DaCapo"),
        DirJump::DaCapoAlFine => Some("DaCapoAlFine"),
        DirJump::DaCapoAlCoda => Some("DaCapoAlCoda"),
        DirJump::DaCapoAlDoubleCoda => Some("DaCapoAlDoubleCoda"),
        DirJump::DalSegno => Some("DaSegno"),
        DirJump::DalSegnoAlFine => Some("DaSegnoAlFine"),
        DirJump::DalSegnoAlCoda => Some("DaSegnoAlCoda"),
        DirJump::DalSegnoSegno => Some("DaSegnoSegno"),
        DirJump::DaCoda => Some("DaCoda"),
        DirJump::DaDoubleCoda => Some("DaDoubleCoda"),
        DirJump::None => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn write_beat_ex(
    ids: &mut Ids,
    t: &Track,
    beat: &Beat,
    notes: &[&Note],
    chords: &[Chord],
    key: i8,
    marks: bool,
    grace: bool,
    strings: Option<&[u8]>,
) -> usize {
    let id = ids.nbeats;
    ids.nbeats += 1;
    let r = ids.rhythm(beat);
    let mut x = format!(
        "<Beat id=\"{id}\"><Dynamic>{}</Dynamic><Rhythm ref=\"{r}\"/>",
        dyn_name(beat.dynamic)
    );
    if grace {
        x.push_str(if beat.fx.grace_on_beat {
            "<GraceNotes>OnBeat</GraceNotes>"
        } else {
            "<GraceNotes>BeforeBeat</GraceNotes>"
        });
    }
    if marks {
        if let Some(c) = chord_id(t, chords, beat) {
            let _ = write!(x, "<Chord><![CDATA[{c}]]></Chord>");
        }
        if let Some(text) = &beat.text {
            let _ = write!(x, "<FreeText>{}</FreeText>", cdata(text));
        }
        match beat.hairpin {
            Hairpin::Crescendo => x.push_str("<Hairpin>Crescendo</Hairpin>"),
            Hairpin::Diminuendo => x.push_str("<Hairpin>Decrescendo</Hairpin>"),
            Hairpin::None => {}
        }
    }
    if ids.variation != 0 {
        let _ = write!(x, "<Variation>{}</Variation>", ids.variation);
    }
    match beat.ottava {
        2 => x.push_str("<Ottavia>15ma</Ottavia>"),
        1 => x.push_str("<Ottavia>8va</Ottavia>"),
        -1 => x.push_str("<Ottavia>8vb</Ottavia>"),
        -2 => x.push_str("<Ottavia>15mb</Ottavia>"),
        _ => {}
    }
    if beat.tremolo {
        x.push_str("<Tremolo>1/8</Tremolo>");
    }
    if beat.fade_in {
        x.push_str("<Fadding>FadeIn</Fadding>");
    }
    // Legato, as Guitar Pro 8 writes it: on the beat the slur starts from
    // (origin) and on the beat it goes to (destination), just before the notes.
    let origin = !grace && notes.iter().any(|n| n.fx.legato);
    let dest = !grace && std::mem::take(&mut ids.legato_dest);
    if origin || dest {
        let _ = write!(x, "<Legato origin=\"{origin}\" destination=\"{dest}\" />");
    }
    // Wah-wah, as Guitar Pro 8 writes it: <Wah>Open</Wah> or <Wah>Closed</Wah>.
    match beat.fx.wah {
        1 => x.push_str("<Wah>Open</Wah>"),
        2 => x.push_str("<Wah>Closed</Wah>"),
        _ => {}
    }
    // Arpeggio, as Guitar Pro 8 writes it: <Arpeggio>Down</Arpeggio> (low
    // string to high) or <Arpeggio>Up</Arpeggio>.
    let arpeggio = if grace { 0 } else { beat.fx.arpeggio };
    match arpeggio {
        1 => x.push_str("<Arpeggio>Down</Arpeggio>"),
        2 => x.push_str("<Arpeggio>Up</Arpeggio>"),
        _ => {}
    }
    // Golpe, as Guitar Pro 8 writes it: <Golpe>Finger</Golpe> or <Golpe>Thumb</Golpe>.
    if !grace {
        match beat.fx.golpe {
            1 => x.push_str("<Golpe>Finger</Golpe>"),
            2 => x.push_str("<Golpe>Thumb</Golpe>"),
            _ => {}
        }
    }
    // Timer, as Guitar Pro 8 writes it: <Timer>time</Timer>. The person's file
    // had one on the first beat (0), so the unit isn't known yet; whole
    // seconds are written, as the timer shows minutes and seconds.
    if !grace && beat.fx.timer {
        let _ = write!(x, "<Timer>{}</Timer>", ids.beat_secs);
    }
    // The whammy bar, as Guitar Pro 8 writes it: an origin, a middle and a destination, each with
    // where along the beat (in percent) it is reached. A bar of other shapes is squeezed into
    // those: its start, its deepest point (from where it gets there to where it leaves) and its end.
    if !grace && beat.fx.whammy {
        let pts = beat.fx.whammy_shape();
        let deep = if pts.len() == 3 {
            pts[1].1
        } else {
            pts.iter().map(|p| p.1).min().unwrap_or(0)
        };
        let first = pts.iter().find(|p| p.1 == deep).map_or(0, |p| p.0);
        let last = pts.iter().rfind(|p| p.1 == deep).map_or(0, |p| p.0);
        let (start, end) = (
            pts.first().copied().unwrap_or((0, 0)),
            pts.last().copied().unwrap_or((60, 0)),
        );
        let percent = |at: u8| f32::from(at) * 100.0 / 60.0;
        let _ = write!(
            x,
            "<Whammy originValue=\"{:.6}\" middleValue=\"{:.6}\" destinationValue=\"{:.6}\" originOffset=\"{:.6}\" middleOffset1=\"{:.6}\" middleOffset2=\"{:.6}\" destinationOffset=\"{:.6}\" />",
            f32::from(start.1),
            f32::from(deep),
            f32::from(end.1),
            percent(start.0),
            percent(first),
            percent(last),
            percent(end.0),
        );
    }
    // A stem the person forced, as Guitar Pro 8 writes it (before the notes): its own choice stays
    // undefined and the forced direction is the user's.
    if marks && !notes.is_empty() && beat.fx.stem != 0 {
        let dir = if beat.fx.stem == 1 {
            "Upward"
        } else {
            "Downward"
        };
        let _ = write!(
            x,
            "<TransposedPitchStemOrientation>Undefined</TransposedPitchStemOrientation><UserTransposedPitchStemOrientation>{dir}</UserTransposedPitchStemOrientation><ConcertPitchStemOrientation>Undefined</ConcertPitchStemOrientation>"
        );
    }
    if !notes.is_empty() {
        let mut nids = vec![];
        // Where each note sits, for a staff Guitar Pro tunes.
        let sounding: Vec<u8> = notes.iter().map(|n| t.pitch(n)).collect();
        let places = strings
            .and_then(|s| crate::gpinstr::place(s, &sounding))
            .unwrap_or_default();
        for (k, n) in notes.iter().enumerate() {
            nids.push(write_note(ids, t, beat, n, key, places.get(k).copied()).to_string());
        }
        let _ = write!(x, "<Notes>{}</Notes>", nids.join(" "));
    }
    let mut props = String::new();
    match beat.stroke {
        Stroke::Down => {
            props.push_str("<Property name=\"Brush\"><Direction>Down</Direction></Property>")
        }
        Stroke::Up => {
            props.push_str("<Property name=\"Brush\"><Direction>Up</Direction></Property>")
        }
        Stroke::None => {}
    }
    match beat.pick {
        PickStroke::Down => {
            props.push_str("<Property name=\"PickStroke\"><Direction>Down</Direction></Property>")
        }
        PickStroke::Up => {
            props.push_str("<Property name=\"PickStroke\"><Direction>Up</Direction></Property>")
        }
        PickStroke::None => {}
    }
    match beat.technique {
        Technique::Tap => props.push_str("<Property name=\"Tapped\"><Enable/></Property>"),
        Technique::Slap => props.push_str("<Property name=\"Slapped\"><Enable/></Property>"),
        Technique::Pop => props.push_str("<Property name=\"Popped\"><Enable/></Property>"),
        Technique::None => {}
    }
    // The pickup settings, when they aren't the usual 0.5.
    if beat.fx.pickup_volume.is_some() || beat.fx.pickup_tone.is_some() {
        for (name, v) in [
            ("PrimaryPickupVolume", beat.fx.pickup_volume),
            ("PrimaryPickupTone", beat.fx.pickup_tone),
        ] {
            let _ = write!(
                props,
                "<Property name=\"{name}\"><Float>{:.6}</Float></Property>",
                v.unwrap_or(0.5).clamp(0.0, 1.0)
            );
        }
    }
    if !props.is_empty() {
        let _ = write!(x, "<Properties>{props}</Properties>");
    }
    // The syllable sung on it, after the properties as Guitar Pro 7 writes it.
    if marks && let Some(l) = &beat.lyric {
        let _ = write!(x, "<Lyrics><Line>{}</Line></Lyrics>", cdata(l));
    }
    // With an arpeggio Guitar Pro 8 adds two settings after the properties
    // (most likely its speed and start, from the Arpeggio window); these are
    // the values it wrote in the person's file (479 down, 478 up, and 1).
    // The person's pictures of the Arpeggio window show what they are: the
    // duration (480 to the quarter note) and the start time (1 starts on time,
    // 0 falls on time).
    if arpeggio != 0 {
        let len = match beat.fx.arp_len {
            0 => {
                if arpeggio == 1 {
                    479
                } else {
                    478
                }
            }
            n => n,
        };
        let start = (1.0 - beat.fx.arp_falls).clamp(0.0, 1.0);
        let start = format!("{start:.6}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string();
        let _ = write!(
            x,
            "<XProperties><XProperty id=\"687931393\"><Int>{len}</Int></XProperty><XProperty id=\"687931394\"><Float>{start}</Float></XProperty></XProperties>"
        );
    }
    x.push_str("</Beat>\n");
    ids.beats.push_str(&x);
    id
}

/// Whole seconds from the start of the song (first time through) to `tick`
/// ticks into bar `bi`.
fn seconds_at(song: &Song, bi: usize, tick: u32) -> u32 {
    let tempos = song.tempos();
    let secs =
        |b: usize, ticks: u32| ticks as f64 / QUARTER as f64 * 60.0 / tempos.at(b).max(1) as f64;
    let total: f64 = (0..bi)
        .map(|b| secs(b, song.master[b].ticks()))
        .sum::<f64>()
        + secs(bi, tick);
    num::whole::<u32>(total.floor())
}

/// Guitar Pro's letter for a finger (1 thumb ... 5 little finger).
pub fn finger_letter(f: u8) -> Option<&'static str> {
    ["P", "I", "M", "A", "C"]
        .get((f as usize).checked_sub(1)?)
        .copied()
}

/// A finger from Guitar Pro's letter (0 = none).
pub fn finger_from_letter(s: &str) -> u8 {
    match s.trim() {
        "P" | "p" | "T" | "t" => 1,
        "I" | "i" => 2,
        "M" | "m" => 3,
        "A" | "a" => 4,
        "C" | "c" | "E" | "e" | "X" | "x" | "O" | "o" => 5,
        _ => 0,
    }
}

fn write_note(
    ids: &mut Ids,
    t: &Track,
    beat: &Beat,
    n: &Note,
    key: i8,
    place: Option<(usize, u8)>,
) -> usize {
    let id = ids.nnotes;
    ids.nnotes += 1;
    let pitch = t.pitch(n) as i32;
    let mut x = format!("<Note id=\"{id}\">");
    // Fingerings, as Guitar Pro 8 writes them: first in the note, one letter
    // for both hands (P thumb, I index, M middle, A ring, C little finger).
    if let Some(f) = finger_letter(n.fx.lh_finger) {
        let _ = write!(x, "<LeftFingering>{f}</LeftFingering>");
    }
    if let Some(f) = finger_letter(n.fx.rh_finger) {
        let _ = write!(x, "<RightFingering>{f}</RightFingering>");
    }
    if n.ghost {
        x.push_str("<AntiAccent>Normal</AntiAccent>");
    }
    let acc = (if n.staccato { 1 } else { 0 })
        | (if n.heavy_accent { 4 } else { 0 })
        | (if n.accent { 8 } else { 0 });
    if acc != 0 {
        let _ = write!(x, "<Accent>{acc}</Accent>");
    }
    // Audio Note Settings, as Guitar Pro 8 writes them: only those that are changed.
    let playback = n.playback;
    if playback.percent != 100 {
        let _ = write!(x, "<Duration>{}</Duration>", playback.length());
    }
    if playback.offset != 0 {
        let _ = write!(x, "<Offset>{}</Offset>", playback.offset);
    }
    if playback.db != 0 {
        let _ = write!(x, "<RelativeVelocity>{}</RelativeVelocity>", playback.db);
    }
    if t.instrument == Instrument::Drums {
        let _ = write!(
            x,
            "<InstrumentArticulation>{}</InstrumentArticulation>",
            ids.kit
                .as_ref()
                .and_then(|k| k.iter().position(|&s| s == Some(num::fit::<u8>(pitch))))
                .unwrap_or_else(|| drum_articulation(num::fit::<u8>(pitch)))
        );
    }
    if n.let_ring {
        x.push_str("<LetRing/>");
    }
    if n.vibrato || n.wide_vibrato {
        let _ = write!(
            x,
            "<Vibrato>{}</Vibrato>",
            if n.wide_vibrato { "Wide" } else { "Slight" }
        );
    }
    let tied_on = ids.tie_origins.contains(&n.string);
    if n.tie || tied_on {
        let _ = write!(x, "<Tie origin=\"{tied_on}\" destination=\"{}\"/>", n.tie);
    }
    if n.trill > 0 {
        let _ = write!(
            x,
            "<Trill>{}</Trill>",
            (pitch + n.trill as i32 - n.fret as i32).clamp(0, 127)
        );
    }
    x.push_str("<Properties>");
    let written = pitch + t.written_shift();
    // The spelling is the written note's; a transposing track's sounding pitch (not a whole number of
    // octaves away) is spelled plainly.
    // A note left to spell itself takes flats in a key with flats (as the score draws it), sharps
    // otherwise; a white key is never changed by that.
    let flat_key = written_key(key, t.written_shift()) < 0;
    let spell = if n.spell == 0 && flat_key && matches!(written.rem_euclid(12), 1 | 3 | 6 | 8 | 10)
    {
        2
    } else {
        n.spell
    };
    let (step, accd, oct) = if (written - pitch).rem_euclid(12) == 0 {
        spelled_parts(pitch, spell)
    } else {
        pitch_parts(pitch)
    };
    let (wstep, waccd, woct) = spelled_parts(written, spell);
    // A drum note is drawn from its place in the kit, not from these.
    let lower = (t.instrument == Instrument::Drums) as i32;
    let (oct, woct) = (oct - lower, woct - lower);
    let _ = write!(
        x,
        "<Property name=\"ConcertPitch\"><Pitch><Step>{step}</Step><Accidental>{accd}</Accidental><Octave>{oct}</Octave></Pitch></Property>"
    );
    let _ = write!(
        x,
        "<Property name=\"TransposedPitch\"><Pitch><Step>{wstep}</Step><Accidental>{waccd}</Accidental><Octave>{woct}</Octave></Pitch></Property>"
    );
    let midi = if t.instrument == Instrument::Drums {
        i32::from(crate::drums::file_number(num::fit::<u8>(pitch)))
    } else {
        pitch
    };
    // A drum note's fret is its MIDI number, as in the drum files Guitar Pro 7 writes (seen on every
    // note of alphaTab's `drum-tabs.gp` and `drum-custom-lines.gp`).
    if t.instrument == Instrument::Drums {
        let _ = write!(x, "<Property name=\"Fret\"><Fret>{midi}</Fret></Property>");
    }
    let _ = write!(
        x,
        "<Property name=\"Midi\"><Number>{midi}</Number></Property>"
    );
    if t.instrument == Instrument::Drums {
        // The line of the drum tab it sits on.
        let line =
            n.fx.drum_line
                .checked_sub(1)
                .unwrap_or_else(|| crate::drums::tab_line(num::fit::<u8>(midi)));
        let _ = write!(
            x,
            "<Property name=\"String\"><String>{line}</String></Property>"
        );
    }
    if let Some((string, fret)) = place {
        let _ = write!(
            x,
            "<Property name=\"String\"><String>{string}</String></Property><Property name=\"Fret\"><Fret>{fret}</Fret></Property>"
        );
    }
    if t.has_strings() {
        let nstr = t.strings();
        let _ = write!(
            x,
            "<Property name=\"String\"><String>{}</String></Property><Property name=\"Fret\"><Fret>{}</Fret></Property>",
            nstr - 1 - (n.string as usize).min(nstr - 1),
            n.fret
        );
    }
    // A pick scrape is written on each note as a muted note (as Guitar Pro 8 does).
    if n.dead || beat.fx.scrape != 0 {
        x.push_str("<Property name=\"Muted\"><Enable/></Property>");
    }
    if n.palm_mute {
        x.push_str("<Property name=\"PalmMuted\"><Enable/></Property>");
    }
    if n.hammer {
        x.push_str("<Property name=\"HopoOrigin\"><Enable/></Property>");
    }
    if n.harmonic || n.pinch_harmonic || n.fx.art_harmonic != 0 {
        let kind = match (n.pinch_harmonic, n.fx.art_harmonic) {
            (true, _) => "Pinch",
            (_, 1) => "Artificial",
            (_, 2) => "Tap",
            (_, 3) => "Semi",
            _ => "Natural",
        };
        // A natural harmonic is named by the fret it is touched at; the others by the interval
        // above the fretted note, an octave (12) unless the song says otherwise.
        let hfret = if kind == "Natural" {
            n.fret
        } else if n.fx.art_harmonic != 0 {
            n.harmonic_frets()
        } else {
            12
        };
        let _ = write!(
            x,
            "<Property name=\"HarmonicType\"><HType>{kind}</HType></Property><Property name=\"HarmonicFret\"><HFret>{hfret}</HFret></Property>"
        );
    }
    // Slides are bits of one number: 1 shift slide, 2 legato slide, 4 out
    // downwards, 8 out upwards, 16 in from below, 32 in from above, 64 pick
    // scrape downwards, 128 pick scrape upwards. 64 and 128 are confirmed by a
    // file the person saved in Guitar Pro 8; the others follow the public
    // descriptions of the format.
    let flags = (if n.fx.shift_slide { 1 } else { 0 })
        | (if n.slide { 2 } else { 0 })
        | (if n.slide_out { 4 } else { 0 })
        | (if n.fx.slide_out_up { 8 } else { 0 })
        | (if n.slide_in { 16 } else { 0 })
        | (if n.fx.slide_in_above { 32 } else { 0 })
        | match beat.fx.scrape {
            1 => 128,
            2 => 64,
            _ => 0,
        };
    if flags != 0 {
        let _ = write!(
            x,
            "<Property name=\"Slide\"><Flags>{flags}</Flags></Property>"
        );
    }
    if n.bend > 0 {
        // A plain bend as the player makes it has Guitar Pro's usual timing. One with points is
        // squeezed into the three values Guitar Pro keeps: where it starts, its peak (from where
        // it gets there to where it leaves) and where it ends.
        let v = i16::from(n.bend) * 25;
        let (origin, peak, dest, offsets) = if n.bend_points.is_empty() {
            let (o, d) = match n.bend_kind {
                1 => (0, 0),
                2 => (v, v),
                3 => (v, 0),
                _ => (0, v),
            };
            (o, v, d, [0.0, 12.0, 12.0, 100.0])
        } else {
            let pts = &n.bend_points;
            // With three points the middle one is the middle; with others the middle is the peak.
            let peak = if pts.len() == 3 {
                pts[1].1
            } else {
                pts.iter().map(|p| p.1).max().unwrap_or(0)
            };
            let first = pts.iter().find(|p| p.1 == peak).map_or(0, |p| p.0);
            let last = pts.iter().rfind(|p| p.1 == peak).map_or(0, |p| p.0);
            let (start, end) = (pts[0], pts[pts.len() - 1]);
            let percent = |at: u8| f32::from(at) * 100.0 / 60.0;
            (
                start.1,
                peak,
                end.1,
                [
                    percent(start.0),
                    percent(first),
                    percent(last),
                    percent(end.0),
                ],
            )
        };
        let _ = write!(
            x,
            "<Property name=\"Bended\"><Enable/></Property><Property name=\"BendOriginValue\"><Float>{origin}</Float></Property><Property name=\"BendMiddleValue\"><Float>{peak}</Float></Property><Property name=\"BendDestinationValue\"><Float>{dest}</Float></Property><Property name=\"BendOriginOffset\"><Float>{}</Float></Property><Property name=\"BendMiddleOffset1\"><Float>{}</Float></Property><Property name=\"BendMiddleOffset2\"><Float>{}</Float></Property><Property name=\"BendDestinationOffset\"><Float>{}</Float></Property>",
            offsets[0], offsets[1], offsets[2], offsets[3],
        );
    }
    let _ = beat;
    x.push_str("</Properties>");
    if n.trill > 0 && n.trill_period != 0 {
        // The trill's speed, in Guitar Pro 8's numbers for each (see `gpif::trill_period_of`; the slider has no mark faster than a thirty-second).
        let speed = match n.trill_period {
            5 => 480,
            4 => 238,
            1 => 117,
            _ => 30,
        };
        let _ = write!(
            x,
            "<XProperties><XProperty id=\"688062467\"><Int>{speed}</Int></XProperty></XProperties>"
        );
    }
    x.push_str("</Note>\n");
    ids.notes.push_str(&x);
    id
}

/// Which staves each track shows, for Guitar Pro's part settings: one view of
/// all tracks, then one view per track. Each track: 1 notation, 2 tablature, 8 numbered
/// notation.
pub(crate) fn part_configuration(song: &Song) -> Vec<u8> {
    let flags: Vec<u8> = song
        .tracks
        .iter()
        .map(|t| {
            let (std, tab) = crate::notation::staves(t, crate::notation::Notation::Both);
            // A drum track's tab is the strip of its lines, which it shows unless it is turned off.
            let tab = tab || t.drum_tab();
            (if std { 1 } else { 0 })
                | (if tab { 2 } else { 0 })
                | (if crate::notation::has_numbered(t) {
                    8
                } else {
                    0
                })
        })
        .collect();
    let mut b = vec![];
    b.extend_from_slice(&(1 + num::fit::<i32>(flags.len())).to_be_bytes());
    b.push(0);
    b.extend_from_slice(&num::fit::<i32>(flags.len()).to_be_bytes());
    b.extend_from_slice(&flags);
    for (f, t) in flags.iter().zip(&song.tracks) {
        b.push(t.multirest as u8);
        b.extend_from_slice(&1i32.to_be_bytes());
        b.push(*f);
    }
    b.extend_from_slice(&0i32.to_be_bytes());
    b
}

/// The layout settings record (`Content/LayoutConfiguration`), laid out as in files Guitar Pro
/// 8.1.5 saved: 4, the bytes 1 and 0, a byte to each track saying whether the full score shows it
/// (0: hidden with the eye), a 0xff to each track (meaning not known) and the track the cursor
/// is in, from 0.
pub(crate) fn layout_configuration(song: &Song) -> Vec<u8> {
    let none_shown = song.tracks.iter().all(|t| !t.visible);
    let shown = song.tracks.iter().map(|t| t.visible || none_shown);
    let mut b = 4i32.to_be_bytes().to_vec();
    b.extend_from_slice(&[1, 0]);
    b.extend(shown.map(|on| if on { 0xff } else { 0 }));
    b.extend(std::iter::repeat_n(0xff, song.tracks.len()));
    b.extend_from_slice(&0i32.to_be_bytes());
    b
}

/// What we wrote for that record before 0.38.0, whatever the tracks: it hid the first of them.
const OLD_LAYOUT: [u8; 14] = [0, 0, 0, 4, 1, 0, 0, 0xff, 0xff, 0xff, 0, 0, 0, 1];

/// The whole .gp file.
///
/// # Errors
///
/// The archive can't be put together.
pub fn export_gp(song: &Song) -> Result<Vec<u8>, FormatError> {
    export_gp_with(song, GpOptions::safe(song))
}

/// The whole .gp file, with the score written as the options say.
///
/// # Errors
///
/// The archive can't be put together.
pub fn export_gp_with(song: &Song, o: GpOptions) -> Result<Vec<u8>, FormatError> {
    let xml = gpif_xml_with(song, o);
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let opt = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        z.start_file("VERSION", opt)?;
        z.write_all(b"7.0")?;
        z.start_file("Content/score.gpif", opt)?;
        z.write_all(xml.as_bytes())?;
        // Views kept from the file that was opened, if they still describe the song.
        let mut views = crate::gpkeep::of_song(song).and_then(|k| k.view_files(song));
        // A file of ours from before brings the old record back: it is written anew, unless the
        // first track is hidden, as that record says.
        if let Some(v) = &mut views
            && song.tracks.first().is_some_and(|t| t.visible)
        {
            v.retain(|f| f.0 != "Content/LayoutConfiguration" || f.1 != OLD_LAYOUT);
        }
        let has = |name: &str| {
            views
                .as_ref()
                .is_some_and(|v| v.iter().any(|f| f.0 == name))
        };
        if !has("Content/PartConfiguration") {
            z.start_file("Content/PartConfiguration", opt)?;
            z.write_all(&part_configuration(song))?;
        }
        // The stylesheet and the layout settings Guitar Pro's own files carry.
        z.start_file("Content/BinaryStylesheet", opt)?;
        let kept = crate::gpkeep::of_song(song);
        let stylesheet = kept
            .and_then(|k| k.stylesheet(song))
            .unwrap_or_else(|| crate::gpstyle::write(&song.style));
        z.write_all(&stylesheet)?;
        if !has("Content/LayoutConfiguration") {
            z.start_file("Content/LayoutConfiguration", opt)?;
            z.write_all(&layout_configuration(song))?;
        }
        for (name, data) in kept.map(|k| k.files.as_slice()).unwrap_or_default() {
            z.start_file(name.as_str(), opt)?;
            z.write_all(data)?;
        }
        // Score views: the full score lists only the tracks that are shown.
        let staves_of = |k: usize| -> Vec<(usize, usize)> {
            let (std, tab) =
                crate::notation::staves(&song.tracks[k], crate::notation::Notation::Both);
            let mut v = vec![];
            // Numbered notation alone takes the notation staff's place in a view.
            if std || !tab {
                v.push((k, 0));
            }
            if tab {
                v.push((k, 1));
            }
            v
        };
        let mut shown: Vec<usize> = (0..song.tracks.len())
            .filter(|&k| song.tracks[k].visible)
            .collect();
        if shown.is_empty() {
            shown = (0..song.tracks.len()).collect();
        }
        let full: Vec<(usize, usize)> = shown.iter().flat_map(|&k| staves_of(k)).collect();
        let lines = song
            .explicit_lines()
            .unwrap_or_else(|| crate::gpsv::uniform(song.bar_count(), 4));
        if let Some(views) = &views {
            // The spacing goes in the full score's view and, with only one track, in the track's
            // own, which is the one Guitar Pro then shows. With more, a track whose layout is its
            // own has its spacing in its view.
            let order = crate::gpsv::view_names(views.iter().map(|v| v.0));
            let many = song.tracks.len() > 1;
            let tracks_ok = order.len() == song.tracks.len() + 1;
            for &(name, data) in views {
                z.start_file(name, opt)?;
                let at = order.iter().position(|n| *n == name).unwrap_or(usize::MAX);
                // The track whose view it is (when it is a track's), and what lays it out.
                let track = (at >= 1 && at <= song.tracks.len()).then(|| at - 1);
                let own_track = track.filter(|&k| many && tracks_ok && song.has_own_layout(k));
                let (spacing, view_lines) = match own_track {
                    Some(k) => (
                        spacing_of_layouts(&song.layouts_of(k)),
                        song.track_lines(k)
                            .unwrap_or_else(|| crate::gpsv::uniform(song.bar_count(), 4)),
                    ),
                    None => (spacing_of(song), lines.clone()),
                };
                if at != 0 && !(song.tracks.len() == 1 && at == 1) && own_track.is_none() {
                    z.write_all(data)?;
                } else if crate::gpsv::bar_spacing(data).is_empty()
                    && spacing.iter().any(|s| *s != Default::default())
                {
                    // A view never opened holds no bars to space, so one of ours takes its place.
                    let (title, staves) = match track {
                        Some(k) => (song.tracks[k].name.as_str(), staves_of(k)),
                        None => ("Full score", full.clone()),
                    };
                    let view = crate::gpsv::view(title, &staves, song.bar_count(), &view_lines);
                    z.write_all(&crate::gpsv::with_bar_spacing(&view, &spacing))?;
                } else {
                    z.write_all(&crate::gpsv::with_bar_spacing(data, &spacing))?;
                }
            }
        }
        if views.is_some() || !o.views {
            z.finish()?;
            return Ok(buf.into_inner());
        }
        z.start_file("Content/ScoreViews/0.gpsv", opt)?;
        let view = crate::gpsv::view("Full score", &full, song.bar_count(), &lines);
        z.write_all(&crate::gpsv::with_bar_spacing(&view, &spacing_of(song)))?;
        for k in 0..song.tracks.len() {
            z.start_file(format!("Content/ScoreViews/{}.gpsv", k + 1), opt)?;
            if song.tracks.len() > 1 && song.has_own_layout(k) {
                let own_lines = song
                    .track_lines(k)
                    .unwrap_or_else(|| crate::gpsv::uniform(song.bar_count(), 4));
                let view = crate::gpsv::view(
                    &song.tracks[k].name,
                    &staves_of(k),
                    song.bar_count(),
                    &own_lines,
                );
                z.write_all(&crate::gpsv::with_bar_spacing(
                    &view,
                    &spacing_of_layouts(&song.layouts_of(k)),
                ))?;
                continue;
            }
            // A track without a layout of its own is laid out as the full score is.
            let view = crate::gpsv::view(
                &song.tracks[k].name,
                &staves_of(k),
                song.bar_count(),
                &lines,
            );
            z.write_all(&crate::gpsv::with_bar_spacing(&view, &spacing_of(song)))?;
        }
        z.finish()?;
    }
    Ok(buf.into_inner())
}

/// How each bar is spaced, from a view's layouts.
fn spacing_of_layouts(layouts: &[BarLayout]) -> Vec<crate::gpsv::BarSpacing> {
    layouts
        .iter()
        .map(|l| crate::gpsv::BarSpacing {
            width: l.width_mm,
            by_hand: l.width_by_hand,
            beats: l.beat_pos.clone(),
        })
        .collect()
}

/// How each bar is spaced, for the full score's view.
fn spacing_of(song: &Song) -> Vec<crate::gpsv::BarSpacing> {
    song.master
        .iter()
        .map(|m| crate::gpsv::BarSpacing {
            width: m.width_mm,
            by_hand: m.width_by_hand,
            beats: m.beat_pos.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pitches(t: &Track, b: &Beat) -> Vec<u8> {
        let mut v: Vec<u8> = b.notes.iter().map(|n| t.pitch(n)).collect();
        v.sort();
        v
    }

    /// Views are numbered from 0 or from 1 (the full score first): a hidden track is read from
    /// either.
    #[test]
    fn the_layout_record_shows_every_track_that_is_not_hidden() {
        let mut song = Song::demo();
        let record = |song: &Song| layout_configuration(song);
        assert_eq!(
            record(&song),
            [0, 0, 0, 4, 1, 0, 0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0]
        );
        song.tracks[1].visible = false;
        assert_eq!(record(&song)[6..10], [0xff, 0, 0xff, 0xff]);
        // With all hidden the score shows them all, and the record says so.
        song.tracks[0].visible = false;
        assert_eq!(record(&song)[6..8], [0xff, 0xff]);
    }

    #[test]
    fn a_tracks_engine_switch_is_saved_and_read_back() {
        let mut song = Song::demo();
        song.tracks[1].plays_midi = true;
        let xml = gpif_xml(&song);
        assert!(xml.contains("<AudioEngineState>RSE</AudioEngineState>"));
        let back = crate::gpif::parse_gpif(&xml).unwrap();
        assert!(!back.tracks[0].plays_midi && back.tracks[1].plays_midi);
        // Our older files had tracks on MIDI for want of pedals, not because anyone chose it.
        let older = xml.replace("<GPVersion>7.0</GPVersion>", "<GPVersion>7</GPVersion>");
        let back = crate::gpif::parse_gpif(&older).unwrap();
        assert!(!back.tracks[1].plays_midi);
    }

    #[test]
    fn a_hidden_track_is_read_from_either_numbering() {
        let mut song = Song::demo();
        song.tracks[0].visible = false;
        let ours = export_gp(&song).unwrap();
        let mut from = zip::ZipArchive::new(std::io::Cursor::new(&ours[..])).unwrap();
        let mut to = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for i in 0..from.len() {
            let mut file = from.by_index(i).unwrap();
            let mut name = file.name().unwrap().into_owned();
            if let Some(n) = name
                .strip_prefix("Content/ScoreViews/")
                .and_then(|n| n.strip_suffix(".gpsv"))
            {
                name = format!("Content/ScoreViews/{}.gpsv", n.parse::<u32>().unwrap() + 1);
            }
            to.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            std::io::copy(&mut file, &mut to).unwrap();
        }
        for data in [ours.clone(), to.finish().unwrap().into_inner()] {
            let back = crate::gpif::import_gp(&data).unwrap();
            let shown: Vec<bool> = back.tracks.iter().map(|t| t.visible).collect();
            assert_eq!(shown, [false, true]);
        }
    }

    /// With one track Guitar Pro shows the track's own view (found by the owner, 7 Dec 2026), so
    /// the spacing is written there as well as in the full score's.
    #[test]
    fn one_tracks_spacing_goes_in_its_own_view_too() {
        let mut song = Song::demo();
        song.tracks.truncate(1);
        song.master[1].width_mm = 60.0;
        let data = export_gp(&song).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&data[..])).unwrap();
        for name in ["Content/ScoreViews/0.gpsv", "Content/ScoreViews/1.gpsv"] {
            let mut view = vec![];
            std::io::Read::read_to_end(&mut zip.by_name(name).unwrap(), &mut view).unwrap();
            assert_eq!(crate::gpsv::bar_spacing(&view)[1].width, 60.0, "{name}");
        }
        assert_eq!(
            crate::gpif::import_gp(&data).unwrap().master[1].width_mm,
            60.0
        );
        // A file from Guitar Pro whose views were never opened gets the spacing too.
        let mut theirs =
            crate::gpif::import_gp(&crate::fixture("gp8/Morning Walk - track eq default.gp"))
                .unwrap();
        theirs.master[0].width_mm = 60.0;
        let back = crate::gpif::import_gp(&export_gp(&theirs).unwrap()).unwrap();
        assert_eq!(back.master[0].width_mm, 60.0);
    }

    /// Widths and beat places are saved even where nothing else calls for views: no track is
    /// hidden and none are kept from a file.
    #[test]
    fn spacing_is_saved_in_a_song_that_never_came_from_a_file() {
        let mut song = Song::demo();
        song.master[1].width_mm = 60.0;
        song.master[1].width_by_hand = true;
        song.master[2].set_place(crate::model::QUARTER, 0.4);
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        assert_eq!(
            (back.master[1].width_mm, back.master[1].width_by_hand),
            (60.0, true)
        );
        assert_eq!(back.master[2].place_at(crate::model::QUARTER), Some(0.4));
    }

    /// A track shown alone keeps its own lines, widths and beat places, apart from the full score's.
    #[test]
    fn a_track_shown_alone_has_its_own_layout() {
        let mut song = Song::demo();
        assert!(song.tracks.len() > 1, "the demo has several tracks");
        let bars = song.bar_count();
        song.master[1].width_mm = 50.0;
        // Track 1, shown alone: three bars to a line, bar 2 wide, one beat placed.
        song.view.0 = View::Track(1);
        song.edit_layout(|s| {
            assert!(s.set_lines(&crate::gpsv::uniform(bars, 3)));
            s.master[2].width_mm = 70.0;
            s.master[2].width_by_hand = true;
            s.master[3].set_place(crate::model::QUARTER, 0.4);
        });
        song.view.0 = View::Full;
        assert!(song.tracks[1].bars.iter().all(|b| b.layout.is_some()));
        assert_eq!(song.master[1].width_mm, 50.0, "the full score is as it was");
        assert_eq!(song.master[2].width_mm, 0.0);
        for pass in 0..2 {
            let data = export_gp(&song).unwrap();
            let mut back = crate::gpif::import_gp(&data).unwrap();
            assert_eq!(back.master[1].width_mm, 50.0, "pass {pass}");
            assert_eq!(back.master[2].width_mm, 0.0, "pass {pass}");
            assert_eq!(back.explicit_lines(), song.explicit_lines(), "pass {pass}");
            assert!(
                !back.has_own_layout(0),
                "a track with the full score's layout has none of its own"
            );
            assert_eq!(
                back.track_lines(1),
                crate::model::Song::explicit_lines(&{
                    let mut s = song.clone();
                    s.set_lines(&crate::gpsv::uniform(bars, 3));
                    s
                }),
                "pass {pass}"
            );
            assert_eq!(back.layouts_of(1)[2].width_mm, 70.0, "pass {pass}");
            assert!(back.layouts_of(1)[2].width_by_hand, "pass {pass}");
            assert_eq!(
                back.layouts_of(1)[3].beat_pos,
                vec![(crate::model::QUARTER, 0.4)],
                "pass {pass}"
            );
            assert_eq!(
                back.layouts_of(1)[1].width_mm,
                50.0,
                "it began as a copy of the full score's"
            );
            // Saved again from what was read, nothing changes.
            back.view.0 = View::Full;
            song = back;
        }
    }

    /// A bar marked "keep together" (from a `.gp5`) without every line being pinned must not turn
    /// into one line holding the whole song when saved as `.gp`.
    #[test]
    fn a_lone_keep_together_does_not_pin_every_line() {
        let mut song = Song::demo();
        song.master[3].line_join = true;
        assert_eq!(song.explicit_lines(), None);
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        assert_eq!(back.explicit_lines(), None);
        // Pinned all the way, the lines are kept.
        assert!(song.set_lines(&[4, 4, song.bar_count() - 8]));
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        assert_eq!(back.explicit_lines(), song.explicit_lines());
    }

    /// What made Guitar Pro 8 open our files (checked by the person on 12 Nov
    /// 2026: the old layout crashed it, this one opens): the stylesheet and
    /// layout parts are present, and every chord name has a diagram.
    #[test]
    fn saves_what_guitar_pro_8_needs() {
        let data = export_gp(&Song::demo()).unwrap();
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(&data[..])).unwrap();
        for name in [
            "VERSION",
            "Content/score.gpif",
            "Content/PartConfiguration",
            "Content/BinaryStylesheet",
            "Content/LayoutConfiguration",
        ] {
            assert!(z.by_name(name).is_ok(), "missing {name}");
        }
        let mut xml = String::new();
        std::io::Read::read_to_string(&mut z.by_name("Content/score.gpif").unwrap(), &mut xml)
            .unwrap();
        let doc = roxmltree::Document::parse(&xml).unwrap();
        let items: Vec<_> = doc
            .descendants()
            .filter(|n| n.has_tag_name("Item") && n.attribute("name").is_some())
            .collect();
        assert!(!items.is_empty());
        assert!(
            items
                .iter()
                .all(|it| it.children().any(|c| c.has_tag_name("Diagram")))
        );
        // Each track's details in Guitar Pro's order.
        let pos = |t: &str| xml.find(t).unwrap();
        assert!(
            pos("<ChannelStrip") < pos("<ForcedSound>")
                && pos("<ForcedSound>") < pos("<Sounds>")
                && pos("<Sounds>") < pos("<MidiConnection>")
        );
    }

    /// Legato as Guitar Pro 8 writes it (from a file the person saved in
    /// Guitar Pro 8 with legato on the first two bass notes): the slur's first
    /// beat has origin="true", the next destination="true".
    #[test]
    fn legato_written_like_guitar_pro() {
        let mut song = Song::demo();
        let bass = 1;
        for n in &mut song.tracks[bass].bars[0].beats[0].notes {
            n.fx.legato = true;
        }
        let xml = gpif_xml(&song);
        assert!(xml.contains("<Legato origin=\"true\" destination=\"false\" /><Notes>"));
        assert!(xml.contains("<Legato origin=\"false\" destination=\"true\" /><Notes>"));
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        assert!(
            back.tracks[bass].bars[0].beats[0]
                .notes
                .iter()
                .all(|n| n.fx.legato)
        );
        assert!(
            back.tracks[bass].bars[0].beats[1]
                .notes
                .iter()
                .all(|n| !n.fx.legato)
        );
    }

    /// A bend of any shape keeps its peak and its timing through a `.gp` file; the plain ones
    /// keep no points.
    #[test]
    fn bend_shapes_round_trip_through_gp() {
        let mut song = Song::demo();
        let mut custom = Note::new(0, 7);
        custom.set_bend_points(&[(0, 0), (15, 50), (45, 100)]);
        assert_eq!((custom.bend, custom.bend_points.len()), (4, 3));
        let mut plain = Note::new(1, 5);
        plain.bend = 2;
        plain.bend_kind = 1;
        let beats = &mut song.tracks[0].bars[0].beats;
        beats[0].notes = vec![custom.clone()];
        beats[1].notes = vec![plain];
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        let beats = &back.tracks[0].bars[0].beats;
        let got = &beats[0].notes[0];
        assert_eq!((got.bend, got.bend_kind), (4, 0));
        assert_eq!(got.bend_points, [(0, 0), (15, 50), (45, 100)]);
        let got = &beats[1].notes[0];
        assert_eq!((got.bend, got.bend_kind), (2, 1));
        assert!(!got.has_own_shape());
        // Guitar Pro's usual timing: up by a fifth of the note, and back by its end.
        assert_eq!(got.bend_points, [(0, 0), (7, 50), (60, 0)]);
    }

    #[test]
    fn a_bend_of_four_points_comes_back_whole_from_gp() {
        let mut song = Song::demo();
        let mut custom = Note::new(0, 7);
        custom.set_bend_points(&[(0, 0), (10, 100), (30, 0), (50, 100), (60, 100)]);
        song.tracks[0].bars[0].beats[0].notes = vec![custom.clone()];
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        assert_eq!(
            back.tracks[0].bars[0].beats[0].notes[0].bend_points,
            custom.bend_points
        );
    }

    /// A whammy bar keeps its shape: Guitar Pro's three values from a `.gp` it wrote, and the exact
    /// points from one this app wrote.
    #[test]
    fn whammy_shapes_round_trip_through_gp() {
        let mut song = Song::demo();
        let beats = &mut song.tracks[0].bars[0].beats;
        beats[0].fx.whammy = true;
        beats[1]
            .fx
            .set_whammy_points(&[(0, -100), (36, -250), (60, -400)]);
        beats[2]
            .fx
            .set_whammy_points(&[(0, 0), (10, -200), (20, -100), (40, -400), (60, 0)]);
        let xml = gpif_xml(&song);
        assert!(xml.contains("<Whammy originValue=\"0.000000\" middleValue=\"-100.000000\" destinationValue=\"0.000000\" originOffset=\"0.000000\" middleOffset1=\"50.000000\" middleOffset2=\"50.000000\" destinationOffset=\"100.000000\" />"));
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        let fx = |i: usize| back.tracks[0].bars[0].beats[i].fx.clone();
        assert!(fx(0).whammy && fx(0).whammy_points.is_empty());
        assert_eq!(fx(1).whammy_points, [(0, -100), (36, -250), (60, -400)]);
        assert_eq!(
            fx(2).whammy_points,
            [(0, 0), (10, -200), (20, -100), (40, -400), (60, 0)]
        );
        assert!(!fx(3).whammy);
        // Without the hidden note, a bar of five points is Guitar Pro's three values.
        let squeezed = crate::gpif::parse_gpif(&xml).unwrap().tracks[0].bars[0].beats[2]
            .fx
            .clone();
        assert_eq!(squeezed.whammy_points, [(0, 0), (40, -400), (60, 0)]);
    }

    /// Each kind of harmonic is written under its own name and read back as itself.
    #[test]
    fn each_kind_of_harmonic_round_trips_through_gp() {
        let mut song = Song::demo();
        let marks: [fn(&mut Note); 5] = [
            |n| n.harmonic = true,
            |n| n.fx.art_harmonic = 1,
            |n| n.fx.art_harmonic = 2,
            |n| n.pinch_harmonic = true,
            |n| n.fx.art_harmonic = 3,
        ];
        for (i, mark) in marks.iter().enumerate() {
            let mut note = Note::new(0, num::fit::<u8>(3 + i));
            mark(&mut note);
            song.tracks[0].bars[0].beats[i].notes = vec![note];
        }
        let xml = gpif_xml(&song);
        for name in ["Natural", "Artificial", "Tap", "Pinch", "Semi"] {
            assert!(xml.contains(&format!("<HType>{name}</HType>")), "{name}");
        }
        // Read from the XML alone, without the hidden note that held some of these before.
        let back = crate::gpif::parse_gpif(&xml).unwrap();
        let got: Vec<_> = back.tracks[0].bars[0]
            .beats
            .iter()
            .take(5)
            .map(|b| {
                let n = &b.notes[0];
                (n.harmonic, n.pinch_harmonic, n.fx.art_harmonic)
            })
            .collect();
        assert_eq!(
            got,
            [
                (true, false, 0),
                (false, false, 1),
                (false, false, 2),
                (false, true, 0),
                (false, false, 3)
            ]
        );
    }

    /// Wah as Guitar Pro 8 writes it (from the person's GP8 file with an open
    /// wah on the first bass note and a closed one on the second).
    #[test]
    fn wah_written_like_guitar_pro() {
        let mut song = Song::demo();
        song.tracks[1].bars[0].beats[0].fx.wah = 1;
        song.tracks[1].bars[0].beats[1].fx.wah = 2;
        let xml = gpif_xml(&song);
        assert!(xml.contains("<Wah>Open</Wah><Notes>"));
        assert!(xml.contains("<Wah>Closed</Wah><Notes>"));
        assert!(!xml.contains("AduaExtras"));
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        assert_eq!(back.tracks[1].bars[0].beats[0].fx.wah, 1);
        assert_eq!(back.tracks[1].bars[0].beats[1].fx.wah, 2);
        // And from the file Guitar Pro 8 saved.
        let data = crate::fixture("gp8/Morning Walk - wah.gp");
        {
            let gp = crate::gpif::import_gp(&data).unwrap();
            let bass = gp
                .tracks
                .iter()
                .position(|t| t.instrument == Instrument::Bass)
                .unwrap();
            assert_eq!(gp.tracks[bass].bars[0].beats[0].fx.wah, 1);
            assert_eq!(gp.tracks[bass].bars[0].beats[1].fx.wah, 2);
        }
    }

    /// The track equalizer, checked against Guitar Pro 8 files: "code A" and "code B" set
    /// each knob to a different pair of (left, default, right), which shows which number is
    /// which knob; "default", "max" and "min" have every knob at one place.
    #[test]
    fn track_equalizer_read_and_written_like_guitar_pro() {
        let read = |name: &str| {
            let song = crate::gpif::import_gp(&crate::fixture(&format!("gp8/{name}"))).unwrap();
            song.tracks
                .iter()
                .find(|t| t.equalizer.on)
                .expect("a track with the EQ on")
                .equalizer
        };
        let close = |a: [f32; 9], b: [f32; 9]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.02);
        let e = read("Morning Walk - track eq code A.gp");
        assert!(
            close(e.knobs, [0.0, 0.0, 0.0, 0.5, 0.5, 1.0, 1.0, 1.0, 0.5]),
            "{e:?}"
        );
        let e = read("Morning Walk - track eq code B.gp");
        assert!(
            close(e.knobs, [0.0, 0.5, 1.0, 0.0, 1.0, 0.0, 0.5, 1.0, 0.5]),
            "{e:?}"
        );
        // Every knob at its default, fully right, fully left.
        for (name, v) in [("default", 0.5), ("max", 1.0), ("min", 0.0)] {
            let e = read(&format!("Morning Walk - track eq {name}.gp"));
            assert!(close(e.knobs, [v; 9]), "{name}: {e:?}");
        }
        // Tooltip values from Guitar Pro 8: the Hz and Q knobs' ends and defaults.
        assert!((eq_knob_value(2, 0.0) - 45.0).abs() < 0.5);
        assert!((eq_knob_value(2, 0.5) - 367.0).abs() < 1.0);
        assert!((eq_knob_value(2, 1.0) - 3000.0).abs() < 1.0);
        assert!((eq_knob_value(5, 0.5) - 900.0).abs() < 1.0);
        assert!((eq_knob_value(5, 1.0) - 18000.0).abs() < 1.0);
        assert!((eq_knob_value(7, 0.5) - 3000.0).abs() < 1.0);
        assert!((eq_knob_value(3, 0.0) - 0.5).abs() < 0.001);
        assert!((eq_knob_value(3, 0.5) - 1.2).abs() < 0.03);
        assert!((eq_knob_value(3, 1.0) - 3.0).abs() < 0.001);
        assert!((eq_knob_value(0, 1.0) - 15.0).abs() < 0.01);
        // Written back the same way.
        let mut song = Song::demo();
        song.tracks[0].equalizer = Equalizer {
            on: true,
            knobs: [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9],
        };
        let xml = gpif_xml(&song);
        assert!(xml.contains(
            "<Parameters>0.900000 0.700000 0.800000 0.500000 0.600000 0.400000 0.200000 0.300000 0.100000 1.000000 "
        ));
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        assert_eq!(back.tracks[0].equalizer, song.tracks[0].equalizer);
        assert!(!back.tracks[1].equalizer.on);
    }

    /// Arpeggio as Guitar Pro 8 writes it (from the person's GP8 file with a
    /// downward arpeggio on the first bass note and an upward one on the second).
    #[test]
    fn arpeggio_written_like_guitar_pro() {
        let mut song = Song::demo();
        song.tracks[1].bars[0].beats[0].fx.arpeggio = 1;
        song.tracks[1].bars[0].beats[1].fx.arpeggio = 2;
        let xml = gpif_xml(&song);
        assert!(xml.contains("<Arpeggio>Down</Arpeggio><Notes>"));
        assert!(xml.contains("<Arpeggio>Up</Arpeggio><Notes>"));
        assert!(xml.contains("<XProperty id=\"687931393\"><Int>479</Int></XProperty>"));
        assert!(!xml.contains("AduaExtras"));
        assert!(roxmltree::Document::parse(&xml).is_ok());
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        assert_eq!(back.tracks[1].bars[0].beats[0].fx.arpeggio, 1);
        assert_eq!(back.tracks[1].bars[0].beats[1].fx.arpeggio, 2);
        let data = crate::fixture("gp8/Morning Walk - Arpeggio.gp");
        {
            let gp = crate::gpif::import_gp(&data).unwrap();
            let bass = gp
                .tracks
                .iter()
                .position(|t| t.instrument == Instrument::Bass)
                .unwrap();
            assert_eq!(gp.tracks[bass].bars[0].beats[0].fx.arpeggio, 1);
            assert_eq!(gp.tracks[bass].bars[0].beats[1].fx.arpeggio, 2);
        }
    }

    /// The arpeggio's duration and start time (from the Arpeggio window) are
    /// kept in the XProperties Guitar Pro writes.
    #[test]
    fn arpeggio_settings_saved() {
        let mut song = Song::demo();
        let b = &mut song.tracks[0].bars[0].beats[0];
        b.fx.arpeggio = 2;
        b.fx.arp_len = 240;
        b.fx.arp_falls = 1.0;
        let xml = gpif_xml(&song);
        assert!(xml.contains("<XProperty id=\"687931393\"><Int>240</Int></XProperty><XProperty id=\"687931394\"><Float>0</Float></XProperty>"));
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        let fx = &back.tracks[0].bars[0].beats[0].fx;
        assert_eq!((fx.arpeggio, fx.arp_len, fx.arp_falls), (2, 240, 1.0));
        // The person's file: a quarter-note arpeggio starting on time.
        let data = crate::fixture("gp8/Morning Walk - Arpeggio.gp");
        {
            let gp = crate::gpif::import_gp(&data).unwrap();
            let bass = gp
                .tracks
                .iter()
                .position(|t| t.instrument == Instrument::Bass)
                .unwrap();
            let fx = &gp.tracks[bass].bars[0].beats[0].fx;
            assert_eq!((fx.arp_len, fx.arp_falls), (479, 0.0));
        }
    }

    /// Golpe as Guitar Pro 8 writes it (from the person's GP8 file with a
    /// finger golpe on the first bass note and a thumb golpe on the second).
    #[test]
    fn golpe_written_like_guitar_pro() {
        let mut song = Song::demo();
        song.tracks[1].bars[0].beats[0].fx.golpe = 1;
        song.tracks[1].bars[0].beats[1].fx.golpe = 2;
        let xml = gpif_xml(&song);
        assert!(xml.contains("<Golpe>Finger</Golpe><Notes>"));
        assert!(xml.contains("<Golpe>Thumb</Golpe><Notes>"));
        assert!(!xml.contains("AduaExtras"));
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        assert_eq!(back.tracks[1].bars[0].beats[0].fx.golpe, 1);
        assert_eq!(back.tracks[1].bars[0].beats[1].fx.golpe, 2);
        let data = crate::fixture("gp8/Morning Walk - golpe.gp");
        {
            let gp = crate::gpif::import_gp(&data).unwrap();
            let bass = gp
                .tracks
                .iter()
                .position(|t| t.instrument == Instrument::Bass)
                .unwrap();
            assert_eq!(gp.tracks[bass].bars[0].beats[0].fx.golpe, 1);
            assert_eq!(gp.tracks[bass].bars[0].beats[1].fx.golpe, 2);
        }
    }

    /// Pick scrape as Guitar Pro 8 writes it (from the person's GP8 file with
    /// pick scrapes on the first two bass notes): each note muted, with slide
    /// flag 64 (downwards) or 128 (upwards).
    #[test]
    fn pick_scrape_written_like_guitar_pro() {
        let mut song = Song::demo();
        song.tracks[1].bars[0].beats[0].fx.scrape = 2;
        song.tracks[1].bars[0].beats[1].fx.scrape = 1;
        let xml = gpif_xml(&song);
        assert!(xml.contains("<Property name=\"Slide\"><Flags>64</Flags></Property>"));
        assert!(xml.contains("<Property name=\"Slide\"><Flags>128</Flags></Property>"));
        assert!(!xml.contains("AduaExtras"));
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        let b = &back.tracks[1].bars[0].beats;
        assert_eq!((b[0].fx.scrape, b[1].fx.scrape), (2, 1));
        assert!(!b[0].notes[0].dead);
        // Other slides round-trip through the same flags.
        let mut song = Song::demo();
        let n = &mut song.tracks[0].bars[0].beats[0].notes[0];
        n.fx.shift_slide = true;
        n.fx.slide_in_above = true;
        n.fx.slide_out_up = true;
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        let m = &back.tracks[0].bars[0].beats[0].notes[0];
        assert!(m.fx.shift_slide && m.fx.slide_in_above && m.fx.slide_out_up && !m.slide);
        let data = crate::fixture("gp8/Morning Walk - pick scrape.gp");
        {
            let gp = crate::gpif::import_gp(&data).unwrap();
            let bass = gp
                .tracks
                .iter()
                .position(|t| t.instrument == Instrument::Bass)
                .unwrap();
            let b = &gp.tracks[bass].bars[0].beats;
            assert_eq!((b[0].fx.scrape, b[1].fx.scrape), (2, 1));
        }
    }

    /// Fingerings as Guitar Pro 8 writes them (from the person's GP8 file with
    /// left-hand C, A, M, I, P then right-hand P, I, M, A, C on the bass notes).
    #[test]
    fn fingering_written_like_guitar_pro() {
        let mut song = Song::demo();
        song.tracks[1].bars[0].beats[0].notes[0].fx.lh_finger = 5;
        song.tracks[1].bars[0].beats[1].notes[0].fx.rh_finger = 2;
        let xml = gpif_xml(&song);
        assert!(xml.contains("><LeftFingering>C</LeftFingering>"));
        assert!(xml.contains("><RightFingering>I</RightFingering>"));
        assert!(!xml.contains("AduaExtras"));
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        assert_eq!(back.tracks[1].bars[0].beats[0].notes[0].fx.lh_finger, 5);
        assert_eq!(back.tracks[1].bars[0].beats[1].notes[0].fx.rh_finger, 2);
        let data = crate::fixture("gp8/Morning Walk - fingering.gp");
        {
            let gp = crate::gpif::import_gp(&data).unwrap();
            let bass = gp
                .tracks
                .iter()
                .position(|t| t.instrument == Instrument::Bass)
                .unwrap();
            let f: Vec<(u8, u8)> = gp.tracks[bass].bars[..5]
                .iter()
                .flat_map(|b| {
                    b.beats
                        .iter()
                        .take(2)
                        .map(|x| (x.notes[0].fx.lh_finger, x.notes[0].fx.rh_finger))
                })
                .collect();
            assert_eq!(
                f,
                vec![
                    (5, 0),
                    (4, 0),
                    (3, 0),
                    (2, 0),
                    (1, 0),
                    (0, 1),
                    (0, 2),
                    (0, 3),
                    (0, 4),
                    (0, 5)
                ]
            );
        }
    }

    /// Timer as Guitar Pro 8 writes it (from the person's GP8 file with a timer
    /// on the first bass note: <Timer>0</Timer>).
    #[test]
    fn timer_written_like_guitar_pro() {
        let mut song = Song::demo();
        song.tracks[1].bars[0].beats[0].fx.timer = true;
        // Bar 3 starts after two bars of 4/4 at 96 bpm: 5 seconds.
        song.tracks[1].bars[2].beats[0].fx.timer = true;
        let xml = gpif_xml(&song);
        assert!(xml.contains("<Timer>0</Timer><Notes>"));
        assert!(xml.contains("<Timer>5</Timer><Notes>"));
        assert!(!xml.contains("AduaExtras"));
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        assert!(
            back.tracks[1].bars[0].beats[0].fx.timer && back.tracks[1].bars[2].beats[0].fx.timer
        );
        let data = crate::fixture("gp8/Morning Walk - timer.gp");
        {
            let gp = crate::gpif::import_gp(&data).unwrap();
            let bass = gp
                .tracks
                .iter()
                .position(|t| t.instrument == Instrument::Bass)
                .unwrap();
            assert!(gp.tracks[bass].bars[0].beats[0].fx.timer);
        }
    }

    /// A bar repeated on its own, as Guitar Pro 8 writes it (from the person's
    /// GP8 file with bar 6 played 4 times): repeat start and end on the same bar.
    #[test]
    fn single_bar_repeat_like_guitar_pro() {
        let mut song = Song::demo();
        song.master[5].repeat_open = true;
        song.master[5].repeat_close = 4;
        let xml = gpif_xml(&song);
        assert!(xml.contains("<Repeat start=\"true\" end=\"true\" count=\"4\"/>"));
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        assert!(back.master[5].repeat_open && back.master[5].repeat_close == 4);
        // Played four times in a row.
        let order = back.play_order();
        let start = order.iter().position(|&b| b == 5).unwrap();
        assert_eq!(&order[start..start + 5], &[5, 5, 5, 5, 6]);
        let data = crate::fixture("gp8/Morning Walk - bar repeats.gp");
        {
            let gp = crate::gpif::import_gp(&data).unwrap();
            assert!(gp.master[5].repeat_open && gp.master[5].repeat_close == 4);
        }
    }

    /// Numbered notation as Guitar Pro 8 keeps it. The expected bytes are those of the demo song
    /// saved by Guitar Pro 8.1.5 with it on for the guitar, and shown alone there.
    #[test]
    fn numbered_notation_read_and_written_like_guitar_pro() {
        use crate::notation::{Notation, staves};
        for (num, guitar, flags) in [
            (false, (true, true), 0x03),
            (true, (true, true), 0x0b),
            (true, (false, false), 0x08),
        ] {
            let mut song = Song::demo();
            let t = &mut song.tracks[0];
            (t.show_num, t.show_std, t.show_tab) = (num, guitar.0, guitar.1);
            // The view of both tracks, then each track's own; the last four bytes say which view
            // was open, which we don't set.
            let part = [
                0, 0, 0, 3, 0, 0, 0, 0, 2, flags, 3, 0, 0, 0, 0, 1, flags, 0, 0, 0, 0, 1, 3,
            ];
            assert_eq!(part_configuration(&song)[..part.len()], part);
            // The revision Guitar Pro 8 needs to see before it shows numbered notation.
            assert_eq!(
                gpif_xml(&song).contains("<GPRevision required=\"12026\""),
                num
            );
            // Saved, read, and saved again with what was kept from the file.
            let mut back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
            for _ in 0..2 {
                assert_eq!(
                    (
                        back.tracks[0].show_num,
                        staves(&back.tracks[0], Notation::Both)
                    ),
                    (num, guitar)
                );
                assert_eq!(
                    (
                        back.tracks[1].show_num,
                        staves(&back.tracks[1], Notation::Both)
                    ),
                    (false, (true, true)),
                    "the bass"
                );
                back = crate::gpif::import_gp(&export_gp(&back).unwrap()).unwrap();
            }
        }
        // Switched on here, and on a track without strings, alone.
        let mut song = Song::new_blank();
        song.tracks = vec![crate::model::Track::of_instrument(
            Instrument::Piano,
            "Piano",
        )];
        song.normalize();
        song.tracks[0].show_num = true;
        song.tracks[0].show_std = false;
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        assert!(back.tracks[0].show_num);
        assert_eq!(staves(&back.tracks[0], Notation::Both), (false, false));
        // A .gpx file is the older format: the track shows its notation there.
        let old = crate::gpif::import_gpx(&crate::gpx::export_gpx(&song).unwrap()).unwrap();
        assert!(!old.tracks[0].show_num);
    }

    /// What Guitar Pro 8 needs before it shows chord names (found by trying files in 8.1.5).
    #[test]
    fn chord_names_are_written_as_guitar_pro_shows_them() {
        let song = Song::demo();
        let xml = gpif_xml(&song);
        assert!(xml.contains("<GPRevision required=\"12024\""));
        assert!(xml.contains("<Property name=\"DiagramWorkingSet\"><Items><Item name="));
        assert!(xml.contains("<Chord><![CDATA[0]]></Chord>"));
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        let names = |s: &Song| {
            s.tracks[0]
                .bars
                .iter()
                .flat_map(|b| b.beats.iter().map(|x| x.chord.clone()))
                .collect::<Vec<_>>()
        };
        assert!(names(&song).iter().any(Option::is_some));
        assert_eq!(names(&back), names(&song));
        // A song without chords asks for no more than before.
        assert!(gpif_xml(&Song::new_blank()).contains("<GPRevision required=\"12021\""));
    }

    /// The expected descriptions are those Guitar Pro 8.1.5 wrote for these chords.
    #[test]
    fn chords_are_described_as_guitar_pro_describes_them() {
        let note = |tag: &str, step: &str, acc: &str| {
            format!("<{tag} step=\"{step}\" accidental=\"{acc}\"/>")
        };
        let degree = |i: &str, a: &str| {
            format!("<Degree interval=\"{i}\" alteration=\"{a}\" omitted=\"false\"/>")
        };
        for (name, root, flat, bass, third, fifth, seventh) in [
            ("Am", "A", "Natural", "A", "Minor", "Perfect", None),
            ("G7", "G", "Natural", "G", "Major", "Perfect", Some("Minor")),
            (
                "C7M",
                "C",
                "Natural",
                "C",
                "Major",
                "Perfect",
                Some("Major"),
            ),
            (
                "Em7",
                "E",
                "Natural",
                "E",
                "Minor",
                "Perfect",
                Some("Minor"),
            ),
            ("Gdim/D", "G", "Natural", "D", "Minor", "Diminished", None),
            ("Bbm/F", "B", "Flat", "F", "Minor", "Perfect", None),
        ] {
            let want = [
                "<Chord>".to_string(),
                note("KeyNote", root, flat),
                note("BassNote", bass, "Natural"),
                degree("Third", third),
                degree("Fifth", fifth),
                seventh.map(|a| degree("Seventh", a)).unwrap_or_default(),
                "</Chord>".to_string(),
            ];
            assert_eq!(chord_description(name), want.concat(), "{name}");
        }
        assert!(chord_description("F#m7♭5").contains("step=\"F\" accidental=\"Sharp\""));
        // Not described, so only shown.
        for name in ["Dsus4", "E5", "Cadd9", "N.C.", "Riff"] {
            assert_eq!(chord_description(name), "", "{name}");
        }
        assert!(gpif_xml(&Song::demo()).contains("</Diagram><Chord><KeyNote step=\"G\""));
    }

    #[test]
    fn both_ends_of_a_tie_are_marked() {
        // Bar 2 of the check song ties its second note to its first.
        let mut song = Song::demo();
        song.numbers_check();
        let xml = gpif_xml(&song);
        assert!(xml.contains("<Tie origin=\"true\" destination=\"false\"/>"));
        let back = crate::gpif::parse_gpif(&xml).unwrap();
        let ties = |s: &Song| {
            s.tracks[0].bars[1]
                .beats
                .iter()
                .map(|b| b.notes.iter().any(|n| n.tie))
                .collect::<Vec<_>>()
        };
        assert_eq!(ties(&back), ties(&song));
    }

    #[test]
    fn a_drum_notes_fret_is_its_midi_number() {
        let mut drums = crate::model::Track::of_instrument(Instrument::Drums, "Drums");
        let snare = Note::new(0, 38 - drums.tuning[0]);
        drums.bars = vec![Bar::new(vec![Beat {
            notes: vec![snare],
            ..Beat::rest(Dur::Whole)
        }])];
        let mut song = Song::new_blank();
        song.master = vec![MasterBar::default()];
        song.tracks = vec![drums];
        let xml = gpif_xml(&song);
        assert!(xml.contains("<Property name=\"Fret\"><Fret>38</Fret></Property><Property name=\"Midi\"><Number>38</Number></Property><Property name=\"String\"><String>3</String>"), "the snare is on line 3 of the drum tab");
        // The drum track shows its tab: staff and tab.
        assert_eq!(part_configuration(&song)[9], 3);
        let back = crate::gpif::parse_gpif(&xml).unwrap();
        let t = &back.tracks[0];
        assert_eq!(t.pitch(&t.bars[0].beats[0].notes[0]), 38);
    }

    #[test]
    fn the_tinkle_bell_is_kept_apart_from_the_jingle_bell() {
        use crate::drums::TINKLE_BELL;
        let mut drums = crate::model::Track::of_instrument(Instrument::Drums, "Drums");
        let strings = drums.tuning.clone();
        let hit = |s: usize, p: u8| Note::new(num::fit::<u8>(s), p - strings[s]);
        drums.bars = vec![Bar::new(vec![
            Beat {
                notes: vec![hit(0, TINKLE_BELL)],
                ..Beat::rest(Dur::Half)
            },
            Beat {
                notes: vec![hit(0, 83)],
                ..Beat::rest(Dur::Half)
            },
        ])];
        let mut song = Song::new_blank();
        song.master = vec![MasterBar::default()];
        song.tracks = vec![drums];
        let xml = gpif_xml(&song);
        // Both are number 83 in the file, as in Guitar Pro 8's kit.
        assert_eq!(
            xml.matches("<InputMidiNumbers>83</InputMidiNumbers>")
                .count(),
            2
        );
        assert!(
            !xml.contains("<InputMidiNumbers>88</InputMidiNumbers>")
                && !xml.contains("<Number>88</Number>")
        );
        let back = crate::gpif::parse_gpif(&xml).unwrap();
        let t = &back.tracks[0];
        let pitches: Vec<u8> = t.bars[0]
            .beats
            .iter()
            .map(|b| t.pitch(&b.notes[0]))
            .collect();
        assert_eq!(pitches, [TINKLE_BELL, 83]);
    }

    /// Clefs as Guitar Pro 8 keeps them: on every bar of a track, with the octave sign beside.
    #[test]
    fn clefs_are_kept_on_their_bars() {
        let mut song = Song::demo();
        let t = &mut song.tracks[0];
        let clef = |sign, ottava| BarClef { sign, ottava };
        // Bass from bar 3, alto from bar 5, treble with an 8va from bar 9.
        t.set_clef(2, clef(ClefSign::F4, 0));
        t.set_clef(4, clef(ClefSign::C3, 0));
        t.set_clef(8, clef(ClefSign::G2, 1));
        let of = |t: &Track| {
            t.bars
                .iter()
                .map(|b| b.clef.map(|c| (c.sign, c.ottava)))
                .collect::<Vec<_>>()
        };
        let (bass, alto, high) = (
            Some((ClefSign::F4, 0)),
            Some((ClefSign::C3, 0)),
            Some((ClefSign::G2, 1)),
        );
        assert_eq!(
            of(&song.tracks[0]),
            [
                None, None, bass, bass, alto, alto, alto, alto, high, high, high, high
            ]
        );
        let xml = gpif_xml(&song);
        for element in [
            "<Clef>F4</Clef>",
            "<Clef>C3</Clef>",
            "<Clef>G2</Clef><Ottavia>8va</Ottavia>",
        ] {
            assert!(xml.contains(element), "{element}");
        }
        let back = crate::gpif::parse_gpif(&xml).unwrap();
        assert_eq!(of(&back.tracks[0]), of(&song.tracks[0]));
        // The bass keeps its usual clef, which isn't a clef of the bar's own.
        assert!(back.tracks[1].bars.iter().all(|b| b.clef.is_none()));
        // Back to the usual clef from bar 5, up to the next change.
        let mut t = song.tracks[0].clone();
        t.set_clef(4, t.usual_bar_clef());
        assert_eq!(
            of(&t),
            [
                None, None, bass, bass, None, None, None, None, high, high, high, high
            ]
        );
        // A bar added at the end carries on in the last clef.
        song.master.push(MasterBar::default());
        song.normalize();
        assert_eq!(
            song.tracks[0].bars.last().unwrap().clef,
            Some(clef(ClefSign::G2, 1))
        );
    }

    /// Guitar Pro draws the staff from these pitches, numbering middle C as C5. The expected ones
    /// are those of a new guitar file made in Guitar Pro 8.1.5, with the open top string.
    #[test]
    fn pitches_are_numbered_as_guitar_pro_numbers_them() {
        let mut song = Song::demo();
        song.tracks[0].bars[0].beats[0].notes = vec![Note::new(0, 0)];
        let xml = gpif_xml(&song);
        let e = |name: &str, octave: u8| {
            format!(
                "<Property name=\"{name}\"><Pitch><Step>E</Step><Accidental></Accidental><Octave>{octave}</Octave></Pitch></Property>"
            )
        };
        assert!(xml.contains(&(e("ConcertPitch", 5) + &e("TransposedPitch", 6))));
        assert!(xml.contains("<Property name=\"Midi\"><Number>64</Number></Property>"));
        // A file that gives a note without strings only as a written pitch.
        let mut song = Song::new_blank();
        song.tracks = vec![crate::model::Track::of_instrument(
            Instrument::Piano,
            "Piano",
        )];
        song.normalize();
        song.tracks[0].bars[0].beats[0] = Beat {
            notes: vec![Note::new(0, 60)],
            ..Beat::rest(Dur::Whole)
        };
        let mut xml = without_midi(&gpif_xml(&song));
        {
            let tag = "<InstrumentArticulation>0</InstrumentArticulation>";
            xml = xml.replace(tag, "");
        }
        while let Some(a) = xml.find("<Property name=\"String\">") {
            let z = a + xml[a..].find("</Property>").expect("closed") + "</Property>".len();
            xml.replace_range(a..z, "");
        }
        let back = crate::gpif::parse_gpif(&xml).unwrap();
        let t = &back.tracks[0];
        assert_eq!(t.pitch(&t.bars[0].beats[0].notes[0]), 60);
    }

    /// A transposition as Guitar Pro 8 keeps it (from the owner's check: "C played as" B flat on
    /// a guitar saved -2 semitones and no octaves, and wrote the notes a whole step up).
    #[test]
    fn transposition_changes_what_is_written_and_not_what_sounds() {
        let mut song = Song::demo();
        assert!(
            gpif_xml(&song)
                .contains("<Transpose><Chromatic>0</Chromatic><Octave>-1</Octave></Transpose>")
        );
        song.tracks[0].set_transposition(-2);
        let t = &song.tracks[0];
        // G major sounds; A major is written, three sharps.
        assert_eq!(written_key(song.master[0].key, t.written_shift()), 3);
        let beat = &t.bars[0].beats[0];
        let n = &beat.notes[0];
        assert_eq!(t.pitch(n), 43);
        let xml = gpif_xml(&song);
        assert!(xml.contains("<Transpose><Chromatic>-2</Chromatic><Octave>0</Octave></Transpose>"));
        let back = crate::gpif::parse_gpif(&xml).unwrap();
        assert_eq!(
            (back.tracks[0].transposition(), back.tracks[1].transpose),
            (-2, None)
        );
        // Fourteen under is one octave and two; the usual one is not a setting of the track.
        song.tracks[0].set_transposition(-14);
        assert!(gpif_xml(&song).contains("<Chromatic>-2</Chromatic><Octave>-1</Octave>"));
        song.tracks[0].set_transposition(-12);
        assert_eq!(song.tracks[0].transpose, None);
    }

    /// From the owner's check in Guitar Pro 8: channels 5 and 6 on the guitar, "Force 11-16" on
    /// the bass, which keeps its channels.
    #[test]
    fn midi_settings_are_kept() {
        let mut song = Song::demo();
        song.tracks[0].midi = Some(MidiSetup {
            port: 0,
            channel: 4,
            effects: 5,
            per_string: false,
        });
        song.tracks[1].midi = Some(MidiSetup {
            port: 1,
            channel: 2,
            effects: 3,
            per_string: true,
        });
        let xml = gpif_xml(&song);
        assert!(xml.contains("<Port>0</Port><PrimaryChannel>4</PrimaryChannel><SecondaryChannel>5</SecondaryChannel><ForeOneChannelPerString>false</ForeOneChannelPerString>"));
        assert!(xml.contains("<Port>1</Port><PrimaryChannel>2</PrimaryChannel><SecondaryChannel>3</SecondaryChannel><ForeOneChannelPerString>true</ForeOneChannelPerString>"));
        let back = crate::gpif::parse_gpif(&xml).unwrap();
        assert_eq!(
            (back.tracks[0].midi, back.tracks[1].midi),
            (song.tracks[0].midi, song.tracks[1].midi)
        );
        // And in our own files.
        let own: Song = serde_json::from_str(&serde_json::to_string(&song).unwrap()).unwrap();
        assert_eq!(own.tracks[1].midi, song.tracks[1].midi);
    }

    /// From the owner's check in Guitar Pro 8: sound 27 with bank 1 and 2 chosen on the steel
    /// guitar, which stays a steel guitar.
    #[test]
    fn each_sounds_reverb_is_saved_with_it() {
        use adua_model::effects::{Effect, EffectKind};
        let mut song = Song::demo();
        let reverb = Effect::new(EffectKind::Reverb);
        let t = &mut song.tracks[0];
        let other = t.add_sound(57);
        t.sounds[other - 1].effects = vec![Effect {
            on: false,
            ..reverb
        }];
        song.tracks[1].effects = vec![reverb];
        let xml = gpif_xml(&song);
        // By Guitar Pro's names, so that it keeps the pedals.
        assert!(xml.contains("<Path>Stringed/Basses/Clean Bass</Path>"));
        assert!(xml.contains("<SoundbankPatch>Pre-Bass</SoundbankPatch>"));
        assert!(xml.contains("<AudioEngineState>RSE</AudioEngineState>"));
        let back = crate::gpif::parse_gpif(&xml).unwrap();
        assert_eq!(back.tracks[0].sound_count(), song.tracks[0].sound_count());
        for (was, is) in song.tracks.iter().zip(&back.tracks) {
            for k in 0..was.sound_count() {
                assert_eq!(is.sound_effects(k), was.sound_effects(k), "sound {k}");
            }
        }
    }

    #[test]
    fn the_sound_and_its_bank_are_kept() {
        let mut song = Song::demo();
        let chosen = Patch {
            program: 27,
            msb: 1,
            lsb: 2,
            label: "Lead".into(),
        };
        song.tracks[0].set_patch(chosen.clone());
        let xml = gpif_xml(&song);
        assert!(xml.contains("<MIDI><LSB>2</LSB><MSB>1</MSB><Program>27</Program></MIDI>"));
        let back = crate::gpif::parse_gpif(&xml).unwrap();
        assert_eq!(
            (back.tracks[0].instrument, back.tracks[0].patch()),
            (Instrument::SteelGuitar, chosen)
        );
        assert_eq!(back.tracks[1].patch, None, "the bass has its usual sound");
        let midi = crate::fileio::export_midi(&song);
        assert!(
            midi.windows(3).any(|w| w == [0xB0, 0, 1]) && midi.windows(2).any(|w| w == [0xC0, 27])
        );
        // A list of sounds kept from a file: the first takes the choice, the rest stay.
        let two = "<Sounds><Sound><Name><![CDATA[]]></Name><Label><![CDATA[]]></Label><Path>A</Path><MIDI><LSB>0</LSB><MSB>0</MSB><Program>25</Program></MIDI></Sound><Sound><Label>B</Label><MIDI><LSB>0</LSB><MSB>0</MSB><Program>30</Program></MIDI></Sound></Sounds>";
        let changed = with_sound(
            two,
            &Patch {
                program: 27,
                msb: 1,
                lsb: 2,
                label: "Lead".into(),
            },
        );
        assert!(changed.contains("<Label><![CDATA[Lead]]></Label><Path>A</Path><MIDI><LSB>2</LSB><MSB>1</MSB><Program>27</Program></MIDI></Sound><Sound><Label>B</Label><MIDI><LSB>0</LSB><MSB>0</MSB><Program>30</Program></MIDI>"), "{changed}");
        // A new instrument has its own sound.
        song.tracks[0].set_instrument(Instrument::CleanGuitar);
        assert_eq!(song.tracks[0].patch, None);
    }

    /// From the owner's check in Guitar Pro 8: "Stringed" on is an empty element in the track.
    #[test]
    fn the_stringed_switch_is_kept() {
        let mut song = Song::demo();
        song.tracks[1].stringed = false;
        let xml = gpif_xml(&song);
        assert_eq!(xml.matches("<UseOneChannelPerString />").count(), 1);
        assert!(xml.contains("</PlayingStyle><UseOneChannelPerString /><IconId>"));
        let back = crate::gpif::parse_gpif(&xml).unwrap();
        assert_eq!(
            (back.tracks[0].stringed, back.tracks[1].stringed),
            (true, false)
        );
    }

    #[test]
    fn written_keys() {
        assert_eq!(written_key(1, 12), 1);
        assert_eq!(written_key(1, 2), 3);
        assert_eq!(written_key(0, 9), 3, "an alto saxophone: A for C");
        assert_eq!(written_key(0, 6), 6);
        assert_eq!(written_key(-1, 7), 0);
    }

    #[test]
    fn reads_legato_from_guitar_pro_file() {
        let data = crate::fixture("gp8/Morning Walk - legato.gp");
        let song = crate::gpif::import_gp(&data).unwrap();
        let bass = song
            .tracks
            .iter()
            .position(|t| t.instrument == Instrument::Bass)
            .unwrap();
        let bar = &song.tracks[bass].bars[0];
        assert!(bar.beats[0].notes.iter().all(|n| n.fx.legato));
        assert!(!bar.beats[1].notes.iter().any(|n| n.fx.legato));
    }

    /// Trills as Guitar Pro 8 saves them: four quarter notes set to 1/32, 1/16, 1/8 and 1/4 (the
    /// owner's file `Trill speeds.gp`); each is read, and written back the same.
    #[test]
    fn trills_and_their_speeds_read_and_write_like_guitar_pro() {
        let data = crate::fixture("gp8/Trill speeds.gp");
        let song = crate::gpif::import_gp(&data).unwrap();
        let seen = |song: &Song| {
            song.tracks[0].bars[0]
                .beats
                .iter()
                .map(|b| (b.notes[0].fret, b.notes[0].trill, b.notes[0].trill_period))
                .collect::<Vec<_>>()
        };
        let want = vec![(3, 5, 2), (0, 2, 1), (2, 4, 4), (0, 2, 5)];
        assert_eq!(seen(&song), want);
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        assert_eq!(seen(&back), want);
        let xml = gpif_xml(&song);
        for v in [30, 117, 238, 480] {
            assert!(
                xml.contains(&format!(
                    "<XProperty id=\"688062467\"><Int>{v}</Int></XProperty>"
                )),
                "{v}"
            );
        }
    }

    #[test]
    fn score_xml_alone_reads_back() {
        // Read only the score part, as if another program had changed the file.
        let song = Song::demo();
        let back = crate::gpif::parse_gpif(&gpif_xml(&song)).expect("reads back");
        assert_eq!(back.title, song.title);
        assert_eq!(back.tempo, song.tempo);
        assert_eq!(back.tracks.len(), song.tracks.len());
        for (a, b) in song.tracks.iter().zip(back.tracks.iter()) {
            assert_eq!(a.tuning, b.tuning);
            for (x, y) in a.bars.iter().zip(b.bars.iter()) {
                assert_eq!(x.beats.len(), y.beats.len());
                for (p, q) in x.beats.iter().zip(y.beats.iter()) {
                    assert_eq!(p.dur, q.dur);
                    assert_eq!(pitches(a, p), pitches(b, q));
                }
            }
        }
        for (x, y) in song.master.iter().zip(back.master.iter()) {
            assert_eq!(
                (
                    x.num,
                    x.den,
                    x.key,
                    x.repeat_open,
                    x.repeat_close,
                    &x.marker
                ),
                (
                    y.num,
                    y.den,
                    y.key,
                    y.repeat_open,
                    y.repeat_close,
                    &y.marker
                )
            );
        }
    }

    #[test]
    fn a_notes_chosen_spelling_is_kept_in_gp_and_gpx_and_never_changes_its_pitch() {
        for fret in 0..12u8 {
            for spell in 1..=4u8 {
                let mut song = Song::new_blank();
                let mut n = Note::new(1, fret);
                n.spell = spell;
                song.tracks[0].bars[0].beats[0].notes = vec![n];
                let pitch = song.tracks[0].pitch(&song.tracks[0].bars[0].beats[0].notes[0]);
                let gp = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
                let gpx = crate::gpif::import_gpx(&crate::gpx::export_gpx(&song).unwrap()).unwrap();
                for back in [gp, gpx] {
                    let got = &back.tracks[0].bars[0].beats[0].notes[0];
                    assert_eq!(
                        back.tracks[0].pitch(got),
                        pitch,
                        "fret {fret} spell {spell}"
                    );
                    // Where the chosen spelling can be written, it comes back as chosen.
                    let from: i32 = [0, -1, 1, 2, -2][spell as usize];
                    if [0, 2, 4, 5, 7, 9, 11].contains(&(i32::from(pitch) + from).rem_euclid(12)) {
                        assert_eq!(got.spell, spell, "fret {fret} spell {spell}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_flat_is_written_in_both_the_concert_and_the_written_pitch() {
        use std::io::Read;
        let mut song = Song::new_blank();
        let mut n = Note::new(1, 4);
        n.spell = 2;
        song.tracks[0].bars[0].beats[0].notes = vec![n];
        let mut zip =
            zip::ZipArchive::new(std::io::Cursor::new(export_gp(&song).unwrap())).unwrap();
        let mut xml = String::new();
        zip.by_name("Content/score.gpif")
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        assert_eq!(xml.matches("<Accidental>b</Accidental>").count(), 2);
        assert!(!xml.contains("<Accidental>#</Accidental>"));
    }

    #[test]
    fn a_note_left_to_spell_itself_follows_the_key_in_gp() {
        use std::io::Read;
        let accidentals = |key: i8| {
            let mut song = Song::new_blank();
            song.master[0].key = key;
            // B string: fret 4 is E flat or D sharp, fret 5 is E natural a semitone up (F).
            song.tracks[0].bars[0].beats[0].notes = vec![Note::new(1, 4), Note::new(2, 5)];
            let mut zip =
                zip::ZipArchive::new(std::io::Cursor::new(export_gp(&song).unwrap())).unwrap();
            let mut xml = String::new();
            zip.by_name("Content/score.gpif")
                .unwrap()
                .read_to_string(&mut xml)
                .unwrap();
            (
                xml.matches("<Accidental>b</Accidental>").count(),
                xml.matches("<Accidental>#</Accidental>").count(),
            )
        };
        // Two pitches (concert and written) for the one black key; the white key has none.
        assert_eq!(accidentals(-3), (2, 0));
        assert_eq!(accidentals(0), (0, 2));
        assert_eq!(accidentals(2), (0, 2));
    }

    #[test]
    fn a_natural_harmonic_is_written_with_its_own_fret() {
        use std::io::Read;
        let mut song = Song::new_blank();
        let mut n = Note::new(1, 7);
        n.harmonic = true;
        song.tracks[0].bars[0].beats[0].notes = vec![n];
        let mut zip =
            zip::ZipArchive::new(std::io::Cursor::new(export_gp(&song).unwrap())).unwrap();
        let mut xml = String::new();
        zip.by_name("Content/score.gpif")
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        assert!(xml.contains("<HType>Natural</HType>") && xml.contains("<HFret>7</HFret>"));
    }

    #[test]
    fn a_fermatas_place_counts_quarter_notes_from_the_bars_start() {
        use std::io::Read;
        // Four quarter notes with a fermata on the second and the third.
        let mut song = Song::new_blank();
        let bar = &mut song.tracks[0].bars[0];
        bar.beats = (0..4)
            .map(|_| Beat {
                notes: vec![Note::new(0, 3)],
                ..Beat::rest(Dur::Quarter)
            })
            .collect();
        bar.beats[1].fermata = true;
        bar.beats[2].fermata = true;
        let data = export_gp(&song).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&data)).unwrap();
        let mut xml = String::new();
        zip.by_name("Content/score.gpif")
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        // As Guitar Pro writes them: `1/1` is one quarter note in, `2/1` two.
        assert!(
            xml.contains("<Offset>1/1</Offset>") && xml.contains("<Offset>2/1</Offset>"),
            "{xml}"
        );
        let back = crate::gpif::import_gp(&data).unwrap();
        let held: Vec<bool> = back.tracks[0].bars[0]
            .beats
            .iter()
            .map(|b| b.fermata)
            .collect();
        assert_eq!(held, [false, true, true, false]);
    }

    /// `Drum check.gp` was saved by Guitar Pro 8.1.5 with a note of every drum sound: the drum-tab
    /// line it gave each (0 for those Guitar Pro 7 never used) is the one `tab_line` gives.
    #[test]
    fn drum_tab_lines_are_those_guitar_pro_8_gave_every_sound() {
        use std::io::Read;
        let data = crate::fixture("gp8/Drum check.gp");
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&data)).unwrap();
        let mut xml = String::new();
        zip.by_name("Content/score.gpif")
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        let doc = roxmltree::Document::parse(&xml).unwrap();
        let mut seen = std::collections::BTreeMap::new();
        for note in doc.descendants().filter(|n| n.has_tag_name("Note")) {
            let prop = |name: &str| {
                note.descendants()
                    .find(|p| p.has_tag_name("Property") && p.attribute("name") == Some(name))
                    .and_then(|p| p.first_element_child().and_then(|c| c.text()))
                    .and_then(|t| t.trim().parse::<u8>().ok())
            };
            if let (Some(fret), Some(line)) = (prop("Fret"), prop("String")) {
                seen.insert(fret, line);
            }
        }
        // Every sound of the kit but a few Guitar Pro 8 doesn't list (32, 88 to 90) is in the file.
        assert!(seen.len() >= 90, "{} sounds", seen.len());
        for (fret, line) in seen {
            assert_eq!(crate::drums::tab_line(fret), line, "sound {fret}");
        }
    }

    #[test]
    fn a_fermata_between_the_first_tracks_beats_goes_on_the_beat_sounding_there() {
        use std::io::{Read, Write};
        let mut song = Song::new_blank();
        let bar = &mut song.tracks[0].bars[0];
        bar.beats = (0..4)
            .map(|_| Beat {
                notes: vec![Note::new(0, 3)],
                ..Beat::rest(Dur::Quarter)
            })
            .collect();
        bar.beats[1].fermata = true;
        let data = export_gp(&song).unwrap();
        // Move it to half way through the third quarter note (`5/2`), as another track's eighths could.
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&data)).unwrap();
        let mut out = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        for i in 0..zip.len() {
            let mut f = zip.by_index(i).unwrap();
            let name = f.name().unwrap().to_string();
            let mut bytes = vec![];
            f.read_to_end(&mut bytes).unwrap();
            if name == "Content/score.gpif" {
                let xml = String::from_utf8(bytes)
                    .unwrap()
                    .replace("<Offset>1/1</Offset>", "<Offset>5/2</Offset>");
                bytes = xml.into_bytes();
            }
            out.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            out.write_all(&bytes).unwrap();
        }
        let moved = out.finish().unwrap().into_inner();
        let back = crate::gpif::import_gp(&moved).unwrap();
        let held: Vec<bool> = back.tracks[0].bars[0]
            .beats
            .iter()
            .map(|b| b.fermata)
            .collect();
        assert_eq!(held, [false, false, true, false]);
    }

    #[test]
    fn a_beats_pickup_settings_are_kept_only_when_changed() {
        let mut song = Song::new_blank();
        let bar = &mut song.tracks[0].bars[0];
        bar.beats = (0..3)
            .map(|_| Beat {
                notes: vec![Note::new(0, 3)],
                ..Beat::rest(Dur::Quarter)
            })
            .collect();
        bar.beats[1].fx.pickup_volume = Some(0.25);
        bar.beats[2].fx.pickup_tone = Some(0.8);
        for back in [
            crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap(),
            crate::gpif::import_gpx(&crate::gpx::export_gpx(&song).unwrap()).unwrap(),
        ] {
            let got: Vec<_> = back.tracks[0].bars[0]
                .beats
                .iter()
                .take(3)
                .map(|b| (b.fx.pickup_volume, b.fx.pickup_tone))
                .collect();
            assert_eq!(got, [(None, None), (Some(0.25), None), (None, Some(0.8))]);
        }
    }

    #[test]
    fn a_stem_forced_up_or_down_is_written() {
        use std::io::Read;
        let mut song = Song::new_blank();
        let bar = &mut song.tracks[0].bars[0];
        bar.beats = (0..3)
            .map(|_| Beat {
                notes: vec![Note::new(0, 3)],
                ..Beat::rest(Dur::Quarter)
            })
            .collect();
        bar.beats[0].fx.stem = 1;
        bar.beats[1].fx.stem = 2;
        let data = export_gp(&song).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&data)).unwrap();
        let mut xml = String::new();
        zip.by_name("Content/score.gpif")
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        assert_eq!(
            xml.matches("<UserTransposedPitchStemOrientation>Upward<")
                .count(),
            1
        );
        assert_eq!(
            xml.matches("<UserTransposedPitchStemOrientation>Downward<")
                .count(),
            1
        );
        assert_eq!(
            xml.matches("<UserTransposedPitchStemOrientation>").count(),
            2,
            "an automatic stem writes none"
        );
        // And they come back.
        let back = crate::gpif::import_gp(&data).unwrap();
        let stems: Vec<u8> = back.tracks[0].bars[0]
            .beats
            .iter()
            .take(3)
            .map(|b| b.fx.stem)
            .collect();
        assert_eq!(stems, [1, 2, 0]);
    }

    #[test]
    fn a_fermatas_length_is_kept_in_gp_and_gpx() {
        let mut song = Song::demo();
        for (bar, len) in [(0, 0.0), (1, 0.5), (2, 1.0)] {
            let b = &mut song.tracks[0].bars[bar].beats[0];
            b.fermata = true;
            b.fermata_len = len;
        }
        for back in [
            crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap(),
            crate::gpif::import_gpx(&crate::gpx::export_gpx(&song).unwrap()).unwrap(),
        ] {
            let got: Vec<f32> = (0..3)
                .map(|i| back.tracks[0].bars[i].beats[0].fermata_len)
                .collect();
            assert_eq!(got, [0.0, 0.5, 1.0]);
            let kinds: Vec<u8> = (0..3)
                .map(|i| back.tracks[0].bars[i].beats[0].fermata_kind())
                .collect();
            assert_eq!(kinds, [1, 0, 2]);
        }
    }

    #[test]
    fn whole_file_keeps_everything() {
        let mut song = Song::demo();
        song.tracks[0].volume = 0.37;
        song.tracks[1].pan = -0.5;
        song.tracks[1].solo = true;
        song.tracks[0].mute = true;
        song.tracks[0].bars[1].beats[0].fermata = true;
        song.tracks[0].bars[2].beats[0].notes[0].grace = Some(5);
        song.master[3].direction_jump = DirJump::DalSegnoAlCoda;
        let data = export_gp(&song).unwrap();
        let back = crate::gpif::import_gp(&data).unwrap();
        assert!((back.tracks[0].volume - 0.37).abs() < 0.001);
        assert!((back.tracks[1].pan + 0.5).abs() < 0.001);
        assert!(back.tracks[1].solo);
        assert!(back.tracks[0].mute);
        assert_eq!(
            back.tracks[0].bars[2].beats.len(),
            song.tracks[0].bars[2].beats.len()
        );
        let s0 = song.tracks[0].bars[2].beats[0].notes[0].string;
        assert_eq!(
            back.tracks[0].bars[2].beats[0]
                .note_on(s0)
                .and_then(|n| n.grace),
            Some(5)
        );
        assert!(back.tracks[0].bars[1].beats[0].fermata);
        assert_eq!(back.master[3].direction_jump, DirJump::DalSegnoAlCoda);
        // A hidden track stays hidden.
        let mut three = Song::demo();
        three.tracks.push(three.tracks[0].clone());
        three.normalize();
        three.tracks[1].visible = false;
        let back = crate::gpif::import_gp(&export_gp(&three).unwrap()).unwrap();
        assert_eq!(
            back.tracks.iter().map(|t| t.visible).collect::<Vec<_>>(),
            vec![true, false, true]
        );
    }

    #[test]
    fn piano_drums_and_voice_from_score_xml() {
        let mut song = Song::new_blank();
        let mut piano = Track::of_instrument(Instrument::Piano, "Piano");
        let mut drums = Track::of_instrument(Instrument::Drums, "Drums");
        let mut voc = Track::of_instrument(Instrument::LeadVocals, "Voice");
        voc.lyrics = "la la la".into();
        let chord = |ps: &[u8]| Beat {
            notes: ps
                .iter()
                .enumerate()
                .map(|(k, &p)| Note::new(num::fit::<u8>(k), p))
                .collect(),
            ..Beat::rest(Dur::Whole)
        };
        piano.bars = (0..4)
            .map(|_| Bar::new(vec![chord(&[48, 60, 64, 67])]))
            .collect();
        drums.bars = (0..4).map(|_| Bar::new(vec![chord(&[36, 42])])).collect();
        voc.bars = (0..4).map(|_| Bar::new(vec![chord(&[72])])).collect();
        song.tracks = vec![voc, piano, drums];
        let back = crate::gpif::parse_gpif(&gpif_xml(&song)).expect("reads back");
        assert_eq!(back.tracks.len(), 3);
        assert_eq!(back.tracks[0].kind(), InstrumentType::Vocal);
        assert_eq!(back.tracks[0].lyrics, "la la la");
        assert!(back.tracks[1].grand());
        assert_eq!(
            pitches(&back.tracks[1], &back.tracks[1].bars[0].beats[0]),
            vec![48, 60, 64, 67]
        );
        assert_eq!(back.tracks[2].instrument, Instrument::Drums);
        assert_eq!(
            pitches(&back.tracks[2], &back.tracks[2].bars[0].beats[0]),
            vec![36, 42]
        );
    }

    #[test]
    fn a_grand_staffs_clef_changes_are_kept() {
        let mut song = Song::demo();
        song.tracks[0] = Track {
            name: "Piano".into(),
            instrument: Instrument::Piano,
            grand_staff: true,
            bars: song.tracks[0].bars.clone(),
            ..Track::default()
        };
        assert!(song.tracks[0].grand());
        // As Guitar Pro would have it: the upper staff goes to a bass clef at the third bar.
        let plain = gpif_xml(&song);
        let doc = roxmltree::Document::parse(&plain).expect("our xml");
        let bars: Vec<_> = doc
            .descendants()
            .filter(|n| n.has_tag_name("Bar") && n.attribute("id").is_some())
            .collect();
        let mut changed = plain.clone();
        let upper: Vec<usize> = (2..song.bar_count())
            .map(|bi| bi * (bars.len() / song.bar_count()))
            .collect();
        for &k in upper.iter().rev() {
            let range = bars[k].range();
            let new = plain[range.clone()].replacen(
                "<Clef>G2</Clef>",
                "<Clef>F4</Clef><Ottavia>8va</Ottavia>",
                1,
            );
            changed.replace_range(range, &new);
        }
        let count = |xml: &str| xml.matches("<Clef>F4</Clef><Ottavia>8va</Ottavia>").count();
        assert_eq!(count(&changed), upper.len());
        let mut back = crate::gpif::parse_gpif(&changed).expect("reads back");
        assert_eq!(count(&gpif_xml(&back)), upper.len(), "written back");
        // A bar added at the end carries on in that clef.
        let n = back.bar_count();
        back.master.push(back.master[n - 1].clone());
        for t in &mut back.tracks {
            t.bars.push(Bar::empty());
        }
        assert_eq!(count(&gpif_xml(&back)), upper.len() + 1);
    }

    #[test]
    fn a_grace_notes_play_settings_survive_saving() {
        let mut song = Song::demo();
        let beat = &mut song.tracks[0].bars[2].beats[0];
        beat.fx.grace_on_beat = true;
        beat.dynamic = Dynamic::Mf;
        let s0 = beat.notes[0].string;
        let n = &mut beat.notes[0];
        (n.grace, n.fx.grace_len, n.fx.grace_dyn, n.fx.grace_dead) = (Some(5), 3, 7, true);
        n.fx.grace_move = 2;
        let back = crate::gpif::parse_gpif(&gpif_xml(&song)).expect("reads back");
        let b = &back.tracks[0].bars[2].beats[0];
        let n = b.note_on(s0).expect("the note");
        assert!(b.fx.grace_on_beat);
        assert_eq!(
            (n.grace, n.fx.grace_len, n.fx.grace_dyn, n.fx.grace_dead),
            (Some(5), 3, 7, true)
        );
        assert_eq!(n.fx.grace_move, 2);
        // The other two ways of moving into the note.
        for mv in [1u8, 3] {
            let mut song = Song::demo();
            let n = &mut song.tracks[0].bars[2].beats[0].notes[0];
            (n.grace, n.fx.grace_move) = (Some(5), mv);
            let back = crate::gpif::parse_gpif(&gpif_xml(&song)).expect("reads back");
            let n = back.tracks[0].bars[2].beats[0]
                .note_on(s0)
                .expect("the note");
            assert_eq!(n.fx.grace_move, mv);
            assert!(
                !n.slide && !n.hammer,
                "the grace note's move doesn't land on the note"
            );
        }
        // The usual grace note stays the usual one.
        let mut plain = Song::demo();
        plain.tracks[0].bars[2].beats[0].notes[0].grace = Some(5);
        let back = crate::gpif::parse_gpif(&gpif_xml(&plain)).expect("reads back");
        let b = &back.tracks[0].bars[2].beats[0];
        let n = b.note_on(s0).expect("the note");
        assert!(!b.fx.grace_on_beat);
        assert_eq!(
            (n.fx.grace_len, n.fx.grace_dyn, n.fx.grace_dead),
            (0, 0, false)
        );
    }

    #[test]
    fn a_chords_barres_and_fingers_survive_saving() {
        let mut song = Song::demo();
        let b = &mut song.tracks[0].bars[4].beats[0];
        // A barre chord on the fifth fret: the index finger across all six strings.
        let look = ChordLook {
            first_fret: 5,
            barres: vec![ChordBarre {
                fret: 5,
                from: 0,
                to: 5,
            }],
            fingers: vec![1, 3, 4, 2, 1, 1],
            show_fingers: true,
        };
        (b.chord_diagram, b.chord_frets, b.chord_look) =
            (true, Some([5, 7, 7, 6, 5, 5]), look.clone());
        let xml = gpif_xml(&song);
        assert!(
            xml.contains("<Position finger=\"Index\" fret=\"1\" string=\"0\"/>"),
            "{xml}"
        );
        let back = crate::gpif::parse_gpif(&xml).expect("reads back");
        assert_eq!(back.tracks[0].bars[4].beats[0].chord_look, look);
        // Without fingers a barre still shows: the index finger goes on its two ends.
        let b = &mut song.tracks[0].bars[4].beats[0];
        b.chord_look.fingers.clear();
        let back = crate::gpif::parse_gpif(&gpif_xml(&song)).expect("reads back");
        let got = &back.tracks[0].bars[4].beats[0].chord_look;
        assert_eq!(got.barres, look.barres);
    }

    #[test]
    fn lyrics_typed_in_the_editor_are_also_written_on_the_beats() {
        let mut song = Song::demo();
        song.tracks[0].lyrics = "Row, row, row your boat gent-ly".into();
        let xml = gpif_xml(&song);
        assert!(
            xml.contains("<Lyrics><Line><![CDATA[Row,]]></Line></Lyrics>"),
            "the first syllable is on its beat"
        );
        assert!(
            xml.contains("</Notes><Lyrics><Line>") || xml.contains("</Properties><Lyrics><Line>"),
            "after the beat's notes, as Guitar Pro 7 writes it"
        );
        assert_eq!(
            xml.matches("<Lyrics><Line>").count(),
            7,
            "one beat for each syllable"
        );
        // The song itself is untouched.
        assert!(
            song.tracks[0].bars[0]
                .beats
                .iter()
                .all(|b| b.lyric.is_none())
        );
    }

    #[test]
    fn a_silent_bars_placeholder_rest_is_written_as_long_as_the_bar() {
        let mut song = Song::new_blank();
        song.master = vec![MasterBar {
            num: 6,
            den: 8,
            ..MasterBar::default()
        }];
        song.tracks.truncate(1);
        // Guitar Pro 5 marks a silent bar with one empty beat, read here as a quarter rest.
        song.tracks[0].bars = vec![Bar::new(vec![Beat::rest(Dur::Quarter)])];
        let xml = gpif_xml(&song);
        assert!(
            xml.contains("<NoteValue>Half</NoteValue><AugmentationDot count=\"1\"/>"),
            "a dotted half fills 6/8"
        );
        assert!(
            !xml.contains("<NoteValue>Quarter</NoteValue>"),
            "no quarter rest left"
        );
        // A bar of four quarters is untouched, and so is a short bar with real beats in it.
        let mut song = Song::new_blank();
        song.master.truncate(1);
        song.tracks.truncate(1);
        song.tracks[0].bars = vec![Bar::new(vec![Beat {
            notes: vec![Note::new(0, 3)],
            ..Beat::rest(Dur::Quarter)
        }])];
        let xml = gpif_xml(&song);
        assert!(xml.contains("<NoteValue>Quarter</NoteValue>"));
    }

    #[test]
    fn a_chords_first_fret_survives_saving() {
        let mut song = Song::demo();
        let b = &mut song.tracks[0].bars[4].beats[0];
        // Frets that would fit under the nut, but the diagram starts on the third fret.
        (b.chord_diagram, b.chord_frets, b.chord_look.first_fret) =
            (true, Some([-1, 3, 5, 5, 4, -1]), 3);
        let back = crate::gpif::parse_gpif(&gpif_xml(&song)).expect("reads back");
        assert_eq!(back.tracks[0].bars[4].beats[0].chord_look.first_fret, 3);
    }

    #[test]
    fn a_chords_diagram_fingering_and_description_survive_saving() {
        let mut song = Song::demo();
        let bi = 4;
        let name = song.tracks[0].bars[bi].beats[0]
            .chord
            .clone()
            .expect("a chord on bar 5");
        song.tracks[0].bars[bi].beats[0].chord_diagram = true;
        // Frets of its own, not those of the beat's notes.
        song.tracks[0].bars[bi].beats[0].chord_frets = Some([-1, -1, 5, 4, 3, -1]);
        let first = gpif_xml(&song);
        let back = crate::gpif::parse_gpif(&first).expect("reads back");
        let beat = &back.tracks[0].bars[bi].beats[0];
        assert!(beat.chord_diagram);
        assert_eq!(beat.chord_frets, Some([-1, -1, 5, 4, 3, -1]));
        // As Guitar Pro 8 writes a fingering and a chord it describes.
        let theirs = "<Fingering><Position finger=\"Index\" fret=\"3\" string=\"0\"/></Fingering>";
        let described = "<Chord><KeyNote step=\"G\" accidental=\"Natural\"/></Chord>";
        let item = format!(" name=\"{name}\">");
        let at = first.find(&item).expect("the chord is listed") + item.len();
        let end = at + first[at..].find("</Item>").expect("closed");
        let inner = &first[at..end];
        let diagram = &inner[..inner.find("</Diagram>").expect("a diagram")];
        let changed = diagram.replacen("<Property", &format!("{theirs}<Property"), 1);
        let file = first.replace(inner, &format!("{changed}</Diagram>{described}"));
        let mut back = crate::gpif::parse_gpif(&file).expect("reads back");
        let saved = gpif_xml(&back);
        assert!(
            saved.contains(theirs) && saved.contains(described),
            "kept as it was"
        );
        // Hiding the diagram keeps the fingering.
        back.tracks[0].bars[bi].beats[0].chord_diagram = false;
        let saved = gpif_xml(&back);
        assert!(
            saved.contains(theirs)
                && !saved.contains("name=\"ShowDiagram\" type=\"bool\" value=\"true\"")
        );
        // Other frets for every beat of the name: the fingering no longer fits, the chord is
        // still what it was.
        for beat in back.tracks[0]
            .bars
            .iter_mut()
            .flat_map(|b| &mut b.beats)
            .filter(|b| b.chord.as_deref() == Some(name.as_str()))
        {
            beat.chord_frets = Some([3, 2, 0, 0, 3, 3]);
        }
        let saved = gpif_xml(&back);
        assert!(!saved.contains(theirs) && saved.contains(described));
    }

    /// A chord named and drawn on a banjo, mandolin or bass beat (a diagram made from its notes, as
    /// Put on beat makes it) comes back from a saved file as it was.
    #[test]
    fn a_chord_diagram_on_a_track_of_any_string_count_survives_saving() {
        for (instrument, frets) in [
            (
                Instrument::Banjo,
                vec![(4u8, 0u8), (3, 2), (2, 0), (1, 1), (0, 2)],
            ),
            (Instrument::Mandolin, vec![(3, 0), (2, 0), (1, 2), (0, 3)]),
            (Instrument::Bass, vec![(3, 0), (2, 2)]),
        ] {
            let mut song = Song::demo();
            let mut t = Track::of_instrument(instrument, "Strings");
            t.bars = vec![];
            song.tracks = vec![t];
            song.normalize();
            {
                let beat = &mut song.tracks[0].bars[0].beats[0];
                beat.notes = frets.iter().map(|&(s, f)| Note::new(s, f)).collect();
                beat.chord = Some("C".into());
                beat.chord_diagram = true;
            }
            let back = crate::gpif::parse_gpif(&gpif_xml(&song)).expect("reads back");
            let beat = &back.tracks[0].bars[0].beats[0];
            assert_eq!(
                (beat.chord.as_deref(), beat.chord_diagram),
                (Some("C"), true),
                "{instrument:?}"
            );
            let mut got: Vec<(u8, u8)> = beat.notes.iter().map(|n| (n.string, n.fret)).collect();
            got.sort();
            let mut want = frets.clone();
            want.sort();
            assert_eq!(got, want, "{instrument:?}");
            let n = back.tracks[0].strings();
            assert_eq!(
                beat.diagram_frets(n).iter().flatten().count(),
                frets.len(),
                "{instrument:?}"
            );
        }
    }

    #[test]
    fn a_files_working_set_of_chords_is_kept() {
        let first = gpif_xml(&Song::demo());
        let at = first
            .find("<Property name=\"DiagramWorkingSet\"><Items>")
            .expect("a working set")
            + "<Property name=\"DiagramWorkingSet\"><Items>".len();
        let own = first[at..].matches("<Item name=").count();
        let diagram = "<Diagram stringCount=\"6\" fretCount=\"5\" baseFret=\"0\" barsStates=\"1 1 1 1 1\"><Fret string=\"0\" fret=\"2\"/></Diagram>";
        let file = format!(
            "{}<Item name=\"Zz\">{diagram}</Item>{}",
            &first[..at],
            &first[at..]
        );
        let back = crate::gpif::parse_gpif(&file).expect("reads back");
        let saved = gpif_xml(&back);
        let at = saved
            .find("<Property name=\"DiagramWorkingSet\"><Items>")
            .expect("a working set");
        assert_eq!(
            saved[at..].matches("<Item name=").count(),
            own + 1,
            "the chord only the file's set had stays"
        );
        assert!(saved[at..].contains("<Item name=\"Zz\">"));
        // Saved again, it doesn't grow.
        let again = gpif_xml(&crate::gpif::parse_gpif(&saved).expect("reads back"));
        let at = again
            .find("<Property name=\"DiagramWorkingSet\"><Items>")
            .expect("a working set");
        assert_eq!(again[at..].matches("<Item name=").count(), own + 1);
    }

    #[test]
    fn two_diagrams_under_one_chord_name_are_both_kept() {
        let mut song = Song::demo();
        let (open, barre) = (Some([3, 2, 0, 0, 0, 3]), Some([3, 5, 5, 4, 3, 3]));
        for (bi, frets) in [(4, open), (5, barre), (6, open)] {
            let beat = &mut song.tracks[0].bars[bi].beats[0];
            (beat.chord, beat.chord_diagram, beat.chord_frets) = (Some("G".into()), true, frets);
        }
        let mut at = song;
        for pass in 1..=3 {
            let xml = gpif_xml(&at);
            // Two entries for the name, in the collection and in the working set.
            assert_eq!(xml.matches(" name=\"G\">").count(), 4, "pass {pass}");
            at = crate::gpif::parse_gpif(&xml).expect("reads back");
            let shown = |bi: usize| {
                let beat = &at.tracks[0].bars[bi].beats[0];
                assert_eq!(beat.chord.as_deref(), Some("G"));
                beat.diagram_frets(6)
            };
            let frets = |f: [i8; 6]| {
                f.iter()
                    .rev()
                    .map(|&f| u8::try_from(f).ok())
                    .collect::<Vec<_>>()
            };
            assert_eq!(shown(4), frets(open.expect("frets")), "pass {pass}");
            assert_eq!(shown(5), frets(barre.expect("frets")), "pass {pass}");
            assert_eq!(shown(6), shown(4), "pass {pass}");
        }
    }

    #[test]
    fn every_drum_sound_has_its_own_articulation_and_comes_back() {
        let all: Vec<u8> = crate::drums::SOUNDS.iter().map(|d| d.midi).collect();
        let places: std::collections::BTreeSet<usize> =
            all.iter().map(|&p| drum_articulation(p)).collect();
        assert_eq!(
            places.len(),
            all.len(),
            "no two sounds share an articulation"
        );
        assert_eq!(
            KIT.iter().map(|e| e.articulations.len()).sum::<usize>(),
            all.len()
        );
        assert!(
            NOTATION_SOUNDS
                .iter()
                .flat_map(|n| n.1)
                .all(|m| crate::drums::STAFF_KIT.contains(m))
        );
        // Guitar Pro's order: the snare first, then the hi-hat.
        assert_eq!(
            (
                drum_articulation(38),
                drum_articulation(42),
                drum_articulation(36)
            ),
            (0, 3, 8)
        );
        let mut song = Song::new_blank();
        let mut drums = Track::of_instrument(Instrument::Drums, "Drums");
        drums.bars = all
            .iter()
            .map(|&p| {
                Bar::new(vec![Beat {
                    notes: vec![Note::new(0, p)],
                    ..Beat::rest(Dur::Whole)
                }])
            })
            .collect();
        song.master = vec![MasterBar::default(); all.len()];
        song.tracks = vec![drums];
        let back = crate::gpif::parse_gpif(&gpif_xml(&song)).expect("reads back");
        let read: Vec<u8> = back.tracks[0]
            .bars
            .iter()
            .map(|b| back.tracks[0].pitch(&b.beats[0].notes[0]))
            .collect();
        assert_eq!(read, all);
    }

    #[test]
    fn a_drum_note_is_read_by_its_place_in_the_kit() {
        let mut song = Song::new_blank();
        let mut drums = Track::of_instrument(Instrument::Drums, "Drums");
        drums.bars = vec![Bar::new(vec![Beat {
            notes: vec![Note::new(0, 91)],
            ..Beat::rest(Dur::Whole)
        }])];
        song.master = vec![MasterBar::default()];
        song.tracks = vec![drums];
        // A file may give the sound it plays (a snare) as the note's MIDI number.
        let xml = gpif_xml(&song).replace("<Number>91</Number>", "<Number>38</Number>");
        let back = crate::gpif::parse_gpif(&xml).expect("reads back");
        assert_eq!(
            back.tracks[0].pitch(&back.tracks[0].bars[0].beats[0].notes[0]),
            91
        );
    }

    #[test]
    fn a_drum_note_keeps_its_own_line_of_the_drum_tab() {
        let mut song = Song::new_blank();
        let mut drums = Track::of_instrument(Instrument::Drums, "Drums");
        // The kick on the table's line (0), then on the lines 0 to 3.
        let kick = |line: u8| {
            let mut n = Note::new(0, 36);
            n.fx.drum_line = line;
            Bar::new(vec![Beat {
                notes: vec![n],
                ..Beat::rest(Dur::Whole)
            }])
        };
        drums.bars = (0..5).map(kick).collect();
        song.master = vec![MasterBar::default(); 5];
        song.tracks = vec![drums];
        let xml = gpif_xml(&song);
        let lines: Vec<&str> = xml
            .split("<Property name=\"String\"><String>")
            .skip(1)
            .map(|s| s.split('<').next().unwrap_or(""))
            .collect();
        assert_eq!(lines, ["0", "0", "1", "2", "3"]);
        let back = crate::gpif::parse_gpif(&xml).expect("reads back");
        let kept: Vec<u8> = back.tracks[0]
            .bars
            .iter()
            .map(|b| b.beats[0].notes[0].fx.drum_line)
            .collect();
        // Line 0 is the table's for a kick (36), so it is not kept as one of the note's own.
        assert_eq!(kept, [0, 0, 2, 3, 4]);
    }

    /// alphaTab's `drum-custom-lines.gp` (kept in `shots/`, not in the repository): the same kick on
    /// lines 4, 3, 2 and 1.
    #[test]
    fn the_custom_lines_of_alphatab_are_read_and_written_back() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../shots/drum-custom-lines.gp");
        let Ok(data) = std::fs::read(path) else {
            return;
        };
        let song = crate::gpif::import_gp(&data).unwrap();
        let lines = |s: &Song| -> Vec<(u8, u8)> {
            let t = &s.tracks[0];
            t.bars
                .iter()
                .flat_map(|b| b.beats.iter())
                .flat_map(|b| b.notes.iter())
                .map(|n| (t.pitch(n), n.fx.drum_line))
                .collect()
        };
        let read = lines(&song);
        assert_eq!(read, [(36, 5), (36, 4), (36, 3), (36, 2)]);
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        assert_eq!(lines(&back), read);
    }

    #[test]
    fn bar_repeat_signs_are_kept_the_guitar_pro_way() {
        let mut song = Song::new_blank();
        let mut drums = Track::of_instrument(Instrument::Drums, "Drums");
        let hit = |p: u8| {
            Bar::new(vec![Beat {
                notes: vec![Note::new(0, p)],
                ..Beat::rest(Dur::Whole)
            }])
        };
        let sign = |n: Simile| {
            let mut b = Bar::new(vec![Beat::rest(Dur::Whole)]);
            b.simile = n;
            b
        };
        // Kick, snare, a two-bar repeat of both, then the last bar again.
        drums.bars = vec![
            hit(36),
            hit(38),
            sign(Simile::Two),
            sign(Simile::Two),
            sign(Simile::One),
        ];
        song.master = vec![MasterBar::default(); 5];
        song.tracks = vec![drums];
        let xml = gpif_xml(&song);
        for mark in ["Simple", "FirstOfDouble", "SecondOfDouble"] {
            assert_eq!(
                xml.matches(&format!(
                    "<SimileMark>{mark}</SimileMark><Voices>-1 -1 -1 -1</Voices>"
                ))
                .count(),
                1,
                "{mark}"
            );
        }
        // The score part alone says it all, as in a file Guitar Pro saved.
        let back = crate::gpif::parse_gpif(&xml).expect("reads back");
        let t = &back.tracks[0];
        assert_eq!(
            t.bars.iter().map(|b| b.simile).collect::<Vec<_>>(),
            vec![
                Simile::None,
                Simile::None,
                Simile::Two,
                Simile::Two,
                Simile::One
            ]
        );
        let played: Vec<u8> = (0..5)
            .map(|i| t.pitch(&t.played_bar(i).beats[0].notes[0]))
            .collect();
        assert_eq!(played, vec![36, 38, 36, 38, 38]);
    }

    #[test]
    fn a_drum_track_names_guitar_pros_drum_kit_sound() {
        let mut song = Song::new_blank();
        song.tracks = vec![
            Track::of_instrument(Instrument::Drums, "Drums"),
            Track::of_instrument(Instrument::Piano, "Piano"),
        ];
        song.normalize();
        let xml = gpif_xml(&song);
        let (drums, piano) = xml.split_once("</Track>").expect("two tracks");
        assert!(drums.contains("<Path>Drums/Drums/Drumkit</Path>"));
        assert!(drums.contains("<MSB>0</MSB><Program>0</Program>"));
        assert!(drums.contains("<SoundbankPatch>Drumkit-Master</SoundbankPatch>"));
        // The sound set at bar 1 is the same one.
        assert!(drums.contains("<![CDATA[Drums/Drums/Drumkit;Drum Kit;Factory]]>"));
        assert!(!piano.contains("Drumkit"));
        let back = crate::gpif::parse_gpif(&xml).expect("reads back");
        assert_eq!(back.tracks[0].instrument, Instrument::Drums);
        assert_eq!(back.tracks[1].instrument, Instrument::Piano);
    }

    #[test]
    fn reads_the_instruments_guitar_pro_saved() {
        use Instrument::*;
        let song = crate::gpif::import_gp(&crate::fixture("gp8/Instruments.gp")).unwrap();
        let names: Vec<Instrument> = song.tracks.iter().map(|t| t.instrument).collect();
        assert_eq!(
            names,
            vec![
                Piano,
                LeadVocals,
                Violin,
                Synth,
                ElectricPiano,
                Organ,
                Choir,
                Cello,
                Strings,
                Trumpet,
                Saxophone,
                Flute
            ]
        );
        for i in [0, 3, 4, 5] {
            assert!(
                song.tracks[i].grand(),
                "{} has two staves",
                song.tracks[i].name
            );
        }
        // The piano's chord, at the pitches the file gives.
        let first = |t: &Track| {
            pitches(
                t,
                t.bars[0]
                    .beats
                    .iter()
                    .find(|b| !b.is_rest())
                    .expect("notes"),
            )
        };
        assert!(first(&song.tracks[0]).contains(&72));
        assert_eq!(first(&song.tracks[7]), vec![59], "cello");
        // Saved and read again: the same instruments and notes.
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        for (a, b) in song.tracks.iter().zip(&back.tracks) {
            assert_eq!(
                (a.instrument, a.grand_staff),
                (b.instrument, b.grand_staff),
                "{}",
                a.name
            );
            for (x, y) in a.bars.iter().zip(&b.bars) {
                let all = |t: &Track, bar: &Bar| {
                    bar.beats
                        .iter()
                        .map(|beat| pitches(t, beat))
                        .collect::<Vec<_>>()
                };
                assert_eq!(all(a, x), all(b, y), "{}", a.name);
            }
        }
    }

    #[test]
    fn every_note_of_an_instrument_without_strings_sits_on_a_string() {
        let mut song = Song::new_blank();
        let mut piano = Track::of_instrument(Instrument::Piano, "Piano");
        // A wide chord on both staves, and notes at the ends of the keyboard.
        let chord = |ps: &[u8]| Beat {
            notes: ps
                .iter()
                .enumerate()
                .map(|(k, &p)| Note::new(num::fit::<u8>(k), p))
                .collect(),
            ..Beat::rest(Dur::Whole)
        };
        piano.bars = vec![Bar::new(vec![chord(&[21, 48, 52, 60, 64, 67, 108])])];
        song.master = vec![MasterBar::default()];
        song.tracks = vec![piano];
        let xml = gpif_xml(&song);
        assert_eq!(
            xml.matches("<Property name=\"Tuning\">").count(),
            2,
            "both staves"
        );
        assert_eq!(
            xml.matches("<Property name=\"String\">").count(),
            7,
            "every note"
        );
        assert!(
            xml.contains("<Type>acousticPiano</Type>")
                && xml.contains("<Path>Orchestra/Keyboard/Acoustic Piano</Path>")
        );
        // Without the MIDI numbers, strings and frets say the same.
        let bare = without_midi(&xml);
        for text in [xml, bare] {
            let back = crate::gpif::parse_gpif(&text).expect("reads back");
            assert_eq!(
                pitches(&back.tracks[0], &back.tracks[0].bars[0].beats[0]),
                vec![21, 48, 52, 60, 64, 67, 108]
            );
        }
    }

    /// The XML with every note's MIDI property taken out.
    fn without_midi(xml: &str) -> String {
        let mut out = xml.to_string();
        while let Some(a) = out.find("<Property name=\"Midi\">") {
            let z = a + out[a..].find("</Property>").expect("closed") + "</Property>".len();
            out.replace_range(a..z, "");
        }
        out
    }

    /// A piano bar's voices as (length, pitches), for those with notes.
    fn hands(t: &Track) -> Vec<Vec<(Dur, Vec<u8>)>> {
        let bar = &t.bars[0];
        (0..STORED_VOICES)
            .filter(|&v| bar.voice_used(v))
            .map(|v| {
                bar.voice(v)
                    .iter()
                    .map(|b| (b.dur, pitches(t, b)))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn a_left_hand_with_its_own_rhythm_survives_saving_and_opening() {
        let note = |d: Dur, p: u8| Beat {
            notes: vec![Note::new(0, p)],
            ..Beat::rest(d)
        };
        let four = || {
            vec![
                note(Dur::Quarter, 72),
                note(Dur::Quarter, 74),
                note(Dur::Quarter, 76),
                note(Dur::Quarter, 77),
            ]
        };
        let halves = || vec![note(Dur::Half, 48), note(Dur::Half, 43)];
        let rest = || vec![Beat::rest(Dur::Whole)];
        // Both hands; the left alone; the right alone; a second line in the right hand too.
        let second = || vec![note(Dur::Half, 64), note(Dur::Half, 65)];
        for (first, others) in [
            (four(), vec![halves()]),
            (rest(), vec![halves()]),
            (four(), vec![]),
            (four(), vec![second(), vec![note(Dur::Whole, 36)]]),
        ] {
            let mut song = Song::new_blank();
            let mut piano = Track::of_instrument(Instrument::Piano, "Piano");
            let mut bar = Bar::new(first);
            bar.pad_voices();
            for (k, v) in others.into_iter().enumerate() {
                bar.voices[k] = v;
            }
            piano.bars = vec![bar];
            song.master = vec![MasterBar::default()];
            song.tracks = vec![piano];
            song.normalize();
            let typed = hands(&song.tracks[0]);
            let mut at = song;
            for pass in 1..=3 {
                at = crate::gpif::parse_gpif(&gpif_xml(&at)).expect("reads back");
                assert_eq!(hands(&at.tracks[0]), typed, "pass {pass}");
            }
        }
    }

    /// Guitar Pro allows four voices on each of a piano's staves.
    #[test]
    fn eight_voices_on_two_staves_survive_saving_and_opening() {
        use Dur::{Eighth as E, Half as H, Quarter as Q, Whole as W};
        let line = |p: u8, durs: &[Dur]| {
            durs.iter()
                .map(|&d| Beat {
                    notes: vec![Note::new(0, p)],
                    ..Beat::rest(d)
                })
                .collect::<Vec<_>>()
        };
        // Every voice has a rhythm of its own, so none can share another's.
        let upper = [
            line(72, &[Q, Q, Q, Q]),
            line(74, &[H, H]),
            line(76, &[W]),
            line(77, &[H, Q, Q]),
        ];
        let lower = [
            line(48, &[Q, Q, H]),
            line(47, &[Q, H, Q]),
            line(45, &[E, E, Q, H]),
            line(43, &[H, E, E, Q]),
        ];
        let mut song = Song::new_blank();
        let mut piano = Track::of_instrument(Instrument::Piano, "Piano");
        let mut voices = upper.into_iter().chain(lower);
        let mut bar = Bar::new(voices.next().expect("a first voice"));
        bar.voices = voices.collect();
        piano.bars = vec![bar];
        song.master = vec![MasterBar::default()];
        song.tracks = vec![piano];
        song.normalize();
        let typed = hands(&song.tracks[0]);
        assert_eq!(typed.len(), STORED_VOICES);
        let mut at = song;
        for pass in 1..=3 {
            at = crate::gpif::parse_gpif(&gpif_xml(&at)).expect("reads back");
            assert_eq!(hands(&at.tracks[0]), typed, "pass {pass}");
        }
        // Adua's own file keeps them too.
        let text = serde_json::to_string(&at).expect("saves");
        let mut own: Song = serde_json::from_str(&text).expect("opens");
        own.normalize();
        assert_eq!(hands(&own.tracks[0]), typed);
        // Editing a voice past the fourth in place, as playback does, gives it back unharmed.
        own.swap_in(0, STORED_VOICES - 1);
        own.swap_out_all();
        assert_eq!(hands(&own.tracks[0]), typed);
    }

    #[test]
    fn the_left_hand_is_written_as_the_lower_staffs_first_voice() {
        let note = |d: Dur, p: u8| Beat {
            notes: vec![Note::new(0, p)],
            ..Beat::rest(d)
        };
        let mut song = Song::new_blank();
        let mut piano = Track::of_instrument(Instrument::Piano, "Piano");
        let mut bar = Bar::new(vec![note(Dur::Whole, 72)]);
        bar.pad_voices();
        bar.voices[0] = vec![note(Dur::Half, 48), note(Dur::Half, 43)];
        piano.bars = vec![bar];
        song.master = vec![MasterBar::default()];
        song.tracks = vec![piano];
        song.normalize();
        let xml = gpif_xml(&song);
        // Each staff has one voice, in its first place: no empty second voice of rests.
        assert_eq!(xml.matches("-1 -1 -1</Voices>").count(), 2, "{xml}");
        // As Guitar Pro stores it, with the lower staff's voice first, it opens with both hands.
        let back = crate::gpif::parse_gpif(&xml).unwrap();
        assert_eq!(hands(&back.tracks[0]).len(), 2);
    }

    #[test]
    fn a_drum_tracks_tab_is_on_or_off_as_the_file_says() {
        // Guitar Pro 8 saved this one with the tab button of its drum track off (part flag 1, not 3).
        let data = crate::fixture("gp8/Drum check.gp");
        let mut song = crate::gpif::import_gp(&data).unwrap();
        assert!(!song.tracks[0].show_tab);
        let part = |s: &Song| part_configuration(s)[9];
        assert_eq!(part(&song), 1);
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        assert!(!back.tracks[0].show_tab);
        // Turned on, it is written as the other of alphaTab's drum files has it (flag 3), and comes back on.
        song.tracks[0].show_tab = true;
        assert_eq!(part(&song), 3);
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        assert!(back.tracks[0].show_tab);
    }

    /// alphaTab's `sound-drum-kits.gp` (kept in `shots/`): its drum track changes kit at bars 2 and 3.
    #[test]
    fn a_drum_tracks_kit_changes_are_kept_as_the_file_had_them() {
        use std::io::Read;
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shots/sound-drum-kits.gp");
        let Ok(data) = std::fs::read(path) else {
            return;
        };
        let song = crate::gpif::import_gp(&data).unwrap();
        let saved = export_gp(&song).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&saved[..])).unwrap();
        let mut xml = String::new();
        zip.by_name("Content/score.gpif")
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        // Each change, with the bar it is at, as the file has them.
        let doc = roxmltree::Document::parse(&xml).unwrap();
        let drums = doc
            .descendants()
            .filter(|n| n.has_tag_name("Track"))
            .nth(1)
            .expect("the drum track");
        let at = |n: roxmltree::Node, tag: &str| {
            n.children()
                .find(|c| c.has_tag_name(tag))
                .and_then(|c| c.text())
                .unwrap_or_default()
                .trim()
                .to_string()
        };
        let changes: Vec<(String, String)> = drums
            .descendants()
            .filter(|n| n.has_tag_name("Automation") && at(*n, "Type") == "Sound")
            .map(|n| (at(n, "Bar"), at(n, "Value")))
            .collect();
        let kit = |name: &str| format!("Drums/Drums/Drumkit;{name};Factory");
        assert_eq!(
            changes,
            [
                ("0".to_string(), kit("Drumkit")),
                ("1".to_string(), kit("Jazz")),
                ("2".to_string(), kit("Metal"))
            ]
        );
    }

    /// The kits of that file are the drum track's sounds: listed by name, changed by hand, and the
    /// file saved says so (and still plays as the one kit).
    #[test]
    fn a_drum_tracks_kits_are_sounds_that_can_be_changed() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shots/sound-drum-kits.gp");
        let Ok(data) = std::fs::read(path) else {
            return;
        };
        let mut song = crate::gpif::import_gp(&data).unwrap();
        let t = &mut song.tracks[1];
        assert_eq!(
            (0..t.sound_count())
                .map(|k| t.sound_name(k))
                .collect::<Vec<_>>(),
            ["Drumkit", "Jazz", "Metal"]
        );
        assert_eq!(t.changes(), [(1, 0, 1), (2, 0, 2)]);
        // Metal from the second bar on, and no change at the third.
        t.set_change(1, 0, Some(2));
        t.set_change(2, 0, None);
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        assert_eq!(back.tracks[1].changes(), [(1, 0, 2)]);
        assert_eq!(
            (0..3)
                .map(|b| back.tracks[1].sound_at(b))
                .collect::<Vec<_>>(),
            [0, 2, 2]
        );
    }

    /// A copy of a kit, made as Guitar Pro 8's + menu does it, is the same element named "Jazz(1)"
    /// (Guitar Pro 8 saved `kit-samba.gp` with one, and a Kit Samba from its library, in `shots/`).
    #[test]
    fn a_copied_kit_is_written_as_guitar_pro_8_writes_it() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shots");
        let (Ok(data), Ok(gp8)) = (
            std::fs::read(dir.join("sound-drum-kits.gp")),
            std::fs::read(dir.join("kit-samba.gp")),
        ) else {
            return;
        };
        let mut song = crate::gpif::import_gp(&data).unwrap();
        let t = &mut song.tracks[1];
        let jazz = t.copy_sound(1);
        assert_eq!(t.sound_name(jazz), "Jazz(1)");
        // Another copy of it is Jazz(2), and of a copy a copy of the original.
        let second = t.copy_sound(jazz);
        assert_eq!(t.sound_name(second), "Jazz(2)");
        t.set_change(3, 0, Some(jazz));
        let xml = gpif_xml(&song).replace('\r', "");
        let flat = xml.replace('\n', " ");
        assert!(flat.contains("<Name><![CDATA[Jazz(1)]]></Name> <Label><![CDATA[Jazz]]></Label> <Path>Drums/Drums/Drumkit</Path>") || flat.contains("<Name><![CDATA[Jazz(1)]]></Name><Label><![CDATA[Jazz]]></Label><Path>Drums/Drums/Drumkit</Path>"), "{flat}");
        assert!(xml.contains("Drums/Drums/Drumkit;Jazz(1);Factory"));
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        let t = &back.tracks[1];
        assert_eq!(
            (0..t.sound_count())
                .map(|k| t.sound_name(k))
                .collect::<Vec<_>>(),
            ["Drumkit", "Jazz", "Metal", "Jazz(1)", "Jazz(2)"]
        );
        assert_eq!(t.sound_at(3), 3);
        // What Guitar Pro 8 saved comes back the same: the copy and the library's Kit Samba.
        let theirs = crate::gpif::import_gp(&gp8).unwrap();
        let t = &theirs.tracks[1];
        let names = |s: &Song| {
            (0..s.tracks[1].sound_count())
                .map(|k| s.tracks[1].sound_name(k))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(&theirs),
            ["Drumkit", "Jazz", "Metal", "Jazz(1)", "Kit Samba"]
        );
        assert_eq!(
            (t.sounds[2].path.as_str(), t.sounds[3].path.as_str()),
            ("Drums/Drums/Drumkit", "Drums/Drums/Kit Samba")
        );
        let again = crate::gpif::import_gp(&export_gp(&theirs).unwrap()).unwrap();
        assert_eq!(names(&again), names(&theirs));
        assert!(gpif_xml(&theirs).contains("<Path>Drums/Drums/Kit Samba</Path>"));
    }

    #[test]
    fn a_bar_with_no_beats_in_its_file_is_written_without_beats_again() {
        let mut song = Song::new_blank();
        let mut drums = Track::of_instrument(Instrument::Drums, "Drums");
        // A real whole rest, an empty bar as the file had it, and one that has since been given a note.
        let mut blank = Bar::empty();
        crate::gpkeep::keep_blank(&mut blank);
        let mut played = Bar::new(vec![Beat {
            notes: vec![Note::new(0, 36)],
            ..Beat::rest(Dur::Whole)
        }]);
        crate::gpkeep::keep_blank(&mut played);
        drums.bars = vec![Bar::empty(), blank, played];
        song.master = vec![MasterBar::default(); 3];
        song.tracks = vec![drums];
        let xml = gpif_xml(&song);
        assert_eq!(
            xml.matches("<Voices>-1 -1 -1 -1</Voices>").count(),
            1,
            "{xml}"
        );
        // Read back, the empty bar is the same again, and the others are not.
        let back = crate::gpif::parse_gpif(&xml).expect("reads back");
        let flags: Vec<bool> = back.tracks[0]
            .bars
            .iter()
            .map(|b| crate::gpkeep::of_bar(b).is_some_and(|k| k.blank()))
            .collect();
        assert_eq!(flags, [false, true, false]);
    }

    /// The second bar of alphaTab's `drum-custom-lines.gp` (kept in `shots/`) is empty.
    #[test]
    fn an_empty_bar_of_alphatab_comes_back_empty() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../shots/drum-custom-lines.gp");
        let Ok(data) = std::fs::read(path) else {
            return;
        };
        let song = crate::gpif::import_gp(&data).unwrap();
        let back = crate::gpif::parse_gpif(&gpif_xml(&song)).unwrap();
        let blank = |s: &Song| {
            s.tracks[0]
                .bars
                .iter()
                .map(|b| crate::gpkeep::of_bar(b).is_some_and(|k| k.blank()))
                .collect::<Vec<_>>()
        };
        assert_eq!(blank(&song), [false, true]);
        assert_eq!(blank(&back), [false, true]);
    }

    #[test]
    fn audio_note_settings_read_and_written_like_guitar_pro() {
        // The demo song with settings on the first five notes of the guitar, saved by
        // Guitar Pro 8.
        let song =
            crate::gpif::import_gp(&crate::fixture("gp8/Morning Walk - audio note settings.gp"))
                .unwrap();
        let of = |song: &Song| -> Vec<(u16, i16, i8)> {
            song.tracks[0].bars[0]
                .beats
                .iter()
                .take(6)
                .map(|b| {
                    (
                        b.notes[0].playback.percent,
                        b.notes[0].playback.offset,
                        b.notes[0].playback.db,
                    )
                })
                .collect()
        };
        let set = vec![
            (50, 0, 0),
            (100, 5, 0),
            (100, 0, 6),
            (100, 0, -6),
            (200, 0, 3),
            (100, 0, 0),
        ];
        assert_eq!(of(&song), set);
        let xml = gpif_xml(&song);
        for element in [
            "<Duration>0.5</Duration>",
            "<Offset>5</Offset>",
            "<RelativeVelocity>-6</RelativeVelocity>",
            "<Duration>2</Duration><RelativeVelocity>3</RelativeVelocity>",
        ] {
            assert!(xml.contains(element), "{element}");
        }
        assert_eq!(of(&crate::gpif::parse_gpif(&xml).unwrap()), set);
    }

    /// The demo song saved by Guitar Pro 8 opens as the demo song, and Adua's part
    /// settings are byte for byte the ones Guitar Pro 8 wrote.
    #[test]
    fn opens_the_demo_saved_by_guitar_pro() {
        let data = crate::fixture("gp8/Morning Walk Gp8.gp");
        let song = crate::gpif::import_gp(&data).expect("opens");
        let demo = Song::demo();
        assert_eq!(song.tracks.len(), demo.tracks.len());
        for (a, b) in song.tracks.iter().zip(&demo.tracks) {
            assert_eq!(
                (&a.name, a.instrument, &a.tuning),
                (&b.name, b.instrument, &b.tuning)
            );
        }
        // The file's multitrack view shows only the bass.
        let shown: Vec<bool> = song.tracks.iter().map(|t| t.visible).collect();
        assert_eq!(shown, [false, true]);
        assert_eq!(song.bar_count(), demo.bar_count());
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(&data[..])).unwrap();
        let mut theirs = vec![];
        std::io::Read::read_to_end(
            &mut z.by_name("Content/PartConfiguration").unwrap(),
            &mut theirs,
        )
        .unwrap();
        assert_eq!(part_configuration(&song), theirs);
    }

    #[test]
    fn a_mandolin_comes_back_as_a_mandolin() {
        let mut song = Song::demo();
        song.tracks[0] = Track {
            bars: song.tracks[0].bars.clone(),
            ..Track::of_instrument(Instrument::Mandolin, "Mando")
        };
        for beat in song.tracks[0]
            .bars
            .iter_mut()
            .flat_map(|b| b.beats.iter_mut())
        {
            beat.notes.retain(|n| n.string < 4);
        }
        let back = crate::gpif::parse_gpif(&gpif_xml(&song)).unwrap();
        let t = &back.tracks[0];
        assert_eq!(
            (t.instrument, &t.tuning[..]),
            (Instrument::Mandolin, &MANDOLIN[..])
        );
        // With another icon chosen, the sound's name still tells it.
        song.tracks[0].icon = 7;
        let back = crate::gpif::parse_gpif(&gpif_xml(&song)).unwrap();
        assert_eq!(back.tracks[0].instrument, Instrument::Mandolin);
        let xml = crate::musicxml::import_musicxml(
            crate::musicxml::export_musicxml(&song).as_bytes(),
            "x",
        );
        assert_eq!(xml.unwrap().tracks[0].instrument, Instrument::Mandolin);
    }

    /// A kit added here (the + menu's "Jazz kit") is written as the sound Guitar Pro 8 names Jazz, changes
    /// to it are kept, and the file comes back with the same kits.
    #[test]
    fn a_kit_added_here_is_saved_and_comes_back() {
        use adua_model::drums::DrumKit;
        let mut song = Song::demo();
        let mut drums = Track::of_instrument(Instrument::Drums, "Drums");
        drums.bars = (0..song.tracks[0].bars.len())
            .map(|_| Bar::empty())
            .collect();
        let jazz = drums.add_kit(DrumKit::Jazz);
        let metal = drums.add_kit(DrumKit::Metal);
        drums.set_change(1, 0, Some(jazz));
        drums.set_change(2, 0, Some(metal));
        song.tracks.push(drums);
        let ti = song.tracks.len() - 1;
        let xml = gpif_xml(&song).replace('\r', "");
        assert!(xml.contains("Drums/Drums/Drumkit;Jazz;Factory"), "{xml}");
        assert!(xml.contains("Drums/Drums/Drumkit;Metal;Factory"));
        // GP8 lists a kit by its label, so each is written with its own.
        let flat = xml.replace('\n', " ");
        assert!(
            flat.contains("<Name><![CDATA[Jazz]]></Name> <Label><![CDATA[Jazz]]></Label>")
                || flat.contains("<Name><![CDATA[Jazz]]></Name><Label><![CDATA[Jazz]]></Label>"),
            "{flat}"
        );
        assert!(
            flat.contains("<Name><![CDATA[Metal]]></Name> <Label><![CDATA[Metal]]></Label>")
                || flat.contains("<Name><![CDATA[Metal]]></Name><Label><![CDATA[Metal]]></Label>"),
            "{flat}"
        );
        let back = crate::gpif::import_gp(&export_gp(&song).unwrap()).unwrap();
        let t = &back.tracks[ti];
        assert_eq!(
            (0..t.sound_count())
                .map(|k| t.sound_name(k))
                .collect::<Vec<_>>(),
            ["Drum Kit", "Jazz", "Metal"]
        );
        assert_eq!(
            (0..3).map(|k| t.kit_of(k)).collect::<Vec<_>>(),
            [DrumKit::Standard, DrumKit::Jazz, DrumKit::Metal]
        );
        assert_eq!(
            (0..4).map(|b| t.sound_at(b)).collect::<Vec<_>>(),
            [0, 1, 2, 2]
        );
    }
}
