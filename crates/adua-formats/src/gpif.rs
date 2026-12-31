//! Reads newer Guitar Pro files: .gpx (version 6) and .gp (version 7 and later).
//! Both hold an XML score ("score.gpif"); .gp is a zip archive and .gpx a
//! compressed container. Built from the community-documented file layout.
//! Tracks without string tunings (drums, vocals, keyboards) keep their notes by pitch.

use crate::error::FormatError;
use crate::model::*;
use crate::num;
use roxmltree::{Document, Node};
use std::collections::HashMap;

/// A further file of a .gp archive; nothing when it is missing or too large.
fn small_entry<R: std::io::Read + std::io::Seek>(
    zip: &mut zip::ZipArchive<R>,
    name: &str,
) -> Vec<u8> {
    zip.by_name(name)
        .ok()
        .and_then(|f| crate::limits::read_capped(f, crate::limits::MAX_UNPACKED).ok())
        .unwrap_or_default()
}

/// Reads the song of a .gp file.
///
/// # Errors
///
/// The data isn't a .gp archive with a readable score, or asks for more than Adua will read.
pub fn import_gp(data: &[u8]) -> Result<Song, FormatError> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data))
        .map_err(|_| FormatError::Damaged("This .gp file isn't a readable archive.".into()))?;
    let name = (0..zip.len())
        .filter_map(|i| {
            zip.by_index(i)
                .ok()
                .and_then(|f| f.name().ok().map(|n| n.into_owned()))
        })
        .find(|n| n.ends_with("score.gpif"))
        .ok_or_else(|| FormatError::Damaged("No score was found inside this .gp file.".into()))?;
    let xml = crate::limits::read_text(zip.by_name(&name)?)?;
    let mut song = parse_gpif(&xml)?;
    // The full score's view says which tracks it shows (the others are hidden with the eye icon)
    // and how its bars are spaced (Design mode).
    let names: Vec<String> = zip
        .file_names()
        .filter_map(|n| n.ok().map(|n| n.into_owned()))
        .collect();
    let views = crate::gpsv::view_names(names.iter().map(String::as_str));
    let view = views
        .first()
        .map(|name| small_entry(&mut zip, name))
        .unwrap_or_default();
    if let Some(shown) = full_score_tracks(&view)
        && !shown.is_empty()
        && shown.iter().all(|&k| k < song.tracks.len())
    {
        for (k, t) in song.tracks.iter_mut().enumerate() {
            t.visible = shown.contains(&k);
        }
    }
    // With one track, Guitar Pro shows the track's own view, so the spacing is read from there.
    let mut spacing = crate::gpsv::bar_spacing(&view);
    if song.tracks.len() == 1
        && let Some(own) = views.get(1)
    {
        let theirs = crate::gpsv::bar_spacing(&small_entry(&mut zip, own));
        // A view never opened holds no bars.
        if !theirs.is_empty() {
            spacing = theirs;
        }
    }
    for (m, s) in song.master.iter_mut().zip(spacing) {
        (m.width_mm, m.width_by_hand, m.beat_pos) = (s.width, s.by_hand, s.beats);
    }
    // The settings of Guitar Pro's stylesheet that this app has, then this
    // app's full stylesheet when the score carries one.
    let gp_style = small_entry(&mut zip, "Content/BinaryStylesheet");
    if let Some(map) = crate::gpstyle::read(&gp_style) {
        crate::gpstyle::apply(&map, &mut song.style);
    }
    if let Some(st) = crate::gpifwrite::style_from_xml(&xml) {
        song.style = st;
    }
    if let Some(x) = crate::extras::from_xml(&xml) {
        crate::extras::apply(&mut song, &x);
    }
    // A file's own page and text sizes are held to what can be drawn.
    song.style = std::mem::take(&mut song.style).fixed();
    // Which staves each track shows: 1 notation, 2 tablature, 8 numbered notation.
    let part = small_entry(&mut zip, "Content/PartConfiguration");
    if part.len() >= 9 {
        let n = i32::from_be_bytes([part[5], part[6], part[7], part[8]]).max(0) as usize;
        for (k, t) in song.tracks.iter_mut().enumerate().take(n) {
            if let Some(&f) = part.get(9 + k)
                && f & 11 != 0
            {
                t.show_num = f & 8 != 0;
                if t.has_strings() {
                    t.show_std = f & 1 != 0;
                    t.show_tab = f & 2 != 0;
                } else if t.instrument == Instrument::Drums {
                    // A drum track's tab is the strip of its lines, on or off like any tablature.
                    t.show_tab = f & 2 != 0;
                    t.show_std = true;
                } else {
                    t.show_std = f & 1 != 0 || !t.show_num;
                }
            }
        }
        // Then each track's own view: a byte, a count of 1, and the staves it shows. The byte is 1
        // when Bar > Multirest is on for the track (seen in a file Guitar Pro 8 saved with it on).
        for (k, t) in song.tracks.iter_mut().enumerate().take(n) {
            if let Some(&f) = part.get(9 + n + 6 * k) {
                t.multirest = f == 1;
            }
        }
    }
    // What the app doesn't use is kept for saving (once the song is as it was read).
    let kept = crate::gpkeep::read(&mut zip, &xml, &mut song);
    song.kept = Some(crate::kept::Kept::new(kept));
    Ok(song)
}

/// Reads the song of a .gpx file.
///
/// # Errors
///
/// The data isn't a .gpx file with a readable score, or asks for more than Adua will read.
pub fn import_gpx(data: &[u8]) -> Result<Song, FormatError> {
    let fs = if data.starts_with(b"BCFZ") {
        decompress_bcfz(&data[4..])?
    } else if data.starts_with(b"BCFS") {
        data[4..].to_vec()
    } else {
        return Err(FormatError::Unsupported(
            "This .gpx file has an unknown layout.".into(),
        ));
    };
    let file = read_bcfs(&fs, "score.gpif")
        .ok_or_else(|| FormatError::Damaged("No score was found inside this .gpx file.".into()))?;
    let xml = String::from_utf8_lossy(&file).to_string();
    let mut song = parse_gpif(&xml)?;
    song.forget_kept();
    // The marks only this app has, which it writes into a .gpx file as it does into a .gp one.
    if let Some(x) = crate::extras::from_xml(&xml) {
        crate::extras::apply(&mut song, &x);
    }
    Ok(song)
}

type PbField<'a> = (u64, u8, u64, &'a [u8]);

/// Fields of a protocol-buffer message: (field number, wire type, number value, bytes).
fn pb_fields(b: &[u8]) -> Option<Vec<PbField<'_>>> {
    fn varint(b: &[u8], i: &mut usize) -> Option<u64> {
        let mut r = 0u64;
        let mut s = 0;
        loop {
            let c = *b.get(*i)?;
            *i += 1;
            r |= ((c & 0x7f) as u64) << s;
            s += 7;
            if c < 0x80 {
                return Some(r);
            }
            if s > 63 {
                return None;
            }
        }
    }
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        let key = varint(b, &mut i)?;
        let (f, wt) = (key >> 3, (key & 7) as u8);
        match wt {
            0 => out.push((f, 0, varint(b, &mut i)?, &b[0..0])),
            2 => {
                let n = num::fit::<usize>(varint(b, &mut i)?);
                let d = b.get(i..i.checked_add(n)?)?;
                i += n;
                out.push((f, 2, 0, d));
            }
            5 => {
                i += 4;
                out.push((f, 5, 0, &b[0..0]));
            }
            1 => {
                i += 8;
                out.push((f, 1, 0, &b[0..0]));
            }
            _ => return None,
        }
    }
    Some(out)
}

/// The tracks laid out in the "full score" view: each line of music lists its
/// staves (after a header entry), each naming its track (missing means track 0).
fn full_score_tracks(view: &[u8]) -> Option<Vec<usize>> {
    let top = pb_fields(view)?;
    let system = top.iter().find(|f| f.0 == 4 && f.1 == 2)?.3;
    let mut shown = vec![];
    for (_, wt, _, d) in pb_fields(system)?.into_iter().filter(|f| f.0 == 13).skip(1) {
        if wt != 2 {
            continue;
        }
        let Some(key) = pb_fields(d)?.into_iter().find(|g| g.0 == 9 && g.1 == 2) else {
            continue;
        };
        let mut track = 0usize;
        for (h, hw, v, _) in pb_fields(key.3)? {
            if h == 1 && hw == 0 {
                track = num::fit::<usize>(v);
            }
        }
        if !shown.contains(&track) {
            shown.push(track);
        }
    }
    Some(shown)
}

struct Bits<'a> {
    d: &'a [u8],
    pos: usize,
    bit: u32,
}

impl Bits<'_> {
    fn bit(&mut self) -> Option<u32> {
        let byte = *self.d.get(self.pos)?;
        let v = (byte >> (7 - self.bit)) & 1;
        self.bit += 1;
        if self.bit == 8 {
            self.bit = 0;
            self.pos += 1;
        }
        Some(v as u32)
    }
    fn bits(&mut self, n: u32) -> Option<u32> {
        let mut w = 0;
        for i in 0..n {
            w |= self.bit()? << (n - i - 1);
        }
        Some(w)
    }
    fn bits_rev(&mut self, n: u32) -> Option<u32> {
        let mut w = 0;
        for i in 0..n {
            w |= self.bit()? << i;
        }
        Some(w)
    }
}

