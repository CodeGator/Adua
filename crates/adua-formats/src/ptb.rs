//! Reads Power Tab song files (.ptb), versions 1.5 and 1.7.
//!
//! A .ptb file is what Microsoft's MFC library writes for a document: little-endian numbers,
//! strings with a length in front, and lists of objects, each object introduced by a class tag
//! (the first of its kind names the class, later ones only refer to it). The layout follows the
//! open-source Power Tab Editor's reader for these files.
//!
//! A file holds two scores, one for guitars and one for basses, each a list of systems (lines of
//! music). A system holds staves, which hold positions (columns of notes), and bar lines placed
//! at columns. Which guitars play which staff is set by "guitar in" markers, so a staff is not a
//! track: each guitar or bass of the file becomes a track here, and takes the beats of the staff
//! it plays at that column.
//!
//! Not read: rhythm slashes, chord diagrams and floating text; the tremolo bar and volume swells;
//! files older than version 1.5.

use crate::error::FormatError;
use crate::model::*;
use crate::num;

type Res<T> = Result<T, FormatError>;

const TOO_SHORT: &str = "The file ended early; it may be damaged or not a Power Tab file.";

struct R<'a> {
    d: &'a [u8],
    p: usize,
}

impl R<'_> {
    fn take(&mut self, n: usize) -> Res<&[u8]> {
        if n > self.d.len() - self.p {
            return Err(TOO_SHORT.into());
        }
        self.p += n;
        Ok(&self.d[self.p - n..self.p])
    }
    fn u8(&mut self) -> Res<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Res<u16> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Res<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    /// A string as MFC writes it: a length (a byte, or 0xff and a word, or 0xffff and a long)
    /// and the characters, in ISO 8859-1.
    fn text(&mut self) -> Res<String> {
        let mut n = usize::from(self.u8()?);
        if n == 0xff {
            n = usize::from(self.u16()?);
            if n == 0xffff {
                n = num::whole::<usize>(f64::from(self.u32()?));
            }
        }
        Ok(self.take(n)?.iter().map(|&b| char::from(b)).collect())
    }
    /// The number of objects in a list.
    fn count(&mut self) -> Res<usize> {
        let n = self.u16()?;
        let n = if n == 0xffff {
            self.u32()?
        } else {
            u32::from(n)
        };
        let n = num::whole::<usize>(f64::from(n));
        // Every object takes at least a byte.
        if n > self.d.len() - self.p {
            return Err(TOO_SHORT.into());
        }
        Ok(n)
    }
    /// What comes before each object of a list: a tag that either names a new class or refers to
    /// one seen before.
    fn class_tag(&mut self) -> Res<()> {
        let w = self.u16()?;
        let tag = if w == 0x7fff {
            self.u32()?
        } else {
            (u32::from(w & 0x8000) << 16) | u32::from(w & 0x7fff)
        };
        if tag & 0x8000_0000 != 0 && w == 0xffff {
            self.u16()?; // the class's schema
            let n = usize::from(self.u16()?);
            self.take(n)?; // its name
        }
        Ok(())
    }
    /// A list of objects read by `one`.
    fn list<T>(&mut self, mut one: impl FnMut(&mut Self) -> Res<T>) -> Res<Vec<T>> {
        let n = self.count()?;
        let mut v = Vec::with_capacity(n.min(4096));
        for _ in 0..n {
            self.class_tag()?;
            v.push(one(self)?);
        }
        Ok(v)
    }
    /// A byte count and that many numbers of `size` bytes, as the low bytes first.
    fn small(&mut self, size: usize) -> Res<Vec<u32>> {
        let n = usize::from(self.u8()?);
        let mut v = Vec::with_capacity(n);
        for _ in 0..n {
            let b = self.take(size)?;
            v.push(b.iter().rev().fold(0u32, |a, &x| (a << 8) | u32::from(x)));
        }
        Ok(v)
    }
}

// What the file holds.

struct Header {
    title: String,
    artist: String,
    composer: String,
    lyricist: String,
    arranger: String,
    transcriber: String,
    copyright: String,
    lyrics: String,
    notes: String,
}

struct Guitar {
    description: String,
    preset: u8,
    volume: u8,
    pan: u8,
    capo: u8,
    tuning: Vec<u8>,
}

struct PtNote {
    string: u8,
    fret: u8,
    simple: u16,
    complex: Vec<u32>,
}

struct Position {
    at: u8,
    beaming: u16,
    data: u32,
    complex: Vec<u32>,
    notes: Vec<PtNote>,
}

struct Staff {
    voices: [Vec<Position>; 2],
}

struct Barline {
    at: u8,
    kind: u8,
    repeats: u8,
    key: u8,
    time: u32,
    rehearsal: Option<String>,
}

struct System {
    end: Barline,
    start: Barline,
    directions: Vec<(u8, Vec<u16>)>,
    chords: Vec<(u8, String)>,
    staves: Vec<Staff>,
    bars: Vec<Barline>,
}

/// Something anchored to a system: its system, position and data.
struct Symbol {
    system: usize,
    at: u8,
    data: u32,
    text: String,
}

struct GuitarIn {
    system: usize,
    staff: usize,
    at: u8,
    data: u16,
}

struct Dynamic {
    system: usize,
    staff: usize,
    at: u8,
    volume: u8,
}

struct Score {
    guitars: Vec<Guitar>,
    guitar_ins: Vec<GuitarIn>,
    tempos: Vec<Symbol>,
    dynamics: Vec<Dynamic>,
    endings: Vec<Symbol>,
    systems: Vec<System>,
}

fn rect(r: &mut R) -> Res<()> {
    r.take(16)?;
    Ok(())
}

/// The spelling of a note of a chord: its key (0 = C, up in half steps) and which spelling of it
/// (0 the next letter down, sharps; 1 the usual; 2 the next letter up, flats).
fn note_name(key: u16, variation: u16) -> String {
    const LETTERS: [char; 7] = ['C', 'D', 'E', 'F', 'G', 'A', 'B'];
    const NATURAL: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
    const USUAL: [usize; 12] = [0, 0, 1, 2, 2, 3, 3, 4, 5, 5, 6, 6];
    let key = i32::from(key % 12);
    let mut letter = USUAL[key as usize];
    match variation {
        0 => letter = (letter + 6) % 7,
        2 => letter = (letter + 1) % 7,
        _ => {}
    }
    let mut diff = (key - NATURAL[letter]).rem_euclid(12);
    if diff > 6 {
        diff -= 12;
    }
    let mark = match diff {
        1 => "#",
        2 => "x",
        -1 => "b",
        -2 => "bb",
        _ => "",
    };
    format!("{}{mark}", LETTERS[letter])
}

