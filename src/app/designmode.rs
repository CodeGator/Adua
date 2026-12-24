//! Design mode (Ctrl+Alt+D, View > Design Mode): on the score, a triangle at the end of each bar
//! to stretch or shrink it, a "-", "+" and cross at the end of each line to take a bar off it, add one, or
//! give its bars their natural widths again. Design: "Design mode" in `docs/gp-checks.md`.

use super::App;
use crate::score::{self, design};
use egui::{Color32, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};

/// What the pointer did to the controls in one frame.
enum Change {
    /// A drag of a bar's triangle began (so there is one undo step for all of it).
    Start,
    /// Width moved from the bar at `i` on a line to the bar after it, `dx` pixels.
    Boundary {
        line: Vec<design::Drawn>,
        i: usize,
        dx: f32,
        mm: f32,
    },
    /// A beat of bar `bar` dragged `dx` pixels: its column and where the bar's columns are now.
    Beat {
        bar: usize,
        ticks: Vec<u32>,
        at: Vec<f32>,
        span: (f32, f32),
        col: usize,
        dx: f32,
    },
    Add(usize),
    Remove(usize),
    Reset(usize),
}

const SIZE: f32 = 16.0;
/// The ruler's height at zoom 1.
const RULER: f32 = 16.0;
const RULER_FILL: Color32 = Color32::from_rgb(214, 228, 250);
const RULER_TICK: Color32 = Color32::from_rgb(140, 165, 210);
const TRIANGLE: Color32 = Color32::from_rgb(90, 120, 190);
const TRIANGLE_HOT: Color32 = Color32::from_rgb(30, 70, 190);
const BUTTON: Color32 = Color32::from_rgb(88, 140, 250);
const BUTTON_HOT: Color32 = Color32::from_rgb(50, 105, 235);
const BUTTON_OFF: Color32 = Color32::from_rgb(186, 202, 235);
const RED: Color32 = Color32::from_rgb(222, 60, 60);
const YELLOW: Color32 = Color32::from_rgb(240, 200, 40);

impl App {
    /// View > Design Mode.
    pub(super) fn toggle_design(&mut self) {
        self.view.design = !self.view.design;
        self.status = if self.view.design {
            "Design mode: drag a bar's triangle to resize it, use + and - to change the bars on a line, the cross resets a line. Ctrl+Alt+D leaves it.".into()
        } else {
            "Design mode off.".into()
        };
    }

    /// View > Spacing Tools > Reset Spacing.
    pub(super) fn reset_design_spacing(&mut self) {
        if design::any_changed(&self.file.song) {
            self.snapshot();
            self.file.song.edit_layout(design::reset_all_spacing);
            self.status = "Bar widths and beat places are back to normal.".into();
        }
    }

