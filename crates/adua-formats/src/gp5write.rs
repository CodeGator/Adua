//! Writes songs as Guitar Pro 5 files (.gp5, version 5.10), following the
//! community-documented layout of the format (the same one the reader uses).
//! Guitar Pro 5 keeps two voices per bar and up to seven strings per track.

use crate::model::*;
use crate::num;

struct W {
    b: Vec<u8>,
}

impl W {
    fn u8(&mut self, v: u8) {
        self.b.push(v);
    }
    fn i8(&mut self, v: i8) {
        self.b.push(v as u8);
    }
    fn i16(&mut self, v: i16) {
        self.b.extend_from_slice(&v.to_le_bytes());
    }
    fn i32(&mut self, v: i32) {
        self.b.extend_from_slice(&v.to_le_bytes());
    }
    fn zeros(&mut self, n: usize) {
        self.b.extend(std::iter::repeat_n(0u8, n));
    }
    /// Text as single bytes (Latin-1); other characters become '?'.
    fn latin(s: &str) -> Vec<u8> {
        s.chars()
            .map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?'))
            .collect()
    }
    /// Byte length, then a block of fixed size.
    fn byte_str(&mut self, s: &str, size: usize) {
        let mut t = W::latin(s);
        t.truncate(size.min(255));
        self.u8(num::fit::<u8>(t.len()));
        let n = t.len();
        self.b.extend_from_slice(&t);
        self.zeros(size - n);
    }
    /// Int total size, byte length, text.
    fn int_byte_str(&mut self, s: &str) {
        let mut t = W::latin(s);
        t.truncate(255);
        self.i32(num::fit::<i32>(t.len()) + 1);
        self.u8(num::fit::<u8>(t.len()));
        self.b.extend_from_slice(&t);
    }
    /// Int length, text.
    fn int_str(&mut self, s: &str) {
        let t = W::latin(s);
        self.i32(num::fit::<i32>(t.len()));
        self.b.extend_from_slice(&t);
    }
}

/// MIDI channel (0..63, over four ports) for each track: drums on channel 10,
/// the others in pairs (main and effect channel).
fn channels(song: &Song) -> Vec<(usize, usize)> {
    let mut free = (0..64usize).filter(|c| c % 16 != 9);
    song.tracks
        .iter()
        .map(|t| {
            if t.instrument == Instrument::Drums {
                (9, 9)
            } else {
                let a = free.next().unwrap_or(0);
                let b = free.next().unwrap_or(a);
                (a, b)
            }
        })
        .collect()
}

/// The song as a Guitar Pro 5 file.
pub fn export_gp5(song: &Song) -> Vec<u8> {
    let mut w = W {
        b: Vec::with_capacity(64 * 1024),
    };
    w.byte_str("FICHIER GUITAR PRO v5.10", 30);
    write_song_info(&mut w, song);
    let chans = channels(song);
    write_settings(&mut w, song, &chans);
    w.i32(0);
    let nbars = song.bar_count();
    w.i32(num::fit::<i32>(nbars));
    w.i32(num::fit::<i32>(song.tracks.len()));

    write_bar_headers(&mut w, song);

    write_tracks(&mut w, song, &chans);

    write_bars(&mut w, song, nbars);
    w.b
}

fn write_song_info(w: &mut W, song: &Song) {
    // Song information.
    for s in [
        &song.title,
        &song.subtitle,
        &song.artist,
        &song.album,
        &song.words,
        &song.music_by,
        &song.copyright,
        &song.tabbed_by,
        &song.instructions,
    ] {
        w.int_byte_str(s);
    }
    // The notice, line by line.
    let notice: Vec<&str> = if song.notice.is_empty() {
        vec![]
    } else {
        song.notice.lines().collect()
    };
    w.i32(num::fit::<i32>(notice.len()));
    for l in notice {
        w.int_byte_str(l);
    }
    // Lyrics: the first track that has some.
    let lyr = song.tracks.iter().position(|t| !t.lyrics.trim().is_empty());
    w.i32(lyr.map(|k| num::fit::<i32>(k) + 1).unwrap_or(0));
    for line in 0..5 {
        match (line, lyr) {
            (0, Some(k)) => {
                w.i32(num::fit::<i32>(song.tracks[k].lyrics_bar) + 1);
                w.int_str(&song.tracks[k].lyrics);
            }
            _ => {
                w.i32(1);
                w.int_str("");
            }
        }
    }
}

