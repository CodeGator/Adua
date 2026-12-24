//! Reads Guitar Pro 3, 4 and 5 song files (.gp3/.gp4/.gp5), following the
//! community-documented layout of these formats. Drum tracks are skipped.

use crate::error::FormatError;
use crate::model::*;
use crate::num;
use std::mem;

struct R<'a> {
    d: &'a [u8],
    p: usize,
}

type Res<T> = Result<T, FormatError>;

impl<'a> R<'a> {
    fn need(&self, n: usize) -> Res<()> {
        if n > self.d.len() - self.p {
            Err("The file ended early; it may be damaged or a format this app can't read.".into())
        } else {
            Ok(())
        }
    }
    fn u8(&mut self) -> Res<u8> {
        self.need(1)?;
        self.p += 1;
        Ok(self.d[self.p - 1])
    }
    fn i8(&mut self) -> Res<i8> {
        Ok(self.u8()? as i8)
    }
    fn i16(&mut self) -> Res<i16> {
        self.need(2)?;
        let v = i16::from_le_bytes([self.d[self.p], self.d[self.p + 1]]);
        self.p += 2;
        Ok(v)
    }
    fn i32(&mut self) -> Res<i32> {
        self.need(4)?;
        let v = i32::from_le_bytes([
            self.d[self.p],
            self.d[self.p + 1],
            self.d[self.p + 2],
            self.d[self.p + 3],
        ]);
        self.p += 4;
        Ok(v)
    }
    fn skip(&mut self, n: usize) -> Res<()> {
        self.need(n)?;
        self.p += n;
        Ok(())
    }
    fn chars(&mut self, n: usize, keep: usize) -> Res<String> {
        self.need(n)?;
        let s: String = self.d[self.p..self.p + keep.min(n)]
            .iter()
            .map(|&b| b as char)
            .collect();
        self.p += n;
        Ok(s)
    }
    /// Byte length followed by a fixed-size block.
    fn byte_str(&mut self, size: usize) -> Res<String> {
        let n = self.u8()? as usize;
        self.chars(size, n)
    }
    /// Int total size, then byte length, then text.
    fn int_byte_str(&mut self) -> Res<String> {
        let d = self.i32()?;
        let n = self.u8()? as usize;
        let size = d.saturating_sub(1).max(0) as usize;
        self.chars(size, n)
    }
    fn int_str(&mut self) -> Res<String> {
        let n = self.i32()?.max(0) as usize;
        self.chars(n, n)
    }
}

#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum V {
    Gp3,
    Gp4,
    Gp50,
    Gp51,
}

/// Reads a Guitar Pro 3, 4 or 5 file.
///
/// # Errors
///
/// The data isn't a .gp3, .gp4 or .gp5 file, is cut short or asks for more than Adua will read.
pub fn import(data: &[u8]) -> Res<Song> {
    let mut r = R { d: data, p: 0 };
    let ver = r.byte_str(30)?;
    let v = if ver.contains("v3.") {
        V::Gp3
    } else if ver.contains("4.") {
        V::Gp4
    } else if ver.contains("5.00") {
        V::Gp50
    } else if ver.contains("5.") {
        V::Gp51
    } else {
        return Err(FormatError::Unsupported(format!(
            "Unrecognised file version \"{ver}\". Only Guitar Pro 3, 4 and 5 files can be opened."
        )));
    };
    let mut song = Song::new_blank();
    let lyrics = read_information(&mut r, v, &mut song)?;
    song.tempo = r.i32()?.clamp(20, 400) as u32;
    if v == V::Gp51 {
        r.u8()?;
    }
    if v >= V::Gp50 {
        r.i8()?;
        r.i32()?;
    } else if v == V::Gp4 {
        r.i32()?;
        r.i8()?;
    } else {
        r.i32()?;
    }
    // MIDI channels.
    let mut channels = vec![];
    for _ in 0..64 {
        let inst = r.i32()?;
        let vol = r.u8()?;
        let bal = r.u8()?;
        r.skip(4 + 2)?;
        channels.push((inst, vol, bal));
    }
    let mut dirs = [-1i16; 19];
    if v >= V::Gp50 {
        for d in dirs.iter_mut() {
            *d = r.i16()?;
        }
        r.i32()?; // master reverb
    }
    let measures = r.i32()?;
    let ntracks = r.i32()?;
    if !(0..=4096).contains(&measures) || !(1..=128).contains(&ntracks) {
        return Err(FormatError::Damaged(
            "This file has an unexpected layout.".into(),
        ));
    }
    let measures = measures as usize;
    let ntracks = ntracks as usize;
    crate::limits::check_size(ntracks, measures)?;

    let mut master = read_measure_headers(&mut r, v, measures)?;

    place_directions(&mut master, &dirs);

    // Tracks.
    let (mut tracks, programs) = read_tracks(&mut r, v, ntracks, &channels)?;
    if v >= V::Gp50 {
        r.skip(if v == V::Gp50 { 2 } else { 1 })?;
    }

    // Measures.
    read_measures(&mut r, v, &mut master, &mut tracks, &programs)?;
    song.master = master;
    if let Some((k, from, text)) = lyrics
        && let Some(t) = tracks.get_mut(k)
    {
        t.lyrics = text;
        t.lyrics_bar = from;
    }
    song.tracks = tracks;
    if song.tracks.is_empty() {
        return Err(FormatError::Empty(
            "This file only has drum tracks, which this app can't show yet.".into(),
        ));
    }
    song.normalize();
    Ok(song)
}

fn read_information(r: &mut R, v: V, song: &mut Song) -> Res<Option<(usize, usize, String)>> {
    song.title = r.int_byte_str()?;
    song.subtitle = r.int_byte_str()?;
    song.artist = r.int_byte_str()?;
    song.album = r.int_byte_str()?;
    let words = r.int_byte_str()?;
    if v >= V::Gp50 {
        song.words = words;
        song.music_by = r.int_byte_str()?;
    } else {
        song.music_by = words;
    }
    song.copyright = r.int_byte_str()?;
    song.tabbed_by = r.int_byte_str()?;
    song.instructions = r.int_byte_str()?;
    let notice = r.i32()?;
    let mut lines = vec![];
    for _ in 0..notice.clamp(0, 256) {
        lines.push(r.int_byte_str()?);
    }
    song.notice = lines.join("\n");
    if v <= V::Gp4 {
        r.u8()?; // triplet feel
    }
    let mut lyrics: Option<(usize, usize, String)> = None;
    if v >= V::Gp4 {
        let lt = r.i32()?;
        for k in 0..5 {
            let from = r.i32()?;
            let text = r.int_str()?;
            if k == 0 && lt > 0 && !text.trim().is_empty() {
                lyrics = Some((
                    lt as usize - 1,
                    from.saturating_sub(1).max(0) as usize,
                    text,
                ));
            }
        }
    }
    if v >= V::Gp50 {
        if v == V::Gp51 {
            r.skip(4 + 4 + 11)?; // master effect
        }
        r.skip(7 * 4 + 2)?; // page setup
        for _ in 0..10 {
            r.int_byte_str()?;
        }
        r.int_byte_str()?; // tempo name
    }
    Ok(lyrics)
}

