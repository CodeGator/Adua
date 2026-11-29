//! A track that changes instrument during a song: the further sounds it holds besides its
//! first, and the changes between them at the start of bars. Matched to files Guitar Pro 8
//! saved (`tests/fixtures/gp8/Sound change.gp`): a track lists its `<Sound>`s, and each
//! change is a `Sound` automation whose value names one as "path;name;role".

use crate::audio::{NoteEvent, Timbre};
use crate::model::{Patch, Song, Track};
use roxmltree::Node;
use serde::{Deserialize, Serialize};

/// A sound of a track besides its first. `path`, `name` and `role` are Guitar Pro's, empty
/// for one chosen here until the song is saved.
#[derive(Clone, Serialize, Deserialize, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct TrackSound {
    pub patch: Patch,
    pub path: String,
    pub name: String,
    pub role: String,
}

impl Track {
    /// How many sounds the track has.
    pub fn sound_count(&self) -> usize {
        1 + self.sounds.len()
    }

    /// Sound `k`: 0 is the track's first, 1 onwards the further ones.
    pub fn sound_patch(&self, k: usize) -> Patch {
        k.checked_sub(1).and_then(|i| self.sounds.get(i)).map_or_else(|| self.patch(), |s| s.patch.clone())
    }

    /// A change that names a sound the track has. (A bar pasted from another track may name
    /// one it doesn't.)
    fn change_at(&self, bar: usize) -> Option<usize> {
        self.bars.get(bar).and_then(|b| b.sound).map(usize::from).filter(|&k| k < self.sound_count())
    }

    /// The sound the song starts with. A change on the first bar takes the place of the
    /// starting choice, as when bars before it are deleted.
    pub fn first_sound(&self) -> usize {
        self.change_at(0).unwrap_or_else(|| Some(self.start_sound as usize).filter(|&k| k < self.sound_count()).unwrap_or(0))
    }

    /// The sound bar `bar` is played with: that of the last change at or before it.
    pub fn sound_at(&self, bar: usize) -> usize {
        (1..=bar.min(self.bars.len().saturating_sub(1))).rev().find_map(|b| self.change_at(b)).unwrap_or_else(|| self.first_sound())
    }

    /// Whether any bar is played with another sound than the track's first.
    pub fn switches(&self) -> bool {
        !self.sounds.is_empty() && (self.first_sound() != 0 || (1..self.bars.len()).any(|b| self.change_at(b).is_some()))
    }

    /// Sets the sound from the start of the song.
    pub fn set_start_sound(&mut self, k: usize) {
        self.start_sound = k.min(self.sound_count() - 1) as u8;
        if let Some(first) = self.bars.first_mut() {
            first.sound = None;
        }
    }

    /// Adds a further sound and returns its number.
    pub fn add_sound(&mut self, program: u8) -> usize {
        self.sounds.push(TrackSound { patch: Patch { program, ..Patch::default() }, ..TrackSound::default() });
        self.sounds.len()
    }

    /// Takes away further sound `k` (1 onwards) with the changes to it.
    pub fn remove_sound(&mut self, k: usize) {
        if k == 0 || k >= self.sound_count() {
            return;
        }
        self.sounds.remove(k - 1);
        // The sounds after it move up a place.
        let after = |s: u8| if s as usize > k { s - 1 } else { s };
        self.start_sound = if self.start_sound as usize == k { 0 } else { after(self.start_sound) };
        for b in &mut self.bars {
            b.sound = b.sound.filter(|&s| s as usize != k).map(after);
        }
    }

    /// The track as it sounds in bar `bar`, for playing a single note there.
    pub fn as_heard_at(&self, bar: usize) -> std::borrow::Cow<'_, Track> {
        let k = self.sound_at(bar);
        if k == 0 {
            return std::borrow::Cow::Borrowed(self);
        }
        let mut t = self.clone();
        t.patch = Some(self.sound_patch(k));
        std::borrow::Cow::Owned(t)
    }
}