/// A chord's name as it is written above the staff.
fn chord_name(r: &mut R) -> Res<String> {
    let key = r.u16()?;
    let formula = r.u8()?;
    let mods = r.u16()?;
    r.u8()?;
    if formula & 0x10 != 0 {
        return Ok("N.C.".into());
    }
    let tonic = note_name((key >> 8) & 0xf, (key >> 12) & 0x3);
    let bass = note_name(key & 0xf, (key >> 4) & 0x3);
    let mut kind = match formula & 0x0f {
        1 => "m",
        2 => "aug",
        3 => "dim",
        4 => "5",
        5 => "6",
        6 => "m6",
        7 => "7",
        8 => "maj7",
        9 => "m7",
        10 => "aug7",
        11 => "dim7",
        12 => "m(maj7)",
        13 => "m7b5",
        _ => "",
    }
    .to_string();
    let extended = [(0x04, "13"), (0x02, "11"), (0x01, "9")]
        .into_iter()
        .find(|(f, _)| mods & f != 0);
    if let Some((_, n)) = extended {
        if kind.ends_with('7') {
            kind.pop();
            kind.push_str(n);
        } else if kind.is_empty() || kind == "m" {
            kind.push_str(n);
        } else {
            kind.push_str(&format!("({n})"));
        }
    }
    for (flag, text) in [
        (0x08, "add2"),
        (0x10, "add4"),
        (0x20, "add6"),
        (0x40, "add9"),
        (0x80, "add11"),
        (0x100, "b5"),
        (0x200, "#5"),
        (0x400, "b9"),
        (0x800, "#9"),
        (0x1000, "#11"),
        (0x2000, "b13"),
        (0x4000, "sus2"),
        (0x8000, "sus4"),
    ] {
        if mods & flag != 0 {
            kind.push_str(text);
        }
    }
    let mut name = format!("{tonic}{kind}");
    if bass != tonic {
        name.push('/');
        name.push_str(&bass);
    }
    if formula & 0x20 != 0 {
        name = format!("({name})");
    }
    Ok(name)
}

fn read_header(r: &mut R) -> Res<Header> {
    if r.u32()? != 0x6261_7470 {
        return Err(FormatError::Damaged("This isn't a Power Tab file.".into()));
    }
    let version = r.u16()?;
    let mut h = Header {
        title: String::new(),
        artist: String::new(),
        composer: String::new(),
        lyricist: String::new(),
        arranger: String::new(),
        transcriber: String::new(),
        copyright: String::new(),
        lyrics: String::new(),
        notes: String::new(),
    };
    match version {
        1 | 2 => {
            return Err(FormatError::Unsupported(
                "This Power Tab file is older than version 1.5. Open it in Power Tab and save it again, then open that copy here.".into(),
            ));
        }
        3 => {
            h.title = r.text()?;
            h.artist = r.text()?;
            r.u8()?;
            r.text()?;
            r.u8()?;
            h.composer = r.text()?;
            h.lyricist = r.text()?;
            h.arranger = r.text()?;
            r.u16()?;
            let traditional = r.u8()? == 1;
            if traditional {
                h.composer.clear();
                h.lyricist.clear();
            }
            h.copyright = r.text()?;
            h.lyrics = r.text()?;
        }
        4 => {
            let kind = r.u8()?;
            if kind == 0 {
                r.u8()?; // what the content is
                h.title = r.text()?;
                h.artist = r.text()?;
                match r.u8()? {
                    0 => {
                        r.u8()?;
                        r.text()?;
                        r.u16()?;
                        r.u8()?;
                    }
                    1 => {
                        r.text()?;
                        r.u8()?;
                    }
                    2 => {
                        r.text()?;
                        r.take(6)?;
                    }
                    _ => {}
                }
                if r.u8()? == 0 {
                    h.composer = r.text()?;
                    h.lyricist = r.text()?;
                }
                h.arranger = r.text()?;
                h.transcriber = r.text()?;
                r.text()?; // the bass transcriber
                h.copyright = r.text()?;
                h.lyrics = r.text()?;
                h.notes = r.text()?;
                r.text()?; // the bass score's notes
            } else {
                h.title = r.text()?;
                r.text()?;
                r.u16()?;
                r.u8()?;
                h.composer = r.text()?;
                h.notes = r.text()?;
                h.copyright = r.text()?;
            }
        }
        _ => {
            return Err(FormatError::Unsupported(
                "This Power Tab file is from a version this app doesn't know.".into(),
            ));
        }
    }
    Ok(h)
}

fn read_guitar(r: &mut R) -> Res<Guitar> {
    r.u8()?; // its number
    let description = r.text()?;
    let preset = r.u8()?;
    let volume = r.u8()?;
    let pan = r.u8()?;
    r.take(4)?; // reverb, chorus, tremolo, phaser
    let capo = r.u8()?;
    r.text()?; // the tuning's name
    r.u8()?;
    let tuning = r
        .small(1)?
        .into_iter()
        .map(|n| num::fit::<u8>(n.min(127) as usize))
        .collect();
    Ok(Guitar {
        description,
        preset,
        volume,
        pan,
        capo,
        tuning,
    })
}

fn read_note(r: &mut R) -> Res<PtNote> {
    let b = r.u8()?;
    let simple = r.u16()?;
    let complex = r.small(4)?;
    Ok(PtNote {
        string: b >> 5,
        fret: b & 0x1f,
        simple,
        complex,
    })
}

fn read_position(r: &mut R) -> Res<Position> {
    let at = r.u8()?;
    let beaming = r.u16()?;
    let data = r.u32()?;
    let complex = r.small(4)?;
    let notes = r.list(read_note)?;
    Ok(Position {
        at,
        beaming,
        data,
        complex,
        notes,
    })
}

fn read_staff(r: &mut R) -> Res<Staff> {
    r.take(5)?; // clef and tablature type, then four spacings
    let a = r.list(read_position)?;
    let b = r.list(read_position)?;
    Ok(Staff { voices: [a, b] })
}

fn read_barline(r: &mut R) -> Res<Barline> {
    let at = r.u8()?;
    let data = r.u8()?;
    let key = r.u8()?;
    let time = r.u32()?;
    r.u8()?; // pulses
    let letter = r.u8()?;
    let description = r.text()?;
    let rehearsal = (letter != 0x7f).then(|| {
        let letter = if letter.is_ascii_graphic() {
            char::from(letter).to_string()
        } else {
            String::new()
        };
        match (letter.is_empty(), description.trim().is_empty()) {
            (_, true) => letter,
            (true, false) => description.clone(),
            (false, false) => format!("{letter}: {description}"),
        }
    });
    Ok(Barline {
        at,
        kind: data >> 5,
        repeats: data & 0x1f,
        key,
        time,
        rehearsal,
    })
}