fn write_settings(w: &mut W, song: &Song, chans: &[(usize, usize)]) {
    // Master effect: volume, reverb, equalizer (10 bands and gain).
    w.i32(100);
    w.i32(0);
    w.zeros(11);
    // Page setup: size, margins, proportion, header/footer flags, then the header texts.
    for v in [210, 297, 10, 10, 15, 10, 100] {
        w.i32(v);
    }
    w.i16(0x01FF);
    for s in [
        "%TITLE%",
        "%SUBTITLE%",
        "%ARTIST%",
        "%ALBUM%",
        "Words by %WORDS%",
        "Music by %MUSIC%",
        "Words & Music by %WORDSMUSIC%",
        "Copyright %COPYRIGHT%",
        "All Rights Reserved - International Copyright Secured",
        "Page %N%/%P%",
    ] {
        w.int_byte_str(s);
    }
    w.int_byte_str("Moderate");
    w.i32(song.tempo.clamp(20, 400) as i32);
    w.u8(0); // tempo shown
    w.i8(song.master.first().map(|m| m.key).unwrap_or(0));
    w.i32(0);
    let mut table = vec![(25i32, 13u8, 8u8); 64];
    for (k, t) in song.tracks.iter().enumerate() {
        let vol = num::whole::<u8>((t.volume.clamp(0.0, 1.0) * 16.0).round());
        let bal = num::whole::<u8>(
            ((t.pan.clamp(-1.0, 1.0) * 8.0) + 8.0)
                .round()
                .clamp(0.0, 16.0),
        );
        let prog = if t.instrument == Instrument::Drums {
            0
        } else {
            i32::from(t.sound_patch(t.first_sound()).program)
        };
        let (a, b) = chans[k];
        table[a] = (prog, vol, bal);
        table[b] = (prog, vol, bal);
    }
    for (prog, vol, bal) in table {
        w.i32(prog);
        w.u8(vol);
        w.u8(bal);
        w.zeros(4); // chorus, reverb, phaser, tremolo
        w.zeros(2);
    }
    // Directions: the bar (counted from 1) of each sign, or -1.
    let mut dirs = [-1i16; 19];
    for (i, mb) in song.master.iter().enumerate() {
        for slot in [
            gp5_direction_slot(mb.direction_target, DirJump::None),
            gp5_direction_slot(DirTarget::None, mb.direction_jump),
        ]
        .into_iter()
        .flatten()
        {
            if dirs[slot] < 0 {
                dirs[slot] = num::fit::<i16>(i) + 1;
            }
        }
    }
    for d in dirs {
        w.i16(d);
    }
}

fn write_bar_headers(w: &mut W, song: &Song) {
    // Bar headers.
    for (i, mb) in song.master.iter().enumerate() {
        let prev = if i > 0 {
            Some(&song.master[i - 1])
        } else {
            None
        };
        let mut flags = 0u8;
        if prev.map(|p| p.num != mb.num).unwrap_or(true) {
            flags |= 0x01;
        }
        if prev.map(|p| p.den != mb.den).unwrap_or(true) {
            flags |= 0x02;
        }
        if mb.repeat_open {
            flags |= 0x04;
        }
        if mb.repeat_close > 0 {
            flags |= 0x08;
        }
        if mb.endings != 0 {
            flags |= 0x10;
        }
        if mb.marker.is_some() {
            flags |= 0x20;
        }
        if prev
            .map(|p| p.key != mb.key || p.key_minor != mb.key_minor)
            .unwrap_or(true)
        {
            flags |= 0x40;
        }
        if mb.double_bar {
            flags |= 0x80;
        }
        if i > 0 {
            w.u8(0);
        }
        w.u8(flags);
        if flags & 0x01 != 0 {
            w.i8(mb.num as i8);
        }
        if flags & 0x02 != 0 {
            w.i8(mb.den as i8);
        }
        if flags & 0x08 != 0 {
            w.i8(mb.repeat_close.max(2) as i8);
        }
        if let Some(m) = &mb.marker {
            w.int_byte_str(m);
            w.b.extend_from_slice(&[255, 0, 0, 0]);
        }
        if flags & 0x40 != 0 {
            w.i8(mb.key);
            w.i8(if mb.key_minor { 1 } else { 0 });
        }
        if flags & 0x10 != 0 {
            w.u8(mb.endings);
        }
        if flags & 0x03 != 0 {
            // Eighth notes per beam group.
            let beams = if mb.den == 8 && mb.num % 3 == 0 {
                [3, 3, 3, 3]
            } else {
                [2, 2, 2, 2]
            };
            w.b.extend_from_slice(&beams);
        }
        if flags & 0x10 == 0 {
            w.u8(0);
        }
        w.u8(if mb.triplet_feel { 1 } else { 0 });
    }
}

fn write_tracks(w: &mut W, song: &Song, chans: &[(usize, usize)]) {
    // Tracks.
    for (k, t) in song.tracks.iter().enumerate() {
        if k == 0 {
            w.u8(0);
        }
        let drum = t.instrument == Instrument::Drums;
        let mut f1 = 0u8;
        if drum {
            f1 |= 0x01;
        }
        if t.instrument == Instrument::Banjo {
            f1 |= 0x04;
        }
        if t.visible {
            f1 |= 0x08;
        }
        if t.solo {
            f1 |= 0x10;
        }
        if t.mute {
            f1 |= 0x20;
        }
        if t.tuning_label_visible {
            f1 |= 0x80;
        }
        w.u8(f1);
        w.byte_str(&t.name, 40);
        let n = t.strings().clamp(1, 7);
        w.i32(num::fit::<i32>(n));
        for s in 0..7 {
            w.i32(if s < n {
                t.tuning.get(s).copied().unwrap_or(0) as i32
            } else {
                0
            });
        }
        let (a, b) = chans[k];
        w.i32(num::fit::<i32>(a / 16) + 1);
        w.i32(num::fit::<i32>(a % 16) + 1);
        w.i32(num::fit::<i32>(b % 16) + 1);
        w.i32(t.frets.max(12) as i32);
        w.i32(t.capo as i32);
        w.b.extend_from_slice(&[t.color[0], t.color[1], t.color[2], 0]);
        let mut f2: i16 = 0;
        if t.has_tab() {
            f2 |= 0x0001;
        }
        if t.show_std || !t.has_tab() {
            f2 |= 0x0002;
        }
        if !t.hide_diagrams {
            f2 |= 0x0040;
        }
        if t.auto_let_ring {
            f2 |= 0x0200;
        }
        w.i16(f2);
        w.u8(num::whole::<u8>(
            (t.accentuation.clamp(0.0, 1.0) * 5.0).round(),
        ));
        w.u8(0); // bank
        // Sound engine settings: humanize, unused values, instrument, equalizer, effect.
        w.u8(0);
        w.zeros(12);
        w.zeros(12);
        for _ in 0..4 {
            w.i32(-1);
        }
        // Equalizer: low, mid and high, then gain, as signed tenths of a dB, negated (so at
        // most 12.7 dB). GP5 has only three bands: Low, Medium and High.
        let g = t.equalizer.gains_db();
        for x in [g[0], g[2], g[4]] {
            let x = if t.equalizer.on { x } else { 0.0 };
            w.i8(num::whole::<i8>((-x * 10.0).round().clamp(-127.0, 127.0)));
        }
        w.i8(0);
        w.int_byte_str("");
        w.int_byte_str("");
    }
    w.u8(0);
}

