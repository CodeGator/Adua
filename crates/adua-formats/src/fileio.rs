//! Saving, opening and exporting songs.

use crate::error::FormatError;
use crate::model::*;
use crate::num;

/// Songs are saved as Guitar Pro files: .gp (current) or .gp5 (older).
pub const GP_EXT: &str = "gp";
/// The extension of a Guitar Pro 5 file.
pub const GP5_EXT: &str = "gp5";
/// Templates: a Guitar Pro file with a song's tracks and empty bars, as Guitar Pro 8 names them.
pub const GPT_EXT: &str = "gpt";

/// The lower-case extension of a path, or "" if it has none.
fn ext_of(path: &std::path::Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// Saves a song as a Guitar Pro file: .gp5 for the older format, .gp (or no
/// extension) for the current one. Other extensions are refused, so a Guitar Pro
/// file never ends up named like a MIDI or text file.
///
/// # Errors
///
/// The extension is another format's, the song is too large for the format or the file can't be
/// written.
pub fn save_song(song: &Song, path: &std::path::Path) -> Result<(), FormatError> {
    let data = match ext_of(path).as_str() {
        GP5_EXT => crate::gp5write::export_gp5(song),
        GP_EXT | GPT_EXT | "" => crate::gpifwrite::export_gp(song)?,
        other => {
            return Err(FormatError::Unsupported(format!(
                "Can't save as .{other}. Songs are saved as .{GP_EXT} or .{GP5_EXT}; \
                 use Export for MIDI or text tab."
            )));
        }
    };
    Ok(crate::safefile::write(path, data)?)
}

/// Writes a song in the format its extension names: Guitar Pro (.gp, .gpx,
/// .gp5), MIDI (.mid, .midi), MusicXML (.musicxml, .xml) or text tab (.txt,
/// .tab). Text tab holds one track, so it takes the first.
///
/// # Errors
///
/// The extension is one Adua doesn't write, the song is too large for the format or the file
/// can't be written.
pub fn export_song(song: &Song, path: &std::path::Path) -> Result<(), FormatError> {
    let data = match ext_of(path).as_str() {
        "gpx" => crate::gpx::export_gpx(song)?,
        "musicxml" | "xml" => crate::musicxml::export_musicxml(song).into_bytes(),
        "mid" | "midi" => export_midi(song),
        "txt" | "tab" => export_ascii(song, 0).into_bytes(),
        _ => return save_song(song, path),
    };
    Ok(crate::safefile::write(path, data)?)
}

/// What saving as a Guitar Pro 5 file loses of this song, in plain words (empty if nothing):
/// what the format has no place for, and what Adua doesn't write to it. The .gp format keeps all
/// of these.
pub fn gp5_losses(song: &Song) -> Vec<&'static str> {
    let tracks = &song.tracks;
    let bars = || tracks.iter().flat_map(|t| t.bars.iter());
    let beats = || bars().flat_map(|b| (0..STORED_VOICES).flat_map(move |v| b.voice(v).iter()));
    let notes = || beats().flat_map(|x| x.notes.iter());
    let track = |f: fn(&Track) -> bool| tracks.iter().any(f);
    let beat = |f: fn(&Beat) -> bool| beats().any(f);
    let note = |f: fn(&Note) -> bool| notes().any(f);
    let sounds =
        |f: fn(&Track, usize) -> bool| tracks.iter().any(|t| (0..t.sound_count()).any(|k| f(t, k)));
    let mut bare = tracks.clone();
    for t in &mut bare {
        t.midi = None;
    }
    let losses = [
        (
            "voices 3 and 4",
            bars().any(|b| (2..STORED_VOICES).any(|v| b.voice_used(v))),
        ),
        (
            "strings beyond the seventh",
            track(|t| t.has_strings() && t.strings() > 7),
        ),
        (
            "chords of more than 7 notes",
            tracks.iter().any(|t| {
                !t.has_strings()
                    && t.bars
                        .iter()
                        .any(|b| b.beats.iter().any(|x| x.notes.len() > 7))
            }),
        ),
        (
            "the ukulele, mandolin or choir instrument (it opens as another)",
            track(|t| {
                matches!(
                    t.instrument,
                    Instrument::Ukulele | Instrument::Mandolin | Instrument::Choir
                )
            }),
        ),
        (
            "bar repeat signs (the notes are written out)",
            bars().any(|b| b.simile != Simile::None),
        ),
        (
            "audio note settings",
            note(|n| n.playback != NotePlayback::default()),
        ),
        ("double dots", beat(|x| x.double_dot)),
        ("fermatas", beat(|x| x.fermata)),
        (
            "crescendo/diminuendo signs",
            beat(|x| x.hairpin != Hairpin::None),
        ),
        ("8va/8vb signs", beat(|x| x.ottava != 0)),
        ("lyrics typed on single beats", beat(|x| x.lyric.is_some())),
        (
            "fade outs and volume swells",
            beat(|x| x.fx.fade_out || x.fx.swell),
        ),
        ("piano pedal marks", beat(|x| x.fx.pedal != 0)),
        ("wah", beat(|x| x.fx.wah != 0)),
        (
            "arpeggios, rasgueados, golpes, pick scrapes and dead slaps",
            beat(|x| {
                x.fx.arpeggio != 0
                    || x.fx.rasgueado
                    || x.fx.golpe != 0
                    || x.fx.scrape != 0
                    || x.fx.dead_slap
            }),
        ),
        (
            "brush and arpeggio timing",
            beat(|x| x.fx.arp_len != 0 || x.fx.arp_falls != 0.0),
        ),
        ("whammy bar vibrato", beat(|x| x.fx.bridge_vibrato != 0)),
        ("slash notation", beat(|x| x.fx.slash)),
        ("wide vibrato", note(|n| n.wide_vibrato)),
        ("legato slurs", note(|n| n.fx.legato)),
        ("turns and mordents", note(|n| n.fx.ornament != 0)),
        ("left-hand taps", note(|n| n.fx.lh_tap)),
        ("string numbers", note(|n| n.fx.string_number)),
        (
            "drum notes moved to other lines",
            note(|n| n.fx.drum_line != 0),
        ),
        (
            "eighth and quarter note trill speeds",
            note(|n| n.trill > 0 && matches!(n.trill_period, 4 | 5)),
        ),
        (
            "chord diagram barres and fingers on other than six strings",
            tracks.iter().any(|t| {
                t.strings() != 6
                    && t.bars.iter().flat_map(|b| b.beats.iter()).any(|x| {
                        x.chord_diagram
                            && !(x.chord_look.barres.is_empty() && x.chord_look.fingers.is_empty())
                    })
            }),
        ),
        (
            "gradual tempo changes",
            song.master.iter().any(|m| m.tempo_ramp),
        ),
        (
            "Design mode's bar widths and spacing",
            song.master.iter().any(|m| {
                m.stretch != 1.0 && m.stretch != 0.0 || m.width_mm > 0.0 || !m.beat_shift.is_empty()
            }) || (0..tracks.len()).any(|k| song.has_own_layout(k)),
        ),
        ("multirests", track(|t| t.multirest)),
        ("short track names", track(|t| !t.short_name.is_empty())),
        ("auto brush", track(|t| t.auto_brush)),
        ("playing styles", track(|t| t.playing_style != 0)),
        ("chosen track icons", track(|t| t.icon != 0)),
        ("palm mute amount", track(|t| t.palm_mute > 0.0)),
        ("accentuation", track(|t| t.accentuation > 0.0)),
        ("numbered notation", track(|t| t.show_num)),
        (
            "single/grand staff choice",
            track(|t| {
                t.grand_staff
                    != matches!(
                        t.instrument,
                        Instrument::Piano | Instrument::ElectricPiano | Instrument::Organ
                    )
                    && t.kind() == InstrumentType::Keyboard
            }),
        ),
        (
            "the Stringed switch",
            track(|t| !t.stringed && t.has_strings()),
        ),
        ("transposition", track(|t| t.transpose.is_some())),
        ("partial capos", track(|t| t.partial_capo != 0)),
        (
            "tuning names",
            track(|t| !t.tuning_label.is_empty() || !t.tuning_flat),
        ),
        ("the MIDI switch", track(|t| t.plays_midi)),
        (
            "your MIDI ports and channels",
            crate::midi::connections(tracks) != crate::midi::connections(&bare),
        ),
        (
            "sound banks",
            sounds(|t, k| {
                let p = t.sound_patch(k);
                p.msb != 0 || p.lsb != 0
            }),
        ),
        (
            "sound labels",
            sounds(|t, k| !t.sound_patch(k).label.is_empty()),
        ),
        (
            "effect pedals",
            sounds(|t, k| !t.sound_effects(k).is_empty()),
        ),
        (
            "sounds the song never changes to",
            tracks.iter().any(|t| {
                (0..t.sound_count()).any(|k| {
                    k != t.first_sound()
                        && !(0..t.bars.len()).any(|i| {
                            t.sound_in(i, 0) == k
                                || t.changes_in_bar(i).into_iter().any(|c| c.1 == k)
                        })
                })
            }),
        ),
        (
            "sound changes inside a beat",
            beat(|x| x.fx.sound.is_some() && x.fx.sound_offset != 0),
        ),
        (
            "parts of the equalizer (it has only low, middle and high)",
            track(|t| {
                let e = &t.equalizer;
                let usual = Equalizer::default().knobs;
                let g = e.gains_db();
                e.audible()
                    && (g[1].abs() > 0.05
                        || g[3].abs() > 0.05
                        || [2, 3, 5, 7].iter().any(|&k| e.knobs[k] != usual[k]))
            }),
        ),
    ];
    losses
        .into_iter()
        .filter_map(|(what, lost)| lost.then_some(what))
        .collect()
}

