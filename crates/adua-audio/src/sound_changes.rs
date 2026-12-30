//! Giving the notes of a track that changes sound the sound it has in each bar: on the
//! built-in sound and for a MIDI device. (Which sound a bar has is in `adua_model::sounds`.)

use crate::audio::{NoteEvent, Timbre};
use crate::drums::DrumKit;
use crate::model::{InstrumentType, Song};
use crate::num;

/// Gives the notes of bar `bar`, which starts at sample `bar_start` with `spt` samples to a tick,
/// the sound their track has there, on the built-in sound and for a MIDI device. A change part-way
/// through the bar applies from its place on (`pauses` are the bar's fermata waits). A drum track's
/// sounds are kits, which the built-in sound plays (a MIDI device plays the one kit). Other tracks
/// that never change are left as they are.
pub fn apply_to_events(
    song: &Song,
    bar: usize,
    bar_start: u64,
    spt: f64,
    pauses: &[(u32, f64)],
    events: &mut [NoteEvent],
) {
    let switching: Vec<bool> = song.tracks.iter().map(|t| t.switches()).collect();
    // A drum track's sounds are its kits: each sound's kit, for the notes played in it.
    let kits: Vec<Option<Vec<DrumKit>>> = song
        .tracks
        .iter()
        .map(|t| {
            (t.kind() == InstrumentType::Drums)
                .then(|| (0..t.sound_count()).map(|k| t.kit_of(k)).collect())
        })
        .collect();
    // For each switching track, the sound at the bar's start and where it changes inside the bar.
    let inside: Vec<Vec<(u64, usize)>> = song
        .tracks
        .iter()
        .map(|t| {
            let mut found = vec![];
            if t.switches() {
                for (tick, k) in t.changes_in_bar(bar) {
                    found.push((
                        bar_start
                            + num::whole::<u64>(
                                (f64::from(tick) + crate::audio::paused_before(pauses, tick)) * spt,
                            ),
                        k,
                    ));
                }
            }
            found
        })
        .collect();
    for e in events {
        let Some(track) = song.tracks.get(e.track) else {
            continue;
        };
        let drum_kits = kits.get(e.track).and_then(Option::as_ref);
        if switching.get(e.track) != Some(&true) {
            if let Some(kit) = drum_kits.and_then(|k| k.first()) {
                e.kit = *kit;
            }
            continue;
        }
        let k = inside
            .get(e.track)
            .and_then(|c| c.iter().rev().find(|(at, _)| *at <= e.start))
            .map_or_else(|| track.sound_at(bar), |&(_, k)| k);
        e.sound = num::fit::<u8>(k);
        // A drum track changes kit, which the MIDI device plays as the one kit on channel 10.
        if let Some(kits) = drum_kits {
            e.kit = kits.get(k).copied().unwrap_or_default();
            continue;
        }
        let patch = track.sound_patch(k);
        if k != 0 {
            e.timbre = Timbre::of_program(track.instrument, patch.program);
        }
        if let Some(m) = &mut e.midi {
            m.program = patch.program;
            m.bank = Some((patch.msb, patch.lsb));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Instrument;
    use crate::num;

    /// The demo song with a trombone on its guitar from bar 5 to bar 8.
    fn changing() -> Song {
        let mut song = Song::demo();
        let t = &mut song.tracks[0];
        let trombone = t.add_sound(57);
        t.bars[4].sound = Some(num::fit::<u8>(trombone));
        t.bars[8].sound = Some(0);
        song
    }

    #[test]
    fn a_change_between_beats_applies_from_where_it_falls() {
        use crate::model::{Beat, Dur, Note};
        let q = crate::model::QUARTER;
        let mut song = Song::demo();
        let t = &mut song.tracks[0];
        let trombone = t.add_sound(57);
        t.bars[0].beats = (0..4)
            .map(|_| Beat {
                notes: vec![Note::new(0, 3)],
                ..Beat::rest(Dur::Quarter)
            })
            .collect();
        t.bars[0].beats[1].fx.sound = Some(num::fit::<u8>(trombone));
        t.bars[0].beats[1].fx.sound_offset = num::fit::<u16>(q / 2);
        // A second voice has a note exactly where the change falls: a beat and a half in.
        let eighth = || Beat::rest(Dur::Eighth);
        let note = Beat {
            notes: vec![Note::new(0, 5)],
            ..Beat::rest(Dur::Quarter)
        };
        t.bars[0].pad_voices();
        t.bars[0].voices[0] = vec![
            eighth(),
            eighth(),
            eighth(),
            note,
            Beat {
                dotted: true,
                ..Beat::rest(Dur::Quarter)
            },
        ];
        let sch = crate::audio::build_schedule(
            &song,
            44100.0,
            &crate::audio::ScheduleOptions {
                from_bar: 0,
                metronome: false,
                count_in: false,
                speed: 1.0,
                only_bars: None,
            },
        );
        let start = sch.timeline.iter().find(|b| b.bar == 0).unwrap().start;
        // The notes in order: voice 1's on beats 1 and 2, the second voice's where the change falls, then
        // voice 1's on beats 3 and 4. Only the first two are before it.
        let mut notes: Vec<_> = sch
            .events
            .iter()
            .filter(|e| e.track == 0 && e.start >= start && e.midi.is_some())
            .collect();
        notes.sort_by_key(|e| e.start);
        let programs: Vec<u8> = notes
            .iter()
            .take(5)
            .map(|e| e.midi.unwrap().program)
            .collect();
        assert_eq!(programs, [25, 25, 57, 57, 57]);
    }

    #[test]
    fn playing_and_midi_use_the_bars_sound() {
        let song = changing();
        let sch = crate::audio::build_schedule(
            &song,
            44100.0,
            &crate::audio::ScheduleOptions {
                from_bar: 0,
                metronome: false,
                count_in: false,
                speed: 1.0,
                only_bars: None,
            },
        );
        // The first note of a bar the first time it is played (the song has repeats).
        let at = |bar: usize| {
            let start = sch.timeline.iter().find(|b| b.bar == bar).unwrap().start;
            sch.events
                .iter()
                .find(|e| e.track == 0 && e.start >= start && e.midi.is_some())
                .unwrap()
        };
        assert_eq!(
            at(0).midi.unwrap().program,
            Instrument::SteelGuitar.midi_program()
        );
        assert_eq!(at(0).timbre, Timbre::Steel);
        assert_eq!(
            (at(4).midi.unwrap().program, at(4).midi.unwrap().bank),
            (57, Some((0, 0)))
        );
        assert_eq!(
            at(4).timbre,
            Timbre::of_program(Instrument::SteelGuitar, 57)
        );
        assert_ne!(at(4).timbre, Timbre::Steel);
        assert_eq!(at(8).timbre, Timbre::Steel);
        // The bass doesn't change, so its notes name no bank.
        assert!(
            sch.events
                .iter()
                .filter(|e| e.track == 1)
                .all(|e| e.midi.is_none_or(|m| m.bank.is_none()))
        );
        // The MIDI file changes program on the way and back.
        let midi = adua_formats::fileio::export_midi(&song);
        let programs: Vec<u8> = midi
            .windows(2)
            .filter(|w| w[0] == 0xC0)
            .map(|w| w[1])
            .collect();
        // Channel 1: the guitar starts as itself, changes and changes back. (Only the end is
        // compared: a byte of the file's text can look like a program change.)
        assert!(programs.ends_with(&[25, 57, 25]), "{programs:?}");
    }

    #[test]
    fn a_drum_tracks_notes_are_on_the_kit_its_bar_has() {
        use crate::drums::DrumKit;
        use crate::model::{Bar, Beat, Dur, Instrument, Note, Track};
        let mut song = Song::demo();
        let mut drums = Track::of_instrument(Instrument::Drums, "Drums");
        drums.bars = (0..song.tracks[0].bars.len())
            .map(|_| {
                Bar::new(vec![
                    Beat {
                        notes: vec![Note::new(0, 36)],
                        ..Beat::rest(Dur::Quarter)
                    };
                    4
                ])
            })
            .collect();
        let jazz = drums.add_kit(DrumKit::Jazz);
        let metal = drums.add_kit(DrumKit::Metal);
        drums.bars[1].sound = Some(num::fit::<u8>(jazz));
        drums.bars[2].beats[2].fx.sound = Some(num::fit::<u8>(metal));
        drums.bars[3].sound = Some(0);
        song.tracks.push(drums);
        let ti = song.tracks.len() - 1;
        let sch = crate::audio::build_schedule(
            &song,
            44100.0,
            &crate::audio::ScheduleOptions {
                from_bar: 0,
                metronome: false,
                count_in: false,
                speed: 1.0,
                only_bars: None,
            },
        );
        let kits = |bar: usize| {
            let start = sch.timeline.iter().find(|b| b.bar == bar).unwrap().start;
            let mut notes: Vec<_> = sch
                .events
                .iter()
                .filter(|e| e.track == ti && e.start >= start && e.timbre == Timbre::Drum)
                .collect();
            notes.sort_by_key(|e| e.start);
            notes.iter().take(4).map(|e| e.kit).collect::<Vec<_>>()
        };
        use DrumKit::{Jazz, Metal, Standard};
        assert_eq!(kits(0), [Standard; 4]);
        assert_eq!(kits(1), [Jazz; 4]);
        assert_eq!(kits(2), [Jazz, Jazz, Metal, Metal]);
        assert_eq!(kits(3), [Standard; 4]);
        // The other tracks' notes are not on a kit, and the drums stay drums for a MIDI device.
        assert!(
            sch.events
                .iter()
                .filter(|e| e.track != ti)
                .all(|e| e.kit == Standard)
        );
    }
}
