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
    n.map(|n| {
        n.children()
            .filter(|c| c.is_text())
            .filter_map(|c| c.text())
            .collect::<String>()
            .trim()
            .to_string()
    })
    .unwrap_or_default()
}

/// How a change names a `<Sound>` element.
pub fn identity(sound: Node) -> String {
    ["Path", "Name", "Role"]
        .map(|tag| text(child(sound, tag)))
        .join(";")
}

/// A change of sound within a bar, as (bar, quarter notes from its start, sound).
pub type Inside = (usize, f64, u8);

/// What a `<Track>` element of a score says: the further sounds, the changes at the start of
/// bars as (bar, sound), and those within a bar (a position counts quarter notes into it).
pub fn read(track: Node) -> (Vec<TrackSound>, Vec<(usize, u8)>, Vec<Inside>) {
    let sounds: Vec<Node> = child(track, "Sounds")
        .map(|s| s.children().filter(|c| c.has_tag_name("Sound")).collect())
        .unwrap_or_default();
    let further = sounds
        .iter()
        .skip(1)
        .take(u8::MAX as usize - 1)
        .map(|&s| {
            let midi = child(s, "MIDI");
            let number = |tag: &str| {
                text(midi.and_then(|m| child(m, tag)))
                    .parse::<u8>()
                    .unwrap_or(0)
                    .min(127)
            };
            TrackSound {
                effects: crate::gpeffects::read(s),
                patch: Patch {
                    program: number("Program"),
                    msb: number("MSB"),
                    lsb: number("LSB"),
                    label: text(child(s, "Label")),
                },
                path: text(child(s, "Path")),
                name: text(child(s, "Name")),
                role: text(child(s, "Role")),
                copy_of: None,
            }
        })
        .collect();
    let names: Vec<String> = sounds.iter().map(|&s| identity(s)).collect();
    let all: Vec<(usize, f64, u8)> = child(track, "Automations")
        .into_iter()
        .flat_map(|a| a.children().filter(|c| c.has_tag_name("Automation")))
        .filter(|&a| text(child(a, "Type")) == "Sound")
        .filter_map(|a| {
            let bar = text(child(a, "Bar")).parse::<usize>().ok()?;
            let at = text(child(a, "Position"))
                .parse::<f64>()
                .ok()
                .filter(|p| p.is_finite() && *p >= 0.0)
                .unwrap_or(0.0);
            let value = text(child(a, "Value"));
            let k = names.iter().position(|n| *n == value)?;
            u8::try_from(k).ok().map(|k| (bar, at, k))
        })
        .collect();
    let changes = all
        .iter()
        .filter(|c| c.1 == 0.0)
        .map(|&(bar, _, k)| (bar, k))
        .collect();
    let inside = all.into_iter().filter(|c| c.1 > 0.0).collect();
    (further, changes, inside)
}

#[cfg(test)]
mod tests {
    use crate::model::{Song, Track};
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

    fn heard(t: &Track) -> Vec<usize> {
        (0..t.bars.len()).map(|b| t.sound_at(b)).collect()
    }

