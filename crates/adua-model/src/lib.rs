//! The song as Adua holds it, and the small things anything else in Adua may rely on. Nothing
//! here opens a window, a sound device or a file format: the other crates are built on it.
//!
//! - `model`: songs, tracks, bars, beats and notes, and the rules that belong to them
//! - `style`: how a score looks on the page (the stylesheet)
//! - `sounds`: a track that changes instrument during a song
//! - `kept`: what a file format keeps of a song that the model doesn't hold
//! - `midimap`: the channels a song plays on, and what a MIDI device sends
//! - `chordname`: reading a chord's name
//! - `notation`, `trackicon`: which staves a track shows, and its icon
//! - `drums`, `gm`: drum sounds, and General MIDI's names
//! - `limits`, `safefile`: how much a file may ask of the program, and writing files whole

// Narrowing a number can lose it without a word: each place that does says why it can't here.
#![warn(clippy::cast_possible_truncation)]

pub mod chordname;
pub mod drums;
pub mod gm;
pub mod kept;
pub mod limits;
pub mod midimap;
pub mod model;
pub mod notation;
pub mod safefile;
pub mod sounds;
pub mod style;
pub mod trackicon;