fn decompress_bcfz(d: &[u8]) -> Result<Vec<u8>, FormatError> {
    if d.len() < 4 {
        return Err("This .gpx file is too short.".into());
    }
    let expected = i32::from_le_bytes([d[0], d[1], d[2], d[3]]).max(0) as usize;
    if expected > crate::limits::MAX_UNPACKED {
        return Err(crate::limits::TooLarge::UNPACKED.into());
    }
    // The length is the file's own claim, so room is made as the data comes.
    let mut out: Vec<u8> = vec![];
    let mut b = Bits {
        d: &d[4..],
        pos: 0,
        bit: 0,
    };
    while out.len() < expected {
        let Some(flag) = b.bit() else { break };
        if flag == 1 {
            let (Some(ws), _) = (b.bits(4), ()) else {
                break;
            };
            let (Some(offset), Some(size)) = (b.bits_rev(ws), b.bits_rev(ws)) else {
                break;
            };
            let offset = offset as usize;
            if offset == 0 || offset > out.len() {
                return Err("This .gpx file is damaged.".into());
            }
            let src = out.len() - offset;
            let n = offset.min(size as usize);
            for k in 0..n {
                out.push(out[src + k]);
            }
        } else {
            let Some(size) = b.bits_rev(2) else { break };
            for _ in 0..size {
                let Some(x) = b.bits(8) else { break };
                out.push(num::fit::<u8>(x));
            }
        }
    }
    if out.starts_with(b"BCFS") {
        out.drain(..4);
    }
    Ok(out)
}

fn le32(d: &[u8], at: usize) -> Option<usize> {
    let s = d.get(at..at + 4)?;
    Some(i32::from_le_bytes([s[0], s[1], s[2], s[3]]).max(0) as usize)
}

/// The data of the entry sector at `at`: the sectors it lists, up to the size it
/// gives. None when that is more than Adua will read, or a sector is missing.
fn entry_data(fs: &[u8], at: usize) -> Option<Vec<u8>> {
    const SECTOR: usize = 0x1000;
    let size = le32(fs, at + 0x8C)?;
    if size > crate::limits::MAX_UNPACKED {
        return None;
    }
    let mut data = vec![];
    let mut k = 0;
    while data.len() < size {
        let Some(sector) = le32(fs, at + 0x94 + 4 * k) else {
            break;
        };
        k += 1;
        if sector == 0 {
            break;
        }
        let start = sector.checked_mul(SECTOR)?;
        data.extend_from_slice(fs.get(start..start.saturating_add(SECTOR).min(fs.len()))?);
    }
    data.truncate(size);
    Some(data)
}

