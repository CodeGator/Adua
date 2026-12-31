//! The Markup tab, and the ink drawn over the pages: a pen, a highlighter and an eraser that work
//! anywhere on a page, with no selecting. Nothing here is saved (see `markup.rs`).

use super::App;
use super::ribbon::{Groups, big, big_lit, big_menu};
use crate::markup::{COLORS, PEN_WIDTHS, PENS, Tool};
use egui::{Color32, Pos2, Rect, RichText, Sense, Ui};
use egui_phosphor::regular as ph;

impl App {
    /// Removes all the ink, which Undo Markup brings back.
    pub(super) fn clear_markup(&mut self) {
        self.status = if self.doc.markup.clear() {
            "Markup cleared (Undo Markup brings it back).".into()
        } else {
            "There is no markup.".into()
        };
    }

    /// What the mouse does on the score while a markup tool is in hand: draw or erase where it is.
    /// `at` is the page and the point on it, in the page's own units, or None off the pages.
    pub(super) fn ink_to(&mut self, at: Option<(usize, [f32; 2])>) {
        if let Some((page, pt)) = at {
            self.doc.markup.touch(page, pt);
        }
    }

    /// Picks a tool, with a word on the status line the first time ink is put down.
    fn pick_tool(&mut self, tool: Tool) {
        self.doc.markup.pick(tool);
        self.status = match self.doc.markup.tool {
            Tool::Off => "Markup tool put down: the mouse works on the score again.".into(),
            Tool::Eraser => "Drag over the markup to erase it. Markup is only for as long as the score is open: it is never saved.".into(),
            _ => "Draw anywhere on the page. Markup is only for as long as the score is open: it is never saved.".into(),
        };
    }

    /// The Markup tab's groups.
    pub(super) fn markup_group(&mut self, ui: &mut Ui, g: &mut Groups) {
        g.group(ui, "Pens", ph::PEN_NIB, |ui| {
            for (k, (name, _)) in PENS.iter().enumerate() {
                if big_lit(
                    ui,
                    ph::PEN_NIB,
                    &format!("{name} Pen"),
                    true,
                    self.doc.markup.tool == Tool::Pen(k),
                )
                .clicked()
                {
                    self.pick_tool(Tool::Pen(k));
                }
            }
            big_menu(ui, ph::LINE_SEGMENT, "Pen Width", true, |ui| {
                for (k, (name, w)) in PEN_WIDTHS.iter().enumerate() {
                    if ui
                        .selectable_label(self.doc.markup.pen_width == k, format!("{name} ({w})"))
                        .clicked()
                    {
                        self.doc.markup.pen_width = k;
                        ui.close();
                    }
                }
            });
        });
        g.group(ui, "Highlighter", ph::HIGHLIGHTER_CIRCLE, |ui| {
            if big_lit(
                ui,
                ph::HIGHLIGHTER_CIRCLE,
                "Highlighter",
                true,
                self.doc.markup.tool == Tool::Highlighter,
            )
            .clicked()
            {
                self.pick_tool(Tool::Highlighter);
            }
            let mut marker = None;
            big_menu(ui, ph::PALETTE, "Colour", true, |ui| {
                for (name, c) in COLORS {
                    if ui
                        .selectable_label(
                            self.doc.markup.highlighter_color == c,
                            RichText::new(format!("\u{25A0} {name}"))
                                .color(Color32::from_rgb(c[0], c[1], c[2])),
                        )
                        .clicked()
                    {
                        marker = Some(c);
                        ui.close();
                    }
                }
            });
            if let Some(c) = marker {
                self.doc.markup.highlighter_color = c;
                if self.doc.markup.tool != Tool::Highlighter {
                    self.pick_tool(Tool::Highlighter);
                }
            }
        });
        g.group(ui, "Markup", ph::EYE, |ui| {
            if big_lit(ui, ph::ERASER, "Eraser", true, self.doc.markup.tool == Tool::Eraser).clicked() {
                self.pick_tool(Tool::Eraser);
            }
            if big_lit(ui, ph::EYE, "Show Markup", true, self.doc.markup.shown)
                .on_hover_text("Markup mode: while it shows, the mouse draws with the tool in hand and the markup prints. Hide it and the mouse works on the score as usual.")
                .clicked()
            {
                self.doc.markup.shown = !self.doc.markup.shown;
                self.status = match (self.doc.markup.shown, self.doc.markup.tool) {
                    (false, _) => "Markup hidden: the mouse works on the score as usual, and the markup will not print.".into(),
                    (true, Tool::Off) => "Markup shown.".into(),
                    (true, _) => "Markup shown: the mouse draws until you hide it or put the tool down.".into(),
                };
            }
            if big(ui, ph::ARROW_U_UP_LEFT, "Undo Markup", self.doc.markup.can_undo()).clicked() {
                self.doc.markup.undo();
            }
            if big(ui, ph::ARROW_U_UP_RIGHT, "Redo Markup", self.doc.markup.can_redo()).clicked() {
                self.doc.markup.redo();
            }
            if big(ui, ph::TRASH, "Clear Markup", !self.doc.markup.strokes.is_empty()).clicked() {
                self.clear_markup();
            }
        });
    }
}

