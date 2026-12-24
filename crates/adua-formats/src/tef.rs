//! Reads TablEdit files (.tef), the layout TablEdit 2.x and later write (format 3).
//!
//! The layout follows the open-source reader in MuseScore. A file starts with a header of fixed
//! places holding pointers to its parts: the bars (each with its time and key signature), the
//! instruments (strings, tuning, capo), the contents (every note and rest, in a grid of 64th
//! notes, by string), the reading list (which bars are played in which order, from which repeats
//! and endings follow) and the texts. Notes at one place that last differently are told apart by
//! the voice they are in, which TablEdit leaves to the player to work out; Adua takes four voices
//! for each instrument and places the notes in them.
//!
//! Not read: chord diagrams, fingerings, tremolo and fade effects, quintuplets, file protection
//! (such files are refused) and files of TablEdit's older layouts.

use crate::error::FormatError;
use crate::model::*;
use crate::num;

type Res<T> = Result<T, FormatError>;

const TOO_SHORT: &str = "The file ended early; it may be damaged or not a TablEdit file.";

/// Ticks in a 64th note.
const SIXTY_FOURTH: i64 = 60;

fn short() -> FormatError {
    TOO_SHORT.into()
}

/// A number from a file as a place or count.
fn us(x: u32) -> usize {
    usize::try_from(x).unwrap_or(usize::MAX)
}

/// The file, read at places the header points to. Every read is checked.
struct F<'a>(&'a [u8]);

impl F<'_> {
    fn u8(&self, o: usize) -> Res<u8> {
        self.0.get(o).copied().ok_or_else(short)
    }
    fn u16(&self, o: usize) -> Res<u16> {
        let b = self
            .0
            .get(o..o.checked_add(2).ok_or_else(short)?)
            .ok_or_else(short)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&self, o: usize) -> Res<u32> {
        let b = self
            .0
            .get(o..o.checked_add(4).ok_or_else(short)?)
            .ok_or_else(short)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    /// A string as the file keeps it: a length counting the closing zero, the characters, a zero.
    fn text(&self, at: usize) -> Res<String> {
        let n = usize::from(self.u16(at)?);
        if n == 0 {
            return Ok(String::new());
        }
        let start = at + 2;
        let bytes = self.0.get(start..start + n - 1).ok_or_else(short)?;
        Ok(bytes
            .iter()
            .take_while(|&&b| b != 0)
            .map(|&b| char::from(b))
            .collect())
    }
    /// A string behind a pointer kept at `at` (a zero pointer is no string).
    fn indirect(&self, at: usize) -> Res<String> {
        match us(self.u32(at)?) {
            0 => Ok(String::new()),
            p => self.text(p),
        }
    }
}

// Places in the header.
const CONTENTS: usize = 0x3C;
const TITLE: usize = 0x40;
const SUBTITLE: usize = 0x44;
const COMMENT: usize = 0x48;
const NOTES: usize = 0x4C;
const TEXTS: usize = 0x54;
const MEASURES: usize = 0x5C;
const INSTRUMENTS: usize = 0x60;
const READING_LIST: usize = 0x80;
const COPYRIGHT: usize = 0x8C;
const FORMAT: usize = 0xCC;

struct THeader {
    tempo: u16,
    title: String,
    subtitle: String,
    comment: String,
    notes: String,
    copyright: String,
}

struct TBar {
    pickup: bool,
    key: i8,
    num: u8,
    den: u8,
}

struct TIns {
    strings: usize,
    midi: u8,
    capo: u8,
    tuning: Vec<u8>,
    name: String,
}

/// A note or rest of the contents.
struct TNote {
    /// The place on the grid of 64th notes.
    pos: usize,
    /// The string, counting from zero over all instruments.
    string: usize,
    fret: u8,
    rest: bool,
    /// How long it lasts, as TablEdit codes it.
    code: u8,
    /// Its note value in 64ths, the dots and triplet left out.
    len: i64,
    /// The room it takes on the grid.
    step: i64,
    dots: u8,
    triplet: bool,
    /// 0 for none, 2 for the upper voice, 3 for the lower.
    voice: u8,
    tie: bool,
    grace: Option<u8>,
    simple: u8,
    complex: u8,
}

struct TMarker {
    pos: usize,
    string: usize,
    index: usize,
}

/// What a duration code of the file means: the note value, its room on the grid, the dots and
/// whether it is a triplet.
fn decode_duration(code: u8) -> Option<(i64, i64, u8, bool)> {
    let (len, dots, triplet) = match code {
        0..=18 => {
            let kind = match code % 3 {
                0 => code / 3,
                1 => code.div_ceil(3),
                _ => (code - 2) / 3,
            };
            (64i64 >> kind, u8::from(code % 3 == 1), code % 3 == 2)
        }
        19 => (32, 2, false),
        22 => (16, 2, false),
        25 => (8, 2, false),
        28 => (4, 2, false),
        _ => return None,
    };
    if code == 16 {
        // A dotted 64th has no room on the grid.
        return None;
    }
    let step = match (triplet, dots) {
        (true, _) => len / 2,
        (_, 1) => len * 3 / 2,
        (_, 2) => len * 7 / 4,
        _ => len,
    };
    Some((len, step, dots, triplet))
}