/// Every file in a .gpx file, by name, in the order its root folder lists
/// them (or the order of the sectors when there is no folder).
///
/// # Errors
///
/// The data isn't a .gpx file of the known layout, or unpacks to more than Adua will read.
pub fn gpx_files(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, FormatError> {
    const SECTOR: usize = 0x1000;
    let fs = if data.starts_with(b"BCFZ") {
        decompress_bcfz(&data[4..])?
    } else if data.starts_with(b"BCFS") {
        data[4..].to_vec()
    } else {
        return Err(FormatError::Unsupported(
            "This .gpx file has an unknown layout.".into(),
        ));
    };
    let read_entry = |at: usize| -> Option<(u32, String, Vec<u8>)> {
        let kind = num::fit::<u32>(le32(&fs, at)?);
        let raw = fs.get(at + 4..at + 4 + 127)?;
        let end = raw.iter().position(|&c| c == 0).unwrap_or(raw.len());
        let name = String::from_utf8_lossy(&raw[..end]).to_string();
        if kind != 1 && kind != 2 {
            return None;
        }
        Some((kind, name, entry_data(&fs, at)?))
    };
    // Entries may name the same sectors, so their total is limited too.
    let mut total = 0;
    let mut keep = |out: &mut Vec<(String, Vec<u8>)>,
                    name: String,
                    body: Vec<u8>|
     -> Result<(), FormatError> {
        total += body.len();
        if total > crate::limits::MAX_UNPACKED {
            return Err(crate::limits::TooLarge::UNPACKED.into());
        }
        out.push((name, body));
        Ok(())
    };
    let mut out = vec![];
    if let Some((1, _, list)) = read_entry(SECTOR) {
        for c in list.chunks(4).filter(|c| c.len() == 4) {
            let s = u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as usize;
            if let Some((2, name, body)) = read_entry(s * SECTOR) {
                keep(&mut out, name, body)?;
            }
        }
    } else {
        let mut at = SECTOR;
        while at + 3 < fs.len() {
            if let Some((2, name, body)) = read_entry(at) {
                keep(&mut out, name, body)?;
            }
            at += SECTOR;
        }
    }
    Ok(out)
}

/// Finds a file in the sector-based container of a .gpx file.
fn read_bcfs(d: &[u8], want: &str) -> Option<Vec<u8>> {
    const SECTOR: usize = 0x1000;
    let mut offset = SECTOR;
    while offset + 3 < d.len() {
        if le32(d, offset) == Some(2) {
            let raw = d.get(offset + 4..offset + 4 + 127)?;
            let end = raw.iter().position(|&c| c == 0).unwrap_or(raw.len());
            let name = String::from_utf8_lossy(&raw[..end]).to_string();
            if name == want {
                return entry_data(d, offset);
            }
        }
        offset += SECTOR;
    }
    None
}

fn child<'a, 'i>(n: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    n.children()
        .find(|c| c.is_element() && c.tag_name().name() == name)
}

fn text(n: Option<Node>) -> String {
    n.and_then(|n| n.text()).unwrap_or("").trim().to_string()
}

fn path<'a, 'i>(n: Node<'a, 'i>, p: &[&str]) -> Option<Node<'a, 'i>> {
    let mut cur = n;
    for s in p {
        cur = child(cur, s)?;
    }
    Some(cur)
}

/// The `<Property name="...">` children of a `<Properties>` element.
fn props<'a, 'i>(n: Node<'a, 'i>) -> HashMap<String, Node<'a, 'i>> {
    let mut m = HashMap::new();
    if let Some(ps) = child(n, "Properties") {
        for p in ps.children().filter(|c| c.has_tag_name("Property")) {
            if let Some(name) = p.attribute("name") {
                m.insert(name.to_string(), p);
            }
        }
    }
    m
}

fn index<'a, 'i>(root: Node<'a, 'i>, coll: &str, item: &str) -> HashMap<String, Node<'a, 'i>> {
    let mut m = HashMap::new();
    if let Some(c) = child(root, coll) {
        for n in c.children().filter(|x| x.has_tag_name(item)) {
            if let Some(id) = n.attribute("id") {
                m.insert(id.to_string(), n);
            }
        }
    }
    m
}

/// A chord of a track's collection.
struct ChordItem {
    name: String,
    show_diagram: bool,
    show_name: bool,
    /// The diagram's frets of a six-string chord, low string first, -1 not played.
    frets: Option<[i8; 6]>,
    /// The diagram's frets whatever the strings, counted from the lowest.
    placed: Vec<(usize, u8)>,
    /// The fret the diagram starts at (0 when it starts at the nut).
    first_fret: u8,
    /// Its barres, fingers and whether the fingers show (the first fret is `first_fret`).
    look: ChordLook,
    /// The collection has another diagram under this name.
    shared: bool,
    /// What the item holds, as written in the file.
    inner: String,
}

fn read_chord_item(item: Node, name: &str, xml: &str) -> ChordItem {
    let diagram = child(item, "Diagram");
    let shown = |property: &str, otherwise: bool| {
        let value = diagram
            .and_then(|d| d.children().find(|p| p.attribute("name") == Some(property)))
            .and_then(|p| p.attribute("value"));
        value.map_or(otherwise, |v| v == "true")
    };
    let number = |n: Node, a: &str| n.attribute(a).and_then(|v| v.parse::<i32>().ok());
    let frets = diagram
        .filter(|d| number(*d, "stringCount") == Some(6))
        .and_then(|d| {
            let base = number(d, "baseFret").unwrap_or(0).clamp(0, 96);
            let mut out = [-1i8; 6];
            for f in d.children().filter(|c| c.has_tag_name("Fret")) {
                if let (Some(s), Some(fret)) = (number(f, "string"), number(f, "fret"))
                    && let Some(slot) = usize::try_from(s).ok().and_then(|s| out.get_mut(s))
                {
                    // Open strings stay open; the rest count from the diagram's first fret.
                    *slot = num::fit::<i8>(if fret == 0 {
                        0
                    } else {
                        (base + fret.clamp(0, 96)).min(127)
                    });
                }
            }
            out.iter().any(|&f| f >= 0).then_some(out)
        });
    let mut placed: Vec<(usize, u8)> = diagram.map_or_else(Vec::new, |d| {
        let base = number(d, "baseFret").unwrap_or(0).clamp(0, 96);
        let at = |f: Node| {
            let (s, fret) = (
                usize::try_from(number(f, "string")?).ok()?,
                number(f, "fret")?.clamp(0, 96),
            );
            Some((
                s,
                u8::try_from(if fret == 0 { 0 } else { base + fret }).ok()?,
            ))
        };
        d.children()
            .filter(|c| c.has_tag_name("Fret"))
            .filter_map(at)
            .collect()
    });
    placed.sort_unstable();
    let elements: Vec<Node> = item.children().filter(Node::is_element).collect();
    let inner = elements
        .first()
        .zip(elements.last())
        .map_or("", |(a, b)| &xml[a.range().start..b.range().end]);
    let look = diagram.map_or_else(ChordLook::default, |d| {
        chord_look(d, &number, shown("ShowFingering", false))
    });
    ChordItem {
        name: name.to_string(),
        look,
        show_diagram: shown("ShowDiagram", false),
        show_name: shown("ShowName", true),
        frets,
        placed,
        first_fret: diagram
            .and_then(|d| number(d, "baseFret"))
            .filter(|&b| b > 0)
            .map_or(0, |b| num::fit::<u8>(b.min(95) + 1)),
        shared: false,
        inner: inner.to_string(),
    }
}

/// A six-string diagram's fingers and barres. Each `<Position>` names a finger, a fret counted from the
/// diagram's first fret, and a string (0 the lowest); a finger on two strings at one fret is a barre.
fn chord_look(
    d: Node,
    number: &dyn Fn(Node, &str) -> Option<i32>,
    show_fingers: bool,
) -> ChordLook {
    let mut look = ChordLook::default();
    if number(d, "stringCount") != Some(6) {
        return look;
    }
    let base = number(d, "baseFret").unwrap_or(0).clamp(0, 96);
    let mut fingers = vec![-1i8; 6];
    let mut by_finger: Vec<(i8, u8, Vec<u8>)> = vec![];
    for p in d.descendants().filter(|c| c.has_tag_name("Position")) {
        let code = match p.attribute("finger") {
            Some("Index") => 1,
            Some("Middle") => 2,
            Some("Ring") => 3,
            Some("Pinky") => 4,
            _ => continue,
        };
        let (Some(string), Some(fret)) = (
            number(p, "string")
                .and_then(|s| usize::try_from(s).ok())
                .filter(|&s| s < 6),
            number(p, "fret").filter(|&f| (1..=96).contains(&f)),
        ) else {
            continue;
        };
        let (string, fret) = (
            num::fit::<u8>(string),
            num::fit::<u8>((base + fret).min(127)),
        );
        fingers[usize::from(string)] = code;
        match by_finger
            .iter_mut()
            .find(|(c, f, _)| *c == code && *f == fret)
        {
            Some(group) => group.2.push(string),
            None => by_finger.push((code, fret, vec![string])),
        }
    }
    for (_, fret, strings) in by_finger {
        if let (Some(&from), Some(&to)) = (strings.iter().min(), strings.iter().max())
            && from < to
        {
            look.barres.push(ChordBarre { fret, from, to });
        }
    }
    if fingers.iter().any(|&f| f >= 0) {
        look.fingers = fingers;
        look.show_fingers = show_fingers;
    }
    look
}

/// Gives a beat the frets of its chord's diagram, where they aren't simply its notes.
fn diagram_of(beat: &mut Beat, item: Option<&ChordItem>) {
    let Some(frets) = item.and_then(|c| c.frets).filter(|_| beat.chord.is_some()) else {
        return;
    };
    if let Some(c) = item {
        beat.chord_look = ChordLook {
            first_fret: c.first_fret,
            ..c.look.clone()
        };
    }
    let from_notes = beat.diagram_frets(6);
    // With two diagrams under the name, each beat holds its own, so they stay apart.
    let shared = item.is_some_and(|c| c.shared);
    if shared || (0..6).any(|i| from_notes[5 - i] != u8::try_from(frets[i]).ok()) {
        beat.chord_frets = Some(frets);
    }
}

struct TrackInfo {
    keep: bool,
    staff_offset: usize,
    chords: HashMap<String, ChordItem>,
    /// A drum track's sounds in the order of its kit's articulations; empty for other tracks.
    kit: Vec<Option<u8>>,
    /// For a keyboard, voice or orchestral track, the open strings of each staff, lowest first.
    tunings: Vec<Vec<u8>>,
    /// The track's changes over time, to be put on its bars once they are read.
    changes: crate::gpkeep::TrackChanges,
    /// The changes of sound at the start of bars, as (bar, sound).
    switches: Vec<(usize, u8)>,
    /// The changes of sound within bars.
    inside: Vec<crate::gpsounds::Inside>,
}

/// The open strings of each staff of a track, lowest first.
pub(crate) fn staff_strings(track: Node) -> Vec<Vec<u8>> {
    child(track, "Staves")
        .into_iter()
        .flat_map(|s| s.children().filter(|c| c.has_tag_name("Staff")))
        .map(|staff| {
            staff
                .descendants()
                .find(|d| d.has_tag_name("Property") && d.attribute("name") == Some("Tuning"))
                .map(|t| {
                    text(child(t, "Pitches"))
                        .split_whitespace()
                        .filter_map(|x| x.parse::<u8>().ok())
                        .collect()
                })
                .unwrap_or_default()
        })
        .collect()
}

/// The sound number of every articulation of a track's instrument set, in order.
pub(crate) fn kit_sounds(track: Node) -> Vec<Option<u8>> {
    let first = |a: Node, tag: &str| {
        text(child(a, tag))
            .split_whitespace()
            .next()
            .and_then(|x| x.parse::<u8>().ok())
    };
    child(track, "InstrumentSet")
        .into_iter()
        .flat_map(|s| s.descendants())
        .filter(|a| a.has_tag_name("Articulation"))
        .map(|a| {
            // The Tinkle Bell has the Jingle Bell's number: its element's name tells it apart.
            let element = a.ancestors().find(|n| n.has_tag_name("Element"));
            if element.is_some_and(|e| text(child(e, "Name")) == "Tinkle Bell") {
                return Some(crate::drums::TINKLE_BELL);
            }
            first(a, "InputMidiNumbers").or_else(|| first(a, "OutputMidiNumber"))
        })
        .collect()
}

/// Reads a song from the score XML of a .gp or .gpx file.
///
/// # Errors
///
/// The XML can't be read, has no track Adua can show or asks for more than Adua will hold.
pub fn parse_gpif(xml: &str) -> Result<Song, FormatError> {
    let doc = Document::parse(xml).map_err(|e| {
        FormatError::Damaged(format!("The score inside the file couldn't be read ({e})."))
    })?;
    let root = doc.root_element();
    let mut song = Song::new_blank();
    if let Some(sc) = child(root, "Score") {
        song.title = text(child(sc, "Title"));
        song.subtitle = text(child(sc, "SubTitle"));
        song.artist = text(child(sc, "Artist"));
        song.album = text(child(sc, "Album"));
        song.music_by = text(child(sc, "Music"));
        song.tabbed_by = text(child(sc, "Tabber"));
        song.words = text(child(sc, "Words"));
        song.copyright = text(child(sc, "Copyright"));
        song.notice = text(child(sc, "Notices"));
        song.instructions = text(child(sc, "Instructions"));
    }
    if song.title.is_empty() {
        song.title = "Untitled".into();
    }
    let (tempos, ramps) = read_tempos(root);
    let (mut infos, mut tracks) = read_tracks(root, xml);
    if !infos.iter().any(|i| i.keep) {
        return Err(FormatError::Empty(
            "This file has no tracks that this app can show.".into(),
        ));
    }
    let bars_idx = index(root, "Bars", "Bar");
    let voices_idx = index(root, "Voices", "Voice");
    let beats_idx = index(root, "Beats", "Beat");
    let notes_idx = index(root, "Notes", "Note");
    let rhythms_idx = index(root, "Rhythms", "Rhythm");

    let bar_count = child(root, "MasterBars").map_or(0, |m| {
        m.children().filter(|c| c.has_tag_name("MasterBar")).count()
    });
    crate::limits::check_size(infos.len(), bar_count)?;
    // Beats read so far: many bars can name the same ones.
    let built = std::cell::Cell::new(0usize);
    let mut master = vec![];
    let mut num = 4u8;
    let mut den = 4u8;
    let mbs: Vec<Node> = child(root, "MasterBars")
        .map(|m| {
            m.children()
                .filter(|c| c.has_tag_name("MasterBar"))
                .collect()
        })
        .unwrap_or_default();
    for (mi, m) in mbs.iter().enumerate() {
        let time = text(child(*m, "Time"));
        if let Some((a, b)) = time.split_once('/') {
            num = a.trim().parse::<u8>().unwrap_or(num).max(1);
            den = b.trim().parse::<u8>().unwrap_or(den).max(1);
        }
        let mut mb = MasterBar {
            num,
            den,
            ..MasterBar::default()
        };
        if let Some(r) = child(*m, "Repeat") {
            mb.repeat_open = r.attribute("start") == Some("true");
            if r.attribute("end") == Some("true") {
                mb.repeat_close = r
                    .attribute("count")
                    .and_then(|c| c.parse::<u8>().ok())
                    .unwrap_or(2)
                    .max(2);
            }
        }
        if let Some(k) = child(*m, "Key") {
            mb.key = text(child(k, "AccidentalCount"))
                .parse::<i8>()
                .unwrap_or(0)
                .clamp(-7, 7);
            mb.key_minor = text(child(k, "Mode")) == "Minor";
        }
        mb.tempo_ramp = ramps.contains(&mi);
        if let Some(d) = child(*m, "Directions") {
            let tn = text(child(d, "Target"));
            let jn = text(child(d, "Jump"));
            mb.direction_target = DirTarget::ALL
                .iter()
                .copied()
                .find(|&c| crate::gpifwrite::direction_target_name(c) == Some(tn.as_str()))
                .unwrap_or_default();
            mb.direction_jump = DirJump::ALL
                .iter()
                .copied()
                .find(|&c| crate::gpifwrite::direction_jump_name(c) == Some(jn.as_str()))
                .unwrap_or_default();
        }
        // Fermatas: offsets as a number of quarter notes from the bar's start (`1/2` is an eighth).
        let fermata_ticks: Vec<(u32, f32)> = child(*m, "Fermatas")
            .map(|f| {
                f.children()
                    .filter(|c| c.has_tag_name("Fermata"))
                    .filter_map(|c| {
                        let o = text(child(c, "Offset"));
                        let (a, b) = o.split_once('/')?;
                        let (a, b) = (
                            a.trim().parse::<u64>().ok()?,
                            b.trim().parse::<u64>().ok()?.max(1),
                        );
                        let len = text(child(c, "Length"))
                            .trim()
                            .parse::<f32>()
                            .ok()
                            .filter(|l| l.is_finite());
                        // Guitar Pro 8 gives every fermata the type Medium and tells them apart by length;
                        // a file with no length falls back on the type.
                        let by_type = match text(child(c, "Type")).trim() {
                            "Short" => 0.0,
                            "Long" => 1.0,
                            _ => Beat::FERMATA_MEDIUM,
                        };
                        Some((
                            num::fit::<u32>(a * QUARTER as u64 / b),
                            len.unwrap_or(by_type).clamp(0.0, 1.0),
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        mb.double_bar = child(*m, "DoubleBar").is_some();
        mb.endings = text(child(*m, "AlternateEndings"))
            .split_whitespace()
            .filter_map(|x| x.parse::<u8>().ok())
            .filter(|x| (1..=8).contains(x))
            .fold(0u8, |a, x| a | (1 << (x - 1)));
        let feel = text(child(*m, "TripletFeel"));
        mb.triplet_feel = feel.contains("Triplet");
        if let Some(s) = child(*m, "Section") {
            let t = text(child(s, "Text"));
            let l = text(child(s, "Letter"));
            let name = if !t.is_empty() { t } else { l };
            if !name.is_empty() {
                mb.marker = Some(name);
            }
        }
        if let Some(&(_, t)) = tempos.iter().find(|(b, _)| *b == mi && mi > 0) {
            mb.tempo = Some(t);
        }
        let bar_list = text(child(*m, "Bars"));
        let bar_ids: Vec<&str> = bar_list.split_whitespace().collect();
        for (ti, info) in infos.iter().enumerate() {
            let mut bar = Bar::new(vec![]);
            if info.keep {
                let nstr = tracks[ti].tuning.len();
                let virt = !tracks[ti].has_strings();
                let strings = info.tunings.first().map(Vec::as_slice).unwrap_or_default();
                // A voice's beats. Grace notes come as short beats just before the note they
                // lead into.
                let read_voice = |voice: Node, strings: &[u8]| {
                    let mut beats = vec![];
                    let mut grace: Vec<Note> = vec![];
                    // How the grace notes before a beat are played: on the beat, how long, how loud.
                    let mut grace_play = (false, Dur::ThirtySecond, Dynamic::Mf);
                    for bid in text(child(voice, "Beats")).split_whitespace() {
                        built.set(built.get() + 1);
                        if built.get() > crate::limits::MAX_BEATS {
                            break;
                        }
                        let Some(bt) = beats_idx.get(bid) else {
                            continue;
                        };
                        let mut b = read_beat(
                            *bt,
                            &rhythms_idx,
                            &notes_idx,
                            nstr,
                            &info.chords,
                            virt,
                            &info.kit,
                            strings,
                        );
                        if child(*bt, "GraceNotes").is_some() {
                            grace_play =
                                (text(child(*bt, "GraceNotes")) == "OnBeat", b.dur, b.dynamic);
                            grace = b.notes;
                            continue;
                        }
                        if nstr == 6 && !virt {
                            diagram_of(&mut b, info.chords.get(&text(child(*bt, "Chord"))));
                        }
                        let beat_dynamic = b.dynamic;
                        let mut on_beat = false;
                        for g in grace.drain(..) {
                            let target = if virt {
                                b.notes.first_mut()
                            } else {
                                b.note_on_mut(g.string)
                            };
                            if let Some(n) = target {
                                n.grace = Some(g.fret);
                                n.fx.grace_dead = g.dead;
                                n.fx.grace_move = if g.slide {
                                    1
                                } else if g.hammer {
                                    3
                                } else if g.bend > 0 {
                                    2
                                } else {
                                    0
                                };
                                n.fx.grace_len = if grace_play.1 == Dur::Sixteenth { 3 } else { 0 };
                                // Only a dynamic of its own is kept; the beat's is the usual.
                                if grace_play.2 != beat_dynamic
                                    && let Some(k) =
                                        Dynamic::ALL.iter().position(|&d| d == grace_play.2)
                                {
                                    n.fx.grace_dyn = num::fit::<u8>(k + 1);
                                }
                                on_beat = grace_play.0;
                            }
                        }
                        b.fx.grace_on_beat = on_beat;
                        beats.push(b);
                    }
                    beats
                };
                if let Some(bn) = bar_ids
                    .get(info.staff_offset)
                    .and_then(|id| bars_idx.get(*id))
                {
                    crate::gpkeep::read_bar(*bn, xml, 0, &mut bar);
                    if tracks[ti].grand() {
                        crate::gpkeep::read_grand_clef(*bn, xml, 0, &mut bar);
                    }
                    // A clef other than the instrument's usual one.
                    let track = &tracks[ti];
                    let sign = ClefSign::ALL
                        .into_iter()
                        .find(|s| s.name() == text(child(*bn, "Clef")));
                    let ottava = match text(child(*bn, "Ottavia")).as_str() {
                        "8va" => 1,
                        "15ma" => 2,
                        "8vb" => -1,
                        "15mb" => -2,
                        _ => 0,
                    };
                    bar.clef = sign.map(|sign| BarClef { sign, ottava }).filter(|c| {
                        track.clef() != Clef::Percussion
                            && !track.grand()
                            && *c != track.usual_bar_clef()
                    });
                    // The sign for "repeat the previous bar" (or the previous two).
                    bar.simile = match text(child(*bn, "SimileMark")).as_str() {
                        "Simple" => Simile::One,
                        "FirstOfDouble" | "SecondOfDouble" => Simile::Two,
                        _ => Simile::None,
                    };
                    let voice_list = text(child(*bn, "Voices"));
                    if bar.simile == Simile::None
                        && !tracks[ti].grand()
                        && voice_list
                            .split_whitespace()
                            .all(|v| v.parse::<i32>().is_ok_and(|n| n < 0))
                    {
                        crate::gpkeep::keep_blank(&mut bar);
                    }
                    for (vk, vid) in voice_list.split_whitespace().take(VOICES).enumerate() {
                        let Some(vn) = voices_idx.get(vid) else {
                            continue;
                        };
                        let beats = read_voice(*vn, strings);
                        if vk == 0 {
                            bar.beats = beats;
                        } else if !beats.is_empty() {
                            bar.pad_voices();
                            bar.voices[vk - 1] = beats;
                        }
                    }
                }
                if tracks[ti].grand()
                    && let Some(bn) = bar_ids
                        .get(info.staff_offset + 1)
                        .and_then(|id| bars_idx.get(*id))
                {
                    crate::gpkeep::read_bar(*bn, xml, 1, &mut bar);
                    crate::gpkeep::read_grand_clef(*bn, xml, 1, &mut bar);
                    let lower = info.tunings.get(1).map(Vec::as_slice).unwrap_or_default();
                    for vid in text(child(*bn, "Voices")).split_whitespace().take(VOICES) {
                        if let Some(vn) = voices_idx.get(vid) {
                            add_lower_voice(&mut bar, read_voice(*vn, lower), nstr);
                        }
                    }
                }
            }
            if bar.beats.is_empty() {
                bar.beats = vec![Beat::rest(Dur::Whole)];
            }
            if ti == 0 {
                // A fermata sits on the beat that starts at its place, or else on the beat sounding
                // there (it is on the bar in Guitar Pro, which has beats on other tracks to put it on).
                let mut tick = 0;
                for b in bar.beats.iter_mut() {
                    let end = tick + b.ticks();
                    if let Some((_, len)) = fermata_ticks
                        .iter()
                        .find(|(t, _)| *t == tick)
                        .or_else(|| fermata_ticks.iter().find(|(t, _)| *t > tick && *t < end))
                    {
                        b.fermata = true;
                        b.fermata_len = *len;
                    }
                    tick = end;
                }
            }
            tracks[ti].bars.push(bar);
        }
        if built.get() > crate::limits::MAX_BEATS {
            return Err(crate::limits::TooLarge::UNPACKED.into());
        }
        crate::gpkeep::read_master_bar(*m, xml, &mut mb);
        master.push(mb);
    }
    for (track, info) in tracks.iter_mut().zip(&mut infos) {
        crate::gpkeep::place_changes(&mut track.bars, std::mem::take(&mut info.changes));
        // In the order of the collection.
        let mut items: Vec<(&String, &ChordItem)> = info.chords.iter().collect();
        items.sort_by_key(|(id, _)| (id.len(), id.as_str()));
        let chords = items.into_iter().map(|(_, c)| crate::gpkeep::KeptChord {
            name: c.name.clone(),
            inner: c.inner.clone(),
            frets: c.placed.clone(),
            shape: None,
        });
        crate::gpkeep::keep_chords(track, chords.collect());
        crate::sounds::place(track, &info.switches);
        crate::sounds::place_inside(track, &info.inside);
    }
    if let Some(&(_, t)) = tempos.iter().find(|(b, _)| *b == 0) {
        song.tempo = t;
    } else if let Some(&(_, t)) = tempos.first() {
        song.tempo = t;
    }
    song.master = master;
    song.tracks = tracks
        .into_iter()
        .zip(infos.iter())
        .filter(|(_, i)| i.keep)
        .map(|(t, _)| t)
        .collect();
    song.normalize();
    Ok(song)
}

/// Every track of the score, with what the bars will need to know of it.
fn read_tracks(root: Node, xml: &str) -> (Vec<TrackInfo>, Vec<Track>) {
    // Guitar Pro's versions have three parts; these two are ours. Before "7.0" every track
    // without pedals was saved as a MIDI one, so that says nothing.
    let version = text(child(root, "GPVersion"));
    let adua_wrote = matches!(version.trim(), "7" | "7.0");
    let engines_count = version.trim() != "7";
    // Tracks.
    let mut infos = vec![];
    let mut tracks = vec![];
    let mut staff_offset = 0;
    if let Some(ts) = child(root, "Tracks") {
        for (k, t) in ts
            .children()
            .filter(|c| c.has_tag_name("Track"))
            .enumerate()
        {
            let staves = child(t, "Staves")
                .map(|s| s.children().filter(|c| c.has_tag_name("Staff")).count())
                .unwrap_or(1)
                .max(1);
            let mut tuning: Vec<u8> = vec![];
            let mut capo = 0u8;
            let mut tuning_flat = true;
            let mut partial = 0u8;
            let mut partial_bits = String::new();
            let mut tuning_label = String::new();
            let mut tuning_label_visible = true;
            let mut chords = HashMap::new();
            let mut palette: Vec<(String, String)> = vec![];
            for p in t.descendants().filter(|d| d.has_tag_name("Property")) {
                match p.attribute("name") {
                    Some("Tuning") if tuning.is_empty() => {
                        tuning_flat = child(p, "Flat").is_some();
                        tuning_label = text(child(p, "Label"));
                        tuning_label_visible = text(child(p, "LabelVisible")) != "false";
                        let mut v: Vec<u8> = text(child(p, "Pitches"))
                            .split_whitespace()
                            .filter_map(|x| x.parse::<i32>().ok())
                            .map(|x| x.clamp(0, 127) as u8)
                            .collect();
                        v.reverse();
                        tuning = v;
                    }
                    Some("CapoFret") => {
                        capo = text(child(p, "Fret"))
                            .parse::<i32>()
                            .unwrap_or(0)
                            .clamp(0, 24) as u8
                    }
                    Some("PartialCapoFret") => {
                        partial = text(child(p, "Fret"))
                            .parse::<i32>()
                            .unwrap_or(0)
                            .clamp(0, 24) as u8
                    }
                    Some("PartialCapoStringFlags") => partial_bits = text(child(p, "Bitset")),
                    Some("DiagramCollection") | Some("DiagramWorkingSet") => {
                        for it in p.descendants().filter(|d| d.has_tag_name("Item")) {
                            let Some(name) = it.attribute("name") else {
                                continue;
                            };
                            if let Some(id) = it.attribute("id") {
                                chords.insert(id.to_string(), read_chord_item(it, name, xml));
                            } else {
                                // The working set: the chords the file's author keeps at hand.
                                palette
                                    .push((name.to_string(), read_chord_item(it, name, xml).inner));
                            }
                        }
                    }
                    _ => {}
                }
            }
            let twice: Vec<String> = chords
                .values()
                .filter(|c| {
                    chords
                        .values()
                        .any(|o| o.name == c.name && o.placed != c.placed)
                })
                .map(|c| c.name.clone())
                .collect();
            for c in chords.values_mut() {
                c.shared = twice.contains(&c.name);
            }
            let name = text(child(t, "Name"));
            let inst_type = t
                .descendants()
                .find(|d| {
                    d.has_tag_name("Type")
                        && d.parent()
                            .map(|p| p.has_tag_name("InstrumentSet"))
                            .unwrap_or(false)
                })
                .map(|n| text(Some(n)).to_lowercase())
                .unwrap_or_default();
            let program = t
                .descendants()
                .find(|d| d.has_tag_name("Program"))
                .map(|n| text(Some(n)))
                .and_then(|x| x.parse::<i32>().ok())
                .unwrap_or(25);
            let drum = inst_type.contains("drum") || inst_type.contains("percussion");
            // Keyboards, voices and orchestra have a tuning in the file, and none here.
            let sound = t
                .descendants()
                .find(|d| d.has_tag_name("Path"))
                .map(|n| text(Some(n)))
                .unwrap_or_default();
            let pitched = if drum {
                None
            } else {
                crate::gpinstr::from_file(&inst_type, program.clamp(0, 127) as u8, &sound)
            };
            let keep = pitched.is_some() || tuning.len() <= 8;
            let mut tr = Track {
                name: if name.is_empty() {
                    format!("Track {}", k + 1)
                } else {
                    name.clone()
                },
                // A stringed instrument is the one its instrument set says, whatever its sound.
                instrument: match inst_type.as_str() {
                    "steelguitar" => Instrument::SteelGuitar,
                    "nylonguitar" => Instrument::NylonGuitar,
                    "electricguitar" => match program {
                        29 => Instrument::OverdriveGuitar,
                        30 | 31 => Instrument::DistortionGuitar,
                        _ => Instrument::CleanGuitar,
                    },
                    "electricbass" => Instrument::Bass,
                    "ukulele" => Instrument::Ukulele,
                    "banjo" => Instrument::Banjo,
                    _ => Instrument::from_midi_program(program.clamp(0, 127) as u8),
                },
                tuning: tuning.clone(),
                capo,
                color: TRACK_COLORS[k % TRACK_COLORS.len()],
                ..Track::default()
            };
            tr.short_name = text(child(t, "ShortName"));
            tr.icon = text(child(t, "IconId")).parse::<u8>().unwrap_or(0);
            tr.tuning_flat = tuning_flat;
            tr.partial_capo = partial;
            // One digit per string, the lowest string first.
            let n = partial_bits.len();
            tr.partial_capo_strings = partial_bits
                .chars()
                .enumerate()
                .filter(|(_, c)| *c == '1')
                .map(|(k, _)| n - 1 - k)
                .filter(|&s| s < 8)
                .fold(0u8, |a, s| a | (1 << s));
            tr.tuning_label = tuning_label;
            tr.tuning_label_visible = tuning_label_visible;
            tr.palm_mute = text(child(t, "PalmMute"))
                .parse::<f32>()
                .unwrap_or(0.0)
                .clamp(0.0, 1.0);
            tr.accentuation = text(child(t, "AutoAccentuation"))
                .parse::<f32>()
                .unwrap_or(0.0)
                .clamp(0.0, 1.0);
            // Flags: an empty element when on (older files may say true/false).
            tr.auto_let_ring = child(t, "LetRingThroughout")
                .map(|n| text(Some(n)) != "false")
                .unwrap_or(false);
            tr.auto_brush = child(t, "AutoBrush")
                .map(|n| text(Some(n)) != "false")
                .unwrap_or(false);
            let style = text(child(t, "PlayingStyle"));
            // The semitones from written to sounding pitch.
            if let Some(el) = child(t, "Transpose") {
                let number = |tag: &str| text(child(el, tag)).trim().parse::<i32>().unwrap_or(0);
                // A file may name any number, so the sum mustn't overflow.
                let semitones = number("Chromatic")
                    .saturating_add(number("Octave").saturating_mul(12))
                    .clamp(-48, 48);
                tr.set_transposition(num::fit::<i8>(semitones));
            }
            // An empty element when on.
            tr.stringed = child(t, "UseOneChannelPerString").is_some();
            tr.plays_midi = engines_count && text(child(t, "AudioEngineState")).trim() == "MIDI";
            // The sound the track starts with.
            if let Some(el) = t
                .descendants()
                .find(|d| d.has_tag_name("Sound") && child(*d, "MIDI").is_some())
            {
                let midi = child(el, "MIDI");
                let number = |tag: &str| {
                    midi.map(|m| text(child(m, tag)))
                        .and_then(|x| x.trim().parse::<u8>().ok())
                        .unwrap_or(0)
                        .min(127)
                };
                let patch = Patch {
                    program: number("Program"),
                    msb: number("MSB"),
                    lsb: number("LSB"),
                    label: text(child(el, "Label")),
                };
                // Our own files name the sound where no label was chosen.
                let ours = (adua_wrote || text(child(el, "Path")).starts_with("Midi/"))
                    && patch.label == text(child(el, "Name"));
                tr.effects = crate::gpeffects::read(el);
                tr.set_patch(if ours {
                    Patch {
                        label: String::new(),
                        ..patch
                    }
                } else {
                    patch
                });
            }
            // Further sounds and the changes between them (a drum track's are its kits).
            let (further, switches, inside) = crate::gpsounds::read(t);
            tr.sounds = further;
            if let Some(el) = child(t, "MidiConnection") {
                let number = |tag: &str, most: u8| {
                    text(child(el, tag))
                        .trim()
                        .parse::<u8>()
                        .unwrap_or(0)
                        .min(most)
                };
                tr.midi = Some(MidiSetup {
                    port: number("Port", num::fit::<u8>(crate::midi::PORTS) - 1),
                    channel: number("PrimaryChannel", 15),
                    effects: number("SecondaryChannel", 15),
                    per_string: text(child(el, "ForeOneChannelPerString")).trim() == "true",
                });
            }
            tr.playing_style = num::fit::<u8>(
                PLAYING_STYLES
                    .iter()
                    .position(|p| p.1 == style)
                    .unwrap_or(0),
            );
            // Mixer: the channel strip holds the equalizer (0-9), pan (11) and volume (12), from 0 to 1.
            if let Some(ps) = t.descendants().find(|d| {
                d.has_tag_name("Parameters")
                    && d.parent()
                        .map(|p| p.has_tag_name("ChannelStrip"))
                        .unwrap_or(false)
            }) {
                let v: Vec<f32> = text(Some(ps))
                    .split_whitespace()
                    .filter_map(|x| x.parse::<f32>().ok())
                    .collect();
                if v.len() > 12 {
                    tr.pan = (v[11] * 2.0 - 1.0).clamp(-1.0, 1.0);
                    tr.volume = v[12].clamp(0.0, 1.0);
                    // The track equalizer: nine knobs (stored right to left) and On (9).
                    for (k, &gi) in EQ_GPIF_INDEX.iter().enumerate() {
                        tr.equalizer.knobs[k] = v[gi].clamp(0.0, 1.0);
                    }
                    tr.equalizer.on = v[9] >= 0.5;
                }
            }
            match text(child(t, "PlaybackState")).as_str() {
                "Solo" => tr.solo = true,
                "Mute" => tr.mute = true,
                _ => {}
            }
            if let Some(ly) = child(t, "Lyrics")
                && let Some(line) = ly.children().find(|c| c.has_tag_name("Line"))
            {
                tr.lyrics = text(child(line, "Text"));
                tr.lyrics_bar = text(child(line, "Offset")).parse::<usize>().unwrap_or(0);
            }
            let col: Vec<u8> = text(child(t, "Color"))
                .split_whitespace()
                .filter_map(|x| x.parse::<u8>().ok())
                .collect();
            if col.len() >= 3 {
                tr.color = [col[0], col[1], col[2]];
            }
            if !tuning.is_empty()
                && (inst_type.contains("bass")
                    || name.to_lowercase().contains("bass")
                    || tuning.iter().min().map(|&m| m < 36).unwrap_or(false) && tuning.len() <= 5)
            {
                tr.instrument = Instrument::Bass;
            }
            // The instrument family named in the file (e.g. ukulele, banjo, cello).
            if let Some(i) = Instrument::ALL
                .iter()
                .copied()
                .find(|&i| crate::gpifwrite::inst_type(i).0.to_lowercase() == inst_type)
                && crate::gpifwrite::inst_type(tr.instrument).0 != crate::gpifwrite::inst_type(i).0
                && i.has_strings_kind() == !tuning.is_empty()
            {
                tr.instrument = i;
            }
            // A mandolin: four courses, with the mandolin icon or the sound we name it by.
            if tuning.len() == 4
                && (inst_type == "mandolin"
                    || inst_type == "steelguitar"
                        && (tr.icon == 11
                            || sound == "Midi/Mandolin"
                            || sound == "Stringed/Other Stringed Instruments/Mandolin"))
            {
                tr.instrument = Instrument::Mandolin;
            }
            if drum {
                tr.instrument = Instrument::Drums;
            } else if let Some(i) = pitched {
                tr.instrument = i;
            } else if !tuning.is_empty() && !tr.has_strings() {
                // Tuned tracks are played on strings, whatever their sound.
                tr.instrument = if inst_type.contains("bass") {
                    Instrument::Bass
                } else {
                    Instrument::CleanGuitar
                };
            } else if tuning.is_empty() {
                let low = inst_type.as_str();
                tr.instrument =
                    if low.contains("voice") || low.contains("vocal") || low.contains("choir") {
                        Instrument::LeadVocals
                    } else if tr.has_strings() {
                        Instrument::Piano
                    } else {
                        tr.instrument
                    };
            }
            if drum || pitched.is_some() || tuning.is_empty() {
                tr.tuning = tr.instrument.default_tuning();
                tr.frets = 127;
                tr.capo = 0;
                tr.grand_staff = staves > 1 && tr.kind() == InstrumentType::Keyboard;
            }
            let bars = child(root, "MasterBars").map_or(0, |m| {
                m.children().filter(|c| c.has_tag_name("MasterBar")).count()
            });
            let (mut kept, changes) = crate::gpkeep::read_track(t, xml, &tr, bars);
            // Only the working set's chords the collection doesn't have: it writes the others.
            let shape = |inner: &str| {
                inner
                    .split("<Property")
                    .next()
                    .unwrap_or_default()
                    .to_string()
            };
            palette.retain(|(n, i)| {
                !chords
                    .values()
                    .any(|c| &c.name == n && shape(&c.inner) == shape(i))
            });
            kept.keep_palette(palette);
            tr.kept = Some(crate::kept::Kept::new(kept));
            infos.push(TrackInfo {
                keep,
                staff_offset,
                chords,
                kit: if drum { kit_sounds(t) } else { vec![] },
                tunings: if pitched.is_some() {
                    staff_strings(t)
                } else {
                    vec![]
                },
                changes,
                switches,
                inside,
            });
            tracks.push(tr);
            staff_offset += staves;
        }
    }
    (infos, tracks)
}

/// The tempo changes, and the bars where a tempo ramps.
fn read_tempos(root: Node) -> (Vec<(usize, u32)>, Vec<usize>) {
    // Tempo changes.
    let mut tempos: Vec<(usize, u32)> = vec![];
    let mut ramps: Vec<usize> = vec![];
    if let Some(autos) = path(root, &["MasterTrack", "Automations"]) {
        for a in autos.children().filter(|c| c.has_tag_name("Automation")) {
            if text(child(a, "Type")) == "Tempo" {
                let bar = text(child(a, "Bar")).parse::<usize>().unwrap_or(0);
                let v = text(child(a, "Value"))
                    .split_whitespace()
                    .next()
                    .and_then(|x| x.parse::<f32>().ok())
                    .unwrap_or(120.0);
                tempos.push((bar, num::whole::<u32>(v.round().clamp(20.0, 400.0))));
                if text(child(a, "Linear")) == "true" {
                    ramps.push(bar);
                }
            }
        }
    }
    (tempos, ramps)
}

/// Adds a voice of a grand staff's lower staff to the bar, which holds both staves' notes. It
/// joins the voice that has the same rhythm and room for its notes; otherwise it takes a voice
/// that is still free, past the ones that can be edited if need be.
fn add_lower_voice(bar: &mut Bar, beats: Vec<Beat>, most_notes: usize) {
    if beats.iter().all(|b| b.is_rest()) {
        return;
    }
    bar.pad_voices();
    let fits = |other: &[Beat]| {
        other.len() == beats.len()
            && other
                .iter()
                .zip(&beats)
                .all(|(a, b)| a.ticks() == b.ticks() && a.notes.len() + b.notes.len() <= most_notes)
    };
    if let Some(v) = (0..STORED_VOICES).find(|&v| fits(bar.voice(v))) {
        for (low, up) in beats.into_iter().zip(bar.voice_mut(v).iter_mut()) {
            for mut n in low.notes {
                n.string = num::fit::<u8>(up.notes.len());
                up.notes.push(n);
            }
        }
    } else if let Some(slot) = bar
        .voices
        .iter()
        .position(|v| v.iter().all(|b| b.is_rest()))
    {
        bar.voices[slot] = beats;
    } else if bar.voices.len() < STORED_VOICES - 1 {
        bar.voices.push(beats);
    }
}

#[allow(clippy::too_many_arguments)]
fn read_beat(
    bt: Node,
    rhythms: &HashMap<String, Node>,
    notes: &HashMap<String, Node>,
    nstr: usize,
    chords: &HashMap<String, ChordItem>,
    virt: bool,
    kit: &[Option<u8>],
    strings: &[u8],
) -> Beat {
    let mut beat = Beat::rest(Dur::Quarter);
    if let Some(r) = child(bt, "Rhythm")
        .and_then(|r| r.attribute("ref"))
        .and_then(|id| rhythms.get(id))
    {
        beat.dur = match text(child(*r, "NoteValue")).as_str() {
            "Whole" => Dur::Whole,
            "Half" => Dur::Half,
            "Eighth" => Dur::Eighth,
            "16th" => Dur::Sixteenth,
            "32nd" => Dur::ThirtySecond,
            "64th" | "128th" | "256th" => Dur::SixtyFourth,
            _ => Dur::Quarter,
        };
        if let Some(d) = child(*r, "AugmentationDot") {
            match d.attribute("count").unwrap_or("1") {
                "0" => {}
                "2" => beat.double_dot = true,
                _ => beat.dotted = true,
            }
        }
        if let Some(t) = child(*r, "PrimaryTuplet") {
            beat.tuplet = t
                .attribute("num")
                .and_then(|x| x.parse::<u8>().ok())
                .filter(|&n| crate::model::tuplet_time(n) > 0)
                .unwrap_or(0);
        }
    }
    beat.dynamic = match text(child(bt, "Dynamic")).as_str() {
        "PPP" => Dynamic::Ppp,
        "PP" => Dynamic::Pp,
        "P" => Dynamic::P,
        "MP" => Dynamic::Mp,
        "F" => Dynamic::F,
        "FF" => Dynamic::Ff,
        "FFF" => Dynamic::Fff,
        _ => Dynamic::Mf,
    };
    beat.hairpin = match text(child(bt, "Hairpin")).as_str() {
        "Crescendo" => Hairpin::Crescendo,
        "Decrescendo" | "Diminuendo" => Hairpin::Diminuendo,
        _ => Hairpin::None,
    };
    if let Some(l) = child(bt, "Lyrics").and_then(|l| child(l, "Line")) {
        let t = text(Some(l));
        if !t.trim().is_empty() {
            beat.lyric = Some(t);
        }
    }
    let ft = text(child(bt, "FreeText"));
    if !ft.is_empty() {
        beat.text = Some(ft);
    }
    let chord = chords
        .get(&text(child(bt, "Chord")))
        .filter(|c| !c.name.trim().is_empty());
    if let Some(c) = chord {
        beat.chord = Some(c.name.clone());
        beat.chord_diagram = c.show_diagram;
        beat.chord_name_hidden = !c.show_name;
    }
    let bp = props(bt);
    if let Some(b) = bp.get("Brush") {
        beat.stroke = match text(child(*b, "Direction")).as_str() {
            "Up" => Stroke::Up,
            "Down" => Stroke::Down,
            _ => Stroke::None,
        };
    }
    let beat_vib = child(bt, "Vibrato").is_some();
    beat.ottava = match text(child(bt, "Ottavia")).as_str() {
        "8va" => 1,
        "15ma" => 2,
        "8vb" => -1,
        "15mb" => -2,
        _ => 0,
    };
    beat.tremolo = child(bt, "Tremolo").is_some();
    beat.fade_in = text(child(bt, "Fadding")) == "FadeIn";
    // Legato: the slur starts on this beat.
    let legato_origin = child(bt, "Legato").and_then(|l| l.attribute("origin")) == Some("true");
    let mut scrape = 0u8;
    beat.fx.wah = match text(child(bt, "Wah")).as_str() {
        "Open" => 1,
        "Closed" => 2,
        _ => 0,
    };
    beat.fx.timer = child(bt, "Timer").is_some();
    // The whammy bar: three values with where along the beat each is reached, in percent.
    if let Some(w) = child(bt, "Whammy") {
        let at = |k: &str| {
            w.attribute(k)
                .and_then(|x| x.parse::<f32>().ok())
                .unwrap_or(0.0)
        };
        let point = |offset: &str, value: &str| {
            (
                num::whole::<u8>((at(offset).clamp(0.0, 100.0) * 0.6).round()),
                num::whole::<i16>(at(value).round()),
            )
        };
        let mut pts = vec![
            point("originOffset", "originValue"),
            point("middleOffset1", "middleValue"),
            point("middleOffset2", "middleValue"),
            point("destinationOffset", "destinationValue"),
        ];
        // Two values at one place are one point.
        pts.dedup();
        beat.fx.set_whammy_points(&pts);
    }
    beat.fx.golpe = match text(child(bt, "Golpe")).as_str() {
        "Finger" => 1,
        "Thumb" => 2,
        _ => 0,
    };
    beat.fx.arpeggio = match text(child(bt, "Arpeggio")).as_str() {
        "Down" => 1,
        "Up" => 2,
        _ => 0,
    };
    // The arpeggio's duration and start time.
    if beat.fx.arpeggio != 0
        && let Some(xp) = child(bt, "XProperties")
    {
        for p in xp.children().filter(|c| c.has_tag_name("XProperty")) {
            match p.attribute("id") {
                Some("687931393") => {
                    if let Ok(v) = text(child(p, "Int")).trim().parse::<u16>() {
                        beat.fx.arp_len = v.clamp(30, 1920);
                    }
                }
                Some("687931394") => {
                    if let Ok(v) = text(child(p, "Float")).trim().parse::<f32>() {
                        beat.fx.arp_falls = (1.0 - v).clamp(0.0, 1.0);
                    }
                }
                _ => {}
            }
        }
    }
    // A stem the person forced (Guitar Pro's own choice, in `TransposedPitchStemOrientation`, isn't).
    beat.fx.stem = match text(child(bt, "UserTransposedPitchStemOrientation")).trim() {
        "Upward" => 1,
        "Downward" => 2,
        _ => 0,
    };
    // The pickup settings: Guitar Pro writes them on every beat, at 0.5 unless they were changed.
    let pickup = |name: &str| {
        bp.get(name)
            .and_then(|p| text(child(*p, "Float")).trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && (v - 0.5).abs() > 0.0005)
            .map(|v| v.clamp(0.0, 1.0))
    };
    (beat.fx.pickup_volume, beat.fx.pickup_tone) =
        (pickup("PrimaryPickupVolume"), pickup("PrimaryPickupTone"));
    if bp.contains_key("Tapped") {
        beat.technique = Technique::Tap;
    } else if bp.contains_key("Slapped") {
        beat.technique = Technique::Slap;
    } else if bp.contains_key("Popped") {
        beat.technique = Technique::Pop;
    }
    if let Some(ps) = bp.get("PickStroke") {
        beat.pick = match text(child(*ps, "Direction")).as_str() {
            "Down" => PickStroke::Down,
            "Up" => PickStroke::Up,
            _ => PickStroke::None,
        };
    }
    for nid in text(child(bt, "Notes")).split_whitespace() {
        let Some(nn) = notes.get(nid) else { continue };
        let p = props(*nn);
        let mut n = if virt {
            // Instruments without strings: the note's pitch, on the next free virtual string.
            let articulation = text(child(*nn, "InstrumentArticulation"))
                .parse::<usize>()
                .ok();
            let pitch = articulation
                .and_then(|i| kit.get(i).copied().flatten())
                .map(i32::from)
                .or_else(|| {
                    p.get("Midi")
                        .map(|x| text(child(*x, "Number")))
                        .and_then(|x| x.parse::<i32>().ok())
                })
                .or_else(|| {
                    // On a tuned staff: the string's pitch and the fret.
                    let s = text(child(*p.get("String")?, "String"))
                        .parse::<usize>()
                        .ok()?;
                    let f = text(child(*p.get("Fret")?, "Fret")).parse::<i32>().ok()?;
                    Some(*strings.get(s)? as i32 + f)
                })
                .or_else(|| {
                    let cp = p.get("ConcertPitch").or_else(|| p.get("TransposedPitch"))?;
                    let pt = child(*cp, "Pitch")?;
                    let step = match text(child(pt, "Step")).as_str() {
                        "C" => 0,
                        "D" => 2,
                        "E" => 4,
                        "F" => 5,
                        "G" => 7,
                        "A" => 9,
                        "B" => 11,
                        _ => return None,
                    };
                    let acc = match text(child(pt, "Accidental")).as_str() {
                        "#" => 1,
                        "b" => -1,
                        "##" | "x" => 2,
                        "bb" => -2,
                        _ => 0,
                    };
                    let oct = text(child(pt, "Octave")).parse::<i32>().ok()?;
                    // Middle C is C5 in a Guitar Pro file.
                    Some(oct * 12 + step + acc)
                });
            let Some(pitch) = pitch else { continue };
            if beat.notes.len() >= nstr {
                continue;
            }
            Note::new(num::fit::<u8>(beat.notes.len()), pitch.clamp(0, 127) as u8)
        } else {
            let Some(s) = p
                .get("String")
                .and_then(|x| text(child(*x, "String")).parse::<usize>().ok())
            else {
                continue;
            };
            let Some(f) = p
                .get("Fret")
                .and_then(|x| text(child(*x, "Fret")).parse::<i32>().ok())
            else {
                continue;
            };
            if s >= nstr {
                continue;
            }
            Note::new(num::fit::<u8>(nstr - 1 - s), f.clamp(0, 36) as u8)
        };
        n.dead = p.contains_key("Muted");
        // A drum note's own line of the drum tab, where it isn't the one its sound usually has.
        if virt && !kit.is_empty() {
            let line = p
                .get("String")
                .and_then(|x| text(child(*x, "String")).parse::<u8>().ok())
                .filter(|&l| l < 16);
            n.fx.drum_line = line
                .filter(|&l| l != crate::drums::tab_line(crate::drums::file_number(n.fret)))
                .map_or(0, |l| l + 1);
        }
        // The spelling the file chose: a flat or a sharp on the staff.
        if let Some(pt) = p
            .get("TransposedPitch")
            .or_else(|| p.get("ConcertPitch"))
            .and_then(|x| child(*x, "Pitch"))
        {
            n.spell = match text(child(pt, "Accidental")).as_str() {
                "#" => 1,
                "b" => 2,
                "bb" => 3,
                "##" | "x" => 4,
                _ => 0,
            };
        }
        // Audio Note Settings, written only where changed.
        let number = |tag: &str| text(child(*nn, tag)).parse::<f64>().ok();
        if let Some(length) = number("Duration") {
            n.playback.percent = num::whole::<u16>((length * 100.0).round().clamp(1.0, 10000.0));
        }
        if let Some(ticks) = number("Offset") {
            n.playback.offset = num::whole::<i16>(ticks.round());
        }
        if let Some(db) = number("RelativeVelocity") {
            n.playback.db = num::whole::<i8>(db.round().clamp(-100.0, 100.0));
        }
        n.fx.lh_finger = crate::gpifwrite::finger_from_letter(&text(child(*nn, "LeftFingering")));
        n.fx.rh_finger = crate::gpifwrite::finger_from_letter(&text(child(*nn, "RightFingering")));
        n.palm_mute = p.contains_key("PalmMuted");
        n.hammer = p.contains_key("HopoOrigin");
        let htype = p
            .get("HarmonicType")
            .map(|x| text(child(*x, "HType")))
            .unwrap_or_default();
        // Guitar Pro 8's types: Natural, Artificial, Pinch, Tap, Semi and Feedback (a natural
        // harmonic here).
        if htype == "Pinch" {
            n.pinch_harmonic = true;
        } else if htype == "Artificial" {
            n.fx.art_harmonic = 1;
        } else if htype == "Tap" {
            n.fx.art_harmonic = 2;
        } else if htype == "Semi" {
            n.fx.art_harmonic = 3;
        } else {
            n.harmonic = p.contains_key("HarmonicType") || p.contains_key("HarmonicFret");
        }
        // Where an artificial, tapped or semi harmonic is touched, in frets above the note (12, an
        // octave, is the usual one and is left unset); a natural one goes by the note's own fret.
        if n.fx.art_harmonic != 0
            && let Some(hf) = p
                .get("HarmonicFret")
                .and_then(|x| text(child(*x, "HFret")).trim().parse::<f32>().ok())
            && hf.is_finite()
        {
            let rounded = num::whole::<u8>(hf.round().clamp(0.0, 127.0));
            n.fx.harmonic_fret = if rounded == 12 { 0 } else { rounded };
        }
        if let Some(sl) = p.get("Slide") {
            let flags = text(child(*sl, "Flags")).parse::<i32>().unwrap_or(0);
            n.fx.shift_slide = flags & 1 != 0;
            n.slide = flags & 2 != 0;
            n.slide_out = flags & 4 != 0;
            n.fx.slide_out_up = flags & 8 != 0;
            n.slide_in = flags & 16 != 0;
            n.fx.slide_in_above = flags & 32 != 0;
            // Pick scrape: the whole beat; its notes are muted only because of it.
            if flags & 192 != 0 {
                scrape = if flags & 128 != 0 { 1 } else { 2 };
                n.dead = false;
            }
        }
        if p.contains_key("Bended") {
            let value = |k: &str| {
                p.get(k)
                    .and_then(|x| text(child(*x, "Float")).parse::<f32>().ok())
                    .unwrap_or(0.0)
            };
            let (origin, middle, dest) = (
                value("BendOriginValue"),
                value("BendMiddleValue"),
                value("BendDestinationValue"),
            );
            // Where along the note each value is reached, in percent. Guitar Pro leaves them out
            // of a plain bend.
            let at = |k: &str, default: f32| {
                num::whole::<u8>(
                    (p.get(k).map_or(default, |_| value(k)).clamp(0.0, 100.0) * 0.6).round(),
                )
            };
            let mut pts = vec![
                (
                    at("BendOriginOffset", 0.0),
                    num::whole::<i16>(origin.round()),
                ),
                (
                    at("BendMiddleOffset1", 12.0),
                    num::whole::<i16>(middle.round()),
                ),
                (
                    at("BendMiddleOffset2", 12.0),
                    num::whole::<i16>(middle.round()),
                ),
                (
                    at("BendDestinationOffset", 100.0),
                    num::whole::<i16>(dest.round()),
                ),
            ];
            // Two values at one place are one point.
            pts.dedup();
            n.set_bend_points(&pts);
        }
        if let Some(t) = child(*nn, "Tie") {
            n.tie = t.attribute("destination") == Some("true");
        }
        n.vibrato = child(*nn, "Vibrato").is_some() || beat_vib;
        n.wide_vibrato = text(child(*nn, "Vibrato")) == "Wide";
        // A trill: its other pitch (as a fret on the same string) and its speed, which Guitar Pro 8
        // keeps in the note's extra property 688062467.
        if let Some(other) = text(child(*nn, "Trill")).trim().parse::<i32>().ok()
            && let Some(sounding) = p
                .get("Midi")
                .and_then(|x| text(child(*x, "Number")).trim().parse::<i32>().ok())
        {
            let fret = i32::from(n.fret) + other - sounding;
            if (1..=30).contains(&fret) {
                n.trill = num::fit::<u8>(fret);
                n.trill_period = child(*nn, "XProperties")
                    .into_iter()
                    .flat_map(|xp| xp.children())
                    .find(|c| {
                        c.has_tag_name("XProperty")
                            && c.attribute("id") == Some(TRILL_SPEED_PROPERTY)
                    })
                    .and_then(|c| text(child(c, "Int")).trim().parse::<i32>().ok())
                    .map_or(0, trill_period_of);
            }
        }
        n.heavy_accent = text(child(*nn, "Accent")).parse::<i32>().unwrap_or(0) & 4 != 0;
        n.let_ring = child(*nn, "LetRing").is_some();
        n.ghost = child(*nn, "AntiAccent").is_some();
        let acc = text(child(*nn, "Accent")).parse::<i32>().unwrap_or(0);
        n.staccato = acc & 1 != 0;
        n.accent = acc & 8 != 0;
        if beat.note_on(n.string).is_none() {
            beat.notes.push(n);
        }
    }
    beat.notes.sort_by_key(|n| n.string);
    if legato_origin {
        for n in &mut beat.notes {
            n.fx.legato = true;
        }
    }
    if scrape != 0 {
        beat.fx.scrape = scrape;
    }
    beat
}

/// The id of the note property that holds a trill's speed.
const TRILL_SPEED_PROPERTY: &str = "688062467";

/// A trill's speed from Guitar Pro 8's number for it, which comes from a slider with a mark for
/// each of four notes: 30 thirty-second (the far left), 117 sixteenth, 238 eighth and 480 quarter
/// (the far right), as seen on `Trill speeds.gp`. The nearest mark for any other number.
fn trill_period_of(v: i32) -> u8 {
    match v {
        360.. => 5,
        170..=359 => 4,
        70..=169 => 1,
        _ => 2,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_transposition_past_all_sense_is_brought_into_range() {
        let song = crate::model::Song::demo();
        let xml = crate::gpifwrite::gpif_xml(&song);
        let start = xml.find("<Transpose>").expect("written");
        let end = start + xml[start..].find("</Transpose>").expect("closed");
        let huge = format!(
            "{}<Transpose><Chromatic>2147483647</Chromatic><Octave>2147483647</Octave>{}",
            &xml[..start],
            &xml[end..]
        );
        assert_eq!(
            super::parse_gpif(&huge).unwrap().tracks[0].transposition(),
            48
        );
    }

    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<GPIF>
 <Score><Title><![CDATA[Test Song]]></Title><Artist><![CDATA[Someone]]></Artist></Score>
 <MasterTrack><Tracks>0</Tracks><Automations><Automation><Type>Tempo</Type><Bar>0</Bar><Value>100 2</Value></Automation></Automations></MasterTrack>
 <Tracks>
  <Track id="0"><Name><![CDATA[Lead]]></Name><Color>255 0 0</Color>
   <Staves><Staff><Properties><Property name="Tuning"><Pitches>40 45 50 55 59 64</Pitches></Property></Properties></Staff></Staves>
  </Track>
  <Track id="1"><Name><![CDATA[Drums]]></Name><InstrumentSet><Type>drumKit</Type></InstrumentSet><Staves><Staff/></Staves></Track>
 </Tracks>
 <MasterBars>
  <MasterBar><Time>4/4</Time><Repeat start="true" end="true" count="2"/><Section><Text><![CDATA[Intro]]></Text></Section><Bars>0 1</Bars></MasterBar>
 </MasterBars>
 <Bars><Bar id="0"><Voices>0 -1 -1 -1</Voices></Bar><Bar id="1"><Voices>-1 -1 -1 -1</Voices></Bar></Bars>
 <Voices><Voice id="0"><Beats>0 1</Beats></Voice></Voices>
 <Beats>
  <Beat id="0"><Rhythm ref="0"/><Notes>0 1</Notes><Dynamic>F</Dynamic></Beat>
  <Beat id="1"><Rhythm ref="0"/></Beat>
 </Beats>
 <Notes>
  <Note id="0"><Properties><Property name="String"><String>0</String></Property><Property name="Fret"><Fret>3</Fret></Property><Property name="PalmMuted"><Enable/></Property></Properties></Note>
  <Note id="1"><LetRing/><Properties><Property name="String"><String>5</String></Property><Property name="Fret"><Fret>12</Fret></Property><Property name="Bended"><Enable/></Property><Property name="BendDestinationValue"><Float>100</Float></Property></Properties></Note>
 </Notes>
 <Rhythms><Rhythm id="0"><NoteValue>Half</NoteValue></Rhythm></Rhythms>
</GPIF>"#;

    #[test]
    fn reads_gpif() {
        let s = parse_gpif(SAMPLE).unwrap();
        assert_eq!(s.title, "Test Song");
        assert_eq!(s.tempo, 100);
        // The drum track is kept, as a drum kit on the percussion staff.
        assert_eq!(s.tracks.len(), 2);
        assert_eq!(s.tracks[1].instrument, Instrument::Drums);
        assert!(!s.tracks[1].has_tab());
        assert_eq!(s.tracks[0].tuning, STANDARD_GUITAR.to_vec());
        assert_eq!(s.master[0].marker.as_deref(), Some("Intro"));
        assert_eq!(s.master[0].repeat_close, 2);
        let b = &s.tracks[0].bars[0].beats;
        assert_eq!(b.len(), 2);
        assert_eq!(b[0].dur, Dur::Half);
        assert_eq!(b[0].dynamic, Dynamic::F);
        let low = b[0].note_on(5).unwrap();
        assert_eq!(low.fret, 3);
        assert!(low.palm_mute);
        let high = b[0].note_on(0).unwrap();
        assert_eq!(high.fret, 12);
        assert_eq!(high.bend, 4);
        assert!(high.let_ring);
        assert!(b[1].is_rest());
    }

    #[test]
    fn a_whammy_dive_of_one_tone_from_guitar_pro_8_is_a_hundred_down() {
        // As Guitar Pro 8 saved Tremolo Bar > Dive left at its default (`shots/whammy-dive-1tone.gp`):
        // one whole tone is -100, reached 75% of the way along the beat, then held.
        let whammy = r#"<Whammy originValue="0.000000" middleValue="-50.000000" destinationValue="-100.000000" originOffset="0.000000" middleOffset1="35.000000" middleOffset2="35.000000" destinationOffset="75.000000" />"#;
        let xml = SAMPLE.replace(
            "<Beat id=\"1\"><Rhythm ref=\"0\"/>",
            &format!("<Beat id=\"1\"><Rhythm ref=\"0\"/>{whammy}"),
        );
        let s = parse_gpif(&xml).unwrap();
        let fx = &s.tracks[0].bars[0].beats[1].fx;
        assert!(fx.whammy);
        assert_eq!(fx.whammy_shape(), [(0, 0), (21, -50), (45, -100)]);
        let curve = fx.whammy_curve().unwrap();
        assert!(
            (curve.at(1.0) + 2.0).abs() < 1e-4,
            "two semitones down, held to the end"
        );
    }

    #[test]
    fn bcfz_literal_and_copy() {
        // Hand-built stream: literals "ab" then a back-reference copying 2 bytes.
        let mut bits: Vec<u8> = vec![];
        let push = |bits: &mut Vec<u8>, v: u32, n: u32, rev: bool| {
            for i in 0..n {
                let b = if rev {
                    (v >> i) & 1
                } else {
                    (v >> (n - 1 - i)) & 1
                };
                bits.push(num::fit::<u8>(b));
            }
        };
        push(&mut bits, 0, 1, false);
        push(&mut bits, 2, 2, true);
        push(&mut bits, b'a' as u32, 8, false);
        push(&mut bits, b'b' as u32, 8, false);
        push(&mut bits, 1, 1, false);
        push(&mut bits, 2, 4, false);
        push(&mut bits, 2, 2, true);
        push(&mut bits, 2, 2, true);
        let mut bytes = vec![];
        for ch in bits.chunks(8) {
            let mut b = 0u8;
            for (i, &x) in ch.iter().enumerate() {
                b |= x << (7 - i);
            }
            bytes.push(b);
        }
        let mut data = 4i32.to_le_bytes().to_vec();
        data.extend(bytes);
        assert_eq!(decompress_bcfz(&data).unwrap(), b"abab");
    }
}
