//! The drum kit view: a picture of the kit from the player's seat. A piece flashes as it is
//! played, and with the song stopped the pieces of the cursor's beat stay lit. A click puts the
//! piece on the beat, or takes it off. Percussion that is not part of a kit is named in a corner.
//! (The drum staff view, with every sound, is `drumview.rs`.)

use super::App;
use super::side::VOICE_COLORS;
use crate::drums::drum_name;
use crate::model::*;
use crate::num;
use egui::{Align2, Color32, FontId, Painter, Pos2, Sense, Shape, Stroke as PStroke, Ui, Vec2};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Piece {
    Kick,
    Snare,
    HiHat,
    HighTom,
    MidTom,
    LowTom,
    FloorTom,
    Crash,
    CrashMedium,
    Splash,
    China,
    Ride,
    Cowbell,
}

impl Piece {
    /// In the order they are drawn: what is nearer the player, and the cymbals, go over the rest.
    pub const ALL: [Piece; 13] = [
        Piece::Kick,
        Piece::HighTom,
        Piece::MidTom,
        Piece::LowTom,
        Piece::FloorTom,
        Piece::Snare,
        Piece::HiHat,
        Piece::Ride,
        Piece::Crash,
        Piece::CrashMedium,
        Piece::China,
        Piece::Splash,
        Piece::Cowbell,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Piece::Kick => "Kick",
            Piece::Snare => "Snare",
            Piece::HiHat => "Hi-Hat",
            Piece::HighTom => "High Tom",
            Piece::MidTom => "Mid Tom",
            Piece::LowTom => "Low Tom",
            Piece::FloorTom => "Floor Tom",
            Piece::Crash => "Crash",
            Piece::CrashMedium => "Crash 2",
            Piece::Splash => "Splash",
            Piece::China => "China",
            Piece::Ride => "Ride",
            Piece::Cowbell => "Cowbell",
        }
    }

    fn is_cymbal(self) -> bool {
        matches!(
            self,
            Piece::HiHat
                | Piece::Crash
                | Piece::CrashMedium
                | Piece::Splash
                | Piece::China
                | Piece::Ride
        )
    }

    /// Centre and radii in a picture `PICTURE` big, as the player sees the kit.
    fn place(self) -> (f32, f32, f32, f32) {
        match self {
            Piece::Kick => (495.0, 366.0, 122.0, 116.0),
            Piece::Snare => (255.0, 388.0, 104.0, 72.0),
            Piece::HiHat => (108.0, 288.0, 96.0, 46.0),
            Piece::HighTom => (345.0, 205.0, 72.0, 52.0),
            Piece::MidTom => (497.0, 188.0, 74.0, 55.0),
            Piece::LowTom => (650.0, 205.0, 72.0, 52.0),
            Piece::FloorTom => (736.0, 398.0, 112.0, 80.0),
            Piece::Crash => (180.0, 112.0, 108.0, 46.0),
            Piece::CrashMedium => (702.0, 82.0, 102.0, 43.0),
            Piece::Splash => (340.0, 70.0, 58.0, 27.0),
            Piece::China => (900.0, 132.0, 88.0, 40.0),
            Piece::Ride => (862.0, 270.0, 124.0, 58.0),
            Piece::Cowbell => (500.0, 82.0, 44.0, 25.0),
        }
    }

    /// The piece a drum sound is played on, and what to write on it when it is not the plain hit.
    pub fn of(sound: u8) -> Option<(Piece, &'static str)> {
        use Piece::*;
        Some(match sound {
            35 | 36 => (Kick, ""),
            38 | 121 => (Snare, ""),
            31 | 37 => (Snare, "side stick"),
            40 => (Snare, "electric"),
            91 => (Snare, "rim shot"),
            42 => (HiHat, ""),
            44 => (HiHat, "pedal"),
            46 => (HiHat, "open"),
            92 => (HiHat, "half"),
            48 => (HighTom, ""),
            47 => (MidTom, ""),
            45 => (LowTom, ""),
            43 => (FloorTom, ""),
            41 => (FloorTom, "low"),
            50 => (FloorTom, "high"),
            49 => (Crash, ""),
            97 => (Crash, "choke"),
            57 => (CrashMedium, ""),
            98 => (CrashMedium, "choke"),
            55 => (Splash, ""),
            95 => (Splash, "choke"),
            52 => (China, ""),
            96 => (China, "choke"),
            51 | 126 => (Ride, ""),
            53 | 127 => (Ride, "bell"),
            59 | 93 => (Ride, "edge"),
            29 | 94 => (Ride, "choke"),
            56 => (Cowbell, ""),
            101 => (Cowbell, "tip"),
            99 => (Cowbell, "low"),
            100 => (Cowbell, "low tip"),
            102 => (Cowbell, "high"),
            103 => (Cowbell, "high tip"),
            _ => return None,
        })
    }

    /// The sound a click puts in: the plain hit, but the rim of the snare is a rim shot and the
    /// middle of the ride its bell. `from_centre` is 0 in the middle and 1 at the edge.
    pub fn sound_at(self, from_centre: f32) -> u8 {
        match self {
            Piece::Kick => 36,
            Piece::Snare if from_centre > 0.76 => 91,
            Piece::Snare => 38,
            Piece::HiHat => 42,
            Piece::HighTom => 48,
            Piece::MidTom => 47,
            Piece::LowTom => 45,
            Piece::FloorTom => 43,
            Piece::Crash => 49,
            Piece::CrashMedium => 57,
            Piece::Splash => 55,
            Piece::China => 52,
            Piece::Ride if from_centre < 0.3 => 53,
            Piece::Ride => 51,
            Piece::Cowbell => 56,
        }
    }
}