    /// Draws Design mode's controls over the pages of one score view and applies what is done to
    /// them. `left` and `top` are where the pages start on screen.
    pub(super) fn design_overlay(
        &mut self,
        ui: &mut Ui,
        lay: &score::Layout,
        left: f32,
        top: f32,
        pane: usize,
    ) {
        let lines: Vec<design::Line> = lay
            .systems
            .iter()
            .map(|s| s.bars.iter().map(|b| (b.bar, b.run)).collect())
            .collect();
        let clip = ui.clip_rect();
        let mut changes = vec![];
        for page in 0..lay.pages {
            let o = lay.page_origin(page, left, top);
            let page_rect = Rect::from_min_size(o, Vec2::new(lay.page_w(), lay.page_h()));
            if !page_rect.intersects(clip) {
                continue;
            }
            for (si, sys) in lay
                .systems
                .iter()
                .enumerate()
                .filter(|(_, s)| s.page == page)
            {
                let (Some(first), Some(last)) = (sys.bars.first(), sys.bars.last()) else {
                    continue;
                };
                if sys.blocks.is_empty() {
                    continue;
                }
                // Each track has a ruler, just above its first staff and along the whole line.
                let h = (RULER * lay.z).max(RULER * 0.7);
                let ruler_of = |blk: &score::Block| {
                    let staff_top = blk.g.staff_span().0;
                    Rect::from_min_max(
                        Pos2::new(o.x + first.x, o.y + sys.y + staff_top - h - 2.0 * lay.z),
                        Pos2::new(o.x + last.x + last.w, o.y + sys.y + staff_top - 2.0 * lay.z),
                    )
                };
                let ruler = ruler_of(&sys.blocks[0]);
                if o.y + sys.y + sys.h < clip.top() - 30.0 || ruler.top() > clip.bottom() + 30.0 {
                    continue;
                }
                let p = ui.painter().clone();
                let mid = ruler.center().y;
                let mark = |p: &egui::Painter, c: Pos2, col: Color32, what: u8| {
                    let h = SIZE * 0.5 - 4.0;
                    let st = Stroke::new(1.8, col);
                    match what {
                        // Minus.
                        0 => {
                            p.line_segment([c - Vec2::new(h, 0.0), c + Vec2::new(h, 0.0)], st);
                        }
                        // Plus.
                        1 => {
                            p.line_segment([c - Vec2::new(h, 0.0), c + Vec2::new(h, 0.0)], st);
                            p.line_segment([c - Vec2::new(0.0, h), c + Vec2::new(0.0, h)], st);
                        }
                        // Cross.
                        _ => {
                            p.line_segment([c - Vec2::splat(h), c + Vec2::splat(h)], st);
                            p.line_segment([c + Vec2::new(-h, h), c + Vec2::new(h, -h)], st);
                        }
                    }
                };
                for (j, blk) in sys.blocks.iter().enumerate() {
                    let rj = ruler_of(blk);
                    p.rect_filled(rj, 0.0, RULER_FILL);
                    let mut tx = rj.left() + 6.0;
                    while tx < rj.right() {
                        p.line_segment(
                            [Pos2::new(tx, rj.bottom() - 4.0), Pos2::new(tx, rj.bottom())],
                            Stroke::new(1.0, RULER_TICK),
                        );
                        tx += 8.0;
                    }
                    // The triangles show while the pointer is over this ruler (or one of its is
                    // being dragged), and stay on a bar or beat that has been changed.
                    let beat_id = |bi: usize, col: usize| {
                        egui::Id::new(("design-beat", pane, si, j, bi, col))
                    };
                    let hover = ui
                        .input(|i| i.pointer.hover_pos())
                        .is_some_and(|pp| rj.expand2(Vec2::new(8.0, 4.0)).contains(pp));
                    let dragging = ui.ctx().dragged_id().is_some_and(|d| {
                        (0..sys.bars.len()).any(|i| {
                            (j == 0 && d == egui::Id::new(("design-bar", pane, si, i)))
                                || (0..64).any(|c| d == beat_id(i, c))
                        })
                    });
                    let show = hover || dragging;
                    // A small triangle for each beat of this track, with a dotted line down to it.
                    // It moves the beat (the one at that time in every track) sideways in its bar.
                    for (bi, bar) in sys.bars.iter().enumerate().filter(|(_, b)| b.run == 1) {
                        let mut tick = 0u32;
                        for (k, beat) in self.file.song.tracks[blk.ti].bars[bar.bar]
                            .beats
                            .iter()
                            .enumerate()
                        {
                            let t = tick;
                            tick += beat.ticks();
                            let (Some(&nx), Ok(col)) =
                                (bar.beats_x[j].get(k), bar.cols_t.binary_search(&t))
                            else {
                                continue;
                            };
                            let x = o.x + nx;
                            let at = Pos2::new(x, rj.bottom() - 4.0);
                            let r = ui.interact(
                                Rect::from_center_size(at, Vec2::new(11.0, rj.height().max(SIZE))),
                                beat_id(bi, col),
                                Sense::drag(),
                            );
                            let master = &self.file.song.master[bar.bar];
                            let moved = master.shift_at(t) != 0.0
                                || self
                                    .file
                                    .song
                                    .layout_at(bar.bar)
                                    .beat_pos
                                    .iter()
                                    .any(|s| s.0 == t);
                            let on = r.hovered() || r.dragged();
                            if show || moved {
                                let (fill, line) = if moved {
                                    (RED, RED)
                                } else if on {
                                    (TRIANGLE_HOT, TRIANGLE_HOT)
                                } else {
                                    (Color32::from_rgb(244, 248, 255), TRIANGLE)
                                };
                                p.add(Shape::convex_polygon(
                                    vec![
                                        at + Vec2::new(-3.5, -3.0),
                                        at + Vec2::new(3.5, -3.0),
                                        at + Vec2::new(0.0, 3.5),
                                    ],
                                    fill,
                                    Stroke::new(1.0, line),
                                ));
                            }
                            if show {
                                let down = [
                                    Pos2::new(x, rj.bottom()),
                                    Pos2::new(x, o.y + sys.y + blk.g.bottom),
                                ];
                                p.extend(Shape::dashed_line(
                                    &down,
                                    Stroke::new(1.0, RULER_TICK),
                                    2.0,
                                    3.0,
                                ));
                            }
                            if on {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                            }
                            if r.drag_started() {
                                changes.push(Change::Start);
                            }
                            if r.dragged() {
                                changes.push(Change::Beat {
                                    bar: bar.bar,
                                    ticks: bar.cols_t.clone(),
                                    at: bar
                                        .cols_x
                                        .iter()
                                        .zip(&bar.cols_w)
                                        .map(|(x, w)| o.x + x + w * score::NOTE_IN_COLUMN)
                                        .collect(),
                                    span: (o.x + bar.beats_start, o.x + bar.beats_end),
                                    col,
                                    dx: r.drag_delta().x,
                                });
                            }
                            r.on_hover_text("Drag to move this beat");
                        }
                    }
                    if j > 0 {
                        continue;
                    }
                    // The triangle on the first ruler at the end of every bar but the last of the
                    // line: the last one has nothing after it to give width to or take it from.
                    for (i, bar) in sys
                        .bars
                        .iter()
                        .enumerate()
                        .take(sys.bars.len().saturating_sub(1))
                    {
                        let x = o.x + bar.x + bar.w;
                        let at = Pos2::new(x, rj.bottom() - 5.0);
                        let r = ui.interact(
                            Rect::from_center_size(at, Vec2::new(SIZE, rj.height().max(SIZE))),
                            egui::Id::new(("design-bar", pane, si, i)),
                            Sense::drag(),
                        );
                        let master = &self.file.song.master[bar.bar];
                        let changed = master.stretch != 1.0
                            || self.file.song.layout_at(bar.bar).width_by_hand;
                        let on = r.hovered() || r.dragged();
                        if show || changed {
                            let (fill, line) = if changed {
                                (RED, RED)
                            } else if on {
                                (TRIANGLE_HOT, TRIANGLE_HOT)
                            } else {
                                (Color32::from_rgb(244, 248, 255), TRIANGLE)
                            };
                            p.add(Shape::convex_polygon(
                                vec![
                                    at + Vec2::new(-6.0, -5.0),
                                    at + Vec2::new(6.0, -5.0),
                                    at + Vec2::new(0.0, 5.0),
                                ],
                                fill,
                                Stroke::new(1.2, line),
                            ));
                        }
                        if on {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                        }
                        if r.drag_started() {
                            changes.push(Change::Start);
                        }
                        if r.dragged() {
                            // The yellow line shows where the bar line is, to line it up with the
                            // other lines.
                            p.line_segment(
                                [Pos2::new(x, o.y), Pos2::new(x, o.y + lay.page_h())],
                                Stroke::new(1.5, YELLOW),
                            );
                            changes.push(Change::Boundary {
                                // Each bar's width, and the least that leaves room for its beats.
                                line: sys
                                    .bars
                                    .iter()
                                    .map(|b| (b.bar, b.w, b.head + 24.0 * lay.z))
                                    .collect(),
                                i,
                                dx: r.drag_delta().x,
                                mm: bar.mm_per_px,
                            });
                        }
                        r.on_hover_text("Drag to stretch or shrink this bar");
                    }
                }
                // After the line, as in Guitar Pro 8: the cross (normal widths again) level with
                // the ruler, and "+" over "-" below it.
                let any = sys
                    .bars
                    .iter()
                    .any(|b| design::bar_changed(&self.file.song, b.bar));
                let x0 = o.x + last.x + last.w + 4.0 + SIZE * 0.5;
                for (k, (what, tip, ok, dy)) in [
                    (
                        2u8,
                        "Give this line's bars their normal widths and beat places",
                        any,
                        0.0,
                    ),
                    (
                        1,
                        "Add a bar to this line",
                        design::can_add(&lines, si),
                        34.0,
                    ),
                    (
                        0,
                        "Take the last bar off this line",
                        design::can_remove(&lines, si),
                        34.0 + SIZE + 3.0,
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let c = Pos2::new(x0, mid + dy);
                    let r = ui.interact(
                        Rect::from_center_size(c, Vec2::splat(SIZE)),
                        egui::Id::new(("design-line", pane, si, k)),
                        Sense::click(),
                    );
                    let fill = if !ok {
                        BUTTON_OFF
                    } else if r.hovered() {
                        BUTTON_HOT
                    } else {
                        BUTTON
                    };
                    p.rect_filled(Rect::from_center_size(c, Vec2::splat(SIZE)), 4.0, fill);
                    mark(&p, c, Color32::WHITE, what);
                    if ok && r.clicked() {
                        changes.push(match what {
                            0 => Change::Remove(si),
                            1 => Change::Add(si),
                            _ => Change::Reset(si),
                        });
                    }
                    r.on_hover_text(tip);
                }
            }
        }
        if changes.is_empty() {
            return;
        }
        for c in changes {
            match c {
                Change::Start => self.snapshot(),
                Change::Boundary { line, i, dx, mm } => {
                    // Widths belong to a line as it is, so the lines are pinned as they are.
                    self.file.song.edit_layout(|song| {
                        if design::drag_boundary(song, &line, i, dx, mm) {
                            design::freeze(song, &lines);
                        }
                    });
                }
                Change::Beat {
                    bar,
                    ticks,
                    at,
                    span,
                    col,
                    dx,
                } => {
                    self.file.song.edit_layout(|song| {
                        design::drag_beat(song, bar, &ticks, &at, span, (col, dx))
                    });
                }
                Change::Add(si) => {
                    self.snapshot();
                    self.file
                        .song
                        .edit_layout(|song| design::add_bar(song, &lines, si));
                }
                Change::Remove(si) => {
                    self.snapshot();
                    self.file
                        .song
                        .edit_layout(|song| design::remove_bar(song, &lines, si));
                }
                Change::Reset(si) => {
                    self.snapshot();
                    self.file
                        .song
                        .edit_layout(|song| design::reset_spacing(song, &lines[si]));
                }
            }
        }
        ui.ctx().request_repaint();
    }
}
