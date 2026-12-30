//! What the effect pedals do to the sound. Every chain is built away from the sound callback,
//! with all the memory it needs, so that running it asks for none.
//!
//! The reverb is the well-known "Freeverb" arrangement (public domain, by Jezar at Dreampoint):
//! on each side eight echoes that feed back, losing high overtones as a room does, and then
//! four that smear them into a wash. Its room size, loudness and what the knobs do to it were
//! fitted to Guitar Pro 8's audio export of its "Ambience" reverb.

use crate::num;
use crate::synth::Biquad;
use adua_model::effects::{EFFECT_KNOBS, Effect, EffectKind};

/// The lengths of the eight feedback echoes, in samples at 44.1 kHz.
const COMBS: [u16; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
/// The lengths of the four smearing ones.
const ALLPASSES: [u16; 4] = [556, 441, 341, 225];
/// How much longer the right side's are, which is what makes the room wide.
const SPREAD: u16 = 23;
/// How many times Freeverb's lengths the room is, and how loud it is at full Wet.
const ROOM_SIZE: f32 = 1.6;
const ROOM_LEVEL: f32 = 0.774;

/// A delay line and where it has got to.
struct Line {
    buf: Vec<f32>,
    at: usize,
    /// The low-pass filter's memory (feedback echoes only).
    low: f32,
}

impl Line {
    fn new(len: u16, sr: f32) -> Line {
        let len = num::whole::<usize>(f32::from(len) * ROOM_SIZE * sr / 44_100.0).max(1);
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
    /// (how long the high overtones last, and a little how long it all does).
    ///
    /// Each line below goes through what was measured at two places of its knob (Time 40 and
    /// 80, Decay 20 and 80, Colour 50); elsewhere it is a guess.
    fn new(knobs: [u8; EFFECT_KNOBS], sr: f32) -> Reverb {
        let [dry, wet, time, colour, decay, ..] = knobs.map(|k| f32::from(k.min(100)) / 100.0);
        Reverb {
            left: Side::new(0, sr),
            right: Side::new(SPREAD, sr),
            // Short of 1, so that the room always falls silent.
            feedback: (0.397 + 0.569 * time + 0.178 * decay).min(0.98),
            damping: (1.083 - 0.91 * decay).clamp(0.0, 0.95),
            dry,
            wet: wet * ROOM_LEVEL,
            colour: 0.18 + 0.82 * colour,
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

/// The delay's Time knob, as measured in Guitar Pro 8: the wait at nought, in seconds, and how
/// many times over it doubles by the natural measure (e to the 4) across the knob.
const SHORTEST_DELAY: f32 = 0.0496;
const DELAY_CURVE: f32 = 4.0;

/// How long an echo waits, in seconds, with Time at `time` (0 to 1).
fn delay_seconds(time: f32) -> f32 {
    SHORTEST_DELAY * (DELAY_CURVE * time).exp()
}

/// The delay pedal.
struct Delay {
    /// What went in, and what came back of it, going round: left and right.
    buf: Vec<(f32, f32)>,
    at: usize,
    /// How many samples ago an echo is read.
    wait: usize,
    repeats: f32,
    mix: f32,
    /// How much of the high overtones each repeat keeps, and the filter's memory.
    bright: f32,
    low: (f32, f32),
}

impl Delay {
    /// The knobs are Time (50 ms to 2.7 s), Repeats, Tape (how much duller each echo is than the
    /// one before) and Mix.
    fn new(knobs: [u8; EFFECT_KNOBS], sr: f32) -> Delay {
        let [time, repeats, tape, mix, ..] = knobs.map(|k| f32::from(k.min(100)) / 100.0);
        // Room for the longest wait, so that turning Time keeps what is ringing.
        let len = num::whole::<usize>(delay_seconds(1.0) * sr).max(1);
        Delay {
            buf: vec![(0.0, 0.0); len],
            at: 0,
            wait: num::whole::<usize>(delay_seconds(time) * sr).clamp(1, len),
            // Short of 1, so that the echoes always die away.
            repeats: 0.9 * repeats,
            mix,
            bright: 1.0 - 0.85 * tape,
            low: (0.0, 0.0),
        }
    }

    fn run(&mut self, l: f32, r: f32) -> (f32, f32) {
        let len = self.buf.len();
        let (a, b) = self.buf[(self.at + len - self.wait) % len];
        // The very smallest numbers, which some processors are slow with, are dropped.
        let kept = |x: f32| if x.abs() < 1e-18 { 0.0 } else { x };
        self.low = (
            kept(self.low.0 + (a - self.low.0) * self.bright),
            kept(self.low.1 + (b - self.low.1) * self.bright),
        );
        self.buf[self.at] = (
            kept(l + self.low.0 * self.repeats),
            kept(r + self.low.1 * self.repeats),
        );
        self.at = (self.at + 1) % len;
        // Mix trades the instrument for its echoes, as Guitar Pro 8's does (by the owner's ear).
        let dry = 1.0 - self.mix;
        (l * dry + a * self.mix, r * dry + b * self.mix)
    }
}

/// The graphic equalizer's bands, in Hz, as Guitar Pro 8 labels them.
const BANDS: [f32; 7] = [100.0, 200.0, 400.0, 800.0, 1_600.0, 3_200.0, 6_400.0];
/// How far Level goes each way, in dB, as measured in Guitar Pro 8.
const LEVEL_DB: f32 = 15.0;
// What a band's slider does was fitted to Guitar Pro 8's audio export, one band at a time: at
// each distance of the knob from its middle (0 to 0.5), the filter's height in dB and its width
// (Q). A cut is the mirror of a boost. The slider goes further than the scale on screen reads,
// and a band turned only a little is much broader than one turned far.

/// Bands 100 Hz to 3.2 kHz (measured at 800 Hz and 100 Hz): distance, dB, Q.
const BAND: [(f32, f32, f32); 5] = [
    (0.0, 0.0, 0.3),
    (0.1, 2.62, 0.32),
    (0.25, 5.6, 0.41),
    (0.37, 9.15, 0.42),
    (0.5, 18.7, 1.06),
];
/// The top band, a broad rise whose middle is above its label: distance, dB, Q, Hz.
const TOP_BAND: [(f32, f32, f32, f32); 3] = [
    (0.0, 0.0, 0.05, 11_400.0),
    (0.1, 2.33, 0.05, 11_400.0),
    (0.5, 12.6, 0.2, 7_850.0),
];

/// The part of the way `x` is from `a` to `b`, taken from `from` to `to`.
fn between(x: f32, (a, b): (f32, f32), (from, to): (f32, f32)) -> f32 {
    from + (to - from) * (x - a) / (b - a)
}

/// The filter of band `i` with its knob at `knob`: its middle in Hz, its height in dB and its Q.
fn band_filter(i: usize, knob: u8) -> (f32, f32, f32) {
    let turned = f32::from(knob.min(100)) / 100.0 - 0.5;
    let d = turned.abs();
    let (fc, db, q) = if i == BANDS.len() - 1 {
        let [low, middle, high] = TOP_BAND;
        let (from, to) = if d <= middle.0 {
            (low, middle)
        } else {
            (middle, high)
        };
        let at = (from.0, to.0);
        (
            between(d, at, (from.3, to.3)),
            between(d, at, (from.1, to.1)),
            between(d, at, (from.2, to.2)),
        )
    } else {
        let next = BAND.iter().position(|p| d <= p.0).unwrap_or(BAND.len() - 1);
        let (from, to) = (BAND[next.max(1) - 1], BAND[next.max(1)]);
        let at = (from.0, to.0);
        (
            BANDS[i],
            between(d, at, (from.1, to.1)),
            between(d, at, (from.2, to.2)),
        )
    };
    (fc, db.copysign(turned), q)
}

/// A slider's place as decibels up or down from its middle, going `far` each way.
fn slider_db(knob: u8, far: f32) -> f32 {
    (f32::from(knob.min(100)) / 50.0 - 1.0) * far
}

/// A level in decibels as a factor.
fn gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// The graphic equalizer pedal.
struct GraphicEq {
    bands: [Biquad; 7],
    level: f32,
}

impl GraphicEq {
    fn new(knobs: [u8; EFFECT_KNOBS], sr: f32) -> GraphicEq {
        let mut bands = [Biquad::default(); 7];
        for (i, (band, knob)) in bands.iter_mut().zip(knobs).enumerate() {
            let (fc, db, q) = band_filter(i, knob);
            band.set(1, fc, db, q, sr);
        }
        GraphicEq {
            bands,
            level: gain(slider_db(knobs[7], LEVEL_DB)),
        }
    }

    fn run(&mut self, mut l: f32, mut r: f32) -> (f32, f32) {
        for b in &mut self.bands {
            l = b.run(0, l);
            r = b.run(1, r);
        }
        (l * self.level, r * self.level)
    }
}

// The compressor's numbers were fitted to Guitar Pro 8's audio export of its "Classic": within
// about half a decibel, over five settings.

/// The level above which it turns down, in dB below full: Guitar Pro 8's -26, and 7 more as
/// Adua's loudest (ff) notes come in that much louder. Softer ones differ more, as Adua's
/// dynamics are closer together, so it evens those out more than Guitar Pro's does.
const THRESHOLD_DB: f32 = -19.0;
/// How much of what is over the threshold is taken away with Ratio at 0, 50 and 100.
const SLOPES: [f32; 3] = [0.325, 0.55, 0.625];
/// What it gives to everything with Gain and Level in their middles, and what each adds across
/// its whole travel, in dB.
const COMPRESSOR_DB: f32 = 5.8;
const GAIN_SPAN_DB: f32 = 36.0;
const LEVEL_SPAN_DB: f32 = 24.0;
/// How fast it turns down and lets go, in seconds.
const ATTACK: f32 = 0.0004;
const RELEASE: f32 = 0.75;

/// The compressor pedal.
struct Compressor {
    drive: f32,
    /// How much of what is over the threshold is taken away.
    slope: f32,
    makeup: f32,
    attack: f32,
    release: f32,
    /// How loud it has been lately.
    envelope: f32,
}

impl Compressor {
    /// The knobs are Gain (how hard it is driven), Ratio (how much it evens out) and Level.
    fn new(knobs: [u8; EFFECT_KNOBS], sr: f32) -> Compressor {
        let [drive, ratio, level, ..] = knobs.map(|k| f32::from(k.min(100)) / 100.0);
        let [low, middle, high] = SLOPES;
        let slope = if ratio < 0.5 {
            low + (middle - low) * ratio * 2.0
        } else {
            middle + (high - middle) * (ratio - 0.5) * 2.0
        };
        Compressor {
            drive: gain((drive - 0.5) * GAIN_SPAN_DB),
            slope,
            makeup: gain(COMPRESSOR_DB + (level - 0.5) * LEVEL_SPAN_DB),
            attack: 1.0 - (-1.0 / (ATTACK * sr)).exp(),
            release: 1.0 - (-1.0 / (RELEASE * sr)).exp(),
            envelope: 0.0,
        }
    }

    fn run(&mut self, l: f32, r: f32) -> (f32, f32) {
        let (l, r) = (l * self.drive, r * self.drive);
        // Both sides are turned down alike, so that the sound stays where it is.
        let peak = l.abs().max(r.abs());
        let speed = if peak > self.envelope {
            self.attack
        } else {
            self.release
        };
        self.envelope += (peak - self.envelope) * speed;
        if self.envelope < 1e-18 {
            self.envelope = 0.0;
        }
        let over = 20.0 * self.envelope.max(1e-9).log10() - THRESHOLD_DB;
        let turned = gain(-over.max(0.0) * self.slope) * self.makeup;
        (l * turned, r * turned)
    }
}

/// One effect, ready to run.
enum Unit {
    Reverb(Box<Reverb>),
    Delay(Delay),
    GraphicEq(Box<GraphicEq>),
    Compressor(Compressor),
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
                EffectKind::Delay => Unit::Delay(Delay::new(e.knobs, sr)),
                EffectKind::GraphicEq => Unit::GraphicEq(Box::new(GraphicEq::new(e.knobs, sr))),
                EffectKind::Compressor => Unit::Compressor(Compressor::new(e.knobs, sr)),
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
                (Unit::Delay(new), Unit::Delay(old)) => {
                    std::mem::swap(&mut new.buf, &mut old.buf);
                    new.at = old.at;
                    new.low = old.low;
                }
                (Unit::GraphicEq(new), Unit::GraphicEq(old)) => {
                    for (new, old) in new.bands.iter_mut().zip(&old.bands) {
                        new.carry_on_from(old);
                    }
                }
                (Unit::Compressor(new), Unit::Compressor(old)) => new.envelope = old.envelope,
                // Another pedal in this place starts silent.
                _ => {}
            }
        }
    }

    /// Puts what is waiting through the effects, and gives the next stereo sample of them.
    pub fn run(&mut self) -> (f32, f32) {
        let (mut l, mut r) = std::mem::take(&mut self.input);
        for u in &mut self.units {
            (l, r) = match u {
                Unit::Reverb(v) => v.run(l, r),
                Unit::Delay(d) => d.run(l, r),
                Unit::GraphicEq(e) => e.run(l, r),
                Unit::Compressor(c) => c.run(l, r),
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
            knobs: [0, wet, time, 50, 20, 0, 0, 0],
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
    fn a_delay_echoes_after_its_time_and_dies_away() {
        let effect = Effect {
            // No Tape, so each echo is a clean copy.
            knobs: [25, 50, 0, 50, 0, 0, 0, 0],
            ..Effect::new(EffectKind::Delay)
        };
        let sr = 1_000.0;
        let mut chain = Chain::new(0, 0, &[effect], sr).unwrap();
        chain.input = (1.0, 1.0);
        let out: Vec<f32> = (0..1_000).map(|_| chain.run().0).collect();
        // Time at 25 is 134 samples here; each echo comes that long after the last, quieter.
        let heard: Vec<usize> = (0..out.len()).filter(|&i| out[i] != 0.0).collect();
        assert_eq!(heard, [0, 134, 268, 402, 536, 670, 804, 938]);
        assert!(out[134] == 0.5 && out[268] < out[134] && out[402] < out[268]);
    }

    /// The times Guitar Pro 8 gave in its audio export, within one part in a hundred.
    #[test]
    fn the_delay_time_is_guitar_pros() {
        for (knob, seconds) in [
            (0.2, 0.1107),
            (0.35, 0.2013),
            (0.5, 0.3668),
            (0.75, 0.9954),
            (1.0, 2.70),
        ] {
            let ours = delay_seconds(knob);
            assert!((ours / seconds - 1.0).abs() < 0.01, "{knob}: {ours}");
        }
    }

    /// How loud a steady tone of `hz` at `level` comes out of a pedal, once settled.
    fn loudness(effect: Effect, hz: f32, level: f32) -> f32 {
        let mut chain = Chain::new(0, 0, &[effect], SR).unwrap();
        let mut peak = 0.0f32;
        for i in 0..22_050u16 {
            let x = level * (std::f32::consts::TAU * hz * f32::from(i) / SR).sin();
            chain.input = (x, x);
            let (l, _) = chain.run();
            if i > 11_025 {
                peak = peak.max(l.abs());
            }
        }
        peak
    }

    #[test]
    fn an_equalizer_slider_turns_its_own_band() {
        let flat = Effect::new(EffectKind::GraphicEq);
        assert!((loudness(flat, 400.0, 0.1) - 0.1).abs() < 0.001);
        let mut up = flat;
        up.knobs[2] = 100;
        assert!(loudness(up, 400.0, 0.1) > 0.5);
        assert!(loudness(up, 6_400.0, 0.1) < 0.11);
        let mut quieter = flat;
        quieter.knobs[7] = 0;
        assert!(loudness(quieter, 400.0, 0.1) < 0.02);
    }

    /// The heights Guitar Pro 8 gave in its audio export, at the 800 Hz band's middle.
    #[test]
    fn an_equalizers_slider_is_guitar_pros() {
        for (knob, db) in [
            (60, 2.6),
            (75, 5.6),
            (40, -2.6),
            (25, -5.6),
            (0, -18.7),
            (100, 18.7),
        ] {
            let mut effect = Effect::new(EffectKind::GraphicEq);
            effect.knobs[3] = knob;
            let ours = 20.0 * (loudness(effect, 800.0, 0.1) / 0.1).log10();
            assert!((ours - db).abs() < 0.2, "{knob}: {ours}");
        }
    }

    #[test]
    fn a_compressors_gain_and_level_are_guitar_pros() {
        let soft = |knobs: [u8; 3]| {
            let mut effect = Effect::new(EffectKind::Compressor);
            effect.knobs[..3].copy_from_slice(&knobs);
            // Far below the threshold.
            20.0 * (loudness(effect, 400.0, 0.001) / 0.001).log10()
        };
        for (knobs, db) in [
            ([50, 50, 70], 10.6),
            ([80, 50, 70], 21.4),
            ([50, 50, 34], 1.9),
        ] {
            assert!((soft(knobs) - db).abs() < 0.2, "{knobs:?}: {}", soft(knobs));
        }
    }

    #[test]
    fn a_compressor_brings_loud_and_soft_closer() {
        let effect = Effect::new(EffectKind::Compressor);
        let [soft, loud] = [0.02, 0.8].map(|level| loudness(effect, 400.0, level));
        assert!(loud / soft < 15.0, "{soft} {loud}");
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