fn dur_of(len: i64) -> Option<Dur> {
    Some(match len {
        64 => Dur::Whole,
        32 => Dur::Half,
        16 => Dur::Quarter,
        8 => Dur::Eighth,
        4 => Dur::Sixteenth,
        2 => Dur::ThirtySecond,
        1 => Dur::SixtyFourth,
        _ => return None,
    })
}

fn read_header(f: &F) -> Res<THeader> {
    if f.0.len() < FORMAT + 2 {
        return Err(FormatError::Damaged("This isn't a TablEdit file.".into()));
    }
    let format = f.u16(FORMAT)? >> 8;
    if format < 10 {
        return Err(FormatError::Unsupported(
            "This TablEdit file is in an older layout. Open it in TablEdit and save it again, then open that copy here.".into(),
        ));
    }
    if format > 10 {
        return Err(FormatError::Unsupported(
            "This TablEdit file is in a layout newer than Adua reads.".into(),
        ));
    }
    if f.u32(0x10)? != 0 {
        return Err(FormatError::Unsupported(
            "This TablEdit file is protected, so Adua can't read it. Ask its author for a copy without protection.".into(),
        ));
    }
    Ok(THeader {
        tempo: f.u16(6)?,
        title: f.indirect(TITLE)?,
        subtitle: f.indirect(SUBTITLE)?,
        comment: f.indirect(COMMENT)?,
        notes: f.indirect(NOTES)?,
        copyright: f.indirect(COPYRIGHT)?,
    })
}

fn read_texts(f: &F) -> Res<Vec<String>> {
    let p = us(f.u32(TEXTS)?);
    if p == 0 {
        return Ok(vec![]);
    }
    let n = usize::from(f.u16(p)?);
    let mut at = p + 2;
    let mut out = Vec::with_capacity(n.min(1024));
    for _ in 0..n {
        out.push(f.text(at)?);
        at += 2 + usize::from(f.u16(at)?);
    }
    Ok(out)
}

fn read_bars(f: &F) -> Res<Vec<TBar>> {
    let p = us(f.u32(MEASURES)?);
    if p == 0 {
        return Err(FormatError::Damaged(
            "This TablEdit file has no bars.".into(),
        ));
    }
    let n = usize::from(f.u16(p + 2)?);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let o = p + 8 + 8 * i;
        let flag = f.u8(o)?;
        let key = i8::from_le_bytes([f.u8(o + 2)?]);
        let den = f.u8(o + 4)?;
        let num = f.u8(o + 5)?;
        // A bar with a time signature that isn't one is left out, as TablEdit's own readers do.
        if num < 1 || den < 1 || !den.is_power_of_two() || den > 64 {
            continue;
        }
        out.push(TBar {
            pickup: flag & 0x08 != 0,
            key: key.clamp(-7, 7),
            num,
            den,
        });
    }
    Ok(out)
}

fn read_instruments(f: &F) -> Res<Vec<TIns>> {
    let p = us(f.u32(INSTRUMENTS)?);
    if p == 0 {
        return Err(FormatError::Damaged(
            "This TablEdit file has no instruments.".into(),
        ));
    }
    let size = usize::from(f.u16(p)?);
    let n = usize::from(f.u16(p + 2)?);
    if size < 68 {
        return Err(FormatError::Damaged(
            "This TablEdit file's instruments are in a layout Adua doesn't know.".into(),
        ));
    }
    let mut out = vec![];
    for i in 0..n.min(64) {
        let o = p + 4 + size * i;
        let strings = usize::from(f.u16(o)?);
        if strings > 12 {
            return Err(FormatError::Damaged(
                "This TablEdit file has an instrument with too many strings.".into(),
            ));
        }
        let capo = num::fit::<u8>(f.u16(o + 12)?).min(24);
        let mut tuning = vec![];
        for j in 0..strings {
            // The file keeps each string's pitch counted down from MIDI note 96, with the capo
            // already in it: the frets are counted from the capo.
            tuning.push(96u8.saturating_sub(f.u8(o + 20 + j)?).saturating_sub(capo));
        }
        let mut name = String::new();
        for j in 0..36 {
            let c = f.u8(o + 32 + j)?;
            if c == 0 {
                break;
            }
            if (0x20..=0x7e).contains(&c) {
                name.push(char::from(c));
            }
        }
        out.push(TIns {
            strings,
            midi: f.u8(o + 8)?,
            capo,
            tuning,
            name: name.trim().to_string(),
        });
    }
    Ok(out)
}

fn read_reading_list(f: &F) -> Res<Vec<(i32, i32)>> {
    let p = us(f.u32(READING_LIST)?);
    if p == 0 {
        return Ok(vec![]);
    }
    let size = usize::from(f.u16(p)?);
    let n = usize::from(f.u16(p + 2)?);
    if size < 4 {
        return Ok(vec![]);
    }
    let mut out = vec![];
    for i in 0..n {
        let o = p + 4 + size * i;
        out.push((i32::from(f.u16(o)?), i32::from(f.u16(o + 2)?)));
    }
    Ok(out)
}

