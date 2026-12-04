//! Reading a track's sounds and the changes between them from a Guitar Pro score: a track lists
//! its `<Sound>`s, and each change is a `Sound` automation whose value names one as
//! "path;name;role". (What a track does with them is in `adua_model::sounds`.)

use crate::model::Patch;
use crate::sounds::TrackSound;
use roxmltree::Node;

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

#[cfg(test)]
mod tests {
    use crate::num;
    use crate::model::{Song, Track};

    /// The demo song with a trombone on its guitar from bar 5 to bar 8.
    fn changing() -> Song {
        let mut song = Song::demo();
        let t = &mut song.tracks[0];
        let trombone = t.add_sound(57);
        t.bars[4].sound = Some(num::fit::<u8>(trombone));
        t.bars[8].sound = Some(0);
        song
    }

    fn heard(t: &Track) -> Vec<usize> {
        (0..t.bars.len()).map(|b| t.sound_at(b)).collect()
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
        let again = num::fit::<u8>(song.tracks[0].add_sound(57));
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