/// Reads a song in any format Adua opens, chosen by the file's extension.
///
/// # Errors
///
/// The file can't be read, its extension isn't one Adua opens, or what it holds is damaged,
/// unsupported, too large or empty.
pub fn load_song(path: &std::path::Path) -> Result<Song, FormatError> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let data = crate::limits::read_file(path, crate::limits::MAX_FILE)?;
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Untitled".into());
    let mut song = match ext.as_str() {
        "gp3" | "gp4" | "gp5" => crate::gpimport::import(&data)?,
        "gp" | "gpt" => crate::gpif::import_gp(&data)?,
        "gpx" => crate::gpif::import_gpx(&data)?,
        "ptb" => crate::ptb::import_ptb(&data)?,
        "tef" => crate::tef::import_tef(&data)?,
        "mid" | "midi" => crate::textmidi::import_midi(&data, &stem)?,
        "musicxml" | "xml" | "mxl" => crate::musicxml::import_musicxml(&data, &stem)?,
        "txt" | "tab" => song_from_track(
            crate::textmidi::import_ascii(&String::from_utf8_lossy(&data))?,
            &stem,
        ),
        _ => return Err(FormatError::Unsupported("Adua opens Guitar Pro (.gp, .gpx, .gp3-.gp5), MusicXML (.musicxml, .xml, .mxl), MIDI and text tab files.".into())),
    };
    song.normalize();
    Ok(song)
}