fn read_measure_headers(r: &mut R, v: V, measures: usize) -> Res<Vec<MasterBar>> {
    // Measure headers.
    let mut master = vec![];
    let mut num = 4u8;
    let mut den = 4u8;
    for i in 0..measures {
        if v >= V::Gp50 && i > 0 {
            r.skip(1)?;
        }
        let flags = r.u8()?;
        let mut mb = MasterBar::default();
        if flags & 0x01 != 0 {
            num = r.i8()?.max(1) as u8;
        }
        if flags & 0x02 != 0 {
            den = r.i8()?.max(1) as u8;
        }
        mb.num = num;
        mb.den = den;
        mb.repeat_open = flags & 0x04 != 0;
        if v >= V::Gp50 {
            if flags & 0x08 != 0 {
                mb.repeat_close = r.i8()?.max(2) as u8;
            }
            if flags & 0x20 != 0 {
                mb.marker = Some(r.int_byte_str()?);
                r.skip(4)?;
            }
            if flags & 0x40 != 0 {
                mb.key = r.i8()?.clamp(-7, 7);
                mb.key_minor = r.i8()? == 1;
            } else if let Some(p) = master.last() {
                let p: &MasterBar = p;
                mb.key = p.key;
                mb.key_minor = p.key_minor;
            }
            if flags & 0x10 != 0 {
                mb.endings = r.u8()?;
            }
            if flags & 0x03 != 0 {
                r.skip(4)?;
            }
            if flags & 0x10 == 0 {
                r.skip(1)?;
            }
            mb.triplet_feel = r.u8()? == 1;
            mb.double_bar = flags & 0x80 != 0;
        } else {
            if flags & 0x08 != 0 {
                mb.repeat_close = (r.i8()?.max(1) as u8).saturating_add(1);
            }
            if flags & 0x10 != 0 {
                mb.endings = alternate_endings(r.u8()?, &master);
            }
            if flags & 0x20 != 0 {
                mb.marker = Some(r.int_byte_str()?);
                r.skip(4)?;
            }
            if flags & 0x40 != 0 {
                mb.key = r.i8()?.clamp(-7, 7);
                r.skip(1)?;
            }
            mb.double_bar = flags & 0x80 != 0;
        }
        master.push(mb);
    }
    Ok(master)
}

/// The endings a GP3/4 bar plays in. The file stores how many endings there are so far, not which
/// this bar is, so it is every ending up to that count that no bar since the repeat opened took.
fn alternate_endings(count: u8, before: &[MasterBar]) -> u8 {
    let taken = before
        .iter()
        .rev()
        .take_while(|p| !p.repeat_open)
        .fold(0u8, |bits, p| bits | p.endings);
    u8::try_from((1u32 << u32::from(count).min(8)) - 1).unwrap_or(u8::MAX) & !taken
}

fn place_directions(master: &mut [MasterBar], dirs: &[i16; 19]) {
    // Directions (Segno, Coda, Fine and the jumps to them).
    for (slot, &bar) in dirs.iter().enumerate() {
        if bar >= 1 && (bar as usize) <= master.len() {
            let mb = &mut master[bar as usize - 1];
            let (t, j) = gp5_direction_of_slot(slot);
            if t != DirTarget::None && mb.direction_target == DirTarget::None {
                mb.direction_target = t;
            }
            if j != DirJump::None && mb.direction_jump == DirJump::None {
                mb.direction_jump = j;
            }
        }
    }
}

/// Reads the tracks, and the MIDI program each starts with.
fn read_tracks(
    r: &mut R,
    v: V,
    ntracks: usize,
    channels: &[(i32, u8, u8)],
) -> Res<(Vec<Track>, Vec<u8>)> {
    let mut tracks = vec![];
    let mut programs = vec![];
    for i in 0..ntracks {
        if v >= V::Gp50 && (i == 0 || v == V::Gp50) {
            r.skip(1)?;
        }
        let flags = r.u8()?;
        let name = r.byte_str(40)?;
        let nstr = r.i32()?.clamp(1, 7) as usize;
        let mut tuning = vec![];
        for k in 0..7 {
            let t = r.i32()?;
            if k < nstr {
                tuning.push(t.clamp(0, 127) as u8);
            }
        }
        let port = r.i32()?;
        let ch = r.i32()?;
        let _eff = r.i32()?;
        let frets = r.i32()?;
        let capo = r.i32()?;
        let col = [r.u8()?, r.u8()?, r.u8()?];
        r.u8()?;
        let mut shown = (true, true, false);
        let mut hide_diagrams = false;
        let mut eq = [0.0f32; 3];
        // GP5's three equalizer bands go to Guitar Pro 8's Low, Medium and High.
        if v >= V::Gp50 {
            let f2 = r.i16()?;
            shown = (f2 & 0x0002 != 0, f2 & 0x0001 != 0, f2 & 0x0200 != 0);
            hide_diagrams = f2 & 0x0040 == 0;
            r.u8()?;
            r.u8()?;
            // RSE settings.
            r.u8()?;
            r.skip(12 + 12)?;
            // The sound bank: 5.10 gives its effect number an int (16 bytes in all), 5.00 a short and a byte (15).
            r.skip(if v == V::Gp50 { 15 } else { 16 })?;
            if v == V::Gp51 {
                // Equalizer: low, mid and high, then gain, as signed tenths of a dB, negated.
                for g in &mut eq {
                    *g = -(r.i8()? as f32) / 10.0;
                }
                r.i8()?;
                r.int_byte_str()?;
                r.int_byte_str()?;
            }
        }
        let idx = (port
            .saturating_sub(1)
            .max(0)
            .saturating_mul(16)
            .saturating_add(ch.saturating_sub(1).max(0)) as usize)
            .min(63);
        let (inst, vol, bal) = channels[idx];
        let is_drum = flags & 0x01 != 0 || ch == 10;
        let instrument = Instrument::from_midi_program(inst.clamp(0, 127) as u8);
        let mut t = Track {
            name: if name.trim().is_empty() {
                format!("Track {}", i + 1)
            } else {
                name
            },
            instrument,
            tuning,
            capo: capo.clamp(0, 24) as u8,
            frets: frets.clamp(12, 36) as u8,
            color: col,
            volume: (vol as f32 / 16.0).clamp(0.0, 1.0),
            pan: ((bal as f32 - 8.0) / 8.0).clamp(-1.0, 1.0),
            // Only `.gp5` keeps these in the flags; in `.gp3` and `.gp4` the bit for "visible" is
            // never set, though every track shows.
            mute: v >= V::Gp50 && flags & 0x20 != 0,
            solo: v >= V::Gp50 && flags & 0x10 != 0,
            visible: v < V::Gp50 || flags & 0x08 != 0,
            // Whether the tuning is written above the track (the same unreliable bit in older files).
            tuning_label_visible: v < V::Gp50 || flags & 0x80 != 0,
            bars: vec![],
            ..Track::default()
        };
        if t.tuning.len() == 4 && t.tuning.iter().all(|&x| x < 50) {
            t.instrument = Instrument::Bass;
        }
        // Which staves the track shows, and auto let ring.
        if eq.iter().any(|g| *g != 0.0) {
            t.equalizer.on = true;
            t.equalizer.set_gains_db([eq[0], 0.0, eq[1], 0.0, eq[2]]);
        }
        t.show_std = shown.0 || !shown.1;
        t.show_tab = shown.1 || !shown.0;
        t.auto_let_ring = shown.2;
        t.hide_diagrams = hide_diagrams;
        if !t.has_strings() && t.tuning.iter().all(|&x| x == 0) {
            // Saved by this app: the fret is the pitch.
            t.frets = 127;
        }
        if is_drum {
            // Drum tracks keep their notes as General MIDI drum numbers on the frets.
            t.instrument = Instrument::Drums;
            t.tuning = vec![0; t.tuning.len().max(1)];
            t.frets = 127;
            t.capo = 0;
        } else if !t.has_strings() {
            t.grand_staff = matches!(
                t.instrument,
                Instrument::Piano | Instrument::ElectricPiano | Instrument::Organ
            );
        }
        if !is_drum {
            // The exact sound, not just the family of instruments it belongs to.
            t.set_patch(Patch {
                program: inst.clamp(0, 127) as u8,
                ..Patch::default()
            });
        }
        programs.push(inst.clamp(0, 127) as u8);
        tracks.push(t);
    }
    Ok((tracks, programs))
}