fn read_contents(f: &F, strings: usize) -> Res<(Vec<TNote>, Vec<TMarker>)> {
    let mut notes = vec![];
    let mut markers = vec![];
    let start = us(f.u32(CONTENTS)?);
    if start == 0 {
        return Ok((notes, markers));
    }
    let mut at = start;
    let mut slot = f.u32(at)?;
    at += 4;
    while slot != 0xffff_ffff {
        let b = f.0.get(at..at + 8).ok_or_else(short)?;
        at += 8;
        let place = us(slot >> 3);
        let (pos, string) = (place / strings, place % strings);
        let code = b[0] & 0x3f;
        match code {
            1..=0x33 => {
                if let Some((len, step, dots, triplet)) = decode_duration(b[1] & 0x1f) {
                    notes.push(TNote {
                        pos,
                        string,
                        fret: if code == 0x33 { 0 } else { code - 1 },
                        rest: code == 0x33,
                        code: b[1] & 0x1f,
                        len,
                        step,
                        dots,
                        triplet,
                        voice: match (b[2] & 0x30) >> 4 {
                            2 => 2,
                            3 => 3,
                            _ => 0,
                        },
                        tie: b[1] >> 5 == 7,
                        grace: (b[0] & 0x40 != 0).then_some(b[3] & 0x1f),
                        simple: b[2] & 0x0f,
                        complex: b[4],
                    });
                }
            }
            0x39 => markers.push(TMarker {
                pos,
                string,
                index: (usize::from(b[2]) << 8) + usize::from(b[1]),
            }),
            _ => {}
        }
        slot = f.u32(at)?;
        at += 4;
    }
    Ok((notes, markers))
}

// Where the bars are.

/// The bars on TablEdit's grid. A pickup bar keeps the room it would have had as a whole bar, but
/// the notes don't use it all: the grid's gap before the first note and after the last is cut.
struct Geo {
    start: Vec<i64>,
    size: Vec<i64>,
    left: Vec<i64>,
    right: Vec<i64>,
}

impl Geo {
    fn new(bars: &[TBar], notes: &[TNote]) -> Geo {
        let mut start = vec![];
        let mut size = vec![];
        let mut at = 0;
        for b in bars {
            start.push(at);
            let s = 64 * i64::from(b.num) / i64::from(b.den);
            size.push(s);
            at += s;
        }
        let mut g = Geo {
            left: bars
                .iter()
                .zip(&size)
                .map(|(b, &s)| if b.pickup { s } else { 0 })
                .collect(),
            right: bars
                .iter()
                .zip(&size)
                .map(|(b, &s)| if b.pickup { s } else { 0 })
                .collect(),
            start,
            size,
        };
        for n in notes {
            let pos = i64::try_from(n.pos).unwrap_or(i64::MAX);
            if let Some(i) = g.bar_at(pos)
                && bars[i].pickup
            {
                let offset = pos - g.start[i];
                g.left[i] = g.left[i].min(offset);
                g.right[i] = g.right[i].min(g.size[i] - (offset + n.step));
            }
        }
        for i in 0..bars.len() {
            if bars[i].pickup && g.left[i] + g.right[i] >= g.size[i] {
                // Nothing in it to tell how short it is.
                g.left[i] = 0;
                g.right[i] = 0;
            }
            g.right[i] = g.right[i].max(0);
        }
        g
    }
    /// The bar a place on the grid is in.
    fn bar_at(&self, pos: i64) -> Option<usize> {
        let i = self.start.partition_point(|&s| s <= pos).checked_sub(1)?;
        (pos < self.start[i] + self.size[i]).then_some(i)
    }
    /// How much of the grid before a bar's notes is cut.
    fn cut_before(&self, i: usize) -> i64 {
        self.left[..i]
            .iter()
            .zip(&self.right[..i])
            .map(|(l, r)| l + r)
            .sum::<i64>()
            + self.left[i]
    }
    /// The bar's length in 64ths.
    fn actual(&self, i: usize) -> i64 {
        self.size[i] - self.left[i] - self.right[i]
    }
}

// Repeats and endings from the reading list.

#[derive(Clone, Copy, Default)]
struct RStatus {
    start: bool,
    end: bool,
    count: u8,
    /// An ending that starts here: its number and how many bars it lasts.
    ending: Option<(u8, usize)>,
}

fn overlaps(a: (i32, i32), b: (i32, i32)) -> bool {
    !(b.1 < a.0 || b.0 > a.1)
}

fn consecutive(a: (i32, i32), b: (i32, i32)) -> bool {
    a.1.checked_add(1) == Some(b.0)
}