/// While the mouse draws, the pointer is the tool in hand: the system's pointer is hidden and a
/// pen, highlighter or eraser is drawn with its tip at the point (egui has no pen pointer).
pub(super) fn draw_tool_cursor(
    ctx: &egui::Context,
    markup: &crate::markup::Markup,
    at: egui::Pos2,
) {
    let (icon, color) = match markup.tool {
        Tool::Pen(k) => (ph::PEN_NIB, PENS[k.min(PENS.len() - 1)].1),
        Tool::Highlighter => (ph::HIGHLIGHTER_CIRCLE, markup.highlighter_color),
        _ => (ph::ERASER, [235, 235, 235]),
    };
    ctx.set_cursor_icon(egui::CursorIcon::None);
    let p = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::new("markup-cursor"),
    ));
    let font = egui::FontId::proportional(26.0);
    // The tip of the nib is at the bottom left of the picture.
    let corner = egui::Align2::LEFT_BOTTOM;
    p.text(
        at + egui::vec2(1.5, 1.5),
        corner,
        icon,
        font.clone(),
        Color32::from_black_alpha(160),
    );
    p.text(at, corner, icon, font.clone(), Color32::BLACK);
    p.text(
        at,
        corner,
        icon,
        font,
        Color32::from_rgb(color[0], color[1], color[2]),
    );
    // A dot where it draws.
    p.circle_filled(at, 1.5, Color32::from_rgb(color[0], color[1], color[2]));
}

impl App {
    /// Markup mode: a tool is in hand and the markup shows, so the mouse draws (and the score is
    /// not edited, by mouse or by key).
    pub(super) fn marking(&self) -> bool {
        self.doc.markup.drawing() && self.doc.chart.is_none() && !self.browse.show
    }

    /// Puts the tool down: the mouse works on the score again.
    pub(super) fn leave_markup(&mut self) {
        self.doc.markup.tool = Tool::Off;
        self.doc.markup.lift();
        self.status = "Markup mode ended: the mouse works on the score again.".into();
    }