const PICTURE: Vec2 = Vec2::new(1000.0, 500.0);
/// How long a flash takes to fade, in seconds.
const FADE: f64 = 0.25;
const PLAYING: Color32 = Color32::from_rgb(255, 150, 30);

/// What has just been struck: kept between frames while the song plays.
#[derive(Default)]
pub struct Flashes {
    /// Where playback was last seen: the track, the bar and the tick in it.
    seen: Option<(usize, usize, f32)>,
    /// For each sound, the tick of its latest hit in that bar.
    hit: HashMap<u8, u32>,
    /// When each sound last flashed, and the sound.
    lit: Vec<(u8, f64)>,
}

impl Flashes {
    /// Playback is at `tick` of `bar`; `hits` are the bar's strokes as (tick, sound). A sound
    /// flashes when a stroke of it is reached that has not been seen.
    fn follow(&mut self, track: usize, bar: usize, tick: f32, hits: &[(u32, u8)], now: f64) {
        // Another bar or track, or a loop going back: every stroke is new again.
        if !matches!(self.seen, Some((t, b, at)) if t == track && b == bar && at <= tick) {
            self.hit.clear();
        }
        self.seen = Some((track, bar, tick));
        let mut latest: HashMap<u8, u32> = HashMap::new();
        for &(at, sound) in hits.iter().filter(|h| h.0 as f32 <= tick) {
            let e = latest.entry(sound).or_insert(at);
            *e = (*e).max(at);
        }
        for (sound, at) in latest {
            if self.hit.insert(sound, at) != Some(at) {
                self.lit.retain(|l| l.0 != sound);
                self.lit.push((sound, now));
            }
        }
        self.lit.retain(|l| now - l.1 < FADE);
    }

    fn stop(&mut self) {
        *self = Flashes::default();
    }

    /// Each flashing sound and how bright it is, from 1 down to 0.
    fn bright(&self, now: f64) -> Vec<(u8, f32)> {
        self.lit
            .iter()
            .map(|&(s, t)| (s, num::single((1.0 - (now - t) / FADE).clamp(0.0, 1.0))))
            .filter(|l| l.1 > 0.0)
            .collect()
    }
}

/// The strokes of one bar of a track in every voice, as (tick, sound): under a repeat sign, those
/// of the bar it repeats. A tied note is no stroke.
fn strokes(track: &Track, bar: usize) -> Vec<(u32, u8)> {
    let mut out = vec![];
    if bar >= track.bars.len() {
        return out;
    }
    let b = track.played_bar(bar);
    for v in 0..STORED_VOICES {
        let mut at = 0;
        for beat in b.voice(v) {
            out.extend(
                beat.notes
                    .iter()
                    .filter(|n| !n.tie)
                    .map(|n| (at, track.pitch(n))),
            );
            at += beat.ticks();
        }
    }
    out
}

/// `a` mixed with `b`: `t` = 0 gives `a`, 1 gives `b`.
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| num::whole::<u8>(x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0));
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

fn ellipse(p: &Painter, c: Pos2, r: Vec2, fill: Color32, stroke: PStroke) {
    let points = (0..48)
        .map(|i| {
            let a = i as f32 / 48.0 * std::f32::consts::TAU;
            c + Vec2::new(a.cos() * r.x, a.sin() * r.y)
        })
        .collect();
    p.add(Shape::convex_polygon(points, fill, stroke));
}

/// How far `at` is from the middle of an ellipse: 0 in the middle, 1 on its edge.
fn from_centre(at: Pos2, c: Pos2, r: Vec2) -> f32 {
    ((at - c) / r).length()
}