fn read_system(r: &mut R) -> Res<System> {
    rect(r)?;
    let end = r.u8()?;
    r.take(4)?; // spacings
    let start = read_barline(r)?;
    let directions = r.list(|r| {
        let at = r.u8()?;
        let symbols = r
            .small(2)?
            .into_iter()
            .map(|s| u16::try_from(s).unwrap_or(0))
            .collect();
        Ok((at, symbols))
    })?;
    let chords = r.list(|r| {
        let at = r.u8()?;
        Ok((at, chord_name(r)?))
    })?;
    r.list(|r| {
        r.take(1 + 1 + 4)?;
        Ok(())
    })?; // rhythm slashes
    let staves = r.list(read_staff)?;
    let bars = r.list(read_barline)?;
    let end = Barline {
        at: 0,
        kind: end >> 5,
        repeats: end & 0x1f,
        key: 0,
        time: 0,
        rehearsal: None,
    };
    Ok(System {
        end,
        start,
        directions,
        chords,
        staves,
        bars,
    })
}

fn read_symbol(r: &mut R) -> Res<Symbol> {
    let system = usize::from(r.u16()?);
    let at = r.u8()?;
    let data = r.u32()?;
    Ok(Symbol {
        system,
        at,
        data,
        text: String::new(),
    })
}

fn read_score(r: &mut R) -> Res<Score> {
    let guitars = r.list(read_guitar)?;
    r.list(|r| {
        chord_name(r)?;
        r.u8()?;
        r.small(1)?;
        Ok(())
    })?; // chord diagrams
    r.list(|r| {
        r.text()?;
        rect(r)?;
        r.u8()?;
        r.text()?; // the font: face, size, weight, italic, underline, strike-out, colour
        r.take(4 + 4 + 3 + 4)?;
        Ok(())
    })?; // floating text
    let guitar_ins = r.list(|r| {
        let system = usize::from(r.u16()?);
        let staff = usize::from(r.u8()?);
        let at = r.u8()?;
        let data = r.u16()?;
        Ok(GuitarIn {
            system,
            staff,
            at,
            data,
        })
    })?;
    let tempos = r.list(|r| {
        let mut s = read_symbol(r)?;
        s.text = r.text()?;
        Ok(s)
    })?;
    let dynamics = r.list(|r| {
        let system = usize::from(r.u16()?);
        let staff = usize::from(r.u8()?);
        let at = r.u8()?;
        let data = r.u16()?;
        Ok(Dynamic {
            system,
            staff,
            at,
            volume: (data >> 8) as u8,
        })
    })?;
    let endings = r.list(read_symbol)?;
    let systems = r.list(read_system)?;
    Ok(Score {
        guitars,
        guitar_ins,
        tempos,
        dynamics,
        endings,
        systems,
    })
}

// Turning it into a song.

/// A beat and where it was: which system, which column.
struct Placed {
    system: usize,
    at: u8,
    voice: usize,
    beat: Beat,
}

/// One bar of the score, as every track shares it.
struct BarSpec {
    master: MasterBar,
    /// Further bars a multi-bar rest stands for.
    extra: usize,
}

fn dur_of(code: u32) -> Option<Dur> {
    Some(match code {
        1 => Dur::Whole,
        2 => Dur::Half,
        4 => Dur::Quarter,
        8 => Dur::Eighth,
        16 => Dur::Sixteenth,
        32 => Dur::ThirtySecond,
        _ => return None,
    })
}

fn level_of(volume: u8) -> Dynamic_ {
    match volume {
        104.. => Dynamic_::Fff,
        91.. => Dynamic_::Ff,
        78.. => Dynamic_::F,
        65.. => Dynamic_::Mf,
        52.. => Dynamic_::Mp,
        39.. => Dynamic_::P,
        26.. => Dynamic_::Pp,
        _ => Dynamic_::Ppp,
    }
}

use crate::model::Dynamic as Dynamic_;

/// The complex symbol of a type (its letter is the top byte), if the list has one.
fn symbol(list: &[u32], kind: u8) -> Option<u32> {
    list.iter().copied().find(|s| (s >> 24) as u8 == kind)
}

fn convert_note(n: &PtNote, p: &Position) -> Note {
    let s = n.simple;
    let mut note = Note {
        string: n.string,
        fret: n.fret,
        tie: s & 0x01 != 0,
        dead: s & 0x02 != 0,
        hammer: s & 0x08 != 0 || s & 0x10 != 0,
        harmonic: s & 0x40 != 0,
        ghost: s & 0x80 != 0,
        vibrato: p.data & 0x08 != 0 || p.data & 0x10 != 0,
        wide_vibrato: p.data & 0x10 != 0,
        palm_mute: p.data & 0x2000 != 0,
        let_ring: p.data & 0x80000 != 0,
        staccato: p.data & 0x200 != 0,
        heavy_accent: p.data & 0x400 != 0,
        accent: p.data & 0x800 != 0,
        ..Note::default()
    };
    if s & 0x20 != 0 {
        // A hammer-on or pull-off from or to nowhere only marks the note.
        note.hammer = false;
    }
    if let Some(x) = symbol(&n.complex, b'd') {
        let into = ((x >> 16) & 0xff) as u8;
        let out = ((x >> 8) & 0xff) as u8;
        note.slide_in = matches!(into, 1 | 2);
        note.slide = matches!(into, 3..=6) || matches!(out, 1 | 2);
        note.slide_out = matches!(out, 3 | 4);
    }
    if let Some(x) = symbol(&n.complex, b'e') {
        let kind = ((x >> 20) & 0xf) as u8;
        let pitch = ((x >> 4) & 0xf) as u8;
        note.bend = pitch;
        note.bend_kind = match kind {
            1 => 1,
            3 | 5 => 2,
            4 | 6 => 3,
            _ => 0,
        };
    }
    if let Some(x) = symbol(&n.complex, b'g') {
        note.trill = ((x >> 16) & 0xff) as u8;
    }
    if symbol(&n.complex, b'h').is_some() {
        note.pinch_harmonic = true;
    }
    note
}

/// The tuplet a group of positions makes, when Adua has one like it.
fn tuplet_of(beaming: u16) -> u8 {
    let played = ((beaming & 0x78) >> 3) as u8 + 1;
    let over = (beaming & 0x07) as u8 + 1;
    match (played, over) {
        (3, 2) | (5, 4) | (6, 4) | (7, 4) | (9, 8) => played,
        _ => 0,
    }
}

fn convert_beat(p: &Position, dur: Dur) -> Beat {
    let mut beat = Beat::rest(dur);
    beat.dotted = p.data & 0x03 == 0x01;
    beat.double_dot = p.data & 0x03 == 0x02;
    let rest = p.data & 0x04 != 0;
    if !rest {
        beat.notes = p.notes.iter().map(|n| convert_note(n, p)).collect();
        beat.notes.sort_by_key(|n| n.string);
        beat.notes.dedup_by_key(|n| n.string);
    }
    beat.stroke = if p.data & 0x20 != 0 {
        Stroke::Up
    } else if p.data & 0x40 != 0 {
        Stroke::Down
    } else {
        Stroke::None
    };
    beat.pick = if p.data & 0x80 != 0 {
        PickStroke::Up
    } else if p.data & 0x100 != 0 {
        PickStroke::Down
    } else {
        PickStroke::None
    };
    beat.tremolo = p.data & 0x1000 != 0;
    beat.technique = if p.data & 0x4000 != 0 {
        Technique::Tap
    } else {
        Technique::None
    };
    beat.fermata = p.data & 0x10_0000 != 0;
    beat.ottava = p.notes.iter().fold(0, |o, n| {
        let s = n.simple;
        if s & 0x100 != 0 {
            1
        } else if s & 0x200 != 0 {
            2
        } else if s & 0x400 != 0 {
            -1
        } else if s & 0x800 != 0 {
            -2
        } else {
            o
        }
    });
    beat
}

