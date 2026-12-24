//! A panel popped out into a window of its own, which can leave the main window and go to
//! another monitor. It is an immediate viewport: the panel is drawn by the same code as when
//! docked, only into a different window. "Dock" in that window, or View > Dock All Panels, puts
//! it back; closing the window hides the panel.
//!
//! Where each window is, and how big, is remembered with the layout (`Layout::places`), so the
//! panels come back where they were, also after markup mode hid them. A saved place that isn't on
//! any screen now (a monitor unplugged) is not used: the window opens at the default place, a step
//! further down and right for each panel, which is the way back if one is ever lost off-screen.

use super::dock::Pane;
use egui::{Context, Ui, ViewportBuilder, ViewportId};

/// What the person did in a popped-out panel's window this frame.
#[derive(Default, Debug, PartialEq)]
pub struct Outcome {
    /// "Dock" was pressed: put the panel back in the main window.
    pub dock_back: bool,
    /// The window was closed: hide the panel.
    pub closed: bool,
    /// Where the window is now (x, y of its outer corner, width and height of its inside, in
    /// points), when that is worth remembering.
    pub place: Option<[f32; 4]>,
}

/// The least a window may be, as saved or as made.
const MIN_SIZE: [f32; 2] = [160.0, 80.0];

/// How far from the main window's corner the first panel opens, and the step to the next.
const CASCADE_START: [f32; 2] = [60.0, 100.0];
const CASCADE_STEP: f32 = 32.0;

/// Where the `n`th panel opens when it has no saved place, from the main window's corner.
pub fn default_corner(main: [f32; 2], n: usize) -> [f32; 2] {
    let step = CASCADE_STEP * (n % 8) as f32;
    [
        main[0] + CASCADE_START[0] + step,
        main[1] + CASCADE_START[1] + step,
    ]
}

/// Whether a saved place is usable: finite, not tiny, and with a piece of its title bar on a
/// screen, so that it can be grabbed. `scale` is the pixels in a point.
#[allow(clippy::cast_possible_truncation)] // the values are finite and limited above
pub fn place_is_usable(place: [f32; 4], scale: f32) -> bool {
    let [x, y, w, h] = place;
    if ![x, y, w, h, scale].iter().all(|v| v.is_finite())
        || w < MIN_SIZE[0]
        || h < MIN_SIZE[1]
        || w > 10_000.0
        || h > 10_000.0
    {
        return false;
    }
    on_a_screen(
        ((x + w.min(120.0) * 0.5) * scale) as i32,
        ((y + 10.0) * scale) as i32,
    )
}

#[cfg(windows)]
fn on_a_screen(x: i32, y: i32) -> bool {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromPoint};
    // SAFETY: a plain query of the monitor at a point; nothing is kept.
    unsafe { !MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL).is_null() }
}

#[cfg(not(windows))]
fn on_a_screen(x: i32, y: i32) -> bool {
    // No way to ask here: a place that is not absurd is taken.
    x > -20_000 && y > -20_000 && x < 40_000 && y < 40_000
}

/// Draws `pane` in a window of its own. `body` draws the panel's contents.
/// `start` is where a window that is just opening goes: where it was last (`saved`), or with none,
/// or none usable, `corner`. A window that is already open gets `None`: its place is left to the
/// person, as telling egui a place every frame makes it move the window over and over.
pub fn popped_window(
    ctx: &Context,
    pane: Pane,
    start: Option<(Option<[f32; 4]>, [f32; 2])>,
    body: impl FnOnce(&mut Ui),
) -> Outcome {
    let mut out = Outcome::default();
    let mut body = Some(body);
    let title = pane.title();
    let [w, h] = pane.window_size();
    let scale = ctx.pixels_per_point();
    let builder = ViewportBuilder::default()
        .with_title(format!("{title} \u{2013} Adua"))
        .with_min_inner_size(MIN_SIZE);
    let builder = match start {
        None => builder,
        Some((saved, corner)) => match saved.filter(|p| place_is_usable(*p, scale)) {
            Some([x, y, w, h]) => builder.with_position([x, y]).with_inner_size([w, h]),
            None => builder.with_position(corner).with_inner_size([w, h]),
        },
    };
    ctx.show_viewport_immediate(
        ViewportId::from_hash_of(("pane", title)),
        builder,
        |ctx, _class| {
            // When the system can't make a second window egui wraps this in a floating one; the
            // contents are drawn the same way.
            egui::CentralPanel::default()
                .frame(egui::Frame::new())
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .small_button("\u{29C9} Dock")
                                .on_hover_text("Put this panel back in the main window")
                                .clicked()
                            {
                                out.dock_back = true;
                            }
                        });
                    });
                    if let Some(body) = body.take() {
                        body(ui);
                    }
                });
            out.closed |= ctx.input(|i| i.viewport().close_requested());
            // Remembered unless it is minimised (Windows parks those far off-screen).
            out.place = ctx.input(|i| {
                let v = i.viewport();
                match (v.outer_rect, v.inner_rect) {
                    (Some(o), Some(n)) if v.minimized != Some(true) && o.min.x > -10_000.0 => {
                        Some([o.min.x, o.min.y, n.width(), n.height()])
                    }
                    _ => None,
                }
            });
        },
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panels_without_a_place_open_one_step_apart() {
        let a = default_corner([100.0, 50.0], 0);
        let b = default_corner([100.0, 50.0], 1);
        assert_eq!(a, [160.0, 150.0]);
        assert!(b[0] > a[0] && b[1] > a[1]);
    }

    #[test]
    fn a_place_that_is_not_sane_is_not_used() {
        assert!(!place_is_usable([f32::NAN, 0.0, 400.0, 300.0], 1.0));
        assert!(!place_is_usable([0.0, 0.0, 10.0, 10.0], 1.0), "too small");
        assert!(
            !place_is_usable([-90_000.0, 0.0, 400.0, 300.0], 1.0),
            "far from every screen"
        );
    }
}
