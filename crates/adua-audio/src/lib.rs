//! Sound: the built-in synthesizer (`synth`), playing a song through the sound device
//! (`audio`), the microphone and the tuner (`tuner`), and MIDI devices (`midi`). Built on
//! `adua-model`; what it needs of a file format is only in its tests.
//!
//! No test opens a sound device, the microphone or a MIDI port: with the `testing` feature
//! (which the app's tests ask for) or in this crate's own tests, every device is refused.

use adua_model::{drums, model, num};

pub mod audio;
pub mod effects;
pub mod midi;
pub mod sound_changes;
pub mod synth;
pub mod tuner;

/// Whether devices may be opened: not while testing.
pub(crate) const fn devices_allowed() -> bool {
    !cfg!(any(test, feature = "testing"))
}
