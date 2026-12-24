//! A graph for drawing the curve of a bend or of the whammy bar: points along the note or beat
//! (0 to 60, as Guitar Pro divides it) at heights (25 to a quarter tone, so 100 is a whole tone).
//! Drag a point to move it, click an empty place to add one, right-click a point to remove it.
//!
//! The rules for changing the points are plain functions, so they can be checked without a screen.

use crate::model::BEND_LENGTH;
use crate::num;
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};

/// The most points a curve can have.
pub const MAX_POINTS: usize = 16;
/// Points sit on multiples of this along the note.
pub const AT_STEP: u8 = 5;
/// Points sit on multiples of this in height: a quarter tone.
pub const HEIGHT_STEP: i16 = 25;

/// A place along the note, snapped.
pub fn snap_at(at: f32) -> u8 {
    let step = f32::from(AT_STEP);
    num::whole::<u8>(((at / step).round() * step).clamp(0.0, f32::from(BEND_LENGTH)))
}

/// A height, snapped and kept within `min` and `max`.
pub fn snap_height(height: f32, min: i16, max: i16) -> i16 {
    let step = f32::from(HEIGHT_STEP);
    num::whole::<i16>((height / step).round() * step).clamp(min, max)
}

/// Moves point `i` to a new place and height. A point stays between its neighbours; the height
/// stays within `min` and `max`.
pub fn move_point(pts: &mut [(u8, i16)], i: usize, at: u8, height: i16, min: i16, max: i16) {
    let Some(&(old_at, _)) = pts.get(i) else {
        return;
    };
    let before = if i > 0 {
        pts[i - 1].0.saturating_add(1)
    } else {
        0
    };
    let after = pts
        .get(i + 1)
        .map_or(BEND_LENGTH, |p| p.0.saturating_sub(1));
    // Neighbours squeezed together leave no room: the point stays where it is.
    let at = if before > after {
        old_at
    } else {
        at.clamp(before, after)
    };
    pts[i] = (at, height.clamp(min, max));
}

/// Adds a point, keeping them in order. None when it is full or there is already a point there;
/// otherwise the new point's place in the list.
pub fn add_point(
    pts: &mut Vec<(u8, i16)>,
    at: u8,
    height: i16,
    min: i16,
    max: i16,
) -> Option<usize> {
    if pts.len() >= MAX_POINTS || pts.iter().any(|p| p.0 == at) {
        return None;
    }
    let i = pts.partition_point(|p| p.0 < at);
    pts.insert(i, (at, height.clamp(min, max)));
    Some(i)
}

/// Removes point `i`, unless that would leave fewer than two.
pub fn remove_point(pts: &mut Vec<(u8, i16)>, i: usize) -> bool {
    if pts.len() <= 2 || i >= pts.len() {
        return false;
    }
    pts.remove(i);
    true
}

/// A curve with its heights scaled so the highest (or, for a curve that only goes down, the lowest)
/// reaches `to`. A flat curve has nothing to scale.
pub fn scaled(pts: &[(u8, i16)], to: i16) -> Vec<(u8, i16)> {
    let reach = pts.iter().map(|p| p.1).max_by_key(|h| h.abs()).unwrap_or(0);
    if reach == 0 {
        return pts.to_vec();
    }
    // Which way the curve goes decides whether `to` is above or below rest.
    let to = if reach < 0 { -to.abs() } else { to.abs() };
    pts.iter()
        .map(|&(at, h)| {
            (
                at,
                num::whole::<i16>((f32::from(h) * f32::from(to) / f32::from(reach)).round()),
            )
        })
        .collect()
}

/// What a height is called, in tones: ½, 1, 1½.
pub fn tones(height: i16) -> String {
    let sign = if height < 0 { "\u{2212}" } else { "" };
    let h = height.unsigned_abs();
    match h {
        0 => "0".into(),
        25 => format!("{sign}\u{00BC}"),
        50 => format!("{sign}\u{00BD}"),
        75 => format!("{sign}\u{00BE}"),
        _ if h.is_multiple_of(100) => format!("{sign}{}", h / 100),
        _ if h % 100 == 50 => format!("{sign}{}\u{00BD}", h / 100),
        _ => format!("{sign}{}", f32::from(h) / 100.0),
    }
}