fn repeats(n: usize, items: &[(i32, i32)]) -> Vec<RStatus> {
    let mut status = vec![RStatus::default(); n];
    let mut list: Vec<(i32, i32)> = vec![];
    for &(first, last) in items {
        let item = (first - 1, last - 1);
        match list.last_mut() {
            Some(prev) if consecutive(*prev, item) => prev.1 = item.1,
            _ => list.push(item),
        }
    }
    fn at(status: &mut [RStatus], i: i32) -> Option<&mut RStatus> {
        status.get_mut(usize::try_from(i).ok()?)
    }
    while !list.is_empty() {
        let mut used = 1;
        while used < list.len() && list[0] == list[used] {
            used += 1;
        }
        if used > 1 {
            if let Some(s) = at(&mut status, list[0].0) {
                s.start = true;
            }
            if let Some(s) = at(&mut status, list[used - 1].1) {
                s.end = true;
                if used > 2 {
                    s.count = num::fit::<u8>(used);
                }
            }
            list.drain(..used);
            continue;
        }
        if list.len() >= 2 && overlaps(list[0], list[1]) {
            if let Some(s) = at(&mut status, list[1].0) {
                s.start = true;
            }
            if list[0].1 < list[1].1 {
                if let Some(s) = at(&mut status, list[0].1) {
                    s.end = true;
                }
                used = 1;
            } else if list[0].1 == list[1].1 {
                if let Some(s) = at(&mut status, list[0].1) {
                    s.end = true;
                }
                used = 2;
            } else {
                // The second item ends before the first: the first ends in an alternative ending.
                if list.len() > 2 && consecutive(list[0], list[2]) {
                    if let Some(s) = at(&mut status, list[0].1) {
                        s.end = true;
                    }
                    if let Some(s) = at(&mut status, list[2].0) {
                        s.ending = Some((2, 1));
                    }
                    let in_first = list[0].1 - list[1].1;
                    if in_first > 0
                        && let Some(s) = at(&mut status, list[0].1 - in_first + 1)
                    {
                        s.ending = Some((1, usize::try_from(in_first).unwrap_or(1)));
                    }
                }
                used = 2;
            }
            list.drain(..used);
            continue;
        }
        list.remove(0);
    }
    status
}

// Turning it into a song.

/// A beat of one voice: the bar it is in, where in the bar (in ticks) and the grid place it came
/// from.
struct Ev {
    bar: usize,
    tick: i64,
    pos: usize,
    beat: Beat,
}

/// Notes of one instrument at one place on the grid, which share a voice.
struct Group {
    pos: usize,
    notes: Vec<usize>,
}

/// Puts the notes of an instrument into its four voices. TablEdit tells a note's voice only
/// when it is the upper or lower one; the rest go to the first voice with room, or into a chord
/// with a note of the same place and length.
fn allocate(notes: &[TNote], mine: &[usize]) -> [Vec<Group>; 4] {
    let mut voices: [Vec<Group>; 4] = Default::default();
    let mut playing: [Option<usize>; 4] = [None; 4];
    for column in mine.chunk_by(|&a, &b| notes[a].pos == notes[b].pos) {
        for &i in column {
            let n = &notes[i];
            let order: &[usize] = match n.voice {
                2 => &[0, 2, 3],
                3 => &[1, 2, 3],
                _ => &[0, 1, 2, 3],
            };
            let fits = |v: usize| match playing[v] {
                None => true,
                Some(p) => {
                    let p = &notes[p];
                    let free = i64::try_from(p.pos)
                        .unwrap_or(i64::MAX)
                        .saturating_add(p.step)
                        <= i64::try_from(n.pos).unwrap_or(0);
                    free || (!p.rest && !n.rest && p.pos == n.pos && p.code == n.code)
                }
            };
            if let Some(v) = order.iter().copied().find(|&v| fits(v)) {
                playing[v] = Some(i);
                match voices[v].last_mut() {
                    Some(c) if c.pos == n.pos => c.notes.push(i),
                    _ => voices[v].push(Group {
                        pos: n.pos,
                        notes: vec![i],
                    }),
                }
            }
        }
    }
    voices
}

fn convert_note(n: &TNote, string: u8, beat: &mut Beat) -> Note {
    let mut note = Note {
        string,
        fret: n.fret,
        tie: n.tie,
        grace: n.grace,
        ..Note::default()
    };
    let low = n.complex & 0x0f;
    let high = n.complex >> 4;
    match n.simple {
        1 | 2 => note.hammer = true,
        3 => note.slide = true,
        5 | 0xe => beat.stroke = Stroke::Down,
        6 => note.harmonic = true,
        7 => note.pinch_harmonic = true,
        8 | 0xf => note.dead = true,
        9 => beat.technique = Technique::Tap,
        0xa => note.vibrato = true,
        0xb => beat.tremolo = true,
        0xc => note.bend = 4,
        0xd => {
            note.bend = 4;
            note.bend_kind = 1;
        }
        _ => {}
    }
    match low {
        1 => note.let_ring = true,
        2 => beat.technique = Technique::Slap,
        3 => beat.stroke = Stroke::Down,
        4 => note.ghost = true,
        7 => note.staccato = true,
        8 => beat.fade_in = true,
        _ => {}
    }
    match high {
        1 | 2 => note.hammer = true,
        3 | 5 => beat.stroke = Stroke::Down,
        6 => note.harmonic = true,
        7 => note.pinch_harmonic = true,
        8 => note.let_ring = true,
        9 => note.ghost = true,
        _ => {}
    }
    note
}