/// The beats of a voice of a staff, in order, with grace notes joined to the beat they lead into
/// and tuplets marked.
fn voice_beats(positions: &[Position], system: usize, voice: usize) -> Vec<(u8, Beat, usize)> {
    let mut out: Vec<(u8, Beat, usize)> = vec![];
    let mut grace: Vec<(u8, u8)> = vec![];
    let mut group: Option<(usize, u8)> = None;
    for p in positions {
        let Some(dur) = dur_of(p.data >> 24) else {
            continue;
        };
        let flags = p.data;
        if flags & (0x8000 | 0x1_0000) != 0 {
            // A grace note takes no time: its fret goes onto the beat after it.
            if let Some(n) = p.notes.first() {
                grace.push((n.string, n.fret));
            }
            continue;
        }
        let mut beat = convert_beat(p, dur);
        for (s, f) in grace.drain(..) {
            for n in beat.notes.iter_mut().filter(|n| n.string == s) {
                n.grace = Some(f);
            }
        }
        let multi = symbol(&p.complex, b'j').map_or(1, |x| (x & 0xff) as usize);
        out.push((p.at, beat, multi));
        let idx = out.len() - 1;
        if flags & 0x20_0000 != 0 {
            group = Some((idx, tuplet_of(p.beaming)));
        }
        if let Some((_, n)) = group
            && n != 0
        {
            out[idx].1.tuplet = n;
        }
        if flags & 0x80_0000 != 0 {
            group = None;
        }
    }
    let _ = (system, voice);
    out
}

fn keyed(kind: u8, key: u8) -> (i8, bool) {
    let _ = kind;
    let flats = key & 0x0f;
    let minor = key & 0x40 != 0;
    let n = if key & 0x20 != 0 {
        0
    } else if flats <= 7 {
        i8::try_from(flats).unwrap_or(0)
    } else {
        -i8::try_from(flats - 7).unwrap_or(0)
    };
    (n, minor)
}

fn beat_value(kind: u32) -> f64 {
    match kind {
        0 => 2.0,
        1 => 3.0,
        2 => 1.0,
        3 => 1.5,
        4 => 0.5,
        5 => 0.75,
        6 => 0.25,
        7 => 0.375,
        8 => 0.125,
        9 => 0.1875,
        _ => 1.0,
    }
}

/// The bar of a system a column falls in: how many of its bar lines lie before it.
fn bar_in_system(sys: &System, at: u8) -> usize {
    sys.bars.iter().filter(|b| b.at < at).count()
}

fn direction_marks(mb: &mut MasterBar, symbols: &[u16]) {
    for s in symbols {
        let kind = (s >> 8) as u8;
        match kind {
            0 => mb.direction_target = DirTarget::Coda,
            1 => mb.direction_target = DirTarget::DoubleCoda,
            2 => mb.direction_target = DirTarget::Segno,
            3 => mb.direction_target = DirTarget::SegnoSegno,
            4 => mb.direction_target = DirTarget::Fine,
            5 => mb.direction_jump = DirJump::DaCapo,
            6 => mb.direction_jump = DirJump::DalSegno,
            7 | 14 | 15 | 18 => mb.direction_jump = DirJump::DalSegnoSegno,
            8 => mb.direction_jump = DirJump::DaCoda,
            9 => mb.direction_jump = DirJump::DaDoubleCoda,
            10 => mb.direction_jump = DirJump::DaCapoAlCoda,
            11 => mb.direction_jump = DirJump::DaCapoAlDoubleCoda,
            12 => mb.direction_jump = DirJump::DalSegnoAlCoda,
            16 => mb.direction_jump = DirJump::DaCapoAlFine,
            17 => mb.direction_jump = DirJump::DalSegnoAlFine,
            _ => {}
        }
    }
}

/// The bars every track of a score shares, one for each stretch between bar lines.
fn bar_specs(score: &Score, first: bool) -> (Vec<BarSpec>, Vec<usize>) {
    let mut specs = vec![];
    let mut first_bar = Vec::with_capacity(score.systems.len());
    let (mut num, mut den) = (4u8, 4u8);
    let mut key = (0i8, false);
    for (si, sys) in score.systems.iter().enumerate() {
        first_bar.push(specs.len());
        let n = sys.bars.len() + 1;
        for j in 0..n {
            let left = if j == 0 { &sys.start } else { &sys.bars[j - 1] };
            let right = if j == n - 1 { &sys.end } else { &sys.bars[j] };
            let mut mb = MasterBar::default();
            let time = left.time;
            if (time & 0x10_0000 != 0) || (first && si == 0 && j == 0) {
                let (beats, beat) = if time & 0x40_0000 != 0 {
                    (4, 4)
                } else if time & 0x80_0000 != 0 {
                    (2, 2)
                } else {
                    (((time >> 27) & 0x1f) as u8 + 1, 1u8 << ((time >> 24) & 0x7))
                };
                num = beats;
                den = beat.max(1);
            }
            if left.key & 0x10 != 0 || (first && si == 0 && j == 0) {
                key = keyed(0, left.key);
            }
            mb.num = num;
            mb.den = den;
            mb.key = key.0;
            mb.key_minor = key.1;
            mb.repeat_open = left.kind == 3;
            if right.kind == 4 {
                mb.repeat_close = right.repeats.max(2);
            }
            mb.double_bar = matches!(right.kind, 1 | 5);
            mb.marker = left.rehearsal.clone();
            specs.push(BarSpec {
                master: mb,
                extra: 0,
            });
        }
        for (at, symbols) in &sys.directions {
            let j = bar_in_system(sys, *at);
            let idx = first_bar[si] + j;
            if let Some(s) = specs.get_mut(idx) {
                direction_marks(&mut s.master, symbols);
            }
        }
    }
    (specs, first_bar)
}

fn apply_tempos(score: &Score, specs: &mut [BarSpec], first_bar: &[usize]) -> Option<u32> {
    let mut first_tempo = None;
    for t in &score.tempos {
        if (t.data >> 27) & 0x3 != 1 {
            continue;
        }
        let bpm = f64::from(t.data & 0xffff);
        let per_quarter = bpm * beat_value((t.data >> 23) & 0xf);
        let q = num::whole::<u32>(per_quarter.round()).clamp(20, 400);
        let (Some(sys), Some(&base)) = (score.systems.get(t.system), first_bar.get(t.system))
        else {
            continue;
        };
        if let Some(s) = specs.get_mut(base + bar_in_system(sys, t.at)) {
            s.master.tempo = Some(q);
            first_tempo.get_or_insert(q);
        }
    }
    first_tempo
}