fn vlq(out: &mut Vec<u8>, mut v: u32) {
    let mut buf = [0u8; 5];
    let mut i = 4;
    buf[i] = (v & 0x7f) as u8;
    v >>= 7;
    while v > 0 {
        i -= 1;
        buf[i] = ((v & 0x7f) as u8) | 0x80;
        v >>= 7;
    }
    out.extend_from_slice(&buf[i..]);
}

fn chunk(out: &mut Vec<u8>, events: &mut [(u32, Vec<u8>)]) {
    events.sort_by_key(|e| e.0);
    let mut data = vec![];
    let mut last = 0;
    for (t, ev) in events.iter() {
        vlq(&mut data, t - last);
        last = *t;
        data.extend_from_slice(ev);
    }
    vlq(&mut data, 0);
    data.extend_from_slice(&[0xff, 0x2f, 0x00]);
    out.extend_from_slice(b"MTrk");
    out.extend_from_slice(&num::fit::<u32>(data.len()).to_be_bytes());
    out.extend_from_slice(&data);
}

/// A MIDI meta event (0xFF, kind, length, body).
fn meta(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut ev = vec![0xff, kind];
    vlq(&mut ev, num::fit::<u32>(body.len()));
    ev.extend_from_slice(body);
    ev
}

/// Writes the song as a standard MIDI file: a conductor track (title, tempo, time
/// and key signatures, section markers) and one track per instrument. Repeats are
/// played out, since MIDI has no way to mark them.
pub fn export_midi(song: &Song) -> Vec<u8> {
    let order = song.play_order();
    let mut out = vec![];
    out.extend_from_slice(b"MThd");
    out.extend_from_slice(&6u32.to_be_bytes());
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&num::fit::<u16>(song.tracks.len() + 1).to_be_bytes());
    out.extend_from_slice(&num::fit::<u16>(QUARTER).to_be_bytes());

    // Tempo / time signature track.
    let mut tempo_ev = vec![];
    let mut t = 0u32;
    let mut last_tempo = 0;
    let mut last_sig = (0, 0);
    let mut last_key = None;
    let tempos = song.tempos();
    for &bi in &order {
        let tempo = tempos.at(bi);
        if tempo != last_tempo {
            let us = 60_000_000 / tempo;
            // A tempo event holds three bytes of it.
            let [_, hi, mid, lo] = us.to_be_bytes();
            tempo_ev.push((t, vec![0xff, 0x51, 0x03, hi, mid, lo]));
            last_tempo = tempo;
        }
        let mb = &song.master[bi];
        if (mb.num, mb.den) != last_sig {
            let dd = num::whole::<u8>((mb.den as f32).log2());
            tempo_ev.push((t, vec![0xff, 0x58, 0x04, mb.num, dd, 24, 8]));
            last_sig = (mb.num, mb.den);
        }
        if last_key != Some((mb.key, mb.key_minor)) {
            tempo_ev.push((t, meta(0x59, &[mb.key as u8, mb.key_minor as u8])));
            last_key = Some((mb.key, mb.key_minor));
        }
        if let Some(m) = &mb.marker {
            tempo_ev.push((t, meta(0x06, m.as_bytes())));
        }
        t += mb.ticks();
    }
    tempo_ev.insert(0, (0, meta(0x03, song.title.as_bytes())));
    chunk(&mut out, &mut tempo_ev);

    let channels = crate::midi::playing(&song.tracks);
    for (ti, tr) in song.tracks.iter().enumerate() {
        let channels = channels[ti];
        let mut ev: Vec<(u32, Vec<u8>)> = vec![(0, meta(0x03, tr.name.as_bytes()))];
        // (A drum track's other sounds are other kits, which play as the one kit.)
        let switches = tr.switches() && tr.kind() != crate::model::InstrumentType::Drums;
        // The bank only where one is chosen, so other files stay as they were.
        let banked =
            (0..tr.sound_count()).any(|k| (tr.sound_patch(k).msb, tr.sound_patch(k).lsb) != (0, 0));
        let sound_in = |bar: usize, beat: usize| if switches { tr.sound_in(bar, beat) } else { 0 };
        let choose = |ev: &mut Vec<(u32, Vec<u8>)>, at: u32, ch: u8, k: usize| {
            let [msb, lsb, program] = crate::midi::sound_messages(ch, &tr.sound_patch(k));
            if banked {
                ev.extend([(at, msb), (at, lsb)]);
            }
            ev.push((at, program));
        };
        let mut sound = order.first().map_or(0, |&b| sound_in(b, 0));
        for ch in channels.all(tr.tuning.len()) {
            choose(&mut ev, 0, ch, sound);
            ev.push((
                0,
                vec![
                    0xB0 | ch,
                    7,
                    num::whole::<u8>(tr.volume.clamp(0.0, 1.0) * 127.0),
                ],
            ));
            ev.push((
                0,
                vec![
                    0xB0 | ch,
                    10,
                    num::whole::<u8>((tr.pan.clamp(-1.0, 1.0) + 1.0) * 63.5),
                ],
            ));
        }
        // Changes of sound along the way, ahead of the notes that need them.
        let mut at = 0u32;
        for &bi in &order {
            // The bar's own change, then those inside it.
            let mut here = vec![(0, sound_in(bi, 0))];
            if switches {
                here.extend(tr.changes_in_bar(bi));
            }
            for (tick, k) in here {
                if k != sound {
                    sound = k;
                    for ch in channels.all(tr.tuning.len()) {
                        choose(&mut ev, at + tick, ch, sound);
                    }
                }
            }
            at += song.master[bi].ticks();
        }
        for v in 0..STORED_VOICES {
            // Every beat of this voice in play order, with its start time.
            let mut seq: Vec<(u32, &Beat)> = vec![];
            let mut t = 0u32;
            for &bi in &order {
                let bar = tr.played_bar(bi);
                if v == 0 || bar.voice_used(v) {
                    let mut tick = t;
                    for beat in bar.voice(v) {
                        seq.push((tick, beat));
                        tick += beat.ticks();
                    }
                }
                t += song.master[bi].ticks();
            }
            for (i, &(tick, beat)) in seq.iter().enumerate() {
                for n in beat.notes.iter().filter(|n| !n.tie) {
                    // A tied note continues this one, so hold it to the end of the tie.
                    let mut end = tick + beat.ticks();
                    for &(t2, b2) in &seq[i + 1..] {
                        match b2.note_on(n.string) {
                            Some(m) if m.tie && t2 == end => end = t2 + b2.ticks(),
                            _ => break,
                        }
                    }
                    let p = tr.sound(n);
                    // The note's own playback settings (not on an arpeggio's notes).
                    let own = if beat.fx.arpeggio == 0 {
                        n.playback
                    } else {
                        NotePlayback::default()
                    };
                    let vel = num::whole::<u8>(
                        (beat.dynamic.velocity() as f32 * own.gain())
                            .round()
                            .clamp(1.0, 127.0),
                    );
                    let length = num::whole::<u32>((end - tick) as f64 * own.length());
                    let tick = tick.saturating_add_signed(own.offset_ticks());
                    // Bends and slides aren't written, so every note is on the first channel.
                    let ch = channels.of(n.string, false);
                    ev.push((tick, vec![0x90 | ch, p, vel]));
                    let off = length.saturating_sub(10).max(1);
                    ev.push((tick + off, vec![0x80 | ch, p, 0]));
                }
            }
        }
        chunk(&mut out, &mut ev);
    }
    out
}

