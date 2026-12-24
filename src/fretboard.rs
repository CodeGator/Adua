//! The fretboard, bass, mandolin and banjo views at the bottom of the window. A bass's neck is
//! dark with heavy strings. A mandolin track's neck
//! has its strings in pairs; a banjo's fifth string is short and starts at the fifth fret.

use crate::model::*;
use crate::num;
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};

/// A five-string banjo's fifth string begins here: its open note is played at this fret, and
/// its fret 1 (in the score) is the neck's sixth.
const DRONE_START: usize = 5;

/// How many frets up the neck string `s` begins.
fn string_start(track: &Track, s: usize) -> usize {
    if track.instrument == Instrument::Banjo && track.strings() == 5 && s == 4 {
        DRONE_START
    } else {
        0
    }
}

pub enum FretAction {
    None,
    Toggle(u8, u8),
}

/// Draws the neck. `marks` are (string, fret, colour) dots; returns a click.
pub fn fretboard(
    ui: &mut Ui,
    track: &Track,
    marks: &[(u8, u8, Color32)],
    cursor_string: usize,
) -> FretAction {
    let height = ui.available_size().y.clamp(80.0, 190.0);
    fretboard_sized(ui, track, marks, cursor_string, height, 1.0)
}

/// The neck `height` tall, with its dots, lines and lettering `k` times the usual size.
pub fn fretboard_sized(
    ui: &mut Ui,
    track: &Track,
    marks: &[(u8, u8, Color32)],
    cursor_string: usize,
    height: f32,
    k: f32,
) -> FretAction {
    let frets = track.frets.clamp(12, 30) as usize;
    let n = track.strings().max(1);
    let mandolin = track.instrument == Instrument::Mandolin;
    let banjo = track.instrument == Instrument::Banjo;
    let start = |s: usize| string_start(track, s);
    let (resp, p) = ui.allocate_painter(Vec2::new(ui.available_size().x, height), Sense::click());
    let r = resp.rect;
    p.rect_filled(r, 4.0, Color32::from_rgb(34, 36, 40));
    let left = r.left() + 46.0 * k;
    let right = r.right() - 14.0 * k;
    let top = r.top() + 16.0 * k;
    let bottom = r.bottom() - 20.0 * k;
    let neck = Rect::from_min_max(
        Pos2::new(left, top - 6.0 * k),
        Pos2::new(right, bottom + 6.0 * k),
    );
    // Wood.
    p.rect_filled(
        neck,
        3.0,
        match track.instrument {
            Instrument::Bass => Color32::from_rgb(46, 36, 32),
            Instrument::Mandolin => Color32::from_rgb(58, 40, 32),
            Instrument::Banjo => Color32::from_rgb(74, 48, 30),
            _ => Color32::from_rgb(92, 58, 36),
        },
    );
    // Fret positions using a gently compressed scale so high frets stay usable.
    let scale = |f: f32| -> f32 {
        let full = 1.0 - 2f32.powf(-(frets as f32 + 1.0) / 17.0);
        let x = (1.0 - 2f32.powf(-f / 17.0)) / full;
        left + 26.0 * k + x * (right - left - 26.0 * k)
    };
    let sy = |s: usize| top + s as f32 * (bottom - top) / (n as f32 - 1.0).max(1.0);
    // Nut.
    p.rect_filled(
        Rect::from_min_max(
            Pos2::new(left + 22.0 * k, top - 6.0 * k),
            Pos2::new(left + 27.0 * k, bottom + 6.0 * k),
        ),
        0.0,
        Color32::from_rgb(235, 225, 200),
    );
    for f in 1..=frets {
        let x = scale(f as f32);
        p.line_segment(
            [Pos2::new(x, top - 6.0 * k), Pos2::new(x, bottom + 6.0 * k)],
            Stroke::new(2.0 * k, Color32::from_rgb(190, 190, 195)),
        );
        p.text(
            Pos2::new((x + scale(f as f32 - 1.0)) * 0.5, bottom + 14.0 * k),
            Align2::CENTER_CENTER,
            format!("{f}"),
            FontId::proportional(10.0 * k),
            Color32::from_gray(150),
        );
    }
    // Inlays.
    let mid = (top + bottom) * 0.5;
    // A mandolin's and a banjo's fourth inlay is at the tenth fret, not the ninth.
    let inlays: &[usize] = if mandolin {
        &[3, 5, 7, 10, 15, 17]
    } else if banjo {
        &[3, 5, 7, 10, 15, 17, 19, 22]
    } else {
        &[3, 5, 7, 9, 15, 17, 19, 21]
    };
    for &f in inlays {
        if f <= frets {
            let x = (scale(f as f32) + scale(f as f32 - 1.0)) * 0.5;
            p.circle_filled(Pos2::new(x, mid), 4.5 * k, Color32::from_rgb(230, 220, 200));
        }
    }
    for f in [12, 24] {
        if f <= frets {
            let x = (scale(f as f32) + scale(f as f32 - 1.0)) * 0.5;
            let d = (bottom - top) * 0.22;
            p.circle_filled(
                Pos2::new(x, mid - d),
                4.5 * k,
                Color32::from_rgb(230, 220, 200),
            );
            p.circle_filled(
                Pos2::new(x, mid + d),
                4.5 * k,
                Color32::from_rgb(230, 220, 200),
            );
        }
    }
    // Strings.
    for s in 0..n {
        let y = sy(s);
        let gauge = if start(s) > 0 { 0 } else { s };
        let heavy = if track.instrument == Instrument::Bass {
            1.6
        } else {
            1.0
        };
        let w = (1.0 + gauge as f32 * 0.35 * (6.0 / n as f32)) * heavy * k;
        let col = if s == cursor_string {
            Color32::from_rgb(255, 230, 150)
        } else {
            Color32::from_rgb(210, 205, 195)
        };
        // A mandolin's strings come in courses of two, tuned alike.
        let offsets: &[f32] = if mandolin { &[-2.5, 2.5] } else { &[0.0] };
        // A short string starts at its peg, in the fret where its open note is shown.
        let from = match start(s) {
            0 => left + 22.0 * k,
            at => (scale(at as f32) + scale(at as f32 - 1.0)) * 0.5,
        };
        if start(s) > 0 {
            p.circle_filled(
                Pos2::new(from, y),
                4.0 * k,
                Color32::from_rgb(190, 190, 195),
            );
        }
        for dy in offsets {
            p.line_segment(
                [Pos2::new(from, y + dy * k), Pos2::new(right, y + dy * k)],
                Stroke::new(w, col),
            );
        }
        let open = track.tuning.get(s).copied().unwrap_or(40) + track.capo_at(s);
        p.text(
            Pos2::new(r.left() + 22.0 * k, y),
            Align2::CENTER_CENTER,
            note_name(open),
            FontId::proportional(12.0 * k),
            if s == cursor_string {
                Color32::from_rgb(255, 210, 120)
            } else {
                Color32::from_gray(200)
            },
        );
    }
    let pos_of = |s: u8, f: u8| -> Pos2 {
        let at = f as usize + start(s as usize);
        let x = if at == 0 {
            left + 14.0 * k
        } else {
            (scale(at as f32) + scale(at as f32 - 1.0)) * 0.5
        };
        Pos2::new(x, sy(s as usize))
    };
    // Hover hint.
    if let Some(hp) = resp.hover_pos()
        && let Some((s, f)) = locate(hp, n, frets, &sy, &scale, left, k)
            .and_then(|(s, at)| on_string(s, at, start(s as usize)))
    {
        let c = pos_of(s, f);
        p.circle_stroke(
            c,
            8.0 * k,
            Stroke::new(1.5 * k, Color32::from_white_alpha(140)),
        );
        let pitch = track.tuning.get(s as usize).copied().unwrap_or(40) as u32
            + f as u32
            + track.capo_at(s as usize) as u32;
        p.text(
            Pos2::new(r.right() - 16.0 * k, r.top() + 4.0 * k),
            Align2::RIGHT_TOP,
            format!(
                "String {} · Fret {} · {}",
                s + 1,
                f,
                note_name_oct(pitch.min(127) as u8)
            ),
            FontId::proportional(11.0 * k),
            Color32::from_gray(200),
        );
    }
    for &(s, f, col) in marks {
        // A short string runs out of neck sooner.
        if (s as usize) < n && (start(s as usize) == 0 || f as usize + start(s as usize) <= frets) {
            let c = pos_of(s, f);
            p.circle_filled(c, 8.0 * k, col);
            p.text(
                c,
                Align2::CENTER_CENTER,
                format!("{f}"),
                FontId::proportional(10.0 * k),
                Color32::WHITE,
            );
        }
    }
    if resp.clicked()
        && let Some(hp) = resp.interact_pointer_pos()
        && let Some((s, f)) = locate(hp, n, frets, &sy, &scale, left, k)
            .and_then(|(s, at)| on_string(s, at, start(s as usize)))
    {
        return FretAction::Toggle(s, f);
    }
    FretAction::None
}