    #[test]
    fn guitar_pros_changes_are_read_and_written() {
        let data = crate::fixture("gp8/Sound change.gp");
        let song = crate::gpif::import_gp(&data).unwrap();
        let t = &song.tracks[0];
        assert_eq!(t.sound_count(), 2);
        assert_eq!(
            (
                t.sounds[0].patch.program,
                t.sounds[0].name.as_str(),
                t.sounds[0].path.as_str()
            ),
            (57, "Trombone", "Orchestra/Winds/Trombone")
        );
        assert_eq!(heard(t), [0, 0, 0, 0, 1, 1, 1, 1, 0, 0, 0, 0]);
        assert_eq!(song.tracks[1].sound_count(), 1);
        // Saved again: the same three changes, and the same song on reopening.
        let xml = crate::gpifwrite::gpif_xml(&song);
        for (bar, value) in [
            (0, "Stringed/Acoustic Guitars/Steel Guitar;;Factory"),
            (4, "Orchestra/Winds/Trombone;Trombone;User"),
            (8, "Stringed/Acoustic Guitars/Steel Guitar;;Factory"),
        ] {
            let change = format!(
                "<Bar>{bar}</Bar>\n<Position>0</Position>\n<Visible>true</Visible>\n<Value><![CDATA[{value}]]></Value>"
            );
            assert!(xml.replace('\r', "").contains(&change), "bar {bar}");
        }
        assert_eq!(xml.matches("<Type>Sound</Type>").count(), 4);
        assert!(
            xml.contains("Trombone-Solo"),
            "the sound's own settings stay"
        );
        let back = crate::gpif::import_gp(&crate::gpifwrite::export_gp(&song).unwrap()).unwrap();
        assert_eq!(
            (&back.tracks[0].sounds, heard(&back.tracks[0])),
            (&t.sounds, heard(t))
        );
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
    fn a_change_within_a_bar_is_read_played_and_written() {
        // Saved by Guitar Pro 8: bar 1 of four quarter notes, a second sound from the third.
        let data = crate::fixture("gp8/Sound change inside a bar.gp");
        let song = crate::gpif::import_gp(&data).unwrap();
        let t = &song.tracks[0];
        assert_eq!(t.sound_count(), 2);
        let on: Vec<Option<u8>> = t.bars[0].beats.iter().map(|b| b.fx.sound).collect();
        assert_eq!(on, [None, None, Some(1), None]);
        // Saved again, it says the same, two quarter notes in; and reads back the same.
        let xml = crate::gpifwrite::gpif_xml(&song).replace('\r', "");
        assert!(
            xml.contains("<Bar>0</Bar>\n<Position>2</Position>"),
            "{xml}"
        );
        let back = crate::gpif::import_gp(&crate::gpifwrite::export_gp(&song).unwrap()).unwrap();
        assert_eq!(
            back.tracks[0].bars[0]
                .beats
                .iter()
                .map(|b| b.fx.sound)
                .collect::<Vec<_>>(),
            on
        );
        // Moved by one beat here, the file follows.
        let mut edited = song.clone();
        edited.tracks[0].bars[0].beats[2].fx.sound = None;
        edited.tracks[0].bars[0].beats[1].fx.sound = Some(1);
        let xml = crate::gpifwrite::gpif_xml(&edited).replace('\r', "");
        assert!(xml.contains("<Position>1</Position>") && !xml.contains("<Position>2</Position>"));
    }

    #[test]
    fn a_change_between_beats_is_written_and_read_where_it_falls() {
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
        // A beat and a half in: between the second and third beats of this voice.
        t.bars[0].beats[1].fx.sound = Some(num::fit::<u8>(trombone));
        t.bars[0].beats[1].fx.sound_offset = num::fit::<u16>(q / 2);
        let xml = crate::gpifwrite::gpif_xml(&song).replace('\r', "");
        assert!(
            xml.contains(
                "<Bar>0</Bar>
<Position>1.5</Position>"
            ),
            "{xml}"
        );
        let back = crate::gpif::import_gp(&crate::gpifwrite::export_gp(&song).unwrap()).unwrap();
        let beat = &back.tracks[0].bars[0].beats[1];
        assert_eq!(
            (beat.fx.sound, u32::from(beat.fx.sound_offset)),
            (Some(num::fit::<u8>(trombone)), q / 2)
        );
        assert!(back.tracks[0].bars[0].beats[2].fx.sound.is_none());
    }

    #[test]
    fn a_change_inside_a_bars_first_beat_is_written_and_read_there() {
        use crate::model::{Beat, Dur, Note};
        let q = crate::model::QUARTER;
        let mut song = Song::demo();
        let t = &mut song.tracks[0];
        let trombone = t.add_sound(57);
        t.bars[1].beats = (0..4)
            .map(|_| Beat {
                notes: vec![Note::new(0, 3)],
                ..Beat::rest(Dur::Quarter)
            })
            .collect();
        t.bars[1].beats[0].fx.sound = Some(num::fit::<u8>(trombone));
        t.bars[1].beats[0].fx.sound_offset = num::fit::<u16>(q / 2);
        let back = crate::gpif::import_gp(&crate::gpifwrite::export_gp(&song).unwrap()).unwrap();
        assert_eq!(back.tracks[0].changes_in_bar(1), [(q / 2, trombone)]);
        assert_eq!(back.tracks[0].sound_at_tick(1, q / 2 - 1), 0);
    }

    #[test]
    fn sounds_chosen_here_survive_saving() {
        let mut song = changing();
        // Two the same, so their names have to differ.
        let again = num::fit::<u8>(song.tracks[0].add_sound(57));
        song.tracks[0].bars[10].sound = Some(again);
        let back = crate::gpif::import_gp(&crate::gpifwrite::export_gp(&song).unwrap()).unwrap();
        let t = &back.tracks[0];
        assert_eq!(
            t.sounds.iter().map(|s| s.patch.program).collect::<Vec<_>>(),
            [57, 57]
        );
        assert_ne!(t.sounds[0].name, t.sounds[1].name);
        assert_eq!(heard(t), heard(&song.tracks[0]));
        // And once more, from the file just written.
        let twice = crate::gpif::import_gp(&crate::gpifwrite::export_gp(&back).unwrap()).unwrap();
        assert_eq!(
            (&twice.tracks[0].sounds, heard(&twice.tracks[0])),
            (&t.sounds, heard(t))
        );
    }
}