fn read_measures(
    r: &mut R,
    v: V,
    master: &mut [MasterBar],
    tracks: &mut [Track],
    programs: &[u8],
) -> Res<()> {
    let ntracks = tracks.len();
    let mut last_fret = vec![[0u8; 8]; ntracks];
    // Where each track changes its instrument: the bar, the beat in it and the program.
    let mut changes: Vec<Vec<(usize, usize, u8)>> = vec![vec![]; ntracks];
    for (bi, mb) in master.iter_mut().enumerate() {
        for ti in 0..ntracks {
            let voices = if v >= V::Gp50 { 2 } else { 1 };
            let mut bar = Bar::new(vec![]);
            for voice in 0..voices {
                let nb = r.i32()?;
                if !(0..=512).contains(&nb) {
                    return Err(FormatError::Damaged(
                        "This file has an unexpected layout.".into(),
                    ));
                }
                for k in 0..nb {
                    let mut program = None;
                    let beat = read_beat(r, v, &tracks[ti], &mut last_fret[ti], mb, &mut program)?;
                    if let Some(p) =
                        program.filter(|_| voice == 0 && tracks[ti].instrument != Instrument::Drums)
                    {
                        changes[ti].push((bi, k as usize, p));
                    }
                    if voice == 0 {
                        bar.beats.push(beat);
                    } else {
                        if bar.voices.is_empty() {
                            bar.voices.push(vec![]);
                        }
                        bar.voices[0].push(beat);
                    }
                }
            }
            if v >= V::Gp50 && r.p < r.d.len() {
                // The line break flag (0 none, 1 break, 2 keep the next bar on this line);
                // Guitar Pro leaves it off the last bar of the file.
                match r.u8()? {
                    1 => mb.line_break = true,
                    2 => mb.line_join = true,
                    _ => {}
                }
            }
            if bar.beats.is_empty() {
                bar.beats = vec![Beat::rest(Dur::Whole)];
            }
            // A second voice with nothing in it is left out.
            if bar
                .voices
                .first()
                .map(|v| v.iter().all(|b| b.is_rest()))
                .unwrap_or(false)
            {
                bar.voices.clear();
            }
            tracks[ti].bars.push(bar);
        }
    }
    for (track, (changes, &first)) in tracks.iter_mut().zip(changes.iter().zip(programs)) {
        place_sound_changes(track, first, changes);
    }
    Ok(())
}

/// Gives a track the sounds it changes to, which start at the bars and beats named.
fn place_sound_changes(track: &mut Track, first: u8, changes: &[(usize, usize, u8)]) {
    let mut placed = vec![];
    let mut inside = vec![];
    let mut playing = first;
    for &(bar, beat, program) in changes {
        // Changing to the sound it already has is nothing.
        if program == mem::replace(&mut playing, program) {
            continue;
        }
        let k = if program == first {
            0
        } else if let Some(i) = track.sounds.iter().position(|s| s.patch.program == program) {
            i + 1
        } else {
            track.add_sound(program)
        };
        if beat == 0 {
            placed.push((bar, num::fit::<u8>(k)));
        } else {
            inside.push((bar, beat, num::fit::<u8>(k)));
        }
    }
    crate::sounds::place(track, &placed);
    for (bar, beat, k) in inside {
        if let Some(b) = track.bars.get_mut(bar).and_then(|b| b.beats.get_mut(beat)) {
            b.fx.sound = Some(k);
        }
    }
}

type BendPoints = (u8, i32, Vec<(u8, i16)>);

/// A bend or tremolo bar as Guitar Pro keeps it: its type, its height, then its points (how far
/// along, 0 to 60, and how high, 25 to a quarter tone).
fn read_bend_points(r: &mut R) -> Res<BendPoints> {
    let kind = r.u8()?;
    let total = r.i32()?;
    let count = r.i32()?.clamp(0, 64);
    let mut pts = vec![];
    for _ in 0..count {
        let at = r.i32()?;
        let val = r.i32()?;
        r.u8()?;
        pts.push((
            num::fit::<u8>(at.clamp(0, 60)),
            num::fit::<i16>(val.clamp(-1200, 1200)),
        ));
    }
    Ok((kind, total, pts))
}