fn write_bars(w: &mut W, song: &Song, nbars: usize) {
    // Bars: two voices per track.
    for bi in 0..nbars {
        for (ti, t) in song.tracks.iter().enumerate() {
            // A repeat sign for a previous bar is written out as the notes it repeats.
            let bar = t.played_bar(bi);
            for v in 0..2 {
                let beats = bar.voice(v);
                let used = v == 0 || bar.voice_used(v);
                if !used || beats.is_empty() {
                    // An empty voice: one blank beat.
                    w.i32(1);
                    w.u8(0x40);
                    w.u8(0x00);
                    w.i8(0);
                    w.u8(0);
                    w.i16(0);
                    continue;
                }
                w.i32(num::fit::<i32>(beats.len()));
                for (j, beat) in beats.iter().enumerate() {
                    let first = v == 0 && j == 0 && bi > 0;
                    let first_of_voice = v == 0 && (bi > 0 || j > 0);
                    let tempo = if ti == 0 && first {
                        song.master[bi].tempo
                    } else {
                        None
                    };
                    // A track that changes sound says so on the beat where it does.
                    let now = t.sound_in(bi, j);
                    let before = match (j, bi) {
                        (0, 0) => now,
                        (0, _) => t.sound_in(bi - 1, usize::MAX),
                        _ => t.sound_in(bi, j - 1),
                    };
                    let program =
                        (first_of_voice && t.instrument != Instrument::Drums && now != before)
                            .then(|| t.sound_patch(now).program);
                    write_beat(w, t, beat, tempo, program);
                }
            }
            // The line break flag. Guitar Pro leaves it off the last bar of the file.
            if bi + 1 < nbars || ti + 1 < song.tracks.len() {
                let m = &song.master[bi];
                w.u8(if m.line_break {
                    1
                } else if m.line_join {
                    2
                } else {
                    0
                });
            }
        }
    }
}

