//! Track icons: a small picture of the instrument, chosen from a list. Each has a number that
//! is saved with the track (as in .gp files). (Drawing them is the app's.)

use crate::model::{Instrument, Track};

/// Groups of icons: (group name, [(number, name)]).
pub const GROUPS: [(&str, &[(u8, &str)]); 3] = [
    (
        "Guitars & Basses",
        &[
            (22, "Steel-string acoustic guitar"),
            (6, "Nylon-string acoustic guitar"),
            (9, "12-string acoustic guitar"),
            (1, "Electric guitar (Strat type)"),
            (5, "Electric bass"),
            (4, "Classical guitar"),
            (2, "Electric guitar (Les Paul type)"),
            (3, "Electric guitar"),
            (14, "Electric guitar (hooked head)"),
            (10, "Upright bass"),
            (7, "Ukulele"),
            (8, "Banjo"),
            (11, "Mandolin"),
            (13, "Folk guitar"),
        ],
    ),
    (
        "Orchestral",
        &[
            (15, "Piano"),
            (16, "Electric piano"),
            (17, "Violin"),
            (18, "Trumpet"),
            (19, "Saxophone"),
            (20, "Flute"),
            (12, "Voice"),
            (21, "Strings"),
            (23, "Synthesizer"),
        ],
    ),
    (
        "Percussions",
        &[(24, "Drum kit"), (25, "Maracas"), (26, "Conga")],
    ),
];

/// The usual icon of an instrument.
pub fn default_icon(i: Instrument) -> u8 {
    use Instrument::*;
    match i {
        SteelGuitar => 22,
        NylonGuitar => 6,
        CleanGuitar => 1,
        OverdriveGuitar => 2,
        DistortionGuitar => 3,
        Bass => 5,
        Ukulele => 7,
        Banjo => 8,
        Mandolin => 11,
        Piano => 15,
        ElectricPiano | Organ => 16,
        Synth => 23,
        LeadVocals | Choir => 12,
        Violin | Cello => 17,
        Strings => 21,
        Trumpet => 18,
        Saxophone => 19,
        Flute => 20,
        Drums => 24,
    }
}

/// Whether there is an icon with this number.
pub fn known(id: u8) -> bool {
    GROUPS
        .iter()
        .any(|(_, list)| list.iter().any(|(k, _)| *k == id))
}

/// The icon a track shows: the one chosen, or its instrument's usual one.
pub fn icon_of(t: &Track) -> u8 {
    if known(t.icon) {
        t.icon
    } else {
        default_icon(t.instrument)
    }
}