fn apply_endings(score: &Score, specs: &mut [BarSpec], first_bar: &[usize]) {
    for e in &score.endings {
        let numbers = (e.data >> 16) & 0xff;
        if numbers == 0 {
            continue;
        }
        let (Some(sys), Some(&base)) = (score.systems.get(e.system), first_bar.get(e.system))
        else {
            continue;
        };
        // An ending starts at the first bar after its bar line and runs to the repeat it ends.
        let mut i = base + sys.bars.iter().filter(|b| b.at < e.at).count();
        if e.at == 0 {
            i = base;
        }
        while i < specs.len() {
            specs[i].master.endings |= num::fit::<u8>(numbers as usize);
            if specs[i].master.repeat_close > 0 {
                break;
            }
            i += 1;
        }
    }
}

/// Which staff each guitar plays at a column of a system, as the guitar-in markers set it.
struct Plays {
    /// For each system, the markers in order, each with the state they leave.
    steps: Vec<Vec<(u8, Vec<Option<usize>>)>>,
    start: Vec<Vec<Option<usize>>>,
}

fn plays(score: &Score) -> Plays {
    let n = score.guitars.len().clamp(1, 8);
    // With no markers at all, guitar 1 plays staff 1, guitar 2 staff 2 and so on.
    let mut state: Vec<Option<usize>> = (0..n)
        .map(|i| score.guitar_ins.is_empty().then_some(i))
        .collect();
    let mut steps = vec![];
    let mut start = vec![];
    let mut ins: Vec<&GuitarIn> = score.guitar_ins.iter().collect();
    ins.sort_by_key(|g| (g.system, g.at));
    for si in 0..score.systems.len() {
        start.push(state.clone());
        let mut here = vec![];
        for g in ins.iter().filter(|g| g.system == si) {
            let mask = (g.data >> 8) as u8;
            for (i, slot) in state.iter_mut().enumerate() {
                if mask != 0 && *slot == Some(g.staff) {
                    *slot = None;
                }
                if mask & (1 << i) != 0 {
                    *slot = Some(g.staff);
                }
            }
            here.push((g.at, state.clone()));
        }
        steps.push(here);
    }
    Plays { steps, start }
}

impl Plays {
    fn at(&self, system: usize, at: u8) -> &[Option<usize>] {
        // A marker naming a system the file doesn't have plays nobody.
        let (Some(start), Some(steps)) = (self.start.get(system), self.steps.get(system)) else {
            return &[];
        };
        let mut now = start;
        for (pos, state) in steps {
            if *pos <= at {
                now = state;
            }
        }
        now
    }
}

fn track_of(g: &Guitar, name: String) -> Track {
    let tuning = if g.tuning.is_empty() {
        STANDARD_GUITAR.to_vec()
    } else {
        g.tuning.clone()
    };
    let mut t = Track {
        name,
        instrument: Instrument::from_midi_program(g.preset.min(127)),
        tuning,
        capo: g.capo.min(24),
        volume: (f32::from(g.volume) / 127.0).clamp(0.0, 1.0),
        pan: ((f32::from(g.pan) - 64.0) / 64.0).clamp(-1.0, 1.0),
        ..Track::default()
    };
    if t.tuning.len() == 4 && t.instrument != Instrument::Bass && t.tuning.iter().all(|&n| n < 50) {
        t.instrument = Instrument::Bass;
    }
    t
}

/// One score as bars and tracks. The tracks that never play are left out.
fn convert_score(
    score: &Score,
    first: bool,
    kind: &str,
) -> Res<(Vec<BarSpec>, Vec<Track>, Option<u32>)> {
    let (mut specs, first_bar) = bar_specs(score, first);
    crate::limits::check_size(score.guitars.len(), specs.len())?;
    let tempo = apply_tempos(score, &mut specs, &first_bar);
    apply_endings(score, &mut specs, &first_bar);
    let plays = plays(score);
    let n = score.guitars.len().clamp(1, 8);
    let mut per_guitar: Vec<Vec<Placed>> = (0..n).map(|_| vec![]).collect();
    // Which bar of the score each beat falls in, and the bar's tracks' beats.
    for (si, sys) in score.systems.iter().enumerate() {
        for (sti, staff) in sys.staves.iter().enumerate() {
            for (vi, positions) in staff.voices.iter().enumerate() {
                for (at, beat, multi) in voice_beats(positions, si, vi) {
                    let who = plays.at(si, at);
                    for (g, slot) in who.iter().enumerate() {
                        if *slot == Some(sti) {
                            per_guitar[g].push(Placed {
                                system: si,
                                at,
                                voice: vi,
                                beat: beat.clone(),
                            });
                        }
                    }
                    if multi > 1
                        && let Some(&base) = first_bar.get(si)
                        && let Some(s) = specs.get_mut(base + bar_in_system(sys, at))
                    {
                        s.extra = s.extra.max(multi - 1);
                    }
                }
            }
        }
    }
    // Dynamics, which carry on from beat to beat.
    for (g, placed) in per_guitar.iter_mut().enumerate() {
        let mut marks: Vec<&Dynamic> = score
            .dynamics
            .iter()
            .filter(|d| {
                d.volume != 0xff
                    && plays.at(d.system, d.at).get(g).copied().flatten() == Some(d.staff)
            })
            .collect();
        marks.sort_by_key(|d| (d.system, d.at));
        placed.sort_by_key(|p| (p.system, p.at, p.voice));
        let mut now = Dynamic_::Mf;
        let mut k = 0;
        for p in placed.iter_mut() {
            while k < marks.len() && (marks[k].system, marks[k].at) <= (p.system, p.at) {
                now = level_of(marks[k].volume);
                k += 1;
            }
            p.beat.dynamic = now;
        }
    }
    // Chord names go over the first part that plays.
    if let Some(lead) = per_guitar
        .iter()
        .position(|p| p.iter().any(|b| !b.beat.notes.is_empty()))
    {
        for (si, sys) in score.systems.iter().enumerate() {
            for (at, name) in &sys.chords {
                let bar = bar_in_system(sys, *at);
                if let Some(p) = per_guitar[lead].iter_mut().find(|p| {
                    p.system == si && p.voice == 0 && p.at >= *at && bar_in_system(sys, p.at) == bar
                }) && p.beat.chord.is_none()
                {
                    p.beat.chord = Some(name.clone());
                }
            }
        }
    }
    let mut tracks = vec![];
    for (g, placed) in per_guitar.into_iter().enumerate() {
        if !placed.iter().any(|p| !p.beat.notes.is_empty()) {
            continue;
        }
        let guitar = score.guitars.get(g);
        let name = guitar
            .map(|g| g.description.trim().to_string())
            .filter(|d| !d.is_empty() && d != "Untitled")
            .unwrap_or_else(|| format!("{kind} {}", tracks.len() + 1));
        let mut t = guitar.map_or_else(Track::default, |g| track_of(g, name.clone()));
        t.name = name;
        // The bars, with each beat in the bar it falls in.
        let mut bars: Vec<[Vec<Beat>; 2]> = (0..specs.len()).map(|_| [vec![], vec![]]).collect();
        for p in placed {
            let Some(sys) = score.systems.get(p.system) else {
                continue;
            };
            let idx = first_bar[p.system] + bar_in_system(sys, p.at);
            if let Some(b) = bars.get_mut(idx) {
                b[p.voice].push(p.beat);
            }
        }
        t.bars = bars
            .into_iter()
            .map(|[a, b]| {
                let mut bar = Bar::new(a);
                if !b.is_empty() {
                    bar.voices = vec![b];
                }
                bar
            })
            .collect();
        tracks.push(t);
    }
    Ok((specs, tracks, tempo))
}