fn write_beat(w: &mut W, t: &Track, beat: &Beat, tempo: Option<u32>, program: Option<u8>) {
    let mut flags = 0u8;
    if beat.dotted || beat.double_dot {
        flags |= 0x01;
    }
    if beat.chord.is_some() {
        flags |= 0x02;
    }
    if beat.text.is_some() {
        flags |= 0x04;
    }
    let effects = beat.fade_in
        || beat.technique != Technique::None
        || beat.fx.whammy
        || beat.stroke != Stroke::None
        || beat.pick != PickStroke::None;
    if effects {
        flags |= 0x08;
    }
    if tempo.is_some() || program.is_some() || beat.fx.mix.is_some() {
        flags |= 0x10;
    }
    if beat.tuplet > 0 {
        flags |= 0x20;
    }
    if beat.is_rest() {
        flags |= 0x40;
    }
    w.u8(flags);
    if beat.is_rest() {
        w.u8(0x02);
    }
    w.i8(num::fit::<i8>(beat.dur.index()) - 2);
    if beat.tuplet > 0 {
        w.i32(beat.tuplet as i32);
    }
    if let Some(name) = &beat.chord {
        // A chord name, with its diagram when shown.
        let shown = beat.diagram_frets(t.strings());
        let fretted = || shown.iter().flatten().copied().filter(|&f| f > 0);
        let look = &beat.chord_look;
        // The first fret as the diagram had it, when the frets still fit under it.
        let first = match look.first_fret {
            f if f > 0 && fretted().all(|x| x >= f) => f,
            _ => fretted().min().unwrap_or(1).max(1),
        };
        if beat.chord_diagram && t.strings() == 6 && !look.is_plain() {
            // The newer layout, which has room for barres and fingers.
            w.u8(1);
            w.zeros(16);
            w.byte_str(name, 21);
            w.zeros(4);
            w.i32(first as i32);
            for s in 0..6usize {
                w.i32(
                    shown
                        .get(s)
                        .copied()
                        .flatten()
                        .map(|f| f as i32)
                        .unwrap_or(-1),
                );
            }
            w.i32(0);
            let barres: Vec<&ChordBarre> = look.barres.iter().take(5).collect();
            w.u8(num::fit::<u8>(barres.len()));
            for row in 0..3 {
                for k in 0..5 {
                    w.u8(barres.get(k).map_or(0, |b| match row {
                        0 => b.fret,
                        1 => 6 - b.from,
                        _ => 6 - b.to,
                    }));
                }
            }
            w.zeros(8);
            for k in 0..7usize {
                // The file counts from the highest string; the look from the lowest.
                w.i8(if k < 6 {
                    look.fingers.get(5 - k).copied().unwrap_or(-1)
                } else {
                    -1
                });
            }
            w.u8(u8::from(look.show_fingers));
        } else if beat.chord_diagram && t.has_strings() && t.strings() <= 6 {
            w.u8(0);
            w.int_byte_str(name);
            w.i32(first as i32);
            for s in 0..6usize {
                w.i32(
                    shown
                        .get(s)
                        .copied()
                        .flatten()
                        .map(|f| f as i32)
                        .unwrap_or(-1),
                );
            }
        } else {
            w.u8(0);
            w.int_byte_str(name);
            w.i32(0);
        }
    }
    if let Some(text) = &beat.text {
        w.int_byte_str(text);
    }
    if effects {
        let mut f1 = 0u8;
        let mut f2 = 0u8;
        if beat.fade_in {
            f1 |= 0x10;
        }
        if beat.technique != Technique::None {
            f1 |= 0x20;
        }
        if beat.stroke != Stroke::None {
            f1 |= 0x40;
        }
        if beat.pick != PickStroke::None {
            f2 |= 0x02;
        }
        if beat.fx.whammy {
            f2 |= 0x04;
        }
        w.u8(f1);
        w.u8(f2);
        if beat.technique != Technique::None {
            w.u8(beat.technique.into());
        }
        if beat.fx.whammy {
            // The tremolo bar: its points, or the usual dip and back.
            let pts = beat.fx.whammy_shape();
            w.u8(6);
            w.i32(i32::from(pts.iter().map(|p| p.1).min().unwrap_or(0)));
            w.i32(num::fit::<i32>(pts.len()));
            for (pos, val) in pts {
                w.i32(i32::from(pos));
                w.i32(i32::from(val));
                w.u8(0);
            }
        }
        if beat.stroke != Stroke::None {
            let (down, up) = if beat.stroke == Stroke::Down {
                (3, 0)
            } else {
                (0, 3)
            };
            w.u8(down);
            w.u8(up);
        }
        if beat.pick != PickStroke::None {
            w.u8(if beat.pick == PickStroke::Down { 2 } else { 1 });
        }
    }
    if tempo.is_some() || program.is_some() || beat.fx.mix.is_some() {
        // A mix table change: the instrument, the tempo and the beat's volume, pan and effects.
        let mix = beat.fx.mix.unwrap_or_default();
        w.i8(program.map_or(-1, |p| num::fit::<i8>(p.min(127))));
        for _ in 0..4 {
            w.i32(-1);
        }
        let set = [
            mix.volume,
            mix.pan,
            mix.chorus,
            mix.reverb,
            mix.phaser,
            mix.tremolo,
        ];
        for x in set {
            w.i8(x.map_or(-1, |x| num::fit::<i8>(x.min(16))));
        }
        w.int_byte_str("");
        w.i32(tempo.map_or(-1, |bpm| bpm.clamp(20, 400) as i32));
        for _ in set.iter().flatten() {
            w.u8(mix.over);
        }
        if tempo.is_some() {
            w.u8(0); // reached at once
            w.u8(0); // shown
        }
        w.u8(0); // applies to this track's settings only
        w.i8(-1); // no wah
        w.int_byte_str("");
        w.int_byte_str("");
    }
    // Notes, at most seven, on the strings they use (instruments without strings
    // can sit on any of the seven).
    let mut placed: Vec<(usize, &Note)> = vec![];
    if t.has_strings() {
        for n in &beat.notes {
            if (n.string as usize) < 7 && !placed.iter().any(|p| p.0 == n.string as usize) {
                placed.push((n.string as usize, n));
            }
        }
    } else {
        for (k, n) in beat
            .notes
            .iter()
            .take(7.min(t.strings().max(1)))
            .enumerate()
        {
            placed.push((k, n));
        }
    }
    placed.sort_by_key(|p| p.0);
    let mut sflags = 0u8;
    for (s, _) in &placed {
        sflags |= 1 << (6 - s);
    }
    w.u8(sflags);
    for (_, n) in &placed {
        // The string's own pitch class plus the fret, without a capo, as Guitar Pro names a harmonic by.
        let played = t.pitch(n).saturating_sub(t.capo_at(n.string as usize)) % 12;
        write_note(w, beat, n, t.instrument == Instrument::Drums, played);
    }
    w.i16(0);
}