    /// What shows that the score is in markup mode: the panels and the other ribbon tabs dimmed and
    /// out of reach, a border round the score in the tool's colour, and a note with a Done button.
    pub(super) fn markup_mode_ui(&mut self, ctx: &egui::Context, top: f32, score: Rect) {
        let screen = ctx.content_rect();
        let all = Rect::from_min_max(Pos2::new(screen.left(), top), screen.right_bottom());
        // Everything below the ribbon but the score: a veil that takes the clicks.
        let parts = [
            Rect::from_min_max(all.min, Pos2::new(all.max.x, score.top())),
            Rect::from_min_max(Pos2::new(all.min.x, score.bottom()), all.max),
            Rect::from_min_max(
                Pos2::new(all.min.x, score.top()),
                Pos2::new(score.left(), score.bottom()),
            ),
            Rect::from_min_max(
                Pos2::new(score.right(), score.top()),
                Pos2::new(all.max.x, score.bottom()),
            ),
        ];
        // The Tracks panel (the mixer) stays in reach for playing: the veil leaves it out too. Its tab
        // is above what the panel reported.
        let parts: Vec<Rect> = match self.view.tracks_rect {
            Some(t) => parts
                .into_iter()
                .flat_map(|p| {
                    subtract(
                        p,
                        Rect::from_min_max(Pos2::new(t.left(), t.top() - 28.0), t.right_bottom()),
                    )
                })
                .collect(),
            None => parts.to_vec(),
        };
        // One area for each part, so that none lies over the score.
        for (k, r) in parts
            .into_iter()
            .enumerate()
            .filter(|(_, r)| r.width() > 0.0 && r.height() > 0.0)
        {
            egui::Area::new(egui::Id::new(("markup-veil", k)))
                .order(egui::Order::Background)
                .fixed_pos(r.min)
                .constrain(false)
                .show(ctx, |ui| {
                    ui.allocate_exact_size(r.size(), Sense::click_and_drag());
                    ui.painter()
                        .rect_filled(r, 0.0, Color32::from_rgb(24, 25, 29));
                });
        }
        let [r, g, b] = self.markup_tool_color();
        let color = Color32::from_rgb(r, g, b);
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("markup-border"),
        ))
        .rect_stroke(
            score.shrink(1.5),
            0.0,
            egui::Stroke::new(3.0, color),
            egui::StrokeKind::Inside,
        );
        let name = self.markup_tool_name();
        let mut done = false;
        egui::Area::new(egui::Id::new("markup-note"))
            .order(egui::Order::Foreground)
            .anchor(
                egui::Align2::RIGHT_TOP,
                egui::vec2(score.right() - screen.right() - 22.0, score.top() + 8.0),
            )
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgb(30, 32, 38))
                    .stroke(egui::Stroke::new(2.0, color))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("Markup mode: {name}"))
                                    .color(color)
                                    .strong(),
                            );
                            ui.label("Playing and mixing work; editing doesn't.");
                            done = ui
                                .button("Done")
                                .on_hover_text("Put the tool down (Esc)")
                                .clicked();
                        });
                    });
            });
        if done {
            self.leave_markup();
        }
    }

    /// The colour of the tool in hand.
    fn markup_tool_color(&self) -> [u8; 3] {
        match self.doc.markup.tool {
            Tool::Pen(k) => PENS[k.min(PENS.len() - 1)].1,
            Tool::Highlighter => self.doc.markup.highlighter_color,
            _ => [200, 200, 205],
        }
    }

    /// The name of the tool in hand.
    fn markup_tool_name(&self) -> String {
        match self.doc.markup.tool {
            Tool::Pen(k) => format!("{} Pen", PENS[k.min(PENS.len() - 1)].0),
            Tool::Highlighter => "Highlighter".into(),
            Tool::Eraser => "Eraser".into(),
            Tool::Off => String::new(),
        }
    }
}

/// What is left of a rectangle when another is taken out of it (up to four pieces).
fn subtract(r: Rect, hole: Rect) -> Vec<Rect> {
    let h = r.intersect(hole);
    if h.width() <= 0.0 || h.height() <= 0.0 {
        return vec![r];
    }
    [
        Rect::from_min_max(r.min, Pos2::new(r.max.x, h.min.y)),
        Rect::from_min_max(Pos2::new(r.min.x, h.max.y), r.max),
        Rect::from_min_max(Pos2::new(r.min.x, h.min.y), Pos2::new(h.min.x, h.max.y)),
        Rect::from_min_max(Pos2::new(h.max.x, h.min.y), Pos2::new(r.max.x, h.max.y)),
    ]
    .into_iter()
    .filter(|p| p.width() > 0.0 && p.height() > 0.0)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hole_is_cut_out_of_the_veil() {
        let r = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(100.0, 100.0));
        let area = |v: &[Rect]| v.iter().map(|p| p.width() * p.height()).sum::<f32>();
        // Nowhere near: whole. Inside: the rest of its area, and none of it over the hole.
        assert_eq!(
            subtract(
                r,
                Rect::from_min_max(Pos2::new(200.0, 0.0), Pos2::new(300.0, 50.0))
            ),
            vec![r]
        );
        let hole = Rect::from_min_max(Pos2::new(20.0, 30.0), Pos2::new(60.0, 70.0));
        let parts = subtract(r, hole);
        assert_eq!(area(&parts), 10_000.0 - 1_600.0);
        assert!(
            parts
                .iter()
                .all(|p| p.intersect(hole).width() <= 0.0 || p.intersect(hole).height() <= 0.0)
        );
        // A hole on the edge leaves fewer pieces, and one covering all leaves none.
        assert_eq!(
            subtract(
                r,
                Rect::from_min_max(Pos2::new(-10.0, -10.0), Pos2::new(50.0, 100.0))
            )
            .len(),
            1
        );
        assert!(subtract(r, r.expand(5.0)).is_empty());
    }
}