/// Reads a Power Tab 1.5 or 1.7 file.
///
/// # Errors
///
/// The data isn't a Power Tab file of these versions, is cut short or asks for more than Adua will read.
pub fn import_ptb(data: &[u8]) -> Res<Song> {
    let mut r = R { d: data, p: 0 };
    let header = read_header(&mut r)?;
    let guitar = read_score(&mut r)?;
    let bass = read_score(&mut r)?;
    let (g_specs, mut tracks, g_tempo) = convert_score(&guitar, true, "Guitar")?;
    let (b_specs, b_tracks, b_tempo) = convert_score(&bass, false, "Bass")?;
    // The two scores have bars of their own. The song takes the guitar score's, and the basses are
    // read as if their bars lined up with them; a file with only basses takes the bass score's.
    let (specs, tempo) = if tracks.is_empty() && !b_tracks.is_empty() {
        tracks = b_tracks;
        (b_specs, b_tempo)
    } else {
        tracks.extend(b_tracks);
        (g_specs, g_tempo.or(b_tempo))
    };
    crate::limits::check_size(tracks.len(), specs.iter().map(|s| 1 + s.extra).sum())?;
    let mut song = Song::new_blank();
    song.title = header.title;
    song.artist = header.artist;
    song.music_by = header.composer;
    song.words = header.lyricist;
    song.tabbed_by = if header.transcriber.is_empty() {
        header.arranger
    } else {
        header.transcriber
    };
    song.copyright = header.copyright;
    song.instructions = header.notes;
    if !header.lyrics.trim().is_empty() {
        song.notice = header.lyrics;
    }
    song.tempo = tempo.unwrap_or(120);
    // A multi-bar rest stands for several bars: write them all out.
    let mut master = vec![];
    for s in &specs {
        master.push(s.master.clone());
        for k in 0..s.extra {
            let mut m = s.master.clone();
            m.repeat_open = false;
            m.marker = None;
            m.tempo = None;
            m.endings = s.master.endings;
            if k + 1 < s.extra {
                m.repeat_close = 0;
                m.double_bar = false;
            }
            master.push(m);
        }
        if s.extra > 0 {
            let last = master.len() - s.extra - 1;
            master[last].repeat_close = 0;
            master[last].double_bar = false;
        }
    }
    for t in &mut tracks {
        let mut bars = vec![];
        for (i, b) in std::mem::take(&mut t.bars).into_iter().enumerate() {
            bars.push(b);
            for _ in 0..specs.get(i).map_or(0, |s| s.extra) {
                bars.push(Bar::empty());
            }
        }
        t.bars = bars;
    }
    crate::limits::check_size(tracks.len(), master.len())?;
    song.master = master;
    song.tracks = tracks;
    if song.tracks.is_empty() {
        song.tracks.push(Track::default());
    }
    song.normalize();
    Ok(song)
}

#[cfg(test)]
mod tests {
    use super::*;

    // A Power Tab file made here, so the tests need no file from the program.

    #[derive(Default)]
    struct W(Vec<u8>);

    impl W {
        fn u8(&mut self, v: u8) -> &mut Self {
            self.0.push(v);
            self
        }
        fn u16(&mut self, v: u16) -> &mut Self {
            self.0.extend_from_slice(&v.to_le_bytes());
            self
        }
        fn u32(&mut self, v: u32) -> &mut Self {
            self.0.extend_from_slice(&v.to_le_bytes());
            self
        }
        fn text(&mut self, t: &str) -> &mut Self {
            self.u8(u8::try_from(t.len()).unwrap());
            self.0.extend_from_slice(t.as_bytes());
            self
        }
        /// The start of a list: its length, and for each object a tag naming its class.
        fn count(&mut self, n: u16) -> &mut Self {
            self.u16(n)
        }
        fn class(&mut self, name: &str) -> &mut Self {
            self.u16(0xffff)
                .u16(1)
                .u16(u16::try_from(name.len()).unwrap());
            self.0.extend_from_slice(name.as_bytes());
            self
        }
        fn rect(&mut self) -> &mut Self {
            self.0.extend_from_slice(&[0; 16]);
            self
        }
        #[allow(clippy::too_many_arguments)]
        fn barline(
            &mut self,
            at: u8,
            kind: u8,
            repeats: u8,
            key: u8,
            time: u32,
            letter: u8,
            text: &str,
        ) -> &mut Self {
            self.u8(at)
                .u8(kind << 5 | repeats)
                .u8(key)
                .u32(time)
                .u8(0)
                .u8(letter)
                .text(text)
        }
        /// A note: string, fret, flags and complex symbols.
        fn note(&mut self, string: u8, fret: u8, simple: u16, complex: &[u32]) -> &mut Self {
            self.class("CLineData")
                .u8(string << 5 | fret)
                .u16(simple)
                .u8(u8::try_from(complex.len()).unwrap());
            for c in complex {
                self.u32(*c);
            }
            self
        }
        /// A position with its notes: column, beaming, duration code and flags, then the notes.
        fn position(
            &mut self,
            at: u8,
            beaming: u16,
            data: u32,
            notes: &[(u8, u8, u16, Vec<u32>)],
        ) -> &mut Self {
            self.class("CPosition").u8(at).u16(beaming).u32(data).u8(0);
            self.count(u16::try_from(notes.len()).unwrap());
            for (st, fr, fl, cx) in notes {
                self.note(*st, *fr, *fl, cx);
            }
            self
        }
    }

    const THREE_FOUR: u32 = (2 << 27) | (2 << 24) | 0x10_0000;

