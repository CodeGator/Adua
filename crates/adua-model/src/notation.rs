//! Which staves a track shows: notation, tablature or numbered notation.

use crate::model::{Clef, Track};

/// Which staves a score shows.
#[derive(Clone, Copy, PartialEq)]
pub enum Notation {
    /// Standard notation and tablature.
    Both,
    /// Tablature only.
    TabOnly,
    /// Standard notation only.
    StandardOnly,
}

/// Whether a track shows numbered (jianpu) notation. Drums have none.
pub fn has_numbered(t: &Track) -> bool {
    t.show_num && t.clef() != Clef::Percussion
}

/// Which staves a track shows (notation, tablature) for the chosen view. Only
/// stringed instruments have tablature; other tracks show their notation, unless
/// numbered notation is shown instead. Neither: numbered notation alone.
pub fn staves(t: &Track, notation: Notation) -> (bool, bool) {
    let tab_ok = t.has_tab();
    match notation {
        Notation::Both => (t.show_std || (!tab_ok && !has_numbered(t)), tab_ok),
        Notation::TabOnly => (!tab_ok, tab_ok),
        Notation::StandardOnly => (true, false),
    }
}