/// One piece, its colour mixed towards `glow`'s by its strength.
fn draw_piece(p: &Painter, piece: Piece, c: Pos2, r: Vec2, k: f32, glow: Option<(Color32, f32)>) {
    let lit = |base: Color32| glow.map_or(base, |(col, t)| mix(base, col, t));
    if let Some((col, t)) = glow {
        ellipse(p, c, r * 1.12, col.gamma_multiply(0.35 * t), PStroke::NONE);
    }
    let rim = PStroke::new(2.0 * k, Color32::from_gray(200));
    if piece.is_cymbal() {
        let brass = Color32::from_rgb(168, 136, 62);
        ellipse(
            p,
            c,
            r,
            lit(brass),
            PStroke::new(1.5 * k, Color32::from_rgb(220, 190, 110)),
        );
        for f in [0.72, 0.48] {
            ellipse(
                p,
                c,
                r * f,
                Color32::TRANSPARENT,
                PStroke::new(k, lit(Color32::from_rgb(140, 112, 50))),
            );
        }
        ellipse(
            p,
            c,
            r * 0.22,
            lit(Color32::from_rgb(196, 164, 84)),
            PStroke::NONE,
        );
    } else if piece == Piece::Cowbell {
        let points = vec![
            c + Vec2::new(-r.x * 0.7, -r.y),
            c + Vec2::new(r.x * 0.7, -r.y),
            c + Vec2::new(r.x, r.y),
            c + Vec2::new(-r.x, r.y),
        ];
        p.add(Shape::convex_polygon(
            points,
            lit(Color32::from_rgb(112, 108, 96)),
            rim,
        ));
    } else if piece == Piece::Kick {
        // The front hoop and head, behind the other drums.
        ellipse(
            p,
            c,
            r,
            lit(Color32::from_rgb(62, 70, 96)),
            PStroke::new(7.0 * k, Color32::from_rgb(150, 40, 40)),
        );
        ellipse(p, c, r * 0.82, lit(Color32::from_rgb(214, 210, 198)), rim);
    } else {
        ellipse(p, c, r, lit(Color32::from_rgb(150, 40, 40)), rim);
        ellipse(
            p,
            c,
            r * 0.86,
            lit(Color32::from_rgb(222, 218, 206)),
            PStroke::new(k, Color32::from_gray(140)),
        );
    }
}