/// Draws the graph and lets it be edited. `min` and `max` are the lowest and highest height a
/// point can have. Says whether the points changed.
pub fn curve_editor(
    ui: &mut Ui,
    id: egui::Id,
    pts: &mut Vec<(u8, i16)>,
    min: i16,
    max: i16,
) -> bool {
    let size = Vec2::new(ui.available_width().clamp(300.0, 380.0), 170.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let p = ui.painter().clone();
    p.rect_filled(rect, 4.0, Color32::from_rgb(24, 26, 31));
    let area = Rect::from_min_max(
        rect.min + Vec2::new(34.0, 10.0),
        rect.max - Vec2::new(10.0, 20.0),
    );
    let span = f32::from((max - min).max(1));
    let x_of = |at: u8| area.left() + f32::from(at) / f32::from(BEND_LENGTH) * area.width();
    let y_of = |h: i16| area.bottom() - f32::from(h - min) / span * area.height();
    let at_of = |x: f32| snap_at((x - area.left()) / area.width() * f32::from(BEND_LENGTH));
    let height_of = |y: f32| {
        snap_height(
            (area.bottom() - y) / area.height() * span + f32::from(min),
            min,
            max,
        )
    };
    // The grid: a line at every quarter tone, labelled at every half.
    let mut h = min - min.rem_euclid(HEIGHT_STEP);
    while h <= max {
        if h >= min {
            let y = y_of(h);
            let strong = h % 100 == 0;
            let colour = if h == 0 {
                Color32::from_gray(120)
            } else {
                Color32::from_gray(if strong { 58 } else { 38 })
            };
            p.line_segment(
                [Pos2::new(area.left(), y), Pos2::new(area.right(), y)],
                Stroke::new(1.0, colour),
            );
            if h % 50 == 0 {
                p.text(
                    Pos2::new(area.left() - 5.0, y),
                    Align2::RIGHT_CENTER,
                    tones(h),
                    FontId::proportional(10.0),
                    Color32::from_gray(150),
                );
            }
        }
        h += HEIGHT_STEP;
    }
    for at in (0..=BEND_LENGTH).step_by(10) {
        let x = x_of(at);
        p.line_segment(
            [Pos2::new(x, area.top()), Pos2::new(x, area.bottom())],
            Stroke::new(1.0, Color32::from_gray(if at % 30 == 0 { 52 } else { 36 })),
        );
    }
    p.text(
        Pos2::new(area.left(), area.bottom() + 10.0),
        Align2::LEFT_CENTER,
        "start",
        FontId::proportional(10.0),
        Color32::from_gray(150),
    );
    p.text(
        Pos2::new(area.right(), area.bottom() + 10.0),
        Align2::RIGHT_CENTER,
        "end",
        FontId::proportional(10.0),
        Color32::from_gray(150),
    );
    // The curve, and a point at each of its corners.
    let line = Stroke::new(2.0, Color32::from_rgb(110, 200, 120));
    let at_point = |q: &(u8, i16)| Pos2::new(x_of(q.0), y_of(q.1));
    for w in pts.windows(2) {
        p.line_segment([at_point(&w[0]), at_point(&w[1])], line);
    }
    let hover = resp
        .hover_pos()
        .and_then(|pos| pts.iter().position(|q| (at_point(q) - pos).length() < 9.0));
    let dragging: Option<usize> = ui.data(|d| d.get_temp(id));
    for (i, q) in pts.iter().enumerate() {
        let on = hover == Some(i) || dragging == Some(i);
        let c = at_point(q);
        p.circle_filled(
            c,
            if on { 6.5 } else { 5.0 },
            if on {
                Color32::from_rgb(245, 165, 50)
            } else {
                Color32::from_rgb(110, 200, 120)
            },
        );
        if on {
            p.text(
                c + Vec2::new(8.0, -10.0),
                Align2::LEFT_BOTTOM,
                tones(q.1),
                FontId::proportional(11.0),
                Color32::WHITE,
            );
        }
    }
    let mut changed = false;
    let near =
        |pos: Pos2, pts: &[(u8, i16)]| pts.iter().position(|q| (at_point(q) - pos).length() < 9.0);
    if resp.drag_started()
        && let Some(pos) = resp.interact_pointer_pos()
    {
        match near(pos, pts) {
            Some(i) => ui.data_mut(|d| {
                d.insert_temp(id, i);
            }),
            None => ui.data_mut(|d| {
                d.remove_temp::<usize>(id);
            }),
        }
    }
    if resp.dragged()
        && let Some(i) = ui.data(|d| d.get_temp::<usize>(id))
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let before = pts.clone();
        move_point(pts, i, at_of(pos.x), height_of(pos.y), min, max);
        changed |= *pts != before;
    }
    if resp.drag_stopped() {
        ui.data_mut(|d| d.remove_temp::<usize>(id));
    }
    if let Some(pos) = resp.interact_pointer_pos() {
        if resp.clicked() && near(pos, pts).is_none() && area.contains(pos) {
            changed |= add_point(pts, at_of(pos.x), height_of(pos.y), min, max).is_some();
        }
        if resp.secondary_clicked()
            && let Some(i) = near(pos, pts)
        {
            changed |= remove_point(pts, i);
        }
    }
    ui.label(
        egui::RichText::new("Drag a point. Click to add one; right-click a point to remove it.")
            .weak()
            .small(),
    );
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_and_heights_snap() {
        assert_eq!((snap_at(13.0), snap_at(-4.0), snap_at(99.0)), (15, 0, 60));
        assert_eq!(
            (
                snap_height(61.0, 0, 300),
                snap_height(-40.0, 0, 300),
                snap_height(900.0, 0, 300)
            ),
            (50, 0, 300)
        );
        assert_eq!(snap_height(-90.0, -800, 400), -100);
    }

    #[test]
    fn a_point_stays_between_its_neighbours() {
        let mut pts = vec![(0, 0), (30, 100), (60, 0)];
        move_point(&mut pts, 1, 70, 400, 0, 300);
        assert_eq!(
            pts[1],
            (59, 300),
            "kept before the last point and under the top"
        );
        move_point(&mut pts, 1, 0, 100, 0, 300);
        assert_eq!(pts[1], (1, 100), "kept after the first");
        // The ends move along their own side only.
        move_point(&mut pts, 0, 50, 25, 0, 300);
        assert_eq!(pts[0], (0, 25));
        move_point(&mut pts, 2, 10, 50, 0, 300);
        assert_eq!(pts[2], (10, 50));
        // Squeezed neighbours leave the place as it was.
        let mut tight = vec![(10, 0), (11, 50), (12, 0)];
        move_point(&mut tight, 1, 40, 100, 0, 300);
        assert_eq!(tight[1], (11, 100));
    }

    #[test]
    fn points_are_added_in_order_and_removed_down_to_two() {
        let mut pts = vec![(0, 0), (60, 100)];
        assert_eq!(add_point(&mut pts, 30, 50, 0, 300), Some(1));
        assert_eq!(pts, [(0, 0), (30, 50), (60, 100)]);
        assert_eq!(
            add_point(&mut pts, 30, 75, 0, 300),
            None,
            "one place, one point"
        );
        assert!(remove_point(&mut pts, 1));
        assert!(!remove_point(&mut pts, 0), "two points are the least");
        let mut full: Vec<(u8, i16)> = (0..num::fit::<u8>(MAX_POINTS))
            .map(|i| (i * 3, 0))
            .collect();
        assert_eq!(
            add_point(&mut full, 59, 25, 0, 300),
            None,
            "no more than the most"
        );
    }

    #[test]
    fn a_curve_scales_to_a_new_height() {
        assert_eq!(
            scaled(&[(0, 0), (30, 100), (60, 100)], 200),
            [(0, 0), (30, 200), (60, 200)]
        );
        assert_eq!(
            scaled(&[(0, 0), (30, -100), (60, 0)], 300),
            [(0, 0), (30, -300), (60, 0)],
            "a dive stays a dive"
        );
        assert_eq!(scaled(&[(0, 0), (60, 0)], 100), [(0, 0), (60, 0)]);
    }

    #[test]
    fn heights_are_named_in_tones() {
        assert_eq!(
            [
                tones(0),
                tones(25),
                tones(50),
                tones(100),
                tones(150),
                tones(-200)
            ],
            ["0", "\u{00BC}", "\u{00BD}", "1", "1\u{00BD}", "\u{2212}2"]
        );
    }
}
