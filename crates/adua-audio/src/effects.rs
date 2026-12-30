//! What the effect pedals do to the sound. Every chain is built away from the sound callback,
//! with all the memory it needs, so that running it asks for none.
//!
//! The reverb is the well-known "Freeverb" arrangement (public domain, by Jezar at Dreampoint):
//! on each side eight echoes that feed back, losing high overtones as a room does, and then
//! four that smear them into a wash.

use crate::num;
use adua_model::effects::{EFFECT_KNOBS, Effect, EffectKind};

/// The lengths of the eight feedback echoes, in samples at 44.1 kHz.
const COMBS: [u16; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
/// The lengths of the four smearing ones.
const ALLPASSES: [u16; 4] = [556, 441, 341, 225];
/// How much longer the right side's are, which is what makes the room wide.
const SPREAD: u16 = 23;

/// A delay line and where it has got to.
struct Line {
    buf: Vec<f32>,
    at: usize,
    /// The low-pass filter's memory (feedback echoes only).
    low: f32,
}

impl Line {
    fn new(len: u16, sr: f32) -> Line {
        let len = num::whole::<usize>(f32::from(len) * sr / 44_100.0).max(1);
        Line {
            buf: vec![0.0; len],
            at: 0,
            low: 0.0,
        }
    }

    fn step(&mut self) {
        self.at += 1;
        if self.at == self.buf.len() {
            self.at = 0;
        }
    }

    fn comb(&mut self, x: f32, feedback: f32, damping: f32) -> f32 {
        let out = self.buf[self.at];
        self.low = out * (1.0 - damping) + self.low * damping;
        // The very smallest numbers, which some processors are slow with, are dropped.
        if self.low.abs() < 1e-18 {
            self.low = 0.0;
        }
        self.buf[self.at] = x + self.low * feedback;
        self.step();
        out
    }

    fn allpass(&mut self, x: f32) -> f32 {
        let old = self.buf[self.at];
        self.buf[self.at] = x + old * 0.5;
        self.step();
        old - x
    }
}

/// One side of the room.
struct Side {
    combs: [Line; 8],
    allpasses: [Line; 4],
}

impl Side {
    fn new(spread: u16, sr: f32) -> Side {
        Side {
            combs: COMBS.map(|n| Line::new(n + spread, sr)),
            allpasses: ALLPASSES.map(|n| Line::new(n + spread, sr)),
        }
    }

    fn run(&mut self, x: f32, feedback: f32, damping: f32) -> f32 {
        let mut out = 0.0;
        for c in &mut self.combs {
            out += c.comb(x, feedback, damping);
        }
        for a in &mut self.allpasses {
            out = a.allpass(out);
        }
        out
    }
}

/// The reverb pedal.
struct Reverb {
    left: Side,
    right: Side,
    feedback: f32,
    damping: f32,
    dry: f32,
    wet: f32,
    /// How much of the high overtones goes in, and the filter's memory.
    colour: f32,
    tone: f32,
}

impl Reverb {
    /// The knobs are Dry, Wet, Time (how long it rings), Colour (dull to bright) and Decay
    /// (how much sooner the high overtones die).
    fn new(knobs: [u8; EFFECT_KNOBS], sr: f32) -> Reverb {
        let [dry, wet, time, colour, decay] = knobs.map(|k| f32::from(k.min(100)) / 100.0);
        Reverb {
            left: Side::new(0, sr),
            right: Side::new(SPREAD, sr),
            feedback: 0.62 + 0.36 * time,
            damping: 0.1 + 0.8 * decay,
            dry,
            wet,
            colour: 0.1 + 0.9 * colour,
            tone: 0.0,
        }
    }

    fn run(&mut self, l: f32, r: f32) -> (f32, f32) {
        self.tone += ((l + r) * 0.015 - self.tone) * self.colour;
        let a = self.left.run(self.tone, self.feedback, self.damping);
        let b = self.right.run(self.tone, self.feedback, self.damping);
        (l * self.dry + a * self.wet, r * self.dry + b * self.wet)
    }
}

/// One effect, ready to run.
enum Unit {
    Reverb(Box<Reverb>),
}

/// The effects of one sound of one track, with what is waiting to go into them.
pub struct Chain {
    /// The track's place among the tracks.
    pub track: usize,
    /// The sound of the track (0 is its first).
    pub sound: u8,
    units: Vec<Unit>,
    /// The notes of this moment, added up before they go through.
    pub input: (f32, f32),
}

impl Chain {
    /// The chain of the effects that are on; None when none is, and the sound goes straight on.
    pub fn new(track: usize, sound: u8, effects: &[Effect], sr: f32) -> Option<Chain> {
        let units: Vec<Unit> = effects
            .iter()
            .filter(|e| e.on)
            .map(|e| match e.kind {
                EffectKind::Reverb => Unit::Reverb(Box::new(Reverb::new(e.knobs, sr))),
            })
            .collect();
        (!units.is_empty()).then_some(Chain {
            track,
            sound,
            units,
            input: (0.0, 0.0),
        })
    }

    /// Takes over what is still ringing in the chain this one replaces, so that turning a knob
    /// doesn't cut the sound off. Nothing is allocated or freed: the two only swap.
    pub fn carry_on_from(&mut self, old: &mut Chain) {
        for (new, old) in self.units.iter_mut().zip(&mut old.units) {
            match (new, old) {
                (Unit::Reverb(new), Unit::Reverb(old)) => {
                    std::mem::swap(&mut new.left, &mut old.left);
                    std::mem::swap(&mut new.right, &mut old.right);
                }
            }
        }
    }

    /// Puts what is waiting through the effects, and gives the next stereo sample of them.
    pub fn run(&mut self) -> (f32, f32) {
        let (mut l, mut r) = std::mem::take(&mut self.input);
        for u in &mut self.units {
            (l, r) = match u {
                Unit::Reverb(v) => v.run(l, r),
            };
        }
        (l, r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 44_100.0;

    /// The energy in each second after one click into a reverb.
    fn tail(wet: u8, time: u8) -> Vec<f32> {
        let effect = Effect {
            // Dry off, so that only the room is heard.
            knobs: [0, wet, time, 50, 20],
            ..Effect::new(EffectKind::Reverb)
        };
        let mut chain = Chain::new(0, 0, &[effect], SR).unwrap();
        chain.input = (1.0, 1.0);
        (0..4)
            .map(|second| {
                (0..44_100)
                    .map(|i| {
                        let (l, r) = chain.run();
                        // The click itself isn't the room.
                        if second == 0 && i == 0 {
                            0.0
                        } else {
                            l * l + r * r
                        }
                    })
                    .sum()
            })
            .collect()
    }

    #[test]
    fn a_reverb_rings_on_and_dies_away() {
        let t = tail(43, 40);
        assert!(t[0] > 1e-5, "{t:?}");
        assert!(t[1] < t[0] && t[3] < t[0] / 100.0, "{t:?}");
        // A longer time rings longer, and more wet is louder.
        assert!(tail(43, 90)[1] > t[1] * 4.0);
        assert!(tail(90, 40)[0] > t[0] * 2.0);
        // Nothing comes of it at nought.
        assert!(tail(0, 40).iter().all(|&e| e == 0.0));
    }

    #[test]
    fn a_pedal_switched_off_makes_no_chain() {
        let off = Effect {
            on: false,
            ..Effect::new(EffectKind::Reverb)
        };
        assert!(Chain::new(0, 0, &[off], SR).is_none());
        assert!(Chain::new(0, 0, &[], SR).is_none());
    }

    #[test]
    fn turning_a_knob_keeps_what_is_ringing() {
        let effect = Effect::new(EffectKind::Reverb);
        let mut old = Chain::new(0, 0, &[effect], SR).unwrap();
        old.input = (1.0, 1.0);
        for _ in 0..4_000 {
            old.run();
        }
        let mut new = Chain::new(0, 0, &[effect], SR).unwrap();
        new.carry_on_from(&mut old);
        assert!((0..4_000).any(|_| new.run().0.abs() > 1e-5));
    }
}