/// The string and fret for place `at` on the neck, on a string beginning `start` frets up it:
/// none below where the string begins.
fn on_string(s: u8, at: u8, start: usize) -> Option<(u8, u8)> {
    Some((s, at.checked_sub(num::fit::<u8>(start))?))
}

fn locate(
    hp: Pos2,
    n: usize,
    frets: usize,
    sy: &dyn Fn(usize) -> f32,
    scale: &dyn Fn(f32) -> f32,
    left: f32,
    k: f32,
) -> Option<(u8, u8)> {
    let mut best_s = 0;
    let mut bd = f32::MAX;
    for s in 0..n {
        let d = (sy(s) - hp.y).abs();
        if d < bd {
            bd = d;
            best_s = s;
        }
    }
    if bd > 14.0 * k || hp.x < left {
        return None;
    }
    if hp.x < scale(0.0) + 1.0 {
        return Some((num::fit::<u8>(best_s), 0));
    }
    for f in 1..=frets {
        if hp.x < scale(f as f32) {
            return Some((num::fit::<u8>(best_s), num::fit::<u8>(f)));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_banjos_fifth_string_begins_at_the_fifth_fret() {
        let banjo = Track::of_instrument(Instrument::Banjo, "Banjo");
        assert_eq!((string_start(&banjo, 0), string_start(&banjo, 4)), (0, 5));
        assert_eq!(on_string(4, 4, 5), None);
        assert_eq!(on_string(4, 5, 5), Some((4, 0)));
        assert_eq!(on_string(4, 7, 5), Some((4, 2)));
        let bass = Track {
            instrument: Instrument::Bass,
            tuning: vec![43, 38, 33, 28, 23],
            ..Track::default()
        };
        assert_eq!(string_start(&bass, 4), 0);
    }
}