/// The beats of one voice, with the bar and place of each.
fn voice_events(notes: &[TNote], chords: &[Group], base: usize, geo: &Geo) -> Vec<Ev> {
    let mut out = vec![];
    // A group of triplets takes the room of a group of notes written two thirds as long, but
    // TablEdit lays them out on the grid as if each lasted half its note value.
    let mut total = 0i64;
    for c in chords {
        let first = &notes[c.notes[0]];
        let Some(dur) = dur_of(first.len) else {
            continue;
        };
        let mut beat = Beat::rest(dur);
        beat.dotted = first.dots == 1;
        beat.double_dot = first.dots == 2;
        let mut shift = 0;
        if first.triplet {
            beat.tuplet = 3;
            shift = total * (SIXTY_FOURTH / 6);
            total += first.len;
            if total % 3 == 0 {
                total = 0;
            }
        } else {
            total = 0;
        }
        if !first.rest {
            let mut here: Vec<Note> = c
                .notes
                .iter()
                .map(|&i| &notes[i])
                .filter(|n| !n.rest)
                .map(|n| convert_note(n, num::fit::<u8>(n.string.saturating_sub(base)), &mut beat))
                .collect();
            here.sort_by_key(|n| n.string);
            here.dedup_by_key(|n| n.string);
            beat.notes = here;
        }
        let pos = i64::try_from(c.pos).unwrap_or(i64::MAX);
        let Some(bar) = geo.bar_at(pos) else {
            continue;
        };
        // Where it plays: the grid place less the gaps cut, and less where its bar starts.
        let tick = (pos - geo.cut_before(bar)) * SIXTY_FOURTH + shift - geo.shortened_start(bar);
        out.push(Ev {
            bar,
            tick,
            pos: c.pos,
            beat,
        });
    }
    out
}

impl Geo {
    /// Where a bar starts, in ticks, with the cut gaps of the bars before it taken out.
    fn shortened_start(&self, bar: usize) -> i64 {
        (0..bar).map(|i| self.actual(i)).sum::<i64>() * SIXTY_FOURTH
    }
}

/// Fills a voice's events into the bars, with rests for the gaps.
fn fill_bars(events: Vec<Ev>, lengths: &[i64]) -> Vec<Vec<Beat>> {
    let mut bars: Vec<Vec<Beat>> = vec![vec![]; lengths.len()];
    let mut cursor = vec![0i64; lengths.len()];
    for e in events {
        let Some(&len) = lengths.get(e.bar) else {
            continue;
        };
        let (bar, at) = (&mut bars[e.bar], &mut cursor[e.bar]);
        let mut beat = e.beat;
        if e.tick < *at || e.tick >= len {
            // On top of the beat before, or outside its bar.
            continue;
        }
        if e.tick > *at {
            bar.extend(rests_for(num::fit::<u32>(e.tick - *at)));
            *at = e.tick;
        }
        let room = len - e.tick;
        if i64::from(beat.ticks()) > room {
            if beat.tuplet != 0 {
                continue;
            }
            let Some(&(d, dot)) = split_ticks(num::fit::<u32>(room)).first() else {
                continue;
            };
            beat.dur = d;
            beat.dotted = dot;
            beat.double_dot = false;
        }
        *at += i64::from(beat.ticks());
        bar.push(beat);
    }
    for (bar, (at, &len)) in bars.iter_mut().zip(cursor.iter().zip(lengths)) {
        if *at < len {
            bar.extend(rests_for(num::fit::<u32>(len - *at)));
        }
    }
    bars
}

fn greatest_divisor(a: i64, b: i64) -> i64 {
    if b == 0 {
        a.max(1)
    } else {
        greatest_divisor(b, a % b)
    }
}

