//! Reading and writing songs in other programs' file formats: Guitar Pro (.gp, .gpx, and the
//! older .gp3 to .gp5), MusicXML, MIDI and text tab. Built on `adua-model`; nothing here
//! draws or plays.
//!
//! Every reader and writer answers with a `FormatError`, which says whether the file is missing,
//! damaged, too large, unsupported or empty (see `error`).
//!
//! Start with `fileio`: `load_song` opens any of them, `save_song` and `export_song` write them.
//! The rest are the formats themselves: `gpif` reads, and `gpifwrite` writes, the score inside
//! a .gp or .gpx file; `gpkeep` holds what Adua doesn't use of such a file, to write it back.

// What the formats use of the model crate, under the names they have always had here.
use adua_model::{
    chordname, drums, gm, kept, limits, midimap as midi, model, notation, num, safefile, sounds,
    style, trackicon,
};

pub mod error;
pub mod extras;
pub mod fileio;
pub mod gp5write;
pub mod gpeffects;
pub mod gpif;
pub mod gpifwrite;
pub mod gpimport;
pub mod gpinstr;
pub mod gpkeep;
pub mod gpkit;
pub mod gpsounds;
pub mod gpstyle;
pub mod gpsv;
pub mod gpx;
pub mod musicxml;
pub mod ptb;
pub mod tef;
pub mod textmidi;

pub use error::FormatError;

/// A file from the repository's tests/fixtures/ for a test; the test fails if it is missing
/// (tests/fixtures/README.md says what each file is).
#[cfg(test)]
pub(crate) fn fixture(path: &str) -> Vec<u8> {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(path);
    std::fs::read(&p).unwrap_or_else(|e| panic!("test fixture {} missing: {e}", p.display()))
}