impl App {
    pub(super) fn kit_panel(&mut self, ui: &mut Ui) {
        if !self.on_drum_track() {
            self.kit.stop();
            self.drum_track_message(ui);
            return;
        }
        let (full, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click());
        let p = ui.painter().with_clip_rect(full.intersect(ui.clip_rect()));
        let k = (full.width() / PICTURE.x)
            .min(full.height() / PICTURE.y)
            .max(0.05);
        let origin = full.center() - PICTURE * k * 0.5;
        let geometry = |piece: Piece| {
            let (x, y, rx, ry) = piece.place();
            (origin + Vec2::new(x, y) * k, Vec2::new(rx, ry) * k)
        };
        // The sounds to show, each with its colour and strength.
        let now = ui.input(|i| i.time);
        let shown: Vec<(u8, Color32, f32)> = match (self.play.playing, self.play.tick) {
            (true, Some((bar, tick))) => {
                let hits = strokes(self.tr(), bar);
                self.kit
                    .follow(self.doc.cursor.track, bar, tick, &hits, now);
                let lit = self.kit.bright(now);
                if !lit.is_empty() {
                    ui.ctx().request_repaint();
                }
                lit.into_iter().map(|(s, t)| (s, PLAYING, t)).collect()
            }
            _ => {
                self.kit.stop();
                let colour = VOICE_COLORS[self.doc.cursor.voice];
                self.cur_beat()
                    .notes
                    .iter()
                    .map(|n| (self.tr().pitch(n), colour, 0.85))
                    .collect()
            }
        };
        let hovered = resp.hover_pos().and_then(|at| {
            Piece::ALL.iter().rev().copied().find_map(|piece| {
                let (c, r) = geometry(piece);
                let d = from_centre(at, c, r);
                (d <= 1.0).then_some((piece, d))
            })
        });
        for piece in Piece::ALL {
            let (c, r) = geometry(piece);
            // The brightest of the sounds on this piece, and what they are called.
            let here: Vec<(&str, Color32, f32)> = shown
                .iter()
                .filter_map(|&(s, col, t)| {
                    Piece::of(s).filter(|x| x.0 == piece).map(|x| (x.1, col, t))
                })
                .collect();
            let glow = here
                .iter()
                .map(|x| (x.1, x.2))
                .max_by(|a, b| a.1.total_cmp(&b.1));
            draw_piece(&p, piece, c, r, k, glow);
            if hovered.map(|h| h.0) == Some(piece) {
                ellipse(
                    &p,
                    c,
                    r * 1.06,
                    Color32::TRANSPARENT,
                    PStroke::new(1.5, Color32::from_white_alpha(170)),
                );
            }
            let ink = if piece == Piece::Cowbell || (piece.is_cymbal() && glow.is_none()) {
                Color32::WHITE
            } else {
                Color32::BLACK
            };
            let variant: Vec<&str> = here.iter().map(|x| x.0).filter(|v| !v.is_empty()).collect();
            // The cowbell is too small for two lines.
            let size = if piece == Piece::Cowbell { 13.0 } else { 17.0 };
            let name_at = if variant.is_empty() {
                c
            } else {
                c - Vec2::new(0.0, 9.0 * k)
            };
            p.text(
                name_at,
                Align2::CENTER_CENTER,
                piece.name(),
                FontId::proportional(size * k),
                ink,
            );
            if !variant.is_empty() {
                p.text(
                    c + Vec2::new(0.0, 11.0 * k),
                    Align2::CENTER_CENTER,
                    variant.join(", "),
                    FontId::proportional(14.0 * k),
                    ink,
                );
            }
        }
        // Percussion with no place in the picture.
        let others: Vec<&str> = shown
            .iter()
            .filter(|x| Piece::of(x.0).is_none())
            .map(|x| drum_name(x.0))
            .collect();
        for (i, name) in others.iter().enumerate() {
            p.text(
                full.min + Vec2::new(10.0, 8.0 + i as f32 * 17.0),
                Align2::LEFT_TOP,
                *name,
                FontId::proportional(13.0),
                Color32::from_gray(220),
            );
        }
        let Some((piece, d)) = hovered else { return };
        // A click takes off what the beat has on this piece, the clicked kind of hit first.
        let wanted = piece.sound_at(d);
        let on: Vec<u8> = self
            .cur_beat()
            .notes
            .iter()
            .map(|n| self.tr().pitch(n))
            .filter(|&s| Piece::of(s).is_some_and(|x| x.0 == piece))
            .collect();
        let sound = if on.contains(&wanted) {
            wanted
        } else {
            on.first().copied().unwrap_or(wanted)
        };
        let verb = if on.is_empty() { "Add" } else { "Remove" };
        let resp = resp.on_hover_text_at_pointer(format!("{verb} {}", drum_name(sound)));
        if resp.clicked() && !self.play.playing {
            self.toggle_drum(sound);
            self.clamp_cursor();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_piece_is_clicked_in_as_a_sound_of_its_own() {
        for piece in Piece::ALL {
            for d in [0.0, 0.5, 0.9] {
                assert_eq!(
                    Piece::of(piece.sound_at(d)).map(|x| x.0),
                    Some(piece),
                    "{piece:?}"
                );
            }
        }
        assert_eq!(
            (Piece::Snare.sound_at(0.9), Piece::Ride.sound_at(0.1)),
            (91, 53)
        );
        assert_eq!(Piece::of(44), Some((Piece::HiHat, "pedal")));
        // A conga is not part of the kit.
        assert_eq!(Piece::of(63), None);
    }

    #[test]
    fn a_bar_repeat_sign_flashes_the_strokes_of_the_bar_it_repeats() {
        let mut beat = Beat::rest(Dur::Quarter);
        beat.notes = vec![Note::new(0, 36)];
        let mut written = Bar::empty();
        written.beats = vec![beat];
        let sign = |n| Bar {
            simile: n,
            ..Bar::empty()
        };
        let mut track = Track::of_instrument(Instrument::Drums, "Drums");
        track.bars = vec![written, sign(Simile::One), sign(Simile::One)];
        let first = strokes(&track, 0);
        assert_eq!(first.len(), 1);
        assert_eq!(strokes(&track, 1), first);
        assert_eq!(strokes(&track, 2), first);
        assert!(strokes(&track, 3).is_empty());
    }

    #[test]
    fn each_stroke_flashes_once_and_again_when_the_bar_loops() {
        let mut f = Flashes::default();
        let hits = [(0, 42), (480, 42), (0, 36)];
        let sounds = |f: &Flashes, now| {
            let mut s: Vec<u8> = f.bright(now).iter().map(|x| x.0).collect();
            s.sort();
            s
        };
        f.follow(0, 0, 10.0, &hits, 1.0);
        assert_eq!(sounds(&f, 1.0), [36, 42]);
        f.follow(0, 0, 200.0, &hits, 2.0);
        assert!(
            sounds(&f, 2.0).is_empty(),
            "nothing new, and the first flash has faded"
        );
        f.follow(0, 0, 490.0, &hits, 3.0);
        assert_eq!(sounds(&f, 3.0), [42]);
        f.follow(0, 0, 5.0, &hits, 4.0);
        assert_eq!(sounds(&f, 4.0), [36, 42]);
    }
}