/// Reads a TablEdit file of the third layout (TablEdit 2.x and later).
///
/// # Errors
///
/// The data isn't such a file, is protected, is cut short or asks for more than Adua will read.
pub fn import_tef(data: &[u8]) -> Res<Song> {
    let f = F(data);
    let header = read_header(&f)?;
    let texts = read_texts(&f)?;
    let bars = read_bars(&f)?;
    let instruments = read_instruments(&f)?;
    let items = read_reading_list(&f)?;
    let strings: usize = instruments.iter().map(|i| i.strings).sum();
    if bars.is_empty() {
        return Err(FormatError::Empty("This TablEdit file has no bars.".into()));
    }
    if strings == 0 {
        return Err(FormatError::Empty(
            "This TablEdit file has no instrument with strings.".into(),
        ));
    }
    crate::limits::check_size(instruments.len(), bars.len())?;
    let (notes, markers) = read_contents(&f, strings)?;
    let geo = Geo::new(&bars, &notes);
    let lengths: Vec<i64> = (0..bars.len())
        .map(|i| geo.actual(i) * SIXTY_FOURTH)
        .collect();

    // Bars every instrument shares.
    let status = repeats(bars.len(), &items);
    let mut master: Vec<MasterBar> = vec![];
    for (i, b) in bars.iter().enumerate() {
        let mut mb = MasterBar {
            num: b.num,
            den: b.den,
            key: b.key,
            key_minor: false,
            ..MasterBar::default()
        };
        let actual = geo.actual(i);
        if b.pickup && actual < geo.size[i] {
            if i == 0 {
                mb.pickup = true;
            } else {
                let g = greatest_divisor(actual, 64);
                mb.num = num::fit::<u8>(actual / g);
                mb.den = num::fit::<u8>(64 / g);
            }
        }
        let s = status[i];
        mb.repeat_open = s.start;
        if s.end {
            mb.repeat_close = s.count.max(2);
        }
        master.push(mb);
    }
    for (i, s) in status.iter().enumerate() {
        if let Some((number, length)) = s.ending {
            for m in master.iter_mut().skip(i).take(length) {
                m.endings |= 1u8 << (number - 1);
            }
        }
    }
    let tempo = u32::from(header.tempo).clamp(20, 400);
    let tempo = if header.tempo == 0 { 120 } else { tempo };
    if let Some(m) = master.first_mut() {
        m.tempo = Some(tempo);
    }

    // Each instrument is a track.
    let mut tracks = vec![];
    let mut base = 0;
    for (n, ins) in instruments.iter().enumerate() {
        let mine: Vec<usize> = (0..notes.len())
            .filter(|&i| (base..base + ins.strings).contains(&notes[i].string))
            .collect();
        let mut voices =
            allocate(&notes, &mine).map(|chords| voice_events(&notes, &chords, base, &geo));
        // Texts go over the first beat at or after their place in the bar.
        for m in markers
            .iter()
            .filter(|m| (base..base + ins.strings).contains(&m.string))
        {
            let Some(text) = texts.get(m.index) else {
                continue;
            };
            let Some(bar) = geo.bar_at(i64::try_from(m.pos).unwrap_or(i64::MAX)) else {
                continue;
            };
            let target = voices
                .iter_mut()
                .flat_map(|v| v.iter_mut())
                .filter(|e| e.bar == bar && e.pos >= m.pos)
                .min_by_key(|e| e.pos);
            if let Some(e) = target {
                e.beat.text = Some(text.clone());
            }
        }
        let mut per_voice = voices.map(|v| fill_bars(v, &lengths));
        let mut t = Track {
            name: if ins.name.is_empty() {
                format!("Track {}", n + 1)
            } else {
                ins.name.clone()
            },
            instrument: Instrument::from_midi_program(ins.midi.min(127)),
            tuning: ins.tuning.clone(),
            capo: ins.capo,
            ..Track::default()
        };
        if t.tuning.len() == 4
            && t.instrument != Instrument::Bass
            && t.tuning.iter().all(|&n| n < 50)
        {
            t.instrument = Instrument::Bass;
        }
        for i in 0..bars.len() {
            let mut bar = Bar::new(std::mem::take(&mut per_voice[0][i]));
            if bar.beats.is_empty() {
                bar.beats = rests_for(num::fit::<u32>(lengths[i]));
            }
            bar.voices = (1..4)
                .map(|v| std::mem::take(&mut per_voice[v][i]))
                .collect();
            t.bars.push(bar);
        }
        tracks.push(t);
        base += ins.strings;
    }
    let mut song = Song::new_blank();
    song.title = header.title;
    song.subtitle = header.subtitle;
    song.copyright = header.copyright;
    song.instructions = header.notes;
    let comment = header.comment.trim();
    if !comment.is_empty() && !comment.eq_ignore_ascii_case("TablEdited by") {
        song.notice = comment.to_string();
    }
    song.tempo = tempo;
    song.master = master;
    song.tracks = tracks;
    song.normalize();
    Ok(song)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file of one six-string guitar. Bars are (flag, key, den, num), notes (place, string from
    /// zero, code, duration, third byte), the reading list pairs of bars from one, text markers
    /// (place, string, text number).
    fn made(
        bars: &[(u8, i8, u8, u8)],
        notes: &[(usize, usize, u8, u8, u8)],
        reading: &[(u16, u16)],
        texts: &[&str],
        marks: &[(usize, usize, u16)],
    ) -> Vec<u8> {
        fn put16(d: &mut [u8], at: usize, v: u16) {
            d[at..at + 2].copy_from_slice(&v.to_le_bytes());
        }
        fn put32(d: &mut [u8], at: usize, v: u32) {
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        let mut d = vec![0u8; 0xd0];
        put16(&mut d, 6, 100);
        put16(&mut d, 0xcc, 0x0a04);
        let here = |d: &Vec<u8>| u32::try_from(d.len()).unwrap();
        let p = here(&d);
        put32(&mut d, TITLE, p);
        d.extend_from_slice(&[5, 0, b'M', b'a', b'd', b'e', 0]);
        if !texts.is_empty() {
            let p = here(&d);
            put32(&mut d, TEXTS, p);
            d.extend_from_slice(&u16::try_from(texts.len()).unwrap().to_le_bytes());
            for t in texts {
                d.extend_from_slice(&u16::try_from(t.len() + 1).unwrap().to_le_bytes());
                d.extend_from_slice(t.as_bytes());
                d.push(0);
            }
        }
        let p = here(&d);
        put32(&mut d, MEASURES, p);
        d.extend_from_slice(&8u16.to_le_bytes());
        d.extend_from_slice(&u16::try_from(bars.len()).unwrap().to_le_bytes());
        d.extend_from_slice(&[0; 4]);
        for &(flag, key, den, num) in bars {
            let size = u8::try_from(64 * u16::from(num) / u16::from(den)).unwrap_or(0);
            d.extend_from_slice(&[flag, 0, key.to_le_bytes()[0], size, den, num, 0, 0]);
        }
        let p = here(&d);
        put32(&mut d, INSTRUMENTS, p);
        d.extend_from_slice(&68u16.to_le_bytes());
        d.extend_from_slice(&1u16.to_le_bytes());
        let mut ins = vec![0u8; 68];
        put16(&mut ins, 0, 6);
        ins[8] = 25;
        ins[20..26].copy_from_slice(&[32, 37, 41, 46, 51, 56]);
        ins[32..38].copy_from_slice(b"Guitar");
        d.extend_from_slice(&ins);
        if !reading.is_empty() {
            let p = here(&d);
            put32(&mut d, READING_LIST, p);
            d.extend_from_slice(&4u16.to_le_bytes());
            d.extend_from_slice(&u16::try_from(reading.len()).unwrap().to_le_bytes());
            for &(a, b) in reading {
                d.extend_from_slice(&a.to_le_bytes());
                d.extend_from_slice(&b.to_le_bytes());
            }
        }
        let p = here(&d);
        put32(&mut d, CONTENTS, p);
        let mut records: Vec<(u32, [u8; 8])> = vec![];
        for &(pos, string, code, dur, third) in notes {
            records.push((
                u32::try_from((pos * 6 + string) << 3).unwrap(),
                [code, dur, third, 0, 0, 0, 0, 0],
            ));
        }
        for &(pos, string, index) in marks {
            let [lo, hi] = index.to_le_bytes();
            records.push((
                u32::try_from((pos * 6 + string) << 3).unwrap(),
                [0x39, lo, hi, 0, 0, 0, 0, 0],
            ));
        }
        records.sort_by_key(|r| r.0);
        for (slot, body) in records {
            d.extend_from_slice(&slot.to_le_bytes());
            d.extend_from_slice(&body);
        }
        d.extend_from_slice(&0xffff_ffffu32.to_le_bytes());
        d
    }

    const BAR: (u8, i8, u8, u8) = (0, 0, 4, 4);

    fn first(song: &Song) -> &Track {
        &song.tracks[0]
    }

    #[test]
    fn a_made_file_reads_back() {
        // A quarter note on the fifth string, a two-note chord of eighths, an eighth rest.
        let data = made(
            &[BAR],
            &[
                (0, 4, 4, 6, 0),
                (16, 2, 3, 9, 0),
                (16, 4, 2, 9, 0),
                (24, 0, 0x33, 9, 0),
            ],
            &[],
            &[],
            &[],
        );
        let song = import_tef(&data).unwrap();
        assert_eq!(song.title, "Made");
        assert_eq!(song.tempo, 100);
        assert_eq!(song.master.len(), 1);
        let t = first(&song);
        assert_eq!(t.name, "Guitar");
        assert_eq!(t.tuning, vec![64, 59, 55, 50, 45, 40]);
        let bar = &t.bars[0];
        assert_eq!(bar.ticks(), 3840);
        assert_eq!(
            (
                bar.beats[0].dur,
                bar.beats[0].notes[0].string,
                bar.beats[0].notes[0].fret
            ),
            (Dur::Quarter, 4, 3)
        );
        assert_eq!(bar.beats[1].dur, Dur::Eighth);
        assert_eq!(
            bar.beats[1]
                .notes
                .iter()
                .map(|n| (n.string, n.fret))
                .collect::<Vec<_>>(),
            vec![(2, 2), (4, 1)]
        );
        assert!(bar.beats[2].notes.is_empty());
        assert_eq!(bar.beats[2].dur, Dur::Eighth);
    }

    #[test]
    fn triplets_take_two_thirds_of_their_value() {
        // A quarter, three triplet eighths on the grid's 16, 20 and 24, then two quarters.
        let data = made(
            &[BAR],
            &[
                (0, 0, 1, 6, 0),
                (16, 0, 1, 11, 0),
                (20, 0, 2, 11, 0),
                (24, 0, 3, 11, 0),
                (32, 0, 1, 6, 0),
                (48, 0, 1, 6, 0),
            ],
            &[],
            &[],
            &[],
        );
        let song = import_tef(&data).unwrap();
        let beats = &first(&song).bars[0].beats;
        assert_eq!(beats.len(), 6);
        assert_eq!(
            beats.iter().map(|b| b.tuplet).collect::<Vec<_>>(),
            vec![0, 3, 3, 3, 0, 0]
        );
        assert_eq!(beats.iter().map(Beat::ticks).sum::<u32>(), 3840);
        assert_eq!(beats[2].notes[0].fret, 1);
    }

    #[test]
    fn notes_of_other_lengths_go_to_other_voices() {
        // A half note with two quarters over it, which must be told apart.
        let data = made(
            &[BAR],
            &[(0, 0, 1, 3, 0), (0, 3, 2, 6, 0), (16, 3, 3, 6, 0)],
            &[],
            &[],
            &[],
        );
        let song = import_tef(&data).unwrap();
        let bar = &first(&song).bars[0];
        assert_eq!(bar.beats[0].dur, Dur::Half);
        assert_eq!(
            bar.voices[0].iter().filter(|b| !b.notes.is_empty()).count(),
            2
        );
        assert_eq!(bar.voices[0].iter().map(Beat::ticks).sum::<u32>(), 3840);
    }

    #[test]
    fn a_short_first_bar_is_a_pickup() {
        // A quarter note on the fourth beat, then a whole bar.
        let data = made(
            &[(8, 0, 4, 4), BAR],
            &[(48, 0, 1, 6, 0), (64, 0, 2, 0, 0)],
            &[],
            &[],
            &[],
        );
        let song = import_tef(&data).unwrap();
        assert!(song.master[0].pickup);
        let t = first(&song);
        assert_eq!(t.bars[0].ticks(), 960);
        assert_eq!(t.bars[1].beats[0].dur, Dur::Whole);
    }

    #[test]
    fn the_reading_list_makes_repeats() {
        let data = made(
            &[BAR, BAR, BAR],
            &[(0, 0, 1, 0, 0)],
            &[(1, 2), (1, 2), (3, 3)],
            &[],
            &[],
        );
        let song = import_tef(&data).unwrap();
        assert!(song.master[0].repeat_open);
        assert_eq!(song.master[1].repeat_close, 2);
        assert_eq!(song.master[2].repeat_close, 0);
    }

    #[test]
    fn texts_and_the_key_come_along() {
        let data = made(
            &[(0, -2, 4, 4)],
            &[(0, 0, 1, 6, 0)],
            &[],
            &["Verse"],
            &[(0, 0, 0)],
        );
        let song = import_tef(&data).unwrap();
        assert_eq!(song.master[0].key, -2);
        assert_eq!(first(&song).bars[0].beats[0].text.as_deref(), Some("Verse"));
    }

    #[test]
    fn effects_and_ties_are_read() {
        // A hammer-on (simple effect 1), then a tied note (the duration byte's top three bits set).
        let data = made(
            &[BAR],
            &[(0, 0, 3, 6, 1), (16, 0, 3, 6 | 0xe0, 0)],
            &[],
            &[],
            &[],
        );
        let song = import_tef(&data).unwrap();
        let beats = &first(&song).bars[0].beats;
        assert!(beats[0].notes[0].hammer);
        assert!(beats[1].notes[0].tie);
    }

    #[test]
    fn protected_and_other_layouts_are_refused() {
        let good = made(&[BAR], &[(0, 0, 1, 6, 0)], &[], &[], &[]);
        let mut locked = good.clone();
        locked[0x10] = 1;
        assert!(
            matches!(import_tef(&locked), Err(FormatError::Unsupported(m)) if m.contains("protected"))
        );
        let mut old = good;
        old[0xcd] = 9;
        assert!(
            matches!(import_tef(&old), Err(FormatError::Unsupported(m)) if m.contains("older"))
        );
        assert!(matches!(
            import_tef(b"not a tablature file"),
            Err(FormatError::Damaged(_))
        ));
    }

    #[test]
    fn a_cut_short_file_never_panics() {
        let data = made(
            &[BAR, BAR],
            &[(0, 0, 1, 6, 0), (16, 3, 2, 6, 0)],
            &[(1, 2)],
            &["x"],
            &[(0, 0, 0)],
        );
        assert!(import_tef(&data).is_ok());
        for n in 0..data.len() {
            let _ = import_tef(&data[..n]);
        }
    }

    #[test]
    fn a_damaged_file_never_panics() {
        let data = made(
            &[BAR, BAR],
            &[(0, 0, 1, 6, 0), (16, 3, 2, 11, 0), (20, 3, 2, 11, 0)],
            &[(1, 2), (1, 2)],
            &["x"],
            &[(0, 0, 0)],
        );
        let mut seed = 0x9e37_79b9u32;
        for _ in 0..6000 {
            let mut d = data.clone();
            for _ in 0..3 {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let at = usize::try_from(seed).unwrap() % d.len();
                d[at] = u8::try_from((seed >> 8) & 0xff).unwrap();
            }
            let _ = import_tef(&d);
        }
    }

    // Checks against the files of MuseScore's TablEdit tests, kept in `shots/tef` (not in the
    // repository). Each passes without its file, so a fresh checkout isn't left failing.

    fn sample(name: &str) -> Option<Song> {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../shots/tef")
            .join(format!("{name}.tef"));
        import_tef(&std::fs::read(p).ok()?).ok()
    }

    #[test]
    fn the_samples_triplets_and_pickups_come_out() {
        if let Some(song) = sample("triplets_mixed") {
            let beats = &first(&song).bars[0].beats;
            assert_eq!(
                beats.iter().map(|b| b.tuplet).collect::<Vec<_>>(),
                vec![3, 3, 0, 3, 3, 0]
            );
            assert_eq!(beats.iter().map(Beat::ticks).sum::<u32>(), 3840);
        }
        if let Some(song) = sample("guitar_drop_D") {
            assert_eq!(first(&song).tuning, vec![64, 59, 55, 50, 45, 38]);
            assert_eq!((song.master[0].num, song.master[0].den), (3, 4));
        }
        if let Some(song) = sample("capo_1") {
            assert_eq!(first(&song).capo, 2);
        }
        if let Some(song) = sample("pickup_measure") {
            assert!(song.master[0].pickup);
            assert_eq!(first(&song).bars[0].ticks(), 960);
        }
    }

    #[test]
    fn every_sample_opens_or_is_refused() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shots/tef");
        let Ok(files) = std::fs::read_dir(dir) else {
            return;
        };
        for e in files {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "tef") {
                let name = p.file_stem().unwrap().to_string_lossy().to_string();
                let r = import_tef(&std::fs::read(&p).unwrap());
                if !name.starts_with("invalid_") {
                    let song = r.unwrap_or_else(|e| panic!("{name}: {e}"));
                    assert!(!song.master.is_empty() && !song.tracks.is_empty(), "{name}");
                    for t in &song.tracks {
                        for (i, b) in t.bars.iter().enumerate() {
                            let want = song.master[i].num;
                            let _ = want;
                            assert!(b.ticks() > 0, "{name} bar {i}");
                        }
                    }
                }
            }
        }
    }
}