/// Gives the notes of bar `bar` the sound their track has there, on the built-in sound and
/// for a MIDI device. Tracks that never change are left as they are.
pub fn apply_to_events(song: &Song, bar: usize, events: &mut [NoteEvent]) {
    let switching: Vec<bool> = song.tracks.iter().map(|t| t.switches()).collect();
    for e in events {
        let Some(track) = song.tracks.get(e.track).filter(|_| switching.get(e.track) == Some(&true)) else { continue };
        let k = track.sound_at(bar);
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

fn child<'a, 'i>(n: Node<'a, 'i>, tag: &str) -> Option<Node<'a, 'i>> {
    n.children().find(|c| c.has_tag_name(tag))
}

fn text(n: Option<Node>) -> String {
    n.map(|n| n.children().filter(|c| c.is_text()).filter_map(|c| c.text()).collect::<String>().trim().to_string()).unwrap_or_default()
}

/// How a change names a `<Sound>` element.
pub fn identity(sound: Node) -> String {
    ["Path", "Name", "Role"].map(|tag| text(child(sound, tag))).join(";")
}

/// What a `<Track>` element of a score says: the further sounds, and the changes at the
/// start of bars as (bar, sound). A change within a bar isn't shown here (it is kept with
/// the file's other settings).
pub fn read(track: Node) -> (Vec<TrackSound>, Vec<(usize, u8)>) {
    let sounds: Vec<Node> = child(track, "Sounds").map(|s| s.children().filter(|c| c.has_tag_name("Sound")).collect()).unwrap_or_default();
    let further = sounds
        .iter()
        .skip(1)
        .take(u8::MAX as usize - 1)
        .map(|&s| {
            let midi = child(s, "MIDI");
            let number = |tag: &str| text(midi.and_then(|m| child(m, tag))).parse::<u8>().unwrap_or(0).min(127);
            TrackSound {
                patch: Patch { program: number("Program"), msb: number("MSB"), lsb: number("LSB"), label: text(child(s, "Label")) },
                path: text(child(s, "Path")),
                name: text(child(s, "Name")),
                role: text(child(s, "Role")),
            }
        })
        .collect();
    let names: Vec<String> = sounds.iter().map(|&s| identity(s)).collect();
    let changes = child(track, "Automations")
        .into_iter()
        .flat_map(|a| a.children().filter(|c| c.has_tag_name("Automation")))
        .filter(|&a| text(child(a, "Type")) == "Sound" && matches!(text(child(a, "Position")).as_str(), "" | "0"))
        .filter_map(|a| {
            let bar = text(child(a, "Bar")).parse::<usize>().ok()?;
            let value = text(child(a, "Value"));
            let k = names.iter().position(|n| *n == value)?;
            u8::try_from(k).ok().map(|k| (bar, k))
        })
        .collect();
    (further, changes)
}

/// Puts the changes read from a file on the track.
pub fn place(track: &mut Track, changes: &[(usize, u8)]) {
    for &(bar, k) in changes {
        if bar == 0 {
            track.start_sound = k;
        } else if let Some(b) = track.bars.get_mut(bar) {
            b.sound = Some(k);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Instrument;

    /// The demo song with a trombone on its guitar from bar 5 to bar 8.
    fn changing() -> Song {
        let mut song = Song::demo();
        let t = &mut song.tracks[0];
        let trombone = t.add_sound(57);
        t.bars[4].sound = Some(trombone as u8);
        t.bars[8].sound = Some(0);
        song
    }

    fn heard(t: &Track) -> Vec<usize> {
        (0..t.bars.len()).map(|b| t.sound_at(b)).collect()
    }

    #[test]
    fn a_change_lasts_until_the_next() {
        let mut song = changing();
        let t = &mut song.tracks[0];
        assert_eq!(heard(t), [0, 0, 0, 0, 1, 1, 1, 1, 0, 0, 0, 0]);
        assert!(t.switches() && !Song::demo().tracks[0].switches());
        t.set_start_sound(1);
        assert_eq!(heard(t)[..5], [1; 5]);
        // A change that comes to the first bar sets how the song begins.
        t.bars.drain(..8);
        assert_eq!((t.first_sound(), heard(t)), (0, vec![0; 4]));
    }

    #[test]
    fn removing_a_sound_removes_its_changes() {
        let mut song = changing();
        let t = &mut song.tracks[0];
        let organ = t.add_sound(19) as u8;
        t.bars[10].sound = Some(organ);
        t.remove_sound(1);
        assert_eq!(t.sound_count(), 2);
        assert_eq!(heard(t)[3..], [0, 0, 0, 0, 0, 0, 0, 1, 1]);
        assert_eq!(t.sound_patch(1).program, 19);
        t.remove_sound(0);
        assert_eq!(t.sound_count(), 2, "the first sound stays");
        // A change naming a sound the track doesn't have counts for nothing.
        t.bars[2].sound = Some(7);
        assert_eq!(t.sound_at(2), 0);
    }

    #[test]
    fn playing_and_midi_use_the_bars_sound() {
        let song = changing();
        let sch = crate::audio::build_schedule(&song, 44100.0, &crate::audio::ScheduleOptions { from_bar: 0, metronome: false, count_in: false, speed: 1.0, only_bars: None });
        // The first note of a bar the first time it is played (the song has repeats).
        let at = |bar: usize| {
            let start = sch.timeline.iter().find(|b| b.bar == bar).unwrap().start;
            sch.events.iter().find(|e| e.track == 0 && e.start >= start && e.midi.is_some()).unwrap()
        };
        assert_eq!(at(0).midi.unwrap().program, Instrument::SteelGuitar.midi_program());
        assert_eq!(at(0).timbre, Timbre::Steel);
        assert_eq!((at(4).midi.unwrap().program, at(4).midi.unwrap().bank), (57, Some((0, 0))));
        assert_eq!(at(4).timbre, Timbre::of_program(Instrument::SteelGuitar, 57));
        assert_ne!(at(4).timbre, Timbre::Steel);
        assert_eq!(at(8).timbre, Timbre::Steel);
        // The bass doesn't change, so its notes name no bank.
        assert!(sch.events.iter().filter(|e| e.track == 1).all(|e| e.midi.is_none_or(|m| m.bank.is_none())));
        // The MIDI file changes program on the way and back.
        let midi = crate::fileio::export_midi(&song);
        let programs: Vec<u8> = midi.windows(2).filter(|w| w[0] == 0xC0).map(|w| w[1]).collect();
        // Channel 1: the guitar starts as itself, changes and changes back. (Only the end is
        // compared: a byte of the file's text can look like a program change.)
        assert!(programs.ends_with(&[25, 57, 25]), "{programs:?}");
    }

    #[test]
    fn guitar_pros_changes_are_read_and_written() {
        let data = crate::fixture("gp8/Sound change.gp");
        let song = crate::gpif::import_gp(&data).unwrap();
        let t = &song.tracks[0];
        assert_eq!(t.sound_count(), 2);
        assert_eq!((t.sounds[0].patch.program, t.sounds[0].name.as_str(), t.sounds[0].path.as_str()), (57, "Trombone", "Orchestra/Winds/Trombone"));
        assert_eq!(heard(t), [0, 0, 0, 0, 1, 1, 1, 1, 0, 0, 0, 0]);
        assert_eq!(song.tracks[1].sound_count(), 1);
        // Saved again: the same three changes, and the same song on reopening.
        let xml = crate::gpifwrite::gpif_xml(&song);
        for (bar, value) in [(0, "Stringed/Acoustic Guitars/Steel Guitar;;Factory"), (4, "Orchestra/Winds/Trombone;Trombone;User"), (8, "Stringed/Acoustic Guitars/Steel Guitar;;Factory")] {
            let change = format!("<Bar>{bar}</Bar>\n<Position>0</Position>\n<Visible>true</Visible>\n<Value><![CDATA[{value}]]></Value>");
            assert!(xml.replace('\r', "").contains(&change), "bar {bar}");
        }
        assert_eq!(xml.matches("<Type>Sound</Type>").count(), 4);
        assert!(xml.contains("Trombone-Solo"), "the sound's own settings stay");
        let back = crate::gpif::import_gp(&crate::gpifwrite::export_gp(&song).unwrap()).unwrap();
        assert_eq!((&back.tracks[0].sounds, heard(&back.tracks[0])), (&t.sounds, heard(t)));
        // Edited here: a change moved and the file saved says so.
        let mut edited = song.clone();
        edited.tracks[0].bars[4].sound = None;
        edited.tracks[0].bars[2].sound = Some(1);
        let back = crate::gpif::import_gp(&crate::gpifwrite::export_gp(&edited).unwrap()).unwrap();
        assert_eq!(heard(&back.tracks[0]), [0, 0, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0]);
        // The sound taken away: nothing of it is left.
        edited.tracks[0].remove_sound(1);
        let xml = crate::gpifwrite::gpif_xml(&edited);
        assert!(!xml.contains("Trombone"));
    }

    #[test]
    fn sounds_chosen_here_survive_saving() {
        let mut song = changing();
        // Two the same, so their names have to differ.
        let again = song.tracks[0].add_sound(57) as u8;
        song.tracks[0].bars[10].sound = Some(again);
        let back = crate::gpif::import_gp(&crate::gpifwrite::export_gp(&song).unwrap()).unwrap();
        let t = &back.tracks[0];
        assert_eq!(t.sounds.iter().map(|s| s.patch.program).collect::<Vec<_>>(), [57, 57]);
        assert_ne!(t.sounds[0].name, t.sounds[1].name);
        assert_eq!(heard(t), heard(&song.tracks[0]));
        // And once more, from the file just written.
        let twice = crate::gpif::import_gp(&crate::gpifwrite::export_gp(&back).unwrap()).unwrap();
        assert_eq!((&twice.tracks[0].sounds, heard(&twice.tracks[0])), (&t.sounds, heard(t)));
    }
}
