//! The effect pedals on a sound: which there are, in what order, and where their knobs are.
//! (What each does to the sound is in `adua_audio::effects`.)

use serde::{Deserialize, Serialize};

/// The most knobs an effect has; one with fewer leaves the rest at nought.
pub const EFFECT_KNOBS: usize = 8;

/// A kind of effect.
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub enum EffectKind {
    /// The sound of a room around the instrument.
    Reverb,
    /// Echoes, as from a tape.
    Delay,
    /// Seven bands of tone, each turned up or down, and a level.
    GraphicEq,
    /// Evens out loud and soft.
    Compressor,
}

impl EffectKind {
    /// Every kind, in the order they are offered.
    pub const ALL: [EffectKind; 4] = [
        EffectKind::GraphicEq,
        EffectKind::Compressor,
        EffectKind::Reverb,
        EffectKind::Delay,
    ];

    /// The name shown for it.
    pub fn name(self) -> &'static str {
        match self {
            EffectKind::Reverb => "Reverb",
            EffectKind::Delay => "Delay",
            EffectKind::GraphicEq => "Graphic EQ",
            EffectKind::Compressor => "Compressor",
        }
    }

    /// Its knobs' names, in the order of `Effect::knobs`.
    pub fn knob_names(self) -> &'static [&'static str] {
        match self {
            EffectKind::Reverb => &["Dry", "Wet", "Time", "Colour", "Decay"],
            EffectKind::Delay => &["Time", "Repeats", "Tape", "Mix"],
            EffectKind::GraphicEq => &["100", "200", "400", "800", "1.6k", "3.2k", "6.4k", "Level"],
            EffectKind::Compressor => &["Gain", "Ratio", "Level"],
        }
    }

    /// Where its knobs are when it is added, each from 0 to 100.
    pub fn knob_defaults(self) -> [u8; EFFECT_KNOBS] {
        match self {
            // Those of Guitar Pro 8's "Ambience".
            EffectKind::Reverb => [100, 43, 40, 50, 20, 0, 0, 0],
            // Those of Guitar Pro 8's tape delay.
            EffectKind::Delay => [50, 40, 50, 50, 0, 0, 0, 0],
            // Flat.
            EffectKind::GraphicEq => [50; EFFECT_KNOBS],
            // Those of Guitar Pro 8's "Classic" compressor.
            EffectKind::Compressor => [50, 50, 70, 0, 0, 0, 0, 0],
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
    #[serde(deserialize_with = "knobs")]
    pub knobs: [u8; EFFECT_KNOBS],
}

/// Knobs as saved, however many there were then; the rest are at nought.
fn knobs<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[u8; EFFECT_KNOBS], D::Error> {
    let saved = Vec::<u8>::deserialize(d)?;
    let mut knobs = [0; EFFECT_KNOBS];
    for (place, value) in knobs.iter_mut().zip(saved) {
        *place = value;
    }
    Ok(knobs)
}

impl Effect {
    /// The two Guitar Pro 8 puts on its steel guitar, without which it plays the bare guitar
    /// very quietly: an equalizer and a compressor, set as `tests/fixtures/gp8/Sound change.gp`
    /// has them. What it has for other instruments isn't known.
    pub fn steel_guitars() -> [Effect; 2] {
        let mut eq = Effect::new(EffectKind::GraphicEq);
        eq.knobs = [13, 49, 49, 49, 49, 59, 59, 53];
        let mut compressor = Effect::new(EffectKind::Compressor);
        compressor.knobs = [50, 50, 34, 0, 0, 0, 0, 0];
        [eq, compressor]
    }

    /// A new one, switched on.
    pub fn new(kind: EffectKind) -> Effect {
        Effect {
            kind,
            on: true,
            knobs: kind.knob_defaults(),
        }
    }
}