/// Writes a note. `pitch_class` is that of the note played (0 for C), for an artificial harmonic.
fn write_note(w: &mut W, beat: &Beat, n: &Note, drum: bool, pitch_class: u8) {
    let fx = n.bend > 0
        || n.hammer
        || n.let_ring
        || n.grace.is_some()
        || n.staccato
        || n.palm_mute
        || beat.tremolo
        || n.slide
        || n.slide_in
        || n.slide_out
        || n.fx.shift_slide
        || n.fx.slide_out_up
        || n.fx.slide_in_above
        || n.harmonic
        || n.pinch_harmonic
        || n.fx.art_harmonic != 0
        || n.trill > 0
        || n.vibrato
        || n.wide_vibrato;
    let mut flags = 0x20 | 0x10;
    if n.heavy_accent {
        flags |= 0x02;
    }
    if n.ghost {
        flags |= 0x04;
    }
    if fx {
        flags |= 0x08;
    }
    if n.accent {
        flags |= 0x40;
    }
    let fingered = n.fx.lh_finger != 0 || n.fx.rh_finger != 0;
    if fingered {
        flags |= 0x80;
    }
    w.u8(flags);
    w.u8(if n.tie {
        2
    } else if n.dead {
        3
    } else {
        1
    });
    let dynv = num::fit::<i8>(
        Dynamic::ALL
            .iter()
            .position(|d| *d == beat.dynamic)
            .unwrap_or(4),
    ) + 1;
    w.i8(dynv);
    // Drum sounds above Guitar Pro 5's range are written as their General MIDI sound.
    let fret = if drum && !(27..=87).contains(&n.fret) {
        drum_sound(n.fret)
    } else {
        n.fret
    };
    w.i8(fret.min(127) as i8);
    if fingered {
        // The thumb is 0 and the little finger 4; -1 is none.
        w.i8(num::fit::<i8>(n.fx.lh_finger) - 1);
        w.i8(num::fit::<i8>(n.fx.rh_finger) - 1);
    }
    w.u8(0);
    if !fx {
        return;
    }
    let mut f1 = 0u8;
    let mut f2 = 0u8;
    if n.bend > 0 {
        f1 |= 0x01;
    }
    if n.hammer {
        f1 |= 0x02;
    }
    if n.let_ring {
        f1 |= 0x08;
    }
    if n.grace.is_some() {
        f1 |= 0x10;
    }
    if n.staccato {
        f2 |= 0x01;
    }
    if n.palm_mute {
        f2 |= 0x02;
    }
    if beat.tremolo {
        f2 |= 0x04;
    }
    if n.slide
        || n.slide_in
        || n.slide_out
        || n.fx.shift_slide
        || n.fx.slide_out_up
        || n.fx.slide_in_above
    {
        f2 |= 0x08;
    }
    if n.harmonic || n.pinch_harmonic || n.fx.art_harmonic != 0 {
        f2 |= 0x10;
    }
    if n.trill > 0 {
        f2 |= 0x20;
    }
    if n.vibrato || n.wide_vibrato {
        f2 |= 0x40;
    }
    w.u8(f1);
    w.u8(f2);
    if n.bend > 0 {
        // Bend points over 0..60, values in hundredths of a tone / 4.
        let pts = n.bend_shape();
        let v = pts.iter().map(|p| i32::from(p.1)).max().unwrap_or(0);
        let kind: u8 = match n.bend_kind {
            _ if n.has_own_shape() => 3,
            1 => 2,
            2 => 4,
            3 => 5,
            _ => 1,
        };
        w.u8(kind);
        w.i32(v);
        w.i32(num::fit::<i32>(pts.len()));
        for (pos, val) in pts {
            w.i32(i32::from(pos));
            w.i32(i32::from(val));
            w.u8(0);
        }
    }
    if let Some(g) = n.grace {
        w.u8(g);
        w.u8(if n.fx.grace_dyn == 0 {
            5
        } else {
            n.fx.grace_dyn
        });
        w.u8(n.fx.grace_move);
        w.u8(n.fx.grace_len.max(1));
        w.u8(u8::from(n.fx.grace_dead) | if beat.fx.grace_on_beat { 2 } else { 0 });
    }
    if beat.tremolo {
        w.u8(3);
    }
    if f2 & 0x08 != 0 {
        // The bits Guitar Pro reads them from: 1 shift, 2 legato, 4 and 8 out down and up,
        // 16 and 32 in from below and above.
        let mut st = 0i8;
        if n.fx.shift_slide {
            st |= 0x01;
        }
        if n.slide {
            st |= 0x02;
        }
        if n.slide_out {
            st |= 0x04;
        }
        if n.fx.slide_out_up {
            st |= 0x08;
        }
        if n.slide_in {
            st |= 0x10;
        }
        if n.fx.slide_in_above {
            st |= 0x20;
        }
        w.i8(st);
    }
    if f2 & 0x10 != 0 {
        match (n.pinch_harmonic, n.fx.art_harmonic) {
            (true, _) => w.i8(4),
            // Artificial: the harmonic's own pitch, the place it is touched above the note fretted
            // (12, an octave, unless it was set otherwise). It is named by its letter (C 0, D 2, E 4,
            // F 5, G 7, A 9, B 11), whether it is sharp and how many octaves up it is (0 to 2).
            (_, 1) => {
                let place = n.harmonic_frets();
                let (letter, sharp) = match (pitch_class + place % 12) % 12 {
                    0 => (0, 0),
                    1 => (0, 1),
                    2 => (2, 0),
                    3 => (2, 1),
                    4 => (4, 0),
                    5 => (5, 0),
                    6 => (5, 1),
                    7 => (7, 0),
                    8 => (7, 1),
                    9 => (9, 0),
                    10 => (9, 1),
                    _ => (11, 0),
                };
                w.i8(2);
                w.u8(letter);
                w.u8(sharp);
                w.u8((place / 12).min(2));
            }
            // Tapped, with the fret it is tapped at, and semi.
            (_, 2) => {
                w.i8(3);
                // The fret it is tapped at: the note's own and the place above it.
                w.u8(n.fret.saturating_add(n.harmonic_frets()));
            }
            (_, 3) => w.i8(5),
            _ => w.i8(1),
        }
    }
    if n.trill > 0 {
        w.u8(n.trill);
        // Eighth and quarter notes (4 and 5) have no place here: the nearest is sixteenth.
        w.u8(match n.trill_period {
            1 | 4 | 5 => 1,
            3 => 3,
            _ => 2,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_a_harmonic_is_touched_round_trips_through_gp5_and_gp() {
        // An artificial harmonic touched 12, 7, 5 and 24 frets above a note on the B string (the
        // tuning's second string, fretted at 3 and 8), and a tapped one touched at 7.
        let cases: [(u8, u8, u8); 6] = [
            (1, 12, 3),
            (1, 7, 3),
            (1, 5, 8),
            (1, 24, 3),
            (2, 7, 3),
            (2, 12, 8),
        ];
        for (kind, place, fret) in cases {
            let mut song = Song::new_blank();
            let mut n = Note::new(1, fret);
            n.fx.art_harmonic = kind;
            n.fx.harmonic_fret = if place == 12 { 0 } else { place };
            song.tracks[0].bars[0].beats[0].notes = vec![n];
            let up = natural_harmonic_semitones(place);
            let gp5 = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
            let gp = crate::gpif::import_gp(&crate::gpifwrite::export_gp(&song).unwrap()).unwrap();
            for back in [gp5, gp] {
                let got = &back.tracks[0].bars[0].beats[0].notes[0];
                assert_eq!(got.fx.art_harmonic, kind, "kind {kind} place {place}");
                // 19 may come back as 7 (the same sound).
                assert_eq!(
                    natural_harmonic_semitones(got.harmonic_frets()),
                    up,
                    "kind {kind} place {place} fret {fret}"
                );
            }
        }
    }

    #[test]
    fn the_last_bar_has_no_line_break_flag_like_guitar_pro() {
        // Files saved by Guitar Pro 5 end right after the last bar's beats; they open here too.
        let song = Song::demo();
        let data = export_gp5(&song);
        let back = crate::gpimport::import(&data).expect("reads back");
        assert_eq!(back.master.len(), song.master.len());
        // The flag is also accepted when a file does carry it.
        let mut longer = data;
        longer.push(0);
        assert!(crate::gpimport::import(&longer).is_ok());
    }

    #[test]
    fn a_song_that_starts_on_another_sound_keeps_it() {
        let mut song = Song::demo();
        let t = &mut song.tracks[0];
        let trombone = t.add_sound(57);
        t.set_start_sound(trombone);
        let back = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
        assert_eq!(back.tracks[0].program(), 57);
    }

    #[test]
    fn demo_round_trips_through_gp5() {
        let song = Song::demo();
        let data = export_gp5(&song);
        let back = crate::gpimport::import(&data).expect("reads back");
        assert_eq!(back.title, song.title);
        assert_eq!(back.tempo, song.tempo);
        assert_eq!(back.bar_count(), song.bar_count());
        assert_eq!(back.tracks.len(), song.tracks.len());
        for (a, b) in song.tracks.iter().zip(back.tracks.iter()) {
            assert_eq!(a.name, b.name);
            assert_eq!(a.tuning, b.tuning);
            for (x, y) in a.bars.iter().zip(b.bars.iter()) {
                assert_eq!(x.beats.len(), y.beats.len());
                for (p, q) in x.beats.iter().zip(y.beats.iter()) {
                    assert_eq!(p.dur, q.dur);
                    let mut pa: Vec<u8> = p.notes.iter().map(|n| a.pitch(n)).collect();
                    let mut pb: Vec<u8> = q.notes.iter().map(|n| b.pitch(n)).collect();
                    pa.sort();
                    pb.sort();
                    assert_eq!(pa, pb);
                }
            }
        }
        let mut song2 = song.clone();
        song2.master[2].direction_target = DirTarget::Segno;
        song2.master[5].direction_jump = DirJump::DalSegnoAlCoda;
        song2.master[9].direction_target = DirTarget::Coda;
        let back2 = crate::gpimport::import(&export_gp5(&song2)).expect("reads back");
        assert_eq!(back2.master[2].direction_target, DirTarget::Segno);
        assert_eq!(back2.master[5].direction_jump, DirJump::DalSegnoAlCoda);
        assert_eq!(back2.master[9].direction_target, DirTarget::Coda);
        let mut song3 = song.clone();
        song3.tracks[0].equalizer.on = true;
        song3.tracks[0]
            .equalizer
            .set_gains_db([3.5, 0.0, -12.0, 0.0, 6.0]);
        let back3 = crate::gpimport::import(&export_gp5(&song3)).expect("reads back");
        let g = back3.tracks[0].equalizer.gains_db();
        assert!(back3.tracks[0].equalizer.on);
        for (a, b) in g.iter().zip([3.5, 0.0, -12.0, 0.0, 6.0]) {
            assert!((a - b).abs() < 0.01, "{g:?}");
        }
        assert!(!back3.tracks[1].equalizer.on);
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
    fn slide_kinds_round_trip_through_gp5() {
        let mut song = Song::new_blank();
        let kinds: [fn(&mut Note); 6] = [
            |n| n.fx.shift_slide = true,
            |n| n.slide = true,
            |n| n.slide_out = true,
            |n| n.fx.slide_out_up = true,
            |n| n.slide_in = true,
            |n| n.fx.slide_in_above = true,
        ];
        for (i, k) in kinds.iter().enumerate() {
            let mut n = Note::new(num::fit::<u8>(i), num::fit::<u8>(5 + i));
            k(&mut n);
            let beats = &mut song.tracks[0].bars[0].beats;
            while beats.len() <= i {
                beats.push(Beat::rest(Dur::Sixteenth));
            }
            beats[i].notes.push(n);
        }
        let back = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
        let got: Vec<Note> = back.tracks[0].bars[0]
            .beats
            .iter()
            .flat_map(|b| b.notes.clone())
            .collect();
        let want: Vec<Note> = song.tracks[0].bars[0]
            .beats
            .iter()
            .flat_map(|b| b.notes.clone())
            .collect();
        assert_eq!(got.len(), want.len());
        for (g, w) in got.iter().zip(&want) {
            assert_eq!(
                (
                    g.slide,
                    g.slide_in,
                    g.slide_out,
                    g.fx.shift_slide,
                    g.fx.slide_in_above,
                    g.fx.slide_out_up
                ),
                (
                    w.slide,
                    w.slide_in,
                    w.slide_out,
                    w.fx.shift_slide,
                    w.fx.slide_in_above,
                    w.fx.slide_out_up
                )
            );
        }
    }

    #[test]
    fn line_breaks_come_back_from_gp5() {
        let mut song = Song::new_blank();
        let t = song.tracks[0].clone();
        song.tracks[0].bars = vec![t.bars[0].clone(); 3];
        song.master = vec![song.master[0].clone(); 3];
        song.master[1].line_break = true;
        let back = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
        let marks: Vec<bool> = back.master.iter().map(|m| m.line_break).collect();
        assert_eq!(marks, [false, true, false]);
        // "Keep together" is the other flag.
        song.master[0].line_join = true;
        let back = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
        let joins: Vec<bool> = back.master.iter().map(|m| m.line_join).collect();
        assert_eq!(joins, [true, false, false]);
    }

    #[test]
    fn a_trills_speed_round_trips_through_gp5() {
        let mut song = Song::new_blank();
        let beat = &mut song.tracks[0].bars[0].beats[0];
        beat.notes.push(crate::model::Note {
            string: 2,
            fret: 5,
            trill: 7,
            trill_period: 3,
            ..Default::default()
        });
        let back = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
        let n = &back.tracks[0].bars[0].beats[0].notes[0];
        assert_eq!((n.trill, n.trill_period), (7, 3));
        // A trill with no speed set is written as thirty-second notes, which is what it plays as.
        song.tracks[0].bars[0].beats[0].notes[0].trill_period = 0;
        let back = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
        assert_eq!(back.tracks[0].bars[0].beats[0].notes[0].trill_period, 2);
    }

    #[test]
    fn a_chords_diagram_round_trips_through_gp5() {
        let mut song = Song::new_blank();
        let beat = &mut song.tracks[0].bars[0].beats[0];
        (beat.chord, beat.chord_diagram, beat.chord_frets) =
            (Some("G".into()), true, Some([3, 2, 0, 0, 0, 3]));
        let back = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
        let b = &back.tracks[0].bars[0].beats[0];
        assert!(b.chord_diagram);
        assert_eq!(b.chord_frets, Some([3, 2, 0, 0, 0, 3]));
    }

    #[test]
    fn a_chords_first_fret_barres_and_fingers_round_trip_through_gp5() {
        let mut song = Song::new_blank();
        let beat = &mut song.tracks[0].bars[0].beats[0];
        // An F-shaped barre chord on the fifth fret: A minor at the fifth fret, lowest string first.
        let look = ChordLook {
            first_fret: 5,
            barres: vec![ChordBarre {
                fret: 5,
                from: 0,
                to: 5,
            }],
            fingers: vec![1, 3, 4, 1, 1, 1],
            show_fingers: true,
        };
        (
            beat.chord,
            beat.chord_diagram,
            beat.chord_frets,
            beat.chord_look,
        ) = (
            Some("Am".into()),
            true,
            Some([5, 7, 7, 5, 5, 5]),
            look.clone(),
        );
        let back = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
        let b = &back.tracks[0].bars[0].beats[0];
        assert_eq!(b.chord_frets, Some([5, 7, 7, 5, 5, 5]));
        assert_eq!(b.chord_look, look);
    }

    #[test]
    fn a_tracks_hidden_tuning_round_trips_through_gp5() {
        // Guitar Pro 5 says in each track whether its tuning is written above the score (bit 128 of
        // the track's first byte; alphaTab's `hide-tuning.gp5` has one track each way).
        let mut song = Song::new_blank();
        let mut second = song.tracks[0].clone();
        second.name = "Second".into();
        song.tracks.push(second);
        song.tracks[1].tuning_label_visible = false;
        let back = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
        assert_eq!(
            (
                back.tracks[0].tuning_label_visible,
                back.tracks[1].tuning_label_visible
            ),
            (true, false)
        );
    }

    #[test]
    fn a_tracks_hidden_diagrams_round_trip_through_gp5() {
        let mut song = Song::new_blank();
        let mut second = song.tracks[0].clone();
        second.name = "Second".into();
        song.tracks.push(second);
        song.tracks[1].hide_diagrams = true;
        let back = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
        assert!(!back.tracks[0].hide_diagrams && back.tracks[1].hide_diagrams);
    }

    #[test]
    fn track_mute_solo_and_hidden_round_trip_through_gp5() {
        let mut song = Song::new_blank();
        let mut second = song.tracks[0].clone();
        second.name = "Second".into();
        song.tracks.push(second);
        (
            song.tracks[0].mute,
            song.tracks[1].solo,
            song.tracks[1].visible,
        ) = (true, true, false);
        let back = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
        let flags: Vec<_> = back
            .tracks
            .iter()
            .map(|t| (t.mute, t.solo, t.visible))
            .collect();
        assert_eq!(flags, [(true, false, true), (false, true, false)]);
    }

    #[test]
    fn a_grace_note_on_the_beat_round_trips_through_gp5() {
        let mut song = Song::new_blank();
        let beats = &mut song.tracks[0].bars[0].beats;
        beats[0].notes.push(Note {
            grace: Some(3),
            ..Note::new(0, 5)
        });
        beats[0].fx.grace_on_beat = true;
        let back = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
        let b = &back.tracks[0].bars[0].beats[0];
        assert!(b.fx.grace_on_beat && b.notes[0].grace == Some(3));
        song.tracks[0].bars[0].beats[0].fx.grace_on_beat = false;
        let back = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
        assert!(!back.tracks[0].bars[0].beats[0].fx.grace_on_beat);
    }

    #[test]
    fn a_grace_notes_length_move_dynamic_and_dead_flag_round_trip_through_gp5() {
        let mut song = Song::new_blank();
        let mut n = Note {
            grace: Some(3),
            ..Note::new(0, 5)
        };
        n.fx.grace_move = 1;
        n.fx.grace_len = 3;
        n.fx.grace_dyn = 7;
        n.fx.grace_dead = true;
        song.tracks[0].bars[0].beats[0].notes.push(n);
        let back = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
        let g = &back.tracks[0].bars[0].beats[0].notes[0].fx;
        assert_eq!(
            (g.grace_move, g.grace_len, g.grace_dyn, g.grace_dead),
            (1, 3, 7, true)
        );
    }

    #[test]
    fn a_mix_change_round_trips_through_gp5_and_sets_what_is_heard() {
        let mut song = Song::new_blank();
        song.tracks[0].bars[0].beats[0].fx.mix = Some(MixChange {
            volume: Some(4),
            pan: Some(16),
            reverb: Some(9),
            over: 2,
            ..MixChange::default()
        });
        let back = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
        let b = &back.tracks[0].bars[0];
        assert_eq!(b.beats[0].fx.mix, song.tracks[0].bars[0].beats[0].fx.mix);
        assert_eq!(back.tracks[0].mix_at(0, 0), (0.25, 1.0));
    }

    #[test]
    fn a_sound_change_inside_a_bar_round_trips_through_gp5() {
        let mut song = Song::new_blank();
        song.tracks[0].add_sound(57);
        let bar = Bar::new((0..4).map(|_| Beat::rest(Dur::Quarter)).collect());
        song.tracks[0].bars = vec![bar.clone(), bar.clone(), bar];
        song.master = vec![MasterBar::default(); 3];
        song.tracks[0].bars[1].beats[2].fx.sound = Some(1);
        song.tracks[0].bars[2].beats[1].fx.sound = Some(0);
        let back = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
        let t = &back.tracks[0];
        let heard: Vec<usize> = (0..3)
            .flat_map(|b| (0..4).map(move |j| (b, j)))
            .map(|(b, j)| t.sound_in(b, j))
            .collect();
        assert_eq!(heard, [0, 0, 0, 0, 0, 0, 1, 1, 1, 0, 0, 0]);
    }

    #[test]
    fn bend_shapes_round_trip_through_gp5() {
        let mut song = Song::new_blank();
        let mut custom = Note::new(0, 7);
        custom.set_bend_points(&[(0, 0), (10, 100), (30, 0), (50, 50)]);
        let mut plain = Note::new(1, 5);
        plain.bend = 4;
        plain.bend_kind = 3;
        let beats = &mut song.tracks[0].bars[0].beats;
        beats.push(Beat::rest(Dur::Quarter));
        beats[0].notes = vec![custom.clone()];
        beats[1].notes = vec![plain];
        let back = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
        let beats = &back.tracks[0].bars[0].beats;
        assert_eq!(beats[0].notes[0].bend_points, custom.bend_points);
        assert_eq!(
            (beats[1].notes[0].bend, beats[1].notes[0].bend_kind),
            (4, 3)
        );
        assert!(beats[1].notes[0].bend_points.is_empty());
    }

    #[test]
    fn whammy_shapes_round_trip_through_gp5() {
        let mut song = Song::new_blank();
        let beats = &mut song.tracks[0].bars[0].beats;
        beats.extend([Beat::rest(Dur::Quarter), Beat::rest(Dur::Quarter)]);
        beats[0].fx.whammy = true;
        beats[1]
            .fx
            .set_whammy_points(&[(0, -100), (20, -300), (60, 0)]);
        let back = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
        let fx = |i: usize| back.tracks[0].bars[0].beats[i].fx.clone();
        assert!(fx(0).whammy && fx(0).whammy_points.is_empty());
        assert_eq!(fx(1).whammy_points, [(0, -100), (20, -300), (60, 0)]);
        assert!(!fx(2).whammy);
    }

    #[test]
    fn each_kind_of_harmonic_round_trips_through_gp5() {
        let mut song = Song::new_blank();
        let mut beats = vec![];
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
            let mut b = Beat::rest(Dur::Eighth);
            b.notes = vec![note];
            beats.push(b);
        }
        beats.push(Beat::rest(Dur::Eighth));
        beats.push(Beat::rest(Dur::Eighth));
        beats.push(Beat::rest(Dur::Quarter));
        song.tracks[0].bars[0].beats = beats;
        let back = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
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

    #[test]
    fn piano_drums_and_lyrics_round_trip() {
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
        let back = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
        assert_eq!(back.tracks[0].instrument, Instrument::LeadVocals);
        assert_eq!(back.tracks[0].lyrics, "la la la");
        assert_eq!(back.tracks[1].instrument, Instrument::Piano);
        assert!(back.tracks[1].grand());
        assert_eq!(back.tracks[2].instrument, Instrument::Drums);
        let p: Vec<u8> = back.tracks[1].bars[0].beats[0]
            .notes
            .iter()
            .map(|n| back.tracks[1].pitch(n))
            .collect();
        assert_eq!(p, vec![48, 60, 64, 67]);
        let d: Vec<u8> = back.tracks[2].bars[0].beats[0]
            .notes
            .iter()
            .map(|n| back.tracks[2].pitch(n))
            .collect();
        assert_eq!(d, vec![36, 42]);
        assert!(!back.tracks[2].has_tab());
    }

    #[test]
    fn drum_sounds_guitar_pro_5_lacks_are_written_as_general_midi() {
        let mut song = Song::new_blank();
        let mut drums = Track::of_instrument(Instrument::Drums, "Drums");
        // A rim shot, a half-open hi-hat and a ride edge Guitar Pro 5 has.
        let notes = vec![Note::new(0, 91), Note::new(1, 92), Note::new(2, 59)];
        drums.bars = vec![Bar::new(vec![Beat {
            notes,
            ..Beat::rest(Dur::Whole)
        }])];
        song.master = vec![MasterBar::default()];
        song.tracks = vec![drums];
        let back = crate::gpimport::import(&export_gp5(&song)).expect("reads back");
        let mut read: Vec<u8> = back.tracks[0].bars[0].beats[0]
            .notes
            .iter()
            .map(|n| back.tracks[0].pitch(n))
            .collect();
        read.sort();
        assert_eq!(read, vec![38, 46, 59]);
    }
}