/// Reads a bend onto a note. Its points say its shape; Guitar Pro's type byte is only used when
/// there are too few of them.
fn read_bend(r: &mut R, n: &mut Note) -> Res<()> {
    let (kind, total, pts) = read_bend_points(r)?;
    n.set_bend_points(&pts);
    if pts.len() < 2 {
        n.bend = num::whole::<u8>((total.max(0) as f32 / 25.0).round().clamp(0.0, 12.0));
        n.bend_kind = bend_kind(kind);
    }
    Ok(())
}

/// What Adua calls a bend of Guitar Pro's type: 0 bend, 1 bend and release, 2 pre-bend, 3
/// pre-bend and release. (Others, such as bend-release-bend, are kept as a plain bend.)
fn bend_kind(guitar_pro_type: u8) -> u8 {
    match guitar_pro_type {
        2 => 1,
        4 => 2,
        5 => 3,
        _ => 0,
    }
}

/// A chord's name and, when the file gives one, its diagram: the frets from the highest string
/// (-1 for a string not played), at most six.
type Chord = (Option<String>, Option<Vec<i32>>, ChordLook);

fn read_chord(r: &mut R, v: V) -> Res<Chord> {
    let header = r.u8()?;
    let mut frets = vec![];
    let name;
    let mut look = ChordLook::default();
    if header & 0x01 == 0 {
        name = r.int_byte_str()?;
        let first = r.i32()?;
        look.first_fret = u8::try_from(first).ok().filter(|&f| f > 1).unwrap_or(0);
        if first > 0 {
            for _ in 0..6 {
                frets.push(r.i32()?);
            }
        }
    } else if v == V::Gp3 {
        r.skip(25)?;
        name = r.byte_str(34)?;
        look.first_fret = u8::try_from(r.i32()?).ok().filter(|&f| f > 1).unwrap_or(0);
        for _ in 0..6 {
            frets.push(r.i32()?);
        }
        r.skip(36)?;
    } else {
        r.skip(16)?;
        name = r.byte_str(21)?;
        r.skip(4)?;
        look.first_fret = u8::try_from(r.i32()?).ok().filter(|&f| f > 1).unwrap_or(0);
        for _ in 0..7 {
            frets.push(r.i32()?);
        }
        frets.truncate(6);
        // Barres: how many, then each one's fret, first string and last string (strings counted
        // from the highest, 1 to 6, the first being the lower one).
        let count = usize::from(r.u8()?).min(5);
        let mut bytes = [[0u8; 5]; 3];
        for row in &mut bytes {
            for b in row.iter_mut() {
                *b = r.u8()?;
            }
        }
        for k in 0..count {
            let (fret, from, to) = (bytes[0][k], bytes[1][k], bytes[2][k]);
            if (1..=6).contains(&from) && (1..=6).contains(&to) && fret > 0 {
                look.barres.push(ChordBarre {
                    fret,
                    from: 6 - from.max(to),
                    to: 6 - from.min(to),
                });
            }
        }
        r.skip(8)?; // the omitted strings (7) and one blank
        let mut fingers = [-1i8; 7];
        for f in &mut fingers {
            *f = r.i8()?;
        }
        look.show_fingers = r.u8()? != 0;
        if fingers[..6].iter().any(|&f| f >= 0) {
            look.fingers = fingers[..6]
                .iter()
                .rev()
                .map(|&f| if (0..=4).contains(&f) { f } else { -1 })
                .collect();
        }
    }
    frets.iter_mut().for_each(|f| *f = (*f).clamp(-1, 96));
    Ok((
        Some(name),
        Some(frets).filter(|f| f.iter().any(|&x| x >= 0)),
        look,
    ))
}