pub use crate::textmidi::export_ascii;

/// Builds a one-track song around an imported track.
pub fn song_from_track(track: Track, title: &str) -> Song {
    let mut s = Song::new_blank();
    s.title = title.to_string();
    s.master = (0..track.bars.len().max(1))
        .map(|_| MasterBar::default())
        .collect();
    s.tracks = vec![track];
    s.normalize();
    s
}

/// A 16-bit stereo WAV file.
pub fn wav_bytes(samples: &[f32], sr: u32) -> Vec<u8> {
    let data_len = num::fit::<u32>(samples.len() * 2);
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&sr.to_le_bytes());
    out.extend_from_slice(&(sr * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for x in samples {
        out.extend_from_slice(&num::whole::<i16>(x.clamp(-1.0, 1.0) * 32767.0).to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bar of four quarter notes, on the first string at the frets given.
    fn four_notes(frets: [u8; 4]) -> Vec<Beat> {
        frets
            .iter()
            .map(|&f| Beat {
                notes: vec![Note::new(0, f)],
                ..Beat::rest(Dur::Quarter)
            })
            .collect()
    }

    /// The demo with finger marks, a heavy accent, tremolo picking, a whammy bar, the further
    /// harmonics, the four kinds of bend, and a change of sound on bar 5 and back on bar 9.
    fn song_with_the_less_usual_marks() -> Song {
        let mut song = Song::demo();
        let t = &mut song.tracks[0];
        t.bars[1].beats = four_notes([3, 5, 7, 8]);
        t.bars[1].beats[0].notes[0].fx.lh_finger = 2;
        t.bars[1].beats[0].notes[0].fx.rh_finger = 5;
        t.bars[1].beats[1].notes[0].heavy_accent = true;
        t.bars[1].beats[2].tremolo = true;
        t.bars[1].beats[3].fx.whammy = true;
        t.bars[2].beats = four_notes([12, 12, 12, 12]);
        t.bars[2].beats[0].notes[0].fx.art_harmonic = 2;
        t.bars[2].beats[1].notes[0].fx.art_harmonic = 3;
        t.bars[2].beats[2].notes[0].pinch_harmonic = true;
        t.bars[3].beats = four_notes([5, 5, 5, 5]);
        for (k, b) in t.bars[3].beats.iter_mut().enumerate() {
            b.notes[0].bend = 4;
            b.notes[0].bend_kind = crate::num::fit::<u8>(k);
        }
        let trombone = t.add_sound(57);
        t.bars[4].sound = Some(crate::num::fit::<u8>(trombone));
        t.bars[8].sound = Some(0);
        song
    }

    /// What of `song_with_the_less_usual_marks` a file lost.
    fn marks_lost(back: &Song) -> Vec<&'static str> {
        let g = &back.tracks[0];
        let note = |bar: usize, beat: usize| g.bars[bar].beats[beat].notes[0].clone();
        let beat = |bar: usize, beat: usize| &g.bars[bar].beats[beat];
        let mut lost = vec![];
        let mut check = |ok: bool, what: &'static str| {
            if !ok {
                lost.push(what);
            }
        };
        check(
            (note(1, 0).fx.lh_finger, note(1, 0).fx.rh_finger) == (2, 5),
            "finger marks",
        );
        check(
            note(1, 1).heavy_accent && !note(1, 0).heavy_accent,
            "heavy accent",
        );
        check(
            !note(1, 1).accent,
            "heavy accent that is not also a normal one",
        );
        check(beat(1, 2).tremolo && !beat(1, 1).tremolo, "tremolo picking");
        check(beat(1, 3).fx.whammy && !beat(1, 2).fx.whammy, "whammy bar");
        check(note(2, 0).fx.art_harmonic == 2, "tapped harmonic");
        check(note(2, 1).fx.art_harmonic == 3, "semi harmonic");
        check(
            note(2, 2).pinch_harmonic && !note(2, 3).pinch_harmonic && !note(2, 3).harmonic,
            "pinch harmonic",
        );
        check(
            (0..4).map(|k| note(3, k).bend_kind).eq([0, 1, 2, 3]) && note(3, 0).bend == 4,
            "kinds of bend",
        );
        check(
            g.sounds.iter().map(|s| s.patch.program).eq([57]),
            "the sound it changes to",
        );
        check(
            (0..12)
                .map(|b| g.sound_at(b))
                .eq([0, 0, 0, 0, 1, 1, 1, 1, 0, 0, 0, 0]),
            "where the sound changes",
        );
        lost
    }

    #[test]
    fn a_gp5_file_keeps_the_less_usual_marks() {
        let back = crate::gpimport::import(&crate::gp5write::export_gp5(
            &song_with_the_less_usual_marks(),
        ))
        .unwrap();
        assert_eq!(marks_lost(&back), Vec::<&str>::new());
    }

    #[test]
    fn a_gp_file_keeps_the_less_usual_marks() {
        let back = crate::gpif::import_gp(
            &crate::gpifwrite::export_gp(&song_with_the_less_usual_marks()).unwrap(),
        )
        .unwrap();
        assert_eq!(marks_lost(&back), Vec::<&str>::new());
    }

    #[test]
    fn a_gpx_file_keeps_the_less_usual_marks() {
        let back = crate::gpif::import_gpx(
            &crate::gpx::export_gpx(&song_with_the_less_usual_marks()).unwrap(),
        )
        .unwrap();
        assert_eq!(marks_lost(&back), Vec::<&str>::new());
    }

    #[test]
    fn a_file_that_cannot_be_opened_says_why() {
        let dir = temp_dir("why");
        let missing = load_song(&dir.join("nothing.gp")).unwrap_err();
        assert!(
            missing.is_missing() && !missing.is_the_files_fault(),
            "{missing}"
        );
        std::fs::write(dir.join("odd.xyz"), b"x").unwrap();
        assert!(matches!(
            load_song(&dir.join("odd.xyz")),
            Err(FormatError::Unsupported(_))
        ));
        std::fs::write(dir.join("junk.gp"), b"not a zip").unwrap();
        assert!(matches!(
            load_song(&dir.join("junk.gp")),
            Err(FormatError::Damaged(_))
        ));
        assert!(matches!(
            save_song(&Song::demo(), &dir.join("a.mid")),
            Err(FormatError::Unsupported(_))
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A fresh, empty folder for one test's files.
    fn temp_dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("adua-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn save_refuses_formats_it_cannot_write() {
        let d = temp_dir("save-refuses");
        for name in ["song.mid", "song.txt", "song.json"] {
            let p = d.join(name);
            assert!(
                save_song(&Song::demo(), &p).is_err(),
                "{name} should be refused"
            );
            assert!(!p.exists(), "{name} should not be written");
        }
        assert!(save_song(&Song::demo(), &d.join("song")).is_ok());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn export_writes_the_format_the_extension_names() {
        let d = temp_dir("export");
        let song = Song::demo();
        for name in [
            "song.gp",
            "song.gpx",
            "song.gp5",
            "song.mid",
            "song.musicxml",
            "song.txt",
        ] {
            let p = d.join(name);
            export_song(&song, &p).unwrap();
            let back = load_song(&p).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(!back.tracks.is_empty(), "{name} came back empty");
        }
        let midi = std::fs::read(d.join("song.mid")).unwrap();
        assert!(midi.starts_with(b"MThd"));
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod gp5_loss_tests {
    use super::*;
    use adua_model::effects::{Effect, EffectKind};

    /// A plain song with a note or two, of which .gp5 loses nothing.
    fn plain() -> Song {
        let mut song = Song::new_blank();
        for bar in &mut song.tracks[0].bars {
            bar.beats = vec![Beat::default(), Beat::default()];
            for beat in &mut bar.beats {
                beat.notes = vec![Note::new(1, 3)];
            }
        }
        song.normalize();
        song
    }

    /// Whatever a .gp5 file doesn't give back must be among what the save warns of. A new field
    /// of the song belongs in this list.
    #[test]
    fn whatever_gp5_loses_is_warned_of() {
        assert_eq!(gp5_losses(&plain()), Vec::<&str>::new());
        let mut silent = vec![];
        macro_rules! check {
            ($name:expr, |$s:ident| $set:expr, $get:expr) => {{
                let mut song = plain();
                {
                    let $s = &mut song;
                    $set;
                }
                song.normalize();
                let want = {
                    let $s = &mut song;
                    format!("{:?}", $get)
                };
                let data = crate::gp5write::export_gp5(&song);
                let mut back = crate::gpimport::import(&data).expect("reads back");
                let got = {
                    let $s = &mut back;
                    format!("{:?}", $get)
                };
                if want != got && gp5_losses(&song).is_empty() {
                    silent.push($name);
                }
            }};
        }
        macro_rules! track {
            ($f:ident = $v:expr) => {
                check!(stringify!($f), |s| s.tracks[0].$f = $v, s.tracks[0].$f)
            };
        }
        macro_rules! beat {
            ($($f:ident).+ = $v:expr) => {
                check!(
                    stringify!($($f).+),
                    |s| s.tracks[0].bars[1].beats[0].$($f).+ = $v,
                    s.tracks[0].bars[1].beats[0].$($f).+
                )
            };
        }
        macro_rules! note {
            ($($f:ident).+ = $v:expr) => {
                check!(
                    stringify!($($f).+),
                    |s| s.tracks[0].bars[1].beats[0].notes[0].$($f).+ = $v,
                    s.tracks[0].bars[1].beats[0].notes[0].$($f).+
                )
            };
        }
        macro_rules! bar {
            ($f:ident = $v:expr) => {
                check!(stringify!($f), |s| s.master[1].$f = $v, s.master[1].$f)
            };
        }
        bar!(marker = Some("M".into()));
        bar!(tempo = Some(150));
        bar!(tempo_ramp = true);
        bar!(key = 3);
        bar!(triplet_feel = true);
        bar!(double_bar = true);
        bar!(endings = 5);
        bar!(line_break = true);
        bar!(stretch = 2.0);
        bar!(width_mm = 50.0);
        bar!(beat_shift = vec![(0, 2.0)]);
        track!(capo = 3);
        track!(multirest = true);
        track!(short_name = "s".into());
        track!(auto_let_ring = true);
        track!(hide_diagrams = true);
        track!(auto_brush = true);
        track!(playing_style = 1);
        track!(icon = 5);
        track!(palm_mute = 0.5);
        track!(accentuation = 0.4);
        track!(lyrics = "la".into());
        track!(show_num = true);
        track!(stringed = false);
        track!(transpose = Some(2));
        track!(partial_capo = 3);
        track!(tuning_flat = false);
        track!(tuning_label = "X".into());
        track!(plays_midi = true);
        track!(
            midi = Some(MidiSetup {
                port: 1,
                channel: 4,
                effects: 5,
                per_string: false
            })
        );
        for i in Instrument::ALL {
            check!(
                "instrument",
                |s| s.tracks[0].set_instrument(i),
                s.tracks[0].instrument
            );
        }
        check!(
            "bank",
            |s| {
                let mut p = s.tracks[0].patch();
                (p.msb, p.lsb) = (2, 3);
                s.tracks[0].set_patch(p);
            },
            (s.tracks[0].patch().msb, s.tracks[0].patch().lsb)
        );
        check!(
            "label",
            |s| {
                let mut p = s.tracks[0].patch();
                p.label = "L".into();
                s.tracks[0].set_patch(p);
            },
            s.tracks[0].patch().label
        );
        check!(
            "effects",
            |s| s.tracks[0].effects = vec![Effect::new(EffectKind::Reverb)],
            s.tracks[0].effects
        );
        check!(
            "further sound",
            |s| s.tracks[0].add_sound(57),
            s.tracks[0].sound_count()
        );
        check!(
            "sound inside a beat",
            |s| {
                s.tracks[0].add_sound(57);
                s.tracks[0].bars[1].beats[0].fx.sound = Some(1);
                s.tracks[0].bars[1].beats[0].fx.sound_offset = 10;
            },
            s.tracks[0].bars[1].beats[0].fx.sound_offset
        );
        check!(
            "equalizer",
            |s| {
                s.tracks[0].equalizer.on = true;
                s.tracks[0].equalizer.set_gains_db([3.0; 5]);
            },
            s.tracks[0].equalizer.gains_db()
        );
        check!(
            "simile",
            |s| s.tracks[0].bars[2].simile = Simile::One,
            s.tracks[0].bars[2].simile
        );
        beat!(dotted = true);
        beat!(text = Some("x".into()));
        beat!(chord = Some("Am".into()));
        beat!(stroke = Stroke::Down);
        beat!(double_dot = true);
        beat!(fermata = true);
        beat!(hairpin = Hairpin::Crescendo);
        beat!(lyric = Some("la".into()));
        beat!(ottava = 1);
        beat!(pick = PickStroke::Down);
        beat!(tremolo = true);
        beat!(fade_in = true);
        beat!(fx.fade_out = true);
        beat!(fx.swell = true);
        beat!(fx.pedal = 1);
        beat!(fx.wah = 1);
        beat!(fx.arpeggio = 1);
        beat!(fx.rasgueado = true);
        beat!(fx.golpe = 1);
        beat!(fx.scrape = 1);
        beat!(fx.dead_slap = true);
        beat!(fx.arp_len = 100);
        beat!(fx.arp_falls = 0.5);
        beat!(fx.whammy = true);
        beat!(fx.bridge_vibrato = 1);
        beat!(fx.slash = true);
        note!(tie = true);
        note!(hammer = true);
        note!(slide = true);
        note!(bend = 4);
        note!(vibrato = true);
        note!(palm_mute = true);
        note!(let_ring = true);
        note!(dead = true);
        note!(ghost = true);
        note!(harmonic = true);
        note!(accent = true);
        note!(staccato = true);
        note!(heavy_accent = true);
        note!(pinch_harmonic = true);
        note!(slide_in = true);
        note!(slide_out = true);
        note!(wide_vibrato = true);
        note!(trill = 7);
        note!(grace = Some(3));
        note!(fx.legato = true);
        note!(fx.ornament = 1);
        note!(fx.lh_tap = true);
        note!(fx.shift_slide = true);
        note!(fx.lh_finger = 2);
        note!(fx.rh_finger = 2);
        note!(fx.string_number = true);
        note!(fx.drum_line = 3);
        assert_eq!(silent, Vec::<&str>::new());
    }
}
