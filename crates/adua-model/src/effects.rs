//! The effect pedals on a sound: which there are, in what order, and where their knobs are.
//! (What each does to the sound is in `adua_audio::effects`.)

use serde::{Deserialize, Serialize};

/// The most knobs an effect has; one with fewer leaves the rest at nought.
pub const EFFECT_KNOBS: usize = 5;

/// A kind of effect.
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub enum EffectKind {
    /// The sound of a room around the instrument.
    Reverb,
    /// Echoes, as from a tape.
    Delay,
}

impl EffectKind {
    /// Every kind, in the order they are offered.
    pub const ALL: [EffectKind; 2] = [EffectKind::Reverb, EffectKind::Delay];

    /// The name shown for it.
    pub fn name(self) -> &'static str {
        match self {
            EffectKind::Reverb => "Reverb",
            EffectKind::Delay => "Delay",
        }
    }

    /// Its knobs' names, in the order of `Effect::knobs`.
    pub fn knob_names(self) -> &'static [&'static str] {
        match self {
            EffectKind::Reverb => &["Dry", "Wet", "Time", "Colour", "Decay"],
            EffectKind::Delay => &["Time", "Repeats", "Tape", "Mix"],
        }
    }

    /// Where its knobs are when it is added, each from 0 to 100.
    pub fn knob_defaults(self) -> [u8; EFFECT_KNOBS] {
        match self {
            // Those of Guitar Pro 8's "Ambience".
            EffectKind::Reverb => [100, 43, 40, 50, 20],
            // Those of Guitar Pro 8's tape delay.
            EffectKind::Delay => [50, 40, 50, 50, 0],
        }
    }
}

/// One effect of a sound's chain.
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub struct Effect {
    /// What it does.
    pub kind: EffectKind,
    /// Whether it is switched on.
    pub on: bool,
    /// Its knobs, each from 0 to 100 (see `EffectKind::knob_names`).
    pub knobs: [u8; EFFECT_KNOBS],
}

impl Effect {
    /// A new one, switched on.
    pub fn new(kind: EffectKind) -> Effect {
        Effect {
            kind,
            on: true,
            knobs: kind.knob_defaults(),
        }
    }
}