/// Reads a beat. A change of the track's instrument that comes with it is left in `program`.
fn read_beat(
    r: &mut R,
    v: V,
    track: &Track,
    last: &mut [u8; 8],
    mb: &mut MasterBar,
    program: &mut Option<u8>,
) -> Res<Beat> {
    let flags = r.u8()?;
    let mut beat = Beat::rest(Dur::Quarter);
    if flags & 0x40 != 0 {
        r.u8()?;
    }
    let d = r.i8()?;
    beat.dur = Dur::from_index((d as i32 + 2).clamp(0, 6) as usize);
    beat.dotted = flags & 0x01 != 0;
    if flags & 0x20 != 0 {
        let t = r.i32()?;
        beat.tuplet = u8::try_from(t)
            .ok()
            .filter(|&n| tuplet_time(n) > 0)
            .unwrap_or(0);
    }
    let mut diagram: Option<Vec<i32>> = None;
    let mut look = ChordLook::default();
    if flags & 0x02 != 0 {
        let (name, frets, shape) = read_chord(r, v)?;
        look = shape;
        beat.chord = name.filter(|s| !s.trim().is_empty());
        diagram = frets.filter(|_| beat.chord.is_some());
    }
    if flags & 0x04 != 0 {
        let t = r.int_byte_str()?;
        if !t.trim().is_empty() {
            beat.text = Some(t);
        }
    }
    let mut beat_vibrato = false;
    let mut beat_harm = false;
    let mut beat_artificial = false;
    if flags & 0x08 != 0 {
        if v == V::Gp3 {
            let f1 = r.u8()?;
            beat_vibrato = f1 & 0x03 != 0;
            beat_harm = f1 & 0x04 != 0;
            beat_artificial = f1 & 0x08 != 0;
            beat.fade_in = f1 & 0x10 != 0;
            if f1 & 0x20 != 0 {
                // Tapping, slapping or popping; a tremolo bar dip has none of these.
                let t = r.u8()?;
                beat.technique = Technique::from(t);
                // The one number is how far the bar goes down (100 is a whole tone, as in a bend).
                let depth = r.i32()?;
                if t == 0 {
                    let down = i16::try_from(depth.clamp(-1200, 1200)).unwrap_or(0);
                    beat.fx.set_whammy_points(&[(0, 0), (30, -down), (60, 0)]);
                    // A bar that goes nowhere is still a whammy bar effect.
                    beat.fx.whammy = true;
                }
            }
            if f1 & 0x40 != 0 {
                let down = r.u8()?;
                let up = r.u8()?;
                beat.stroke = if down > 0 {
                    Stroke::Down
                } else if up > 0 {
                    Stroke::Up
                } else {
                    Stroke::None
                };
            }
        } else {
            let f1 = r.u8()?;
            let f2 = r.u8()?;
            beat_vibrato = f1 & 0x03 != 0;
            beat.fade_in = f1 & 0x10 != 0;
            if f1 & 0x20 != 0 {
                let t = r.u8()?;
                beat.technique = Technique::from(t);
            }
            if f2 & 0x04 != 0 {
                // The tremolo bar. One without points is still a whammy bar effect.
                let (_, _, pts) = read_bend_points(r)?;
                beat.fx.set_whammy_points(&pts);
                beat.fx.whammy = true;
            }
            if f1 & 0x40 != 0 {
                let down = r.u8()?;
                let up = r.u8()?;
                beat.stroke = if down > 0 {
                    Stroke::Down
                } else if up > 0 {
                    Stroke::Up
                } else {
                    Stroke::None
                };
            }
            if f2 & 0x02 != 0 {
                let ps = r.u8()?;
                beat.pick = match ps {
                    1 => PickStroke::Up,
                    2 => PickStroke::Down,
                    _ => PickStroke::None,
                };
            }
        }
    }
    if flags & 0x10 != 0 {
        // Mix table change: first the instrument, when it changes.
        *program = u8::try_from(r.i8()?).ok().filter(|&p| p < 128);
        if v >= V::Gp50 {
            r.skip(16)?;
        }
        let mut vals = [0i8; 6];
        for x in vals.iter_mut() {
            *x = r.i8()?;
        }
        if v >= V::Gp50 {
            r.int_byte_str()?;
        }
        let tempo = r.i32()?;
        let mut over = 0;
        for x in vals {
            if x >= 0 {
                over = over.max(r.u8()?);
            }
        }
        let set = |i: usize| u8::try_from(vals[i]).ok().map(|x| x.min(16));
        let mix = MixChange {
            volume: set(0),
            pan: set(1),
            chorus: set(2),
            reverb: set(3),
            phaser: set(4),
            tremolo: set(5),
            over,
        };
        if mix
            != (MixChange {
                over,
                ..MixChange::default()
            })
        {
            beat.fx.mix = Some(mix);
        }
        if tempo >= 0 {
            r.u8()?;
            if v == V::Gp51 {
                r.u8()?;
            }
            mb.tempo = Some(tempo.clamp(20, 400) as u32);
        }
        if v >= V::Gp4 {
            r.u8()?;
        }
        if v >= V::Gp50 {
            r.i8()?;
        }
        if v == V::Gp51 {
            r.int_byte_str()?;
            r.int_byte_str()?;
        }
    }
    let sflags = r.u8()?;
    let n = track.tuning.len();
    let mut tremolo = false;
    let mut grace_on_beat = false;
    for s in 0..7usize {
        if sflags & (1 << (6 - s)) != 0 {
            let open = track
                .tuning
                .get(s)
                .copied()
                .map_or(40, |t| num::fit::<u8>(i32::from(t).clamp(0, 127)));
            let note = read_note(r, v, s, open, last, &mut tremolo, &mut grace_on_beat)?;
            if let Some((mut note, dynv)) = note {
                if beat_vibrato {
                    note.vibrato = true;
                }
                if beat_harm {
                    note.harmonic = true;
                }
                if beat_artificial {
                    note.fx.art_harmonic = 1;
                }
                if s < n {
                    if let Some(d) = dynv {
                        beat.dynamic = d;
                    }
                    beat.notes.push(note);
                }
            }
        }
    }
    beat.tremolo = tremolo;
    beat.fx.grace_on_beat = grace_on_beat;
    if let Some(frets) = diagram.filter(|f| f.len() == 6 && n == 6) {
        // Shown as a diagram. The file counts strings from the highest, the model from the lowest.
        beat.chord_diagram = true;
        let mut shape = [-1i8; 6];
        for (i, &f) in frets.iter().enumerate() {
            shape[5 - i] = num::fit::<i8>(f);
        }
        beat.chord_look = look;
        let from_notes = beat.diagram_frets(6);
        if (0..6).any(|i| from_notes[5 - i] != u8::try_from(shape[i]).ok()) {
            beat.chord_frets = Some(shape);
        }
    }
    if v >= V::Gp50 {
        let f2 = r.i16()?;
        if f2 & 0x0800 != 0 {
            r.u8()?;
        }
    }
    Ok(beat)
}

/// Sets a note's slide from Guitar Pro's slide byte. In `.gp5` it is a set of bits: 1 shift, 2
/// legato, 4 out downwards, 8 out upwards, 16 in from below, 32 in from above. Before that it is
/// one kind: 1 shift, 2 legato, 3 out downwards, 4 out upwards, -1 in from below, -2 in from above.
/// They go where the `.gp` reader puts them: legato in `slide`, the rest in `NoteFx`.
fn read_slide(n: &mut Note, st: i8, v: V) {
    let bits = if v >= V::Gp50 {
        st as u8
    } else {
        match st {
            1 => 0x01,
            2 => 0x02,
            3 => 0x04,
            4 => 0x08,
            -1 => 0x10,
            -2 => 0x20,
            _ => 0,
        }
    };
    n.fx.shift_slide = bits & 0x01 != 0;
    n.slide = bits & 0x02 != 0;
    n.slide_out = bits & 0x04 != 0;
    n.fx.slide_out_up = bits & 0x08 != 0;
    n.slide_in = bits & 0x10 != 0;
    n.fx.slide_in_above = bits & 0x20 != 0;
}

