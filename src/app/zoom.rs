//! The score's zoom, with Guitar Pro 8's choices: fit to the width or to the whole page, a list
//! of sizes, or a size typed in.

use super::App;
use crate::num;
use crate::score;
use crate::style::{MM, Stylesheet};
use egui::{Align2, Key, Ui, Vec2};

/// The sizes in the zoom list, as in Guitar Pro 8.
pub const ZOOMS: [f32; 12] = [
    0.25, 0.5, 0.75, 0.9, 1.0, 1.1, 1.25, 1.5, 2.0, 3.0, 4.0, 8.0,
];
pub const ZOOM_MIN: f32 = ZOOMS[0];
pub const ZOOM_MAX: f32 = ZOOMS[ZOOMS.len() - 1];

/// A zoom that follows the size of the window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ZoomFit {
    Width,
    Page,
}

impl ZoomFit {
    fn name(self) -> &'static str {
        match self {
            ZoomFit::Width => "Fit to Width",
            ZoomFit::Page => "Fit to Page",
        }
    }
}

/// The zoom at which a page of the score fits a view of this size: its width, or all of it.
pub fn fit_zoom(fit: ZoomFit, style: &Stylesheet, view: Vec2) -> f32 {
    let (w, h) = style.page_mm();
    // Room for the gaps around the page and the scroll bar.
    let across = (view.x - 2.0 * score::PAGE_GAP - 16.0) / (w * MM);
    let down = (view.y - 2.0 * score::PAGE_GAP - 4.0) / (h * MM);
    let z = match fit {
        ZoomFit::Width => across,
        ZoomFit::Page => across.min(down),
    };
    z.clamp(ZOOM_MIN, ZOOM_MAX)
}

/// The next size in the list above (`dir` 1) or below (-1) a zoom.
fn next_zoom(zoom: f32, dir: i32) -> f32 {
    if dir > 0 {
        ZOOMS
            .iter()
            .copied()
            .find(|&z| z > zoom + 0.001)
            .unwrap_or(ZOOM_MAX)
    } else {
        ZOOMS
            .iter()
            .rev()
            .copied()
            .find(|&z| z < zoom - 0.001)
            .unwrap_or(ZOOM_MIN)
    }
}

fn percent(zoom: f32) -> u32 {
    num::whole::<u32>((zoom * 100.0).round())
}

impl App {
    /// A zoom of a set size (it no longer follows the window).
    pub(super) fn set_zoom(&mut self, zoom: f32) {
        self.view.zoom = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        self.view.zoom_fit = None;
    }

    pub(super) fn zoom_step(&mut self, dir: i32) {
        self.set_zoom(next_zoom(self.view.zoom, dir));
    }

    /// The zoom box of the toolbar.
    pub(super) fn zoom_box(&mut self, ui: &mut Ui) {
        egui::ComboBox::from_id_salt("zoom")
            .width(84.0)
            .height(600.0)
            .selected_text(format!(
                "{}  {}%",
                egui_phosphor::regular::MAGNIFYING_GLASS,
                percent(self.view.zoom)
            ))
            .show_ui(ui, |ui| {
                ui.set_min_width(120.0);
                let tick = |on: bool, name: &str| {
                    format!("{}  {name}", if on { "\u{2714}" } else { "     " })
                };
                for fit in [ZoomFit::Width, ZoomFit::Page] {
                    let on = self.view.zoom_fit == Some(fit);
                    if ui.selectable_label(on, tick(on, fit.name())).clicked() {
                        self.view.zoom_fit = Some(fit);
                    }
                }
                ui.separator();
                for z in ZOOMS {
                    let on = self.view.zoom_fit.is_none() && percent(self.view.zoom) == percent(z);
                    if ui
                        .selectable_label(on, tick(on, &format!("{}%", percent(z))))
                        .clicked()
                    {
                        self.set_zoom(z);
                    }
                }
                ui.separator();
                if ui
                    .selectable_label(false, tick(false, "Custom\u{2026}"))
                    .clicked()
                {
                    self.view.zoom_custom = Some(percent(self.view.zoom));
                }
            });
    }

    /// Zoom > Custom: a size in a box with up and down arrows, which can also be typed.
    pub(super) fn zoom_custom_window(&mut self, ctx: &egui::Context) {
        let Some(mut value) = self.view.zoom_custom else {
            return;
        };
        let (mut ok, mut cancel) = (false, false);
        egui::Window::new("Zoom")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 140.0))
            .show(ctx, |ui| {
                ui.set_min_width(220.0);
                ui.horizontal(|ui| {
                    ui.label("Zoom:");
                    let range = percent(ZOOM_MIN) as i32..=percent(ZOOM_MAX) as i32;
                    let (new, _, _) = super::audionotes::spin_box(
                        ui,
                        "Zoom:",
                        value as i32,
                        range,
                        format!("{value}%"),
                    );
                    if let Some(new) = new {
                        value = new as u32;
                    }
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ok = ui.button("OK").clicked();
                    cancel = ui.button("Cancel").clicked();
                });
            });
        ok |= ctx.input(|i| i.key_pressed(Key::Enter));
        cancel |= ctx.input(|i| i.key_pressed(Key::Escape));
        if cancel {
            self.view.zoom_custom = None;
        } else if ok {
            self.set_zoom(value as f32 / 100.0);
            self.view.zoom_custom = None;
        } else {
            self.view.zoom_custom = Some(value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_in_and_out_go_to_the_next_size_in_the_list() {
        assert_eq!(next_zoom(1.0, 1), 1.1);
        assert_eq!(next_zoom(1.0, -1), 0.9);
        // From between two sizes, to the nearer one in that direction.
        assert_eq!(next_zoom(1.05, 1), 1.1);
        assert_eq!(next_zoom(1.05, -1), 1.0);
        assert_eq!(next_zoom(ZOOM_MAX, 1), ZOOM_MAX);
        assert_eq!(next_zoom(ZOOM_MIN, -1), ZOOM_MIN);
    }

    #[test]
    fn a_fitted_page_fits() {
        let style = Stylesheet::default();
        let (w, h) = style.page_mm();
        let view = Vec2::new(900.0, 600.0);
        let wide = fit_zoom(ZoomFit::Width, &style, view);
        let whole = fit_zoom(ZoomFit::Page, &style, view);
        assert!(
            w * MM * wide < view.x && w * MM * wide >= view.x - 2.0 * score::PAGE_GAP - 17.0,
            "fills the width"
        );
        assert!(whole < wide && h * MM * whole < view.y && w * MM * whole < view.x);
    }
}