    /// A song in 3/4: a bar of three quarter notes (the first a chord with a bend, the second a
    /// hammer-on, the third tied), then a dotted half note that ends a repeat. One guitar.
    #[test]
    fn a_made_file_reads_back() {
        let song = import_ptb(&made()).unwrap();
        assert_eq!(song.title, "A Song");
        assert_eq!(song.artist, "A Band");
        assert_eq!(song.music_by, "Composer");
        assert_eq!(song.tabbed_by, "Transcriber");
        assert_eq!(song.tempo, 200);
        assert_eq!(song.master.len(), 2);
        assert_eq!((song.master[0].num, song.master[0].den), (3, 4));
        assert_eq!((song.master[1].num, song.master[1].den), (3, 4));
        assert_eq!(song.master[0].repeat_close, 0);
        assert_eq!(song.master[1].repeat_close, 2);
        assert_eq!(song.tracks.len(), 1);
        let t = &song.tracks[0];
        assert_eq!(t.name, "Rhythm");
        assert_eq!(t.tuning, [64, 59, 55, 50, 45, 40]);
        assert_eq!(t.instrument, Instrument::SteelGuitar);
        assert_eq!(t.bars[0].beats.len(), 3);
        let first = &t.bars[0].beats[0];
        assert_eq!(first.chord.as_deref(), Some("D"));
        assert_eq!(first.notes.len(), 2);
        assert_eq!((first.notes[0].string, first.notes[0].fret), (1, 3));
        assert_eq!(first.notes[1].bend, 4);
        assert_eq!(first.notes[1].bend_kind, 1, "a bend and release");
        assert_eq!(first.dynamic, Dynamic_::F);
        assert!(t.bars[0].beats[1].notes[0].hammer);
        assert!(t.bars[0].beats[2].notes[0].tie);
        assert_eq!(t.bars[0].ticks(), 3 * QUARTER);
        assert_eq!(t.bars[1].beats.len(), 1);
        assert_eq!(t.bars[1].beats[0].dur, Dur::Half);
        assert!(t.bars[1].beats[0].dotted);
        // Each bar is as long as 3/4 asks.
        assert_eq!(t.bars[1].ticks(), 3 * QUARTER);
    }

    fn made() -> Vec<u8> {
        let mut w = W::default();
        w.u32(0x6261_7470)
            .u16(4)
            .u8(0)
            .u8(1)
            .text("A Song")
            .text("A Band")
            .u8(3);
        w.u8(0)
            .text("Composer")
            .text("Writer")
            .text("Arr")
            .text("Transcriber")
            .text("Bass transcriber");
        w.text("(c)").text("la la").text("play it well").text("");
        w.count(1)
            .class("CGuitar")
            .u8(0)
            .text("Rhythm")
            .u8(25)
            .u8(100)
            .u8(64)
            .u8(0)
            .u8(0)
            .u8(0)
            .u8(0)
            .u8(2);
        w.text("Standard")
            .u8(1)
            .u8(6)
            .u8(64)
            .u8(59)
            .u8(55)
            .u8(50)
            .u8(45)
            .u8(40);
        w.count(0);
        w.count(0);
        w.count(1).class("CGuitarIn").u16(0).u8(0).u8(0).u16(0x0100);
        w.count(1)
            .class("CTempoMarker")
            .u16(0)
            .u8(0)
            .u32((1 << 27) | (2 << 23) | 200)
            .text("");
        w.count(1).class("CDynamic").u16(0).u8(0).u8(1).u16(0x4e00);
        w.count(0);
        w.count(1).class("CSection").rect().u8(4 << 5 | 2);
        w.u8(20).u8(0).u8(0).u8(0);
        w.barline(0, 0, 0, 0x10, THREE_FOUR, 0x7f, "");
        w.count(0);
        w.count(1)
            .class("CChordText")
            .u8(1)
            .u16(0x1212)
            .u8(0)
            .u16(0)
            .u8(0);
        w.count(0);
        w.count(1).class("CStaff").u8(0).u8(6).u8(0).u8(0).u8(0);
        w.count(4);
        w.position(
            1,
            0,
            4 << 24,
            &[
                (1, 3, 0, vec![]),
                (
                    2,
                    0,
                    0,
                    vec![(u32::from(b'e') << 24) | (1 << 20) | (4 << 4) | (1 << 8)],
                ),
            ],
        );
        w.position(2, 0, 4 << 24, &[(1, 5, 0x08, vec![])]);
        w.position(3, 0, 4 << 24, &[(1, 5, 0x01, vec![])]);
        w.position(5, 0, (2 << 24) | 1, &[(0, 0, 0, vec![])]);
        w.count(0);
        w.count(1);
        w.class("CBarline")
            .u8(4)
            .u8(0)
            .u8(0)
            .u32(0)
            .u8(0)
            .u8(0x7f)
            .text("");
        for _ in 0..8 {
            w.count(0);
        }
        w.0
    }

    #[test]
    fn a_cut_short_file_is_refused_and_never_panics() {
        let data = made();
        assert!(import_ptb(&data).is_ok());
        for n in 0..data.len() {
            assert!(import_ptb(&data[..n]).is_err(), "{n} bytes");
        }
    }

    #[test]
    fn a_damaged_file_never_panics() {
        let data = made();
        let mut seed = 0x9e37_79b9u32;
        for _ in 0..4000 {
            let mut d = data.clone();
            for _ in 0..3 {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let at = (seed as usize) % d.len();
                d[at] = u8::try_from((seed >> 8) & 0xff).unwrap();
            }
            let _ = import_ptb(&d);
        }
    }

    #[test]
    fn older_and_foreign_files_are_refused() {
        assert!(matches!(
            import_ptb(b"not a power tab file"),
            Err(FormatError::Damaged(_))
        ));
        let mut old = made();
        old[4] = 1;
        assert!(matches!(import_ptb(&old), Err(FormatError::Unsupported(m)) if m.contains("1.5")));
    }

    // Checks against the files of the Power Tab Editor's own tests, kept in `shots/ptb` (not in the
    // repository). Each passes without its file, so a fresh checkout isn't left failing.

    fn sample(name: &str) -> Option<Vec<u8>> {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../shots/ptb")
            .join(name);
        std::fs::read(p).ok()
    }

    /// The raw guitar score and bass score of a sample.
    fn scores(name: &str) -> Option<(Header, Score, Score)> {
        let d = sample(name)?;
        let mut r = R { d: &d, p: 0 };
        let h = read_header(&mut r).unwrap();
        let g = read_score(&mut r).unwrap();
        let b = read_score(&mut r).unwrap();
        Some((h, g, b))
    }

    #[test]
    fn the_samples_header_is_read() {
        let Some((h, ..)) = scores("song_header.ptb") else {
            return;
        };
        assert_eq!(h.title, "Some Title");
        assert_eq!(h.artist, "Some Artist");
        assert_eq!(h.composer, "Some Author");
        assert_eq!(h.lyricist, "Some Lyricist");
        assert_eq!(h.arranger, "Some Arranger");
        assert_eq!(h.transcriber, "Some Transcriber");
        assert_eq!(h.copyright, "2001");
        assert_eq!(h.lyrics, "Some lyrics");
        assert_eq!(h.notes, "Some notes.");
    }