/// `open` is the pitch of the string played, for the pitch an artificial harmonic is named by.
fn read_note(
    r: &mut R,
    v: V,
    s: usize,
    open: u8,
    last: &mut [u8; 8],
    tremolo: &mut bool,
    grace_on_beat: &mut bool,
) -> Res<Option<(Note, Option<Dynamic>)>> {
    let mut dynv = None;
    let flags = r.u8()?;
    let mut n = Note::new(num::fit::<u8>(s), 0);
    n.ghost = flags & 0x04 != 0;
    n.accent = flags & 0x40 != 0;
    n.heavy_accent = flags & 0x02 != 0;
    let mut kind = 1;
    if flags & 0x20 != 0 {
        kind = r.u8()?;
    }
    if v <= V::Gp4 && flags & 0x01 != 0 {
        r.skip(2)?;
    }
    if flags & 0x10 != 0 {
        let x = r.i8()?;
        dynv = Some(Dynamic::ALL[(x.clamp(1, 8) - 1) as usize]);
    }
    if flags & 0x20 != 0 {
        let f = r.i8()?;
        n.fret = f.clamp(0, 127) as u8;
    }
    if flags & 0x80 != 0 {
        // Fingering: Guitar Pro numbers the thumb 0 to the little finger 4 (-1 for none).
        let finger = |x: i8| {
            u8::try_from(x + 1)
                .ok()
                .filter(|f| (1..=5).contains(f))
                .unwrap_or(0)
        };
        n.fx.lh_finger = finger(r.i8()?);
        n.fx.rh_finger = finger(r.i8()?);
    }
    if v >= V::Gp50 {
        if flags & 0x01 != 0 {
            r.skip(8)?;
        }
        r.u8()?;
    }
    match kind {
        2 => {
            n.tie = true;
            n.fret = last[s];
        }
        3 => n.dead = true,
        _ => {}
    }
    last[s] = n.fret;
    if flags & 0x08 != 0 {
        if v == V::Gp3 {
            let f1 = r.u8()?;
            if f1 & 0x01 != 0 {
                read_bend(r, &mut n)?;
            }
            n.hammer = f1 & 0x02 != 0;
            n.slide = f1 & 0x04 != 0;
            n.let_ring = f1 & 0x08 != 0;
            if f1 & 0x10 != 0 {
                let g = r.u8()?;
                n.grace = Some(g.min(30));
                r.skip(3)?;
            }
        } else {
            // (GP4 and GP5 below keep more of the grace note.)
            let f1 = r.u8()?;
            let f2 = r.u8()?;
            if f1 & 0x01 != 0 {
                read_bend(r, &mut n)?;
            }
            n.hammer = f1 & 0x02 != 0;
            n.let_ring = f1 & 0x08 != 0;
            if f1 & 0x10 != 0 {
                let g = r.u8()?;
                n.grace = Some(g.min(30));
                // Its dynamic, how it moves into the note and its length.
                n.fx.grace_dyn = r.u8()?.min(8);
                n.fx.grace_move = r.u8()?.min(3);
                n.fx.grace_len = r.u8()?.min(3);
                if v >= V::Gp50 {
                    // Its flags: 1 dead, 2 on the beat.
                    let gf = r.u8()?;
                    n.fx.grace_dead = gf & 0x01 != 0;
                    *grace_on_beat |= gf & 0x02 != 0;
                }
            }
            n.staccato = f2 & 0x01 != 0;
            n.palm_mute = f2 & 0x02 != 0;
            if f2 & 0x04 != 0 {
                // Tremolo picking, with its speed.
                r.u8()?;
                *tremolo = true;
            }
            if f2 & 0x08 != 0 {
                let st = r.i8()?;
                read_slide(&mut n, st, v);
            }
            if f2 & 0x10 != 0 {
                let h = r.i8()?;
                match h {
                    // Artificial (GP4 names three places to touch it: 5, 7 and 12 frets above the note
                    // as 15, 17 and 22) and pinch.
                    2 | 15 | 17 | 22 => {
                        n.fx.art_harmonic = 1;
                        n.fx.harmonic_fret = match h {
                            15 => 5,
                            17 => 7,
                            _ => 0,
                        };
                    }
                    4 => n.pinch_harmonic = true,
                    3 => n.fx.art_harmonic = 2,
                    5 => n.fx.art_harmonic = 3,
                    _ => n.harmonic = true,
                }
                if v >= V::Gp50 {
                    if h == 2 {
                        // The harmonic's pitch class (C 0, D 2 ...), a sharp or flat, and the octave
                        // sign (0 none, 1 8va, 2 15ma); the place it is touched is how far above the
                        // fretted note that pitch is, as alphaTab works it out.
                        let tone = i32::from(r.u8()?);
                        let accidental = i32::from(r.i8()?);
                        let octave = i32::from(r.u8()?);
                        let played = (i32::from(n.fret) + i32::from(open)).rem_euclid(12);
                        let mut target = tone + accidental + octave * 12;
                        if target < played {
                            target += 12;
                        }
                        let delta = (target - played).clamp(0, 127);
                        n.fx.harmonic_fret = if delta == 12 {
                            0
                        } else {
                            num::fit::<u8>(delta)
                        };
                    } else if h == 3 {
                        // The fret it is tapped at, which is 12 above the note's for the usual one
                        // (`harmonics.gp5` has 14 on a note at fret 2, where its `.gp` has 12).
                        let tapped = r.u8()?;
                        let place = if tapped >= n.fret {
                            tapped - n.fret
                        } else {
                            tapped
                        };
                        n.fx.harmonic_fret = if place == 12 { 0 } else { place };
                    }
                }
            }
            if f2 & 0x20 != 0 {
                let tf = r.u8()?;
                let period = r.u8()?;
                n.trill = tf.min(30);
                n.trill_period = if (1..=3).contains(&period) { period } else { 0 };
            }
            n.vibrato = f2 & 0x40 != 0;
        }
    }
    Ok(Some((n, dynv)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(repeat_open: bool, endings: u8) -> MasterBar {
        MasterBar {
            repeat_open,
            endings,
            ..MasterBar::default()
        }
    }

    #[test]
    fn gp4_endings_are_every_one_not_yet_taken() {
        // Repeat.gp4: bars 5 to 7 are a repeat with endings 1 to 4 and then 5 to 8.
        let mut master = vec![bar(true, 0)];
        let first = alternate_endings(4, &master);
        assert_eq!(first, 0b1111);
        master.push(bar(false, first));
        assert_eq!(alternate_endings(8, &master), 0b1111_0000);
        // A new repeat starts counting again.
        master.push(bar(true, 0));
        assert_eq!(alternate_endings(1, &master), 0b1);
        assert_eq!(alternate_endings(2, &[bar(true, 0), bar(false, 1)]), 0b10);
    }

    fn beat_with(version: V, bytes: &[u8]) -> (Beat, usize) {
        let mut r = R { d: bytes, p: 0 };
        let track = Track {
            tuning: vec![64, 59, 55, 50, 45, 40],
            ..Track::default()
        };
        let beat = read_beat(
            &mut r,
            version,
            &track,
            &mut [0; 8],
            &mut MasterBar::default(),
            &mut None,
        )
        .expect("a beat");
        (beat, r.p)
    }

    #[test]
    fn gp3_beat_effects_keep_fade_in_and_the_technique() {
        // Flags: has effects; a quarter note; the effects; no notes.
        let (fade, used) = beat_with(V::Gp3, &[0x08, 0x00, 0x10, 0x00]);
        assert!(fade.fade_in);
        assert_eq!(used, 4);
        for (code, want) in [
            (1u8, Technique::Tap),
            (2, Technique::Slap),
            (3, Technique::Pop),
        ] {
            let (b, used) = beat_with(V::Gp3, &[0x08, 0x00, 0x20, code, 0, 0, 0, 0, 0x00]);
            assert_eq!(b.technique, want);
            assert_eq!(used, 9);
        }
    }

    #[test]
    fn gp3_artificial_harmonics_reach_the_notes() {
        // A quarter note with a beat effect of artificial harmonic, then a note on the top string.
        let (b, _) = beat_with(V::Gp3, &[0x08, 0x00, 0x08, 0x40, 0x20, 0x01, 0x05]);
        assert_eq!(b.notes[0].fx.art_harmonic, 1);
        assert!(!b.notes[0].harmonic && !b.notes[0].pinch_harmonic);
        let (b, _) = beat_with(V::Gp3, &[0x08, 0x00, 0x04, 0x40, 0x20, 0x01, 0x05]);
        assert!(b.notes[0].harmonic);
    }

    #[test]
    fn a_gp5_tapped_harmonics_byte_is_the_fret_it_is_tapped_at() {
        // A note at fret 2 tapped at fret 14 is the usual 12 above; at fret 9, 7 above.
        for (tapped, place) in [(14u8, 0u8), (9, 7)] {
            let bytes = [0x28u8, 0x01, 0x02, 0x00, 0x00, 0x10, 0x03, tapped];
            let mut r = R { d: &bytes, p: 0 };
            let (n, _) = read_note(&mut r, V::Gp50, 0, 40, &mut [0; 8], &mut false, &mut false)
                .expect("a note")
                .expect("kept");
            assert_eq!(
                (n.fx.art_harmonic, n.fx.harmonic_fret),
                (2, place),
                "tapped {tapped}"
            );
        }
    }

    #[test]
    fn gp4_artificial_harmonics_keep_where_they_are_touched() {
        for (code, place) in [(15u8, 5u8), (17, 7), (22, 0)] {
            let bytes = [0x28u8, 0x01, 0x05, 0x00, 0x10, code];
            let mut r = R { d: &bytes, p: 0 };
            let (n, _) = read_note(&mut r, V::Gp4, 0, 40, &mut [0; 8], &mut false, &mut false)
                .expect("a note")
                .expect("kept");
            assert_eq!(
                (n.fx.art_harmonic, n.fx.harmonic_fret),
                (1, place),
                "code {code}"
            );
        }
    }

    #[test]
    fn gp4_harmonic_types_are_told_apart() {
        // A note with effects (flags 0x28: effects and a fret), then the second effect byte's
        // harmonic flag and the harmonic's type.
        for (code, natural, pinch, art) in [
            (1i8, true, false, 0u8),
            (3, false, false, 2),
            (4, false, true, 0),
            (5, false, false, 3),
            (15, false, false, 1),
            (17, false, false, 1),
            (22, false, false, 1),
        ] {
            let bytes = [0x28u8, 0x01, 0x05, 0x00, 0x10, code as u8];
            let mut r = R { d: &bytes, p: 0 };
            let (n, _) = read_note(&mut r, V::Gp4, 0, 40, &mut [0; 8], &mut false, &mut false)
                .expect("a note")
                .expect("kept");
            assert_eq!(
                (n.harmonic, n.pinch_harmonic, n.fx.art_harmonic),
                (natural, pinch, art),
                "type {code}"
            );
        }
    }

    fn note_with(version: V, bytes: &[u8]) -> (Note, bool, usize) {
        let mut r = R { d: bytes, p: 0 };
        let mut tremolo = false;
        let (n, _) = read_note(
            &mut r,
            version,
            0,
            40,
            &mut [0; 8],
            &mut tremolo,
            &mut false,
        )
        .expect("a note")
        .expect("kept");
        (n, tremolo, r.p)
    }

    #[test]
    fn gp4_notes_keep_tremolo_picking_accents_and_fingering() {
        // An effects note (0x28), a normal one (1), fret 5, effect flags 1 and 2.
        let (n, tremolo, used) = note_with(V::Gp4, &[0x28, 0x01, 0x05, 0x00, 0x04, 0x03]);
        assert!(tremolo && used == 6);
        assert!(!note_with(V::Gp4, &[0x28, 0x01, 0x05, 0x00, 0x00]).1);
        assert!(!n.heavy_accent && !n.accent);
        // Heavy and normal accents are not the same.
        let heavy = note_with(V::Gp4, &[0x22, 0x01, 0x05]).0;
        assert!(heavy.heavy_accent && !heavy.accent);
        let normal = note_with(V::Gp4, &[0x60, 0x01, 0x05]).0;
        assert!(normal.accent && !normal.heavy_accent);
        // Fingering: the left thumb and right little finger, and one of neither.
        let f = note_with(V::Gp4, &[0xA0, 0x01, 0x05, 0x00, 0x04]).0.fx;
        assert_eq!((f.lh_finger, f.rh_finger), (1, 5));
        let f = note_with(V::Gp4, &[0xA0, 0x01, 0x05, 0xFF, 0x02]).0.fx;
        assert_eq!((f.lh_finger, f.rh_finger), (0, 3));
    }

    #[test]
    fn slide_kinds_are_told_apart() {
        // Note flags 0x28: a fret and effects; first effect byte 0, second 0x08 (a slide), then its byte.
        let slide = |v: V, st: u8| {
            // From .gp5 a byte (the note's flags 2) follows the fret.
            let mut b = vec![0x28, 0x01, 0x05];
            if v >= V::Gp50 {
                b.push(0);
            }
            b.extend([0x00, 0x08, st]);
            note_with(v, &b).0
        };
        let n = slide(V::Gp4, 1);
        assert!(n.fx.shift_slide && !n.slide && !n.slide_out && !n.slide_in);
        assert!(slide(V::Gp4, 2).slide);
        let n = slide(V::Gp4, 3);
        assert!(n.slide_out && !n.fx.slide_out_up);
        let n = slide(V::Gp4, 4);
        assert!(!n.slide_out && n.fx.slide_out_up);
        let n = slide(V::Gp4, 0xFF);
        assert!(n.slide_in && !n.fx.slide_in_above);
        let n = slide(V::Gp4, 0xFE);
        assert!(!n.slide_in && n.fx.slide_in_above);
        // In .gp5 the byte is a set of bits.
        let n = slide(V::Gp50, 0x08);
        assert!(n.fx.slide_out_up && !n.slide_out && !n.slide);
        let n = slide(V::Gp50, 0x20);
        assert!(n.fx.slide_in_above && !n.slide_in);
        let n = slide(V::Gp50, 0x03);
        assert!(n.fx.shift_slide && n.slide);
    }

    #[test]
    fn tuplets_other_than_the_usual_keep_their_length() {
        // A quarter note flagged as a tuplet, then the tuplet's size, then no notes.
        let tuplet = |n: i32| {
            let mut b = vec![0x20, 0x00];
            b.extend(n.to_le_bytes());
            b.push(0x00);
            beat_with(V::Gp4, &b).0
        };
        let eighth_in = |n: i32| {
            let mut b = tuplet(n);
            b.dur = Dur::Eighth;
            b.ticks()
        };
        assert_eq!(tuplet(4).tuplet, 4);
        assert_eq!(tuplet(2).ticks(), Dur::Quarter.ticks() * 3 / 2);
        assert_eq!(tuplet(4).ticks(), Dur::Quarter.ticks() * 3 / 4);
        assert_eq!(tuplet(11).ticks(), Dur::Quarter.ticks() * 8 / 11);
        assert_eq!(eighth_in(3), Dur::Eighth.ticks() * 2 / 3);
        // Something that isn't a tuplet is a plain note.
        assert_eq!(tuplet(1).tuplet, 0);
        assert_eq!(tuplet(40).tuplet, 0);
    }

    #[test]
    fn a_chords_diagram_is_kept() {
        // A rest with a chord: header 0, the name "G", the first fret and six frets from the
        // highest string, then no notes.
        let rest_with = |frets: [i32; 6]| {
            let mut b = vec![0x42, 0x02, 0x00, 0x00];
            b.extend(2i32.to_le_bytes());
            b.extend([1, b'G']);
            b.extend(1i32.to_le_bytes());
            for f in frets {
                b.extend(f.to_le_bytes());
            }
            b.push(0x00);
            beat_with(V::Gp4, &b).0
        };
        let g = rest_with([3, 0, 0, 0, 2, 3]);
        assert_eq!(g.chord.as_deref(), Some("G"));
        assert!(g.chord_diagram);
        assert_eq!(g.chord_frets, Some([3, 2, 0, 0, 0, 3]));
        // Nothing played is no diagram.
        assert!(!rest_with([-1; 6]).chord_diagram);
    }

    fn bent_note(kind: u8, points: &[(i32, i32)]) -> Note {
        let mut b = vec![0x28, 0x01, 0x05, 0x01, 0x00, kind];
        b.extend(100i32.to_le_bytes());
        b.extend(i32::try_from(points.len()).unwrap().to_le_bytes());
        for &(pos, val) in points {
            b.extend(pos.to_le_bytes());
            b.extend(val.to_le_bytes());
            b.push(0);
        }
        note_with(V::Gp4, &b).0
    }

    #[test]
    fn bends_keep_whether_they_release_or_start_bent() {
        let kind = |t: u8, pts: &[(i32, i32)]| {
            let n = bent_note(t, pts);
            assert!(
                !n.has_own_shape(),
                "a plain bend, though it keeps its timing"
            );
            (n.bend, n.bend_kind)
        };
        // Bend, bend and release, pre-bend, pre-bend and release.
        let got = [
            kind(1, &[(0, 0), (6, 100), (12, 100)]),
            kind(2, &[(0, 0), (6, 100), (12, 100), (18, 0)]),
            kind(4, &[(0, 100), (12, 100)]),
            kind(5, &[(0, 100), (6, 100), (12, 0)]),
        ];
        assert_eq!(got, [(4, 0), (4, 1), (4, 2), (4, 3)]);
    }

    #[test]
    fn a_bend_release_and_bend_again_keeps_its_points() {
        let n = bent_note(3, &[(0, 0), (10, 100), (30, 0), (50, 50)]);
        assert_eq!(n.bend, 4);
        assert_eq!(n.bend_points, [(0, 0), (10, 100), (30, 0), (50, 50)]);
        // A bend to half a tone and on to a whole one has its own timing too.
        let n = bent_note(1, &[(0, 0), (20, 50), (40, 100)]);
        assert_eq!((n.bend, n.bend_points.len()), (4, 3));
    }

    #[test]
    fn a_gp4_tremolo_bar_marks_the_beat_as_whammy() {
        // A beat with effects (second flag byte 0x04), the dip and no notes.
        let mut b = vec![0x08, 0x00, 0x00, 0x04, 0x01];
        b.extend(100i32.to_le_bytes());
        b.extend(0i32.to_le_bytes());
        b.push(0x00);
        let (beat, used) = beat_with(V::Gp4, &b);
        assert!(beat.fx.whammy);
        assert_eq!(used, b.len());
        assert!(
            !beat_with(V::Gp4, &[0x08, 0x00, 0x00, 0x00, 0x00])
                .0
                .fx
                .whammy
        );
    }

    #[test]
    fn a_gp3_tremolo_bar_keeps_how_far_it_goes_down() {
        // A beat with effects (first flag byte 0x20, no slap) and a dip of 200: down two tones.
        let gp3 = |depth: i32| {
            let mut b = vec![0x08, 0x00, 0x20, 0x00];
            b.extend(depth.to_le_bytes());
            b.push(0x00);
            let (beat, used) = beat_with(V::Gp3, &b);
            assert_eq!(used, b.len());
            beat
        };
        assert_eq!(gp3(200).fx.whammy_shape(), [(0, 0), (30, -200), (60, 0)]);
        let usual = gp3(100);
        assert!(usual.fx.whammy && usual.fx.whammy_points.is_empty());
        assert!(gp3(0).fx.whammy);
    }

    #[test]
    fn a_change_of_instrument_on_a_beat_is_reported() {
        // A GP3 mix table change to program 25 and nothing else (-1 leaves a setting alone).
        let mut b = vec![0x10, 0x00, 0x19];
        b.extend([0xFF; 6]);
        b.extend((-1i32).to_le_bytes());
        b.push(0x00);
        let mut r = R { d: &b, p: 0 };
        let track = Track {
            tuning: vec![64, 59, 55, 50, 45, 40],
            ..Track::default()
        };
        let mut program = None;
        read_beat(
            &mut r,
            V::Gp3,
            &track,
            &mut [0; 8],
            &mut MasterBar::default(),
            &mut program,
        )
        .expect("a beat");
        assert_eq!((program, r.p), (Some(25), b.len()));
    }

    #[test]
    fn instrument_changes_become_the_tracks_sounds() {
        let mut t = Track {
            bars: vec![Bar::new(vec![]); 12],
            ..Track::default()
        };
        // Starts on 30; goes to 48 at bar 3, to 48 again (nothing), back to 30, then to 27 and 48.
        place_sound_changes(
            &mut t,
            30,
            &[(2, 0, 48), (4, 0, 48), (6, 0, 30), (8, 0, 27), (10, 0, 48)],
        );
        assert_eq!(
            t.sounds.iter().map(|s| s.patch.program).collect::<Vec<_>>(),
            [48, 27]
        );
        let heard: Vec<_> = (0..12).map(|b| t.sound_at(b)).collect();
        assert_eq!(heard, [0, 0, 1, 1, 1, 1, 0, 0, 2, 2, 1, 1]);
        // A change at the very start sets how the song begins.
        let mut t = Track {
            bars: vec![Bar::new(vec![]); 2],
            ..Track::default()
        };
        place_sound_changes(&mut t, 30, &[(0, 0, 48)]);
        assert_eq!(t.first_sound(), 1);
    }
}