    #[test]
    fn the_samples_guitars_are_read() {
        let Some((_, g, b)) = scores("guitars.ptb") else {
            return;
        };
        assert_eq!((g.guitars.len(), b.guitars.len()), (2, 1));
        assert_eq!(g.guitars[0].description, "First Player");
        assert_eq!(g.guitars[1].description, "Second Player");
        assert_eq!(g.guitars[1].tuning.len(), 7);
        assert_eq!(b.guitars[0].tuning.len(), 4);
        assert_eq!(g.guitars[0].preset, 27);
    }

    #[test]
    fn the_samples_bar_line_carries_its_changes() {
        let Some((_, g, _)) = scores("barlines.ptb") else {
            return;
        };
        let b = &g.systems[0].bars[0];
        assert_eq!(b.kind, 1, "a double bar");
        assert_eq!(b.rehearsal.as_deref(), Some("A: Intro"));
        assert_eq!(keyed(0, b.key), (2, true));
        let song = import_ptb(&sample("barlines.ptb").unwrap()).unwrap();
        assert_eq!((song.master[1].num, song.master[1].den), (5, 8));
        assert_eq!(song.master[1].marker.as_deref(), Some("A: Intro"));
        assert!(song.master[0].double_bar);
        assert_eq!((song.master[1].key, song.master[1].key_minor), (2, true));
    }

    #[test]
    fn the_samples_tempo_is_a_half_note_at_99() {
        let Some((_, g, _)) = scores("tempo_markers.ptb") else {
            return;
        };
        assert_eq!(
            (g.tempos[0].at, g.tempos[0].text.as_str()),
            (3, "Fast Rock")
        );
        assert_eq!(
            import_ptb(&sample("tempo_markers.ptb").unwrap())
                .unwrap()
                .tempo,
            198
        );
    }

    #[test]
    fn the_samples_endings_are_numbered_two_and_three() {
        let Some((_, g, _)) = scores("alternate_endings.ptb") else {
            return;
        };
        assert_eq!((g.endings[0].data >> 16) & 0xff, 0b110);
        let song = import_ptb(&sample("alternate_endings.ptb").unwrap()).unwrap();
        assert!(song.master.iter().any(|m| m.endings & 0b110 == 0b110));
    }

    #[test]
    fn the_samples_directions_are_a_coda_and_a_segno() {
        let Some((_, g, _)) = scores("directions.ptb") else {
            return;
        };
        let (at, symbols) = &g.systems[0].directions[0];
        assert_eq!((*at, symbols.len()), (9, 2));
        assert_eq!((symbols[0] >> 8, symbols[0] & 0x3f), (0, 1));
        assert_eq!(
            (symbols[1] >> 8, symbols[1] & 0x3f, (symbols[1] >> 6) & 3),
            (2, 2, 1)
        );
    }

    #[test]
    fn the_samples_dynamic_is_mezzo_piano() {
        let Some((_, g, _)) = scores("staves.ptb") else {
            return;
        };
        assert_eq!(g.systems[0].staves.len(), 2);
        let d = g.dynamics.iter().find(|d| d.staff == 1).unwrap();
        assert_eq!(d.at, 4);
        assert_eq!(level_of(d.volume), Dynamic_::Mp);
    }

    #[test]
    fn the_samples_positions_carry_their_marks() {
        let Some((_, g, _)) = scores("positions.ptb") else {
            return;
        };
        let v = &g.systems[0].staves[0].voices[0];
        assert_eq!((v.len(), v[0].at), (3, 2));
        assert_eq!(dur_of(v[0].data >> 24), Some(Dur::Half));
        let beat = convert_beat(&v[0], Dur::Half);
        assert!(beat.double_dot);
        assert_eq!((beat.stroke, beat.pick), (Stroke::Down, PickStroke::Up));
        let n = convert_note(&v[0].notes[0], &v[0]);
        assert!(n.vibrato && n.let_ring && !n.palm_mute);
        assert!(v[1].data & 0x04 != 0, "a rest");
        assert_eq!(dur_of(v[1].data >> 24), Some(Dur::Eighth));
        assert_eq!(symbol(&v[2].complex, b'j').map(|x| x & 0xff), Some(3));
        // The multi-bar rest stands for three bars.
        let song = import_ptb(&sample("positions.ptb").unwrap()).unwrap();
        assert_eq!(song.master.len(), g.systems[0].bars.len() + 1 + 2);
    }

    #[test]
    fn the_samples_notes_carry_their_marks() {
        let Some((_, g, _)) = scores("notes.ptb") else {
            return;
        };
        let v = &g.systems[0].staves[0].voices[0];
        let n1 = convert_note(&v[0].notes[0], &v[0]);
        assert_eq!((n1.fret, n1.string), (3, 3));
        assert!(n1.ghost && n1.hammer);
        assert_eq!(
            symbol(&v[0].notes[0].complex, b'f').map(|x| x & 0xff),
            Some(15)
        );
        let n2 = convert_note(&v[1].notes[0], &v[1]);
        assert_eq!(n2.trill, 1);
        assert!(n2.harmonic);
        assert_eq!(convert_beat(&v[1], Dur::Quarter).ottava, -2);
    }

    #[test]
    fn the_samples_bends_are_read() {
        let Some((_, g, _)) = scores("bends.ptb") else {
            return;
        };
        let v = &g.systems[0].staves[0].voices[0];
        let x = symbol(&v[0].notes[0].complex, b'e').unwrap();
        assert_eq!(
            ((x >> 20) & 0xf, (x >> 4) & 0xf, x & 0xf, (x >> 8) & 0xff),
            (2, 3, 0, 1)
        );
        let y = symbol(&v[1].notes[0].complex, b'e').unwrap();
        assert_eq!((y >> 20) & 0xf, 7, "an immediate release");
    }

    #[test]
    fn the_samples_chord_names_are_spelled() {
        let Some((_, g, _)) = scores("chordtext.ptb") else {
            return;
        };
        let chords = &g.systems[0].chords;
        assert_eq!((chords.len(), chords[0].0), (2, 4));
        let first = &chords[0].1;
        assert!(
            first.starts_with("(F#maj7") && first.ends_with("/Bb)"),
            "{first}"
        );
        assert!(first.contains("add9") && first.contains("#11"), "{first}");
        assert_eq!(chords[1].1, "C/F");
    }

    #[test]
    fn every_sample_opens() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shots/ptb");
        let Ok(files) = std::fs::read_dir(dir) else {
            return;
        };
        for e in files {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "ptb") {
                let song = import_ptb(&std::fs::read(&p).unwrap())
                    .unwrap_or_else(|e| panic!("{}: {e}", p.display()));
                assert!(!song.master.is_empty() && !song.tracks.is_empty());
            }
        }
    }
}
