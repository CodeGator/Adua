//! The track list with mixer and bar overview, the fretboard, and the score view.

use super::panels::BLUE;
use super::widgets::*;
use super::{App, InspectorTab};
use crate::fretboard::{self, FretAction};
use crate::model::{Instrument, Simile};
use crate::num;
use crate::score;
use crate::violin;
use egui::{
    Align2, Color32, FontFamily, FontId, Pos2, Rect, RichText, Sense, Stroke as PStroke, Ui,
    UiBuilder, Vec2,
};

const ROW_H: f32 = 25.0;
const HEAD_H: f32 = 24.0;
const LEFT_W: f32 = 468.0;
const CELL: f32 = 22.0;

/// What the track list asks for while it is drawn, done once it is.
struct TrackEvents {
    open_eq: Option<usize>,
    select: Option<(usize, Option<usize>)>,
    track_action: Option<(usize, u8)>,
    section_sel: Option<(usize, usize)>,
    changed: bool,
    master: f32,
}

impl App {
    /// A click on a line of the tablature: that string, or on a drum strip the note on that drum
    /// line (the cursor keeps its note where there is none).
    fn click_tab_row(&mut self, st: usize) {
        if !self.tr().drum_tab() {
            self.doc.cursor.string = st;
            self.doc.cursor.std = None;
            return;
        }
        let tr = self.tr();
        let found = self
            .notes_on_tab_row(st, self.cur_beat().notes.clone())
            .first()
            .map(|n| {
                (
                    n.string as usize,
                    crate::model::drum_staff_pos(tr.pitch(n)).0,
                )
            });
        if let Some((string, pos)) = found {
            self.doc.cursor.string = string;
            self.doc.cursor.std = Some(pos);
        }
    }

    /// The notes of a beat that a click on line `st` of the tablature means.
    fn notes_on_tab_row(
        &self,
        st: usize,
        notes: Vec<crate::model::Note>,
    ) -> Vec<crate::model::Note> {
        let tr = self.tr();
        if tr.drum_tab() {
            let line = crate::model::DRUM_TAB_LINES - 1 - st.min(crate::model::DRUM_TAB_LINES - 1);
            notes
                .into_iter()
                .filter(|n| usize::from(tr.drum_line(n)) == line)
                .collect()
        } else {
            notes
                .into_iter()
                .filter(|n| n.string as usize == st)
                .collect()
        }
    }

    pub(super) fn tracks_panel(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        let n = self.doc.song.tracks.len();
        let bars = self.doc.song.bar_count();
        let p = ui.painter().clone();
        let grey = Color32::from_gray(170);
        self.tracks_header(ui, &p, full, grey);
        let mut ev = TrackEvents {
            open_eq: None,
            select: None,
            track_action: None,
            section_sel: None,
            changed: false,
            master: self.play.master_volume,
        };
        self.tracks_left(ui, &p, full, n, &mut ev);
        if let Some(ti) = ev.open_eq {
            self.mixer.eq_track = if self.mixer.eq_track == Some(ti) {
                None
            } else {
                Some(ti)
            };
        }
        self.eq_window(ui.ctx());
        if (ev.master - self.play.master_volume).abs() > 1e-6 {
            self.play.master_volume = ev.master;
        }
        self.tracks_grid(ui, full, n, bars, &mut ev);
        self.tracks_apply(ev);
    }

    /// Does what the track list asked for.
    fn tracks_apply(&mut self, ev: TrackEvents) {
        if ev.changed {
            self.doc.dirty = true;
        }
        if let Some((ti, code)) = ev.track_action {
            self.doc.cursor.track = ti;
            self.clamp_cursor();
            match code {
                0 => self.open_add_track(false),
                1 => self.duplicate_track(),
                2 => self.move_track(-1),
                3 => self.move_track(1),
                4 => {
                    self.doc.song.tracks[ti].visible = !self.doc.song.tracks[ti].visible;
                    self.doc.dirty = true;
                }
                _ => self.remove_track(),
            }
        }
        if let Some((a, b)) = ev.section_sel {
            self.doc.cursor.sel_anchor = Some((a, 0));
            self.doc.cursor.bar = b;
            self.doc.cursor.beat = self.doc.song.tracks[self.doc.cursor.track].bars[b]
                .voice(self.doc.cursor.voice)
                .len()
                - 1;
            self.status = format!("Selected bars {}\u{2013}{}.", a + 1, b + 1);
        }
        if let Some((ti, b)) = ev.select {
            self.doc.cursor.track = ti;
            if let Some(b) = b {
                self.goto_bar(b);
            }
            self.clamp_cursor();
            // Choosing a track brings the bar being worked on into view.
            self.view.scroll_to_cursor = true;
            if self.inspector == InspectorTab::Song {
                self.inspector = InspectorTab::Track;
            }
        }
    }

    /// The bars of every track, with the section names under them.
    fn tracks_grid(
        &mut self,
        ui: &mut Ui,
        full: Rect,
        n: usize,
        bars: usize,
        ev: &mut TrackEvents,
    ) {
        // Bar grid with section names underneath (scrolls sideways).
        let grid_r = Rect::from_min_max(Pos2::new(full.left() + LEFT_W, full.top()), full.max);
        let mut child = ui.new_child(UiBuilder::new().max_rect(grid_r));
        egui::ScrollArea::horizontal()
            .id_salt("bargrid")
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                let total = Vec2::new(bars as f32 * CELL + 30.0, grid_r.height());
                let (r, resp) = ui.allocate_exact_size(total, Sense::click());
                let p = ui.painter();
                let head = Rect::from_min_size(r.min, Vec2::new(r.width(), HEAD_H));
                p.rect_filled(head, 0.0, Color32::from_rgb(46, 49, 57));
                // The bar number under the mouse: its number is boxed and its
                // column lights up in every track, as in Guitar Pro.
                let hover_bar = resp
                    .hover_pos()
                    .or(self
                        .demo
                        .bar_hover
                        .map(|b| Pos2::new(r.left() + (b as f32 + 0.5) * CELL, r.top() + 4.0)))
                    .filter(|pp| head.contains(*pp))
                    .map(|pp| {
                        num::whole::<usize>(((pp.x - r.left()) / CELL).max(0.0))
                            .min(bars.saturating_sub(1))
                    });
                if let Some(b) = hover_bar {
                    let hr = Rect::from_min_size(
                        Pos2::new(r.left() + b as f32 * CELL, r.top()),
                        Vec2::new(CELL, HEAD_H),
                    );
                    p.rect_filled(hr, 0.0, Color32::from_rgb(98, 106, 132));
                }
                for b in 0..bars {
                    let x = r.left() + b as f32 * CELL;
                    if b == 0 || (b + 1) % 4 == 0 || hover_bar == Some(b) {
                        p.text(
                            Pos2::new(x + 3.0, r.top() + 12.0),
                            Align2::LEFT_CENTER,
                            format!("{}", b + 1),
                            FontId::proportional(11.5),
                            Color32::from_gray(200),
                        );
                    }
                    if self.play.beat.map(|x| x.0) == Some(b)
                        || (!self.play.playing && b == self.doc.cursor.bar)
                    {
                        p.add(egui::Shape::convex_polygon(
                            vec![
                                Pos2::new(x + 6.0, r.top() + HEAD_H - 6.0),
                                Pos2::new(x + 16.0, r.top() + HEAD_H - 6.0),
                                Pos2::new(x + 11.0, r.top() + HEAD_H),
                            ],
                            BLUE,
                            PStroke::NONE,
                        ));
                    }
                }
                for ti in 0..n {
                    let t = &self.doc.song.tracks[ti];
                    let col = Color32::from_rgb(t.color[0], t.color[1], t.color[2]);
                    let y = r.top() + HEAD_H + ti as f32 * ROW_H;
                    for (b, bar) in t.bars.iter().enumerate().take(bars) {
                        let cr = Rect::from_min_size(
                            Pos2::new(r.left() + b as f32 * CELL + 1.0, y + 1.0),
                            Vec2::new(CELL - 2.0, ROW_H - 2.0),
                        );
                        // A bar repeating the one before has music too.
                        let filled = !bar.is_empty() || bar.simile != Simile::None;
                        p.rect_filled(
                            cr,
                            0.0,
                            if filled {
                                col
                            } else {
                                Color32::from_rgb(52, 55, 63)
                            },
                        );
                        if ti == self.doc.cursor.track && b == self.doc.cursor.bar {
                            p.rect_stroke(
                                cr,
                                0.0,
                                PStroke::new(2.0, Color32::from_rgb(20, 20, 24)),
                                egui::StrokeKind::Inside,
                            );
                        }
                        if self.play.beat.map(|x| x.0) == Some(b) {
                            p.rect_filled(cr, 0.0, Color32::from_white_alpha(70));
                        }
                        if hover_bar == Some(b) {
                            p.rect_filled(cr, 0.0, Color32::from_white_alpha(60));
                        }
                    }
                }
                // Section names under the grid.
                let my = r.top() + HEAD_H + (n + 1) as f32 * ROW_H;
                p.rect_filled(
                    Rect::from_min_max(Pos2::new(r.left(), my), Pos2::new(r.right(), my + 22.0)),
                    0.0,
                    Color32::from_rgb(28, 30, 35),
                );
                for (b, m) in self.doc.song.master.iter().enumerate() {
                    if let Some(name) = &m.marker {
                        let x = r.left() + b as f32 * CELL + 6.0;
                        flag_icon(
                            p,
                            Rect::from_min_size(Pos2::new(x, my + 5.0), Vec2::new(9.0, 12.0)),
                            Color32::from_gray(220),
                        );
                        p.text(
                            Pos2::new(x + 14.0, my + 11.0),
                            Align2::LEFT_CENTER,
                            name,
                            FontId::proportional(12.0),
                            Color32::from_gray(220),
                        );
                    }
                }
                // Section names: click jumps there, double-click selects the section.
                if (resp.double_clicked() || resp.clicked())
                    && let Some(pp) = resp.interact_pointer_pos()
                    && pp.y >= my
                    && pp.y <= my + 22.0
                {
                    let b =
                        num::whole::<usize>((pp.x - r.left()) / CELL).min(bars.saturating_sub(1));
                    let marks: Vec<usize> = self
                        .doc
                        .song
                        .master
                        .iter()
                        .enumerate()
                        .filter(|(_, m)| m.marker.is_some())
                        .map(|(i, _)| i)
                        .collect();
                    if let Some(&start) = marks.iter().rev().find(|&&m| m <= b) {
                        let end = marks
                            .iter()
                            .find(|&&m| m > start)
                            .map(|&m| m - 1)
                            .unwrap_or(bars - 1);
                        if resp.double_clicked() {
                            ev.section_sel = Some((start, end));
                        } else {
                            ev.select = Some((self.doc.cursor.track, Some(start)));
                        }
                    }
                }
                if resp.clicked()
                    && let Some(pp) = resp.interact_pointer_pos()
                {
                    let b = num::whole::<usize>((pp.x - r.left()) / CELL);
                    let row = ((pp.y - r.top() - HEAD_H) / ROW_H).floor();
                    if pp.y >= my {
                        return;
                    }
                    if row >= 0.0 && num::whole::<usize>(row) < n && b < bars {
                        ev.select = Some((num::whole::<usize>(row), Some(b)));
                    } else if b < bars {
                        ev.select = Some((self.doc.cursor.track, Some(b)));
                    }
                }
            });
    }

    /// One row for each track: eye, name, buttons, volume and pan.
    fn tracks_left(
        &mut self,
        ui: &mut Ui,
        p: &egui::Painter,
        full: Rect,
        n: usize,
        ev: &mut TrackEvents,
    ) {
        let multi = !self.single_track;
        // Left columns.
        for ti in 0..=n {
            let y = full.top() + HEAD_H + ti as f32 * ROW_H;
            let row = Rect::from_min_size(Pos2::new(full.left(), y), Vec2::new(LEFT_W, ROW_H));
            let is_master = ti == n;
            if !is_master && ti == self.doc.cursor.track {
                p.rect_filled(row, 0.0, Color32::from_rgb(56, 60, 70));
            }
            p.line_segment(
                [row.left_bottom(), Pos2::new(full.right(), row.bottom())],
                PStroke::new(1.0, Color32::from_rgb(28, 30, 35)),
            );
            let (vol, pan_opt) = if is_master {
                p.text(
                    row.min + Vec2::new(46.0, ROW_H * 0.5),
                    Align2::LEFT_CENTER,
                    "Master",
                    FontId::proportional(13.0),
                    Color32::from_gray(210),
                );
                (&mut ev.master, None)
            } else {
                let t = &mut self.doc.song.tracks[ti];
                // As in Guitar Pro: the track's colour as a thin chip at the
                // row's edge, and a light picture of the instrument.
                let col = Color32::from_rgb(t.color[0], t.color[1], t.color[2]);
                p.rect_filled(
                    Rect::from_min_size(row.min + Vec2::new(0.0, 1.0), Vec2::new(4.0, ROW_H - 2.0)),
                    0.0,
                    col,
                );
                super::trackicons::draw(
                    p,
                    Rect::from_center_size(
                        row.min + Vec2::new(17.0, ROW_H * 0.5),
                        Vec2::new(14.0, 17.0),
                    ),
                    Color32::from_gray(222),
                    super::trackicons::icon_of(t),
                );
                let name_r =
                    Rect::from_min_size(row.min + Vec2::new(28.0, 0.0), Vec2::new(150.0, ROW_H));
                let nr = ui.interact(name_r, ui.id().with(("trk", ti)), Sense::click());
                let label = format!("{}. {}", ti + 1, t.name);
                let tc = if ti == self.doc.cursor.track {
                    Color32::WHITE
                } else {
                    Color32::from_gray(205)
                };
                let gal = p.layout_no_wrap(label, FontId::proportional(13.0), tc);
                p.with_clip_rect(name_r).galley(
                    Pos2::new(name_r.left() + 6.0, name_r.center().y - gal.size().y * 0.5),
                    gal,
                    tc,
                );
                if nr.clicked() {
                    ev.select = Some((ti, None));
                }
                nr.context_menu(|ui| {
                    for (code, lab) in [
                        (0u8, "Add a track..."),
                        (1, "Duplicate"),
                        (2, "Move up"),
                        (3, "Move down"),
                        (4, "Show / hide in the score"),
                        (5, "Remove"),
                    ] {
                        if ui.button(lab).clicked() {
                            ev.track_action = Some((ti, code));
                            ui.close();
                        }
                    }
                });
                // Eye, mute, solo.
                // The eyes choose the tracks shown in multitrack mode; in single-track mode they're greyed.
                let er = Rect::from_center_size(
                    row.min + Vec2::new(196.0, ROW_H * 0.5),
                    Vec2::splat(20.0),
                );
                if multi {
                    if ui
                        .interact(er, ui.id().with(("eye", ti)), Sense::click())
                        .on_hover_text("Show this track in the score")
                        .clicked()
                    {
                        t.visible = !t.visible;
                        ev.changed = true;
                    }
                } else {
                    ui.interact(er, ui.id().with(("eye", ti)), Sense::hover())
                        .on_hover_text(
                            "Turn on multitrack (the button above) to choose which tracks to show",
                        );
                }
                let eye_col = if !multi {
                    Color32::from_gray(70)
                } else if t.visible {
                    Color32::from_gray(225)
                } else {
                    Color32::from_gray(90)
                };
                eye_icon(p, er.shrink(3.0), eye_col, t.visible);
                let mr = Rect::from_center_size(
                    row.min + Vec2::new(220.0, ROW_H * 0.5),
                    Vec2::splat(20.0),
                );
                if ui
                    .interact(mr, ui.id().with(("mute", ti)), Sense::click())
                    .on_hover_text("Mute")
                    .clicked()
                {
                    t.mute = !t.mute;
                    ev.changed = true;
                }
                if t.mute {
                    p.rect_filled(mr, 3.0, Color32::from_rgb(200, 70, 70));
                }
                speaker_icon(
                    p,
                    mr.shrink(3.0),
                    if t.mute {
                        Color32::WHITE
                    } else {
                        Color32::from_gray(130)
                    },
                );
                let sr = Rect::from_center_size(
                    row.min + Vec2::new(244.0, ROW_H * 0.5),
                    Vec2::splat(20.0),
                );
                if ui
                    .interact(sr, ui.id().with(("solo", ti)), Sense::click())
                    .on_hover_text("Solo")
                    .clicked()
                {
                    t.solo = !t.solo;
                    ev.changed = true;
                }
                if t.solo {
                    p.rect_filled(sr, 3.0, Color32::from_rgb(220, 180, 50));
                }
                headphones_icon(
                    p,
                    sr.shrink(3.0),
                    if t.solo {
                        Color32::BLACK
                    } else {
                        Color32::from_gray(130)
                    },
                );
                // A MIDI device's sound can't be equalized.
                if !t.plays_midi {
                    // Equalizer button: lit while the track's EQ is not flat.
                    let er = Rect::from_center_size(
                        row.min + Vec2::new(446.0, ROW_H * 0.5),
                        Vec2::new(26.0, 16.0),
                    );
                    let eq_on = t.equalizer.on;
                    let eresp = ui
                        .interact(er, ui.id().with(("eq", ti)), Sense::click())
                        .on_hover_text(if eq_on {
                            let g = t.equalizer.gains_db();
                            format!(
                                "Equalizer on: {:+.1} / {:+.1} / {:+.1} / {:+.1} / {:+.1} dB",
                                g[0], g[1], g[2], g[3], g[4]
                            )
                        } else {
                            "Equalizer (off)".into()
                        });
                    if eresp.clicked() {
                        ev.open_eq = Some(ti);
                    }
                    p.rect_filled(
                        er,
                        3.0,
                        if eq_on {
                            BLUE
                        } else if eresp.hovered() {
                            Color32::from_gray(80)
                        } else {
                            Color32::from_rgb(36, 38, 44)
                        },
                    );
                    p.text(
                        er.center(),
                        Align2::CENTER_CENTER,
                        "EQ",
                        FontId::proportional(10.5),
                        if eq_on {
                            Color32::WHITE
                        } else {
                            Color32::from_gray(150)
                        },
                    );
                }
                (&mut t.volume, Some(&mut t.pan))
            };
            // Volume bar.
            let vr = Rect::from_min_size(
                row.min + Vec2::new(262.0, ROW_H * 0.5 - 4.0),
                Vec2::new(112.0, 8.0),
            );
            let vresp = ui
                .interact(
                    vr.expand2(Vec2::new(4.0, 6.0)),
                    ui.id().with(("vol", ti)),
                    Sense::click_and_drag(),
                )
                .on_hover_text(format!("Volume {}%", (*vol * 100.0).round()));
            if (vresp.dragged() || vresp.clicked())
                && let Some(pp) = vresp.interact_pointer_pos()
            {
                *vol = ((pp.x - vr.left()) / vr.width()).clamp(0.0, 1.0);
                ev.changed = true;
            }
            let frac = *vol;
            p.rect_filled(vr, 2.0, Color32::from_rgb(24, 26, 30));
            p.rect_filled(
                Rect::from_min_size(
                    vr.min,
                    Vec2::new(vr.width() * frac.clamp(0.0, 1.0), vr.height()),
                ),
                2.0,
                Color32::from_gray(150),
            );
            let hx = vr.left() + vr.width() * frac.clamp(0.0, 1.0);
            p.rect_filled(
                Rect::from_center_size(Pos2::new(hx, vr.center().y), Vec2::new(5.0, 16.0)),
                1.0,
                Color32::from_gray(225),
            );
            // Pan knob.
            let kc = row.min + Vec2::new(405.0, ROW_H * 0.5);
            let kr = Rect::from_center_size(kc, Vec2::splat(18.0));
            let value = pan_opt.as_ref().map(|v| **v).unwrap_or(0.0);
            if let Some(pan) = pan_opt {
                let kresp = ui
                    .interact(kr, ui.id().with(("pan", ti)), Sense::click_and_drag())
                    .on_hover_text("Pan: drag left or right, double-click to centre");
                if kresp.dragged() {
                    *pan = (*pan + kresp.drag_delta().x / 60.0 - kresp.drag_delta().y / 60.0)
                        .clamp(-1.0, 1.0);
                    ev.changed = true;
                }
                if kresp.double_clicked() {
                    *pan = 0.0;
                    ev.changed = true;
                }
            }
            knob(p, kc, 8.0, value);
            if is_master {
                // Focus / Unfocus: the selected track against the others (not saved).
                let fc = row.min + Vec2::new(232.0, ROW_H * 0.5);
                let fr = Rect::from_center_size(fc, Vec2::splat(18.0));
                let name = self
                    .doc
                    .song
                    .tracks
                    .get(self.doc.cursor.track)
                    .map(|t| t.name.as_str())
                    .unwrap_or("");
                let fresp = ui
                    .interact(fr, ui.id().with("focus"), Sense::click_and_drag())
                    .on_hover_text(format!(
                        "Focus: {:+.0}%
Right brings the selected track ({name}) forward by                          turning the others down; left pushes it back. Double-click to reset.",
                        self.mixer.focus * 100.0
                    ));
                if fresp.dragged() {
                    let d = fresp.drag_delta();
                    self.mixer.focus =
                        (self.mixer.focus + d.x / 60.0 - d.y / 60.0).clamp(-1.0, 1.0);
                }
                if fresp.double_clicked() {
                    self.mixer.focus = 0.0;
                }
                if self.mixer.focus.abs() > 0.005 {
                    p.circle_stroke(fc, 10.5, PStroke::new(1.5, BLUE));
                }
                knob(p, fc, 8.0, self.mixer.focus);
            }
        }
    }

    /// The title row of the track list: add, move, multitrack, mute and solo.
    fn tracks_header(&mut self, ui: &mut Ui, p: &egui::Painter, full: Rect, grey: Color32) {
        // Header.
        let head = Rect::from_min_size(full.min, Vec2::new(full.width(), HEAD_H));
        p.rect_filled(head, 0.0, Color32::from_rgb(46, 49, 57));
        let plus = Rect::from_min_size(head.min + Vec2::new(4.0, 2.0), Vec2::new(20.0, 20.0));
        let pr = ui
            .interact(plus, ui.id().with("addtrack"), Sense::click())
            .on_hover_text("Add a track");
        p.text(
            plus.center(),
            Align2::CENTER_CENTER,
            "+",
            FontId::proportional(18.0),
            Color32::WHITE,
        );
        if pr.clicked() {
            self.open_add_track(false);
        }
        p.text(
            head.min + Vec2::new(30.0, 12.0),
            Align2::LEFT_CENTER,
            "Tracks",
            FontId::new(12.5, FontFamily::Name("bold".into())),
            Color32::from_gray(225),
        );
        // Move the selected track up or down.
        for (k, lab, tip) in [
            (-1i32, "\u{25B2}", "Move the track up"),
            (1, "\u{25BC}", "Move the track down"),
        ] {
            let r = Rect::from_center_size(
                head.min + Vec2::new(if k < 0 { 96.0 } else { 116.0 }, 12.0),
                Vec2::splat(18.0),
            );
            let resp = ui
                .interact(r, ui.id().with(("mvtr", k)), Sense::click())
                .on_hover_text(tip);
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                lab,
                FontId::proportional(10.0),
                if resp.hovered() {
                    Color32::WHITE
                } else {
                    Color32::from_gray(160)
                },
            );
            if resp.clicked() {
                self.move_track(k);
            }
        }
        // Multitrack button above the eye column: all tracks, or only the selected one.
        let mt = Rect::from_center_size(head.min + Vec2::new(196.0, 12.0), Vec2::new(22.0, 20.0));
        let mt_resp = ui
            .interact(mt, ui.id().with("multitrack"), Sense::click())
            .on_hover_text(if self.single_track {
                super::shortcuts::tip(
                    "Multitrack is off: only the selected track is shown",
                    super::shortcuts::Act::Multitrack,
                )
            } else {
                super::shortcuts::tip(
                    "Multitrack is on: all tracks with an open eye are shown",
                    super::shortcuts::Act::Multitrack,
                )
            });
        let multi = !self.single_track;
        if multi {
            p.rect_filled(mt, 3.0, BLUE);
        } else if mt_resp.hovered() {
            p.rect_filled(mt, 3.0, Color32::from_gray(80));
        }
        multitrack_icon(
            p,
            mt.shrink2(Vec2::new(4.0, 3.0)),
            if multi { Color32::WHITE } else { grey },
        );
        if mt_resp.clicked() {
            self.single_track = !self.single_track;
            self.status = if self.single_track {
                "Single track: only the selected track is shown.".into()
            } else {
                "Multitrack: every track with an open eye is shown.".into()
            };
        }
        // The mute and solo buttons at the top: lit while any track is muted
        // (or soloed); a click clears it for every track, as in Guitar Pro.
        let any_mute = self.doc.song.tracks.iter().any(|t| t.mute);
        let any_solo = self.doc.song.tracks.iter().any(|t| t.solo);
        let hm = Rect::from_center_size(head.min + Vec2::new(220.0, 12.0), Vec2::splat(20.0));
        let hm_resp = ui
            .interact(hm, ui.id().with("mute-all"), Sense::click())
            .on_hover_text(if any_mute {
                "Unmute all tracks"
            } else {
                "No track is muted"
            });
        if any_mute {
            p.rect_filled(hm, 3.0, Color32::from_rgb(200, 70, 70));
        } else if hm_resp.hovered() {
            p.rect_filled(hm, 3.0, Color32::from_gray(80));
        }
        speaker_icon(
            p,
            hm.shrink(3.0),
            if any_mute { Color32::WHITE } else { grey },
        );
        if hm_resp.clicked() && any_mute {
            for t in &mut self.doc.song.tracks {
                t.mute = false;
            }
            self.doc.dirty = true;
            self.status = "Every track unmuted.".into();
        }
        let hs = Rect::from_center_size(head.min + Vec2::new(244.0, 12.0), Vec2::splat(20.0));
        let hs_resp = ui
            .interact(hs, ui.id().with("solo-all"), Sense::click())
            .on_hover_text(if any_solo {
                "Turn solo off for all tracks"
            } else {
                "No track is soloed"
            });
        if any_solo {
            p.rect_filled(hs, 3.0, Color32::from_rgb(220, 180, 50));
        } else if hs_resp.hovered() {
            p.rect_filled(hs, 3.0, Color32::from_gray(80));
        }
        headphones_icon(
            p,
            hs.shrink(3.0),
            if any_solo { Color32::BLACK } else { grey },
        );
        if hs_resp.clicked() && any_solo {
            for t in &mut self.doc.song.tracks {
                t.solo = false;
            }
            self.doc.dirty = true;
            self.status = "Solo turned off for every track.".into();
        }
        p.text(
            head.min + Vec2::new(318.0, 12.0),
            Align2::CENTER_CENTER,
            "Vol.",
            FontId::proportional(11.5),
            grey,
        );
        p.text(
            head.min + Vec2::new(405.0, 12.0),
            Align2::CENTER_CENTER,
            "Pan.",
            FontId::proportional(11.5),
            grey,
        );
        p.text(
            head.min + Vec2::new(446.0, 12.0),
            Align2::CENTER_CENTER,
            "EQ",
            FontId::proportional(11.5),
            grey,
        );
    }

    pub(super) fn has_track_of(&self, instrument: Instrument) -> bool {
        self.doc
            .song
            .tracks
            .iter()
            .any(|t| t.instrument == instrument)
    }

    /// The bass, mandolin and banjo views: the neck of the `instrument` track being edited.
    pub(super) fn instrument_neck_panel(
        &mut self,
        ui: &mut Ui,
        instrument: Instrument,
        sounding: &[(usize, u8, u8)],
    ) {
        if self.tr().instrument == instrument {
            if instrument == Instrument::Violin {
                self.violin_panel(ui);
            } else {
                self.fretboard_panel(ui, sounding);
            }
            return;
        }
        let kind = match instrument {
            Instrument::Bass => "bass".to_string(),
            _ => instrument.name().to_lowercase(),
        };
        let first = self
            .doc
            .song
            .tracks
            .iter()
            .position(|t| t.instrument == instrument);
        let text = match first {
            Some(_) => format!("{} is not a {kind} track.", self.tr().name),
            None => {
                format!("This song has no {kind} track. Add one with Track \u{25B8} Add Track.")
            }
        };
        ui.add_space(30.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(text).color(Color32::from_gray(170)));
            if let Some(t) = first {
                ui.add_space(6.0);
                if ui.button(format!("Go to the {kind} track")).clicked() {
                    self.doc.cursor.track = t;
                    self.clamp_cursor();
                }
            }
        });
    }

    /// The violin view's neck for the violin track being edited: the beat at the cursor, or
    /// the one playing, with its suggested fingering.
    fn violin_panel(&mut self, ui: &mut Ui) {
        let tr = &self.doc.song.tracks[self.doc.cursor.track];
        let voice = self.doc.cursor.voice;
        let now = match self.play.beat {
            Some(at) if self.play.playing => at,
            _ => (self.doc.cursor.bar, self.doc.cursor.beat),
        };
        // The whole line is fingered, so that the hand's place allows for what comes next.
        let mut line = vec![];
        let mut here = 0;
        for (b, bar) in tr.bars.iter().enumerate() {
            for (j, beat) in bar.voice(voice).iter().enumerate() {
                if (b, j) == now {
                    here = line.len();
                }
                let wanted = beat.notes.iter().map(|n| violin::Wanted {
                    pitch: tr.pitch(n),
                    // The score counts the thumb as 1.
                    finger: (2..=5)
                        .contains(&n.fx.lh_finger)
                        .then(|| n.fx.lh_finger - 1),
                });
                line.push(wanted.collect::<Vec<_>>());
            }
        }
        let mut marks = vec![];
        if let Some((root, iv)) = self.tools.chord_scales.overlay_pattern() {
            for (string, open) in (0u8..).zip(violin::OPEN) {
                for place in 0..=19u8 {
                    let rel = ((open + place) % 12 + 12 - root) % 12;
                    if iv.contains(&rel) {
                        let color = if rel == 0 {
                            Color32::from_rgb(200, 120, 60)
                        } else {
                            Color32::from_rgb(80, 96, 120)
                        };
                        marks.push(violin::Mark {
                            string,
                            place,
                            finger: None,
                            color,
                        });
                    }
                }
            }
        }
        let placed = violin::place(&line)
            .into_iter()
            .nth(here)
            .unwrap_or_default();
        let color = if self.play.playing {
            Color32::from_rgb(240, 130, 20)
        } else {
            BLUE
        };
        marks.extend(placed.stops.iter().flatten().map(|s| violin::Mark {
            string: s.string,
            place: s.place,
            finger: Some(s.finger),
            color,
        }));
        let missing = placed.stops.iter().any(|s| s.is_none());
        let caption = match (placed.stops.is_empty(), missing) {
            (true, _) => "Suggested fingering".to_string(),
            (false, true) => "A note here can't be played on the violin".to_string(),
            (false, false) => format!(
                "{} \u{b7} suggested fingering",
                violin::position_name(placed.position)
            ),
        };
        // The pitch on each string, for what a click there replaces or takes off.
        let on: Vec<(u8, u8)> = line
            .get(here)
            .into_iter()
            .flatten()
            .zip(&placed.stops)
            .filter_map(|(n, s)| s.map(|s| (s.string, n.pitch)))
            .collect();
        let corner = ui.cursor().min;
        let clicked = violin::neck(ui, &marks, &caption, &self.prefs.violin_lines);
        self.violin_gear(
            ui,
            Rect::from_min_size(corner + Vec2::new(8.0, 3.0), Vec2::new(30.0, 22.0)),
        );
        let Some((string, pitch)) = clicked else {
            return;
        };
        if self.play.playing {
            return;
        }
        // A click takes off the note clicked, or else puts one there, in place of any on
        // that string.
        let old = on.iter().find(|o| o.0 == string).map(|o| o.1);
        let there = self
            .cur_beat()
            .notes
            .iter()
            .any(|n| self.tr().pitch(n) == pitch);
        let gone = if there { Some(pitch) } else { old };
        if let Some(gone) = gone {
            self.remove_pitch(gone);
        }
        if !there {
            self.place_pitch(i32::from(pitch));
        }
    }

    /// The violin view's gear button and the settings of its lines.
    fn violin_gear(&mut self, ui: &mut Ui, r: Rect) {
        let resp = ui
            .interact(r, ui.id().with("violin-gear"), Sense::click())
            .on_hover_text("Finger lines");
        ui.painter().rect_filled(
            r,
            4.0,
            Color32::from_gray(if resp.hovered() { 96 } else { 70 }),
        );
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            "\u{2699}",
            FontId::proportional(17.0),
            Color32::WHITE,
        );
        let mut v = self.prefs.violin_lines.clone();
        egui::Popup::menu(&resp)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.checkbox(&mut v.show, "Show finger lines");
                ui.add_enabled_ui(v.show, |ui| {
                    ui.add(egui::Slider::new(&mut v.width, 1..=10).text("Width"));
                    ui.add(
                        egui::Slider::new(&mut v.transparency, 0..=90)
                            .suffix("%")
                            .text("Transparency"),
                    );
                    ui.horizontal(|ui| {
                        for (name, color) in violin::LINE_COLORS {
                            ui.radio_value(&mut v.color, color, name);
                        }
                    });
                    ui.separator();
                    ui.label(RichText::new("Lines at").strong());
                    for (place, name) in violin::PLACES {
                        let mut on = v.marks(place);
                        if ui.checkbox(&mut on, name).changed() {
                            v.set(place, on);
                        }
                    }
                });
                if ui.button("Reset").clicked() {
                    v = violin::Lines::default();
                }
            });
        if v != self.prefs.violin_lines {
            self.prefs.violin_lines = v;
            self.prefs.save();
        }
    }

    pub(super) fn fretboard_panel(&mut self, ui: &mut Ui, sounding: &[(usize, u8, u8)]) {
        let tr = self.doc.song.tracks[self.doc.cursor.track].clone();
        if !tr.has_strings() {
            let view = if self.on_drum_track() {
                "Drum Staff"
            } else {
                "Keyboard"
            };
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{} has no strings. Use the {view} view ({}) to enter notes.",
                        tr.name,
                        super::shortcuts::sc(super::shortcuts::Act::KeyboardView)
                    ))
                    .color(Color32::from_gray(170)),
                );
            });
            return;
        }
        let mut marks: Vec<(u8, u8, Color32)> = vec![];
        if let Some((root, iv)) = self.tools.chord_scales.overlay_pattern() {
            for s in 0..tr.strings() {
                for f in 0..=tr.frets.min(24) {
                    let pc = ((tr.tuning[s] as u32 + f as u32 + tr.capo_at(s) as u32) % 12) as u8;
                    let rel = (pc + 12 - root) % 12;
                    if iv.contains(&rel) {
                        let col = if rel == 0 {
                            Color32::from_rgb(200, 120, 60)
                        } else {
                            Color32::from_rgb(80, 96, 120)
                        };
                        marks.push((num::fit::<u8>(s), f, col));
                    }
                }
            }
        }
        if self.play.playing {
            let col = Color32::from_rgb(240, 130, 20);
            for &(t, s, f) in sounding {
                if t == self.doc.cursor.track {
                    marks.push((s, f, col));
                }
            }
        } else {
            for n in &self.cur_beat().notes {
                let col = if n.string as usize == self.doc.cursor.string {
                    BLUE
                } else {
                    Color32::from_rgb(tr.color[0], tr.color[1], tr.color[2])
                };
                marks.push((n.string, n.fret, col));
            }
        }
        if let FretAction::Toggle(s, f) =
            fretboard::fretboard(ui, &tr, &marks, self.doc.cursor.string)
        {
            self.doc.cursor.string = s as usize;
            let exists = self
                .cur_beat()
                .note_on(s)
                .map(|n| n.fret == f)
                .unwrap_or(false);
            if exists {
                self.edit(|so, t, b, j, _| {
                    so.tracks[t].bars[b].beats[j]
                        .notes
                        .retain(|n| n.string != s)
                });
            } else {
                self.set_fret(s as usize, f);
            }
        }
    }

    pub(super) fn score(&mut self, ui: &mut Ui) {
        let shown = self.shown_tracks();
        let avail = ui.available_size();
        // Ctrl + mouse wheel zooms.
        if ui.rect_contains_pointer(ui.max_rect()) {
            let zd = ui.input(|i| i.zoom_delta());
            if (zd - 1.0).abs() > 0.001 {
                self.set_zoom(self.view.zoom * zd);
            }
        }
        let split = self.prefs.split_score && matches!(self.view.mode, 0 | 3);
        // A fitted zoom follows the view's size (with the split view, the upper view's).
        if let Some(fit) = self.view.zoom_fit {
            let view = Vec2::new(
                avail.x,
                if split {
                    avail.y * self.view.split_frac
                } else {
                    avail.y
                },
            );
            self.view.zoom = super::zoom::fit_zoom(fit, &self.doc.song.style, view);
        }
        let screen_w = match self.view.mode {
            3 => Some((avail.x - 2.0 * score::PAGE_GAP - 16.0).max(300.0)),
            4 => Some(1.0e6),
            _ => None,
        };
        let mut lay = score::layout_ex(
            &self.doc.song,
            &shown,
            self.doc.cursor.track,
            self.view.zoom,
            self.notation,
            screen_w,
            self.view.mode == 4,
        );
        lay.cols = match self.view.mode {
            1 => lay.pages,
            2 => num::whole::<usize>(
                ((avail.x - score::PAGE_GAP) / (lay.page_w() + score::PAGE_GAP)).floor(),
            )
            .max(1)
            .min(lay.pages),
            _ => 1,
        };
        // Split view: two views of the same score, one above the other, with a bar between them
        // to drag. Only in the layouts that scroll down, where both views have the same width and
        // so the same layout.
        if !split {
            self.score_pane(ui, &lay, 0, true);
            return;
        }
        const MIN_PANE: f32 = 80.0;
        const BAR_H: f32 = 8.0;
        let full = ui.available_rect_before_wrap();
        let usable = (full.height() - BAR_H).max(2.0 * MIN_PANE);
        let top_h = (usable * self.view.split_frac).clamp(MIN_PANE, usable - MIN_PANE);
        let top = Rect::from_min_size(full.min, Vec2::new(full.width(), top_h));
        let bar = Rect::from_min_size(
            Pos2::new(full.left(), top.bottom()),
            Vec2::new(full.width(), BAR_H),
        );
        let bottom = Rect::from_min_max(Pos2::new(full.left(), bar.bottom()), full.max);
        let grab = ui.interact(bar, egui::Id::new("score-split"), Sense::drag());
        if grab.dragged() {
            self.view.split_frac = ((top_h + grab.drag_delta().y) / usable).clamp(0.1, 0.9);
        }
        let hot = grab.hovered() || grab.dragged();
        if hot {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }
        ui.painter()
            .rect_filled(bar, 0.0, Color32::from_gray(if hot { 120 } else { 70 }));
        ui.painter().line_segment(
            [
                Pos2::new(bar.center().x - 16.0, bar.center().y),
                Pos2::new(bar.center().x + 16.0, bar.center().y),
            ],
            egui::Stroke::new(2.0, Color32::from_gray(if hot { 220 } else { 150 })),
        );
        let active = self.view.score_active.min(1);
        for (i, area) in [top, bottom].into_iter().enumerate() {
            let mut pane = ui.new_child(egui::UiBuilder::new().max_rect(area));
            pane.set_clip_rect(area.intersect(ui.clip_rect()));
            self.score_pane(&mut pane, &lay, i, active == i);
        }
        ui.allocate_rect(full, Sense::hover());
    }

    /// One scrolling view of the score. With the split view on there are two, each with its own
    /// scroll position; the one last clicked (`active`) is the one that follows the cursor and
    /// playback.
    fn score_pane(&mut self, ui: &mut Ui, lay: &score::Layout, pane: usize, active: bool) {
        let avail = ui.available_size();
        egui::ScrollArea::both()
            .id_salt(("score", pane))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let total = Vec2::new(lay.total_w().max(avail.x), lay.total_h());
                let (rect, resp) = ui.allocate_exact_size(total, Sense::click_and_drag());
                if resp.clicked() || resp.drag_started() || resp.secondary_clicked() {
                    self.view.score_active = pane;
                }
                let left =
                    rect.left() + ((rect.width() - lay.total_w()) * 0.5).max(0.0) + score::PAGE_GAP;
                let painter = ui.painter().clone();
                let clip = ui.clip_rect();
                let unreached = if self.prefs.err_unreachable {
                    self.doc.song.unreached_bars()
                } else {
                    vec![]
                };
                let dc = score::DrawCtx {
                    song: &self.doc.song,
                    ti: self.doc.cursor.track,
                    cursor: (
                        self.doc.cursor.bar,
                        self.doc.cursor.beat,
                        self.doc.cursor.string,
                    ),
                    selection: self.selection(),
                    play_tick: if self.play.playing {
                        self.play.tick
                    } else {
                        None
                    },
                    music_font: self.music_font,
                    show_cursor: !self.play.playing,
                    voice: self.doc.cursor.voice,
                    cursor_std: self.doc.cursor.std,
                    ring_playback: self.tools.audio_notes.is_some(),
                    printing: false,
                    transparent: false,
                    play_cursor: self.prefs.play_cursor,
                    play_bar: self.prefs.highlight_played_bar,
                    play_note: self.prefs.play_note,
                    play_color: {
                        let [r, g, b] = self.prefs.play_color;
                        Color32::from_rgb(r, g, b)
                    },
                    bar_errors: self.prefs.error_bits(),
                    unreached: &unreached,
                };
                for page in 0..lay.pages {
                    let o = lay.page_origin(page, left, rect.top());
                    let pr = Rect::from_min_size(o, Vec2::new(lay.page_w(), lay.page_h()));
                    if pr.intersects(clip) {
                        score::draw_page(&painter, lay, &dc, page, o);
                        crate::markup::Markup::paint_page(
                            &painter,
                            self.doc.markup.visible(),
                            page,
                            o,
                            lay.z,
                        );
                    }
                }
                if self.view.design {
                    self.design_overlay(ui, lay, left, rect.top(), pane);
                }
                // Which page and beat is under a screen point.
                let locate = |pp: Pos2| -> Option<(usize, Pos2)> {
                    (0..lay.pages).find_map(|page| {
                        let o = lay.page_origin(page, left, rect.top());
                        let pr = Rect::from_min_size(o, Vec2::new(lay.page_w(), lay.page_h()));
                        pr.contains(pp).then(|| (page, (pp - o).to_pos2()))
                    })
                };
                // With a markup tool in hand the mouse draws (or erases) instead of selecting.
                let inking = self.doc.markup.drawing();
                if inking {
                    let z = lay.z;
                    let on_page = |pp: Option<Pos2>| {
                        pp.and_then(&locate)
                            .map(|(page, rel)| (page, [rel.x / z, rel.y / z]))
                    };
                    if resp.hovered()
                        && let Some(at) = ui.input(|i| i.pointer.hover_pos())
                    {
                        super::markupui::draw_tool_cursor(ui.ctx(), &self.doc.markup, at);
                    }
                    if resp.drag_started() {
                        let from = ui.input(|i| i.pointer.press_origin());
                        self.ink_to(on_page(from));
                    }
                    if resp.dragged() {
                        self.ink_to(on_page(resp.interact_pointer_pos()));
                    }
                    if resp.clicked() {
                        self.ink_to(on_page(resp.interact_pointer_pos()));
                    }
                    if !ui.input(|i| i.pointer.primary_down()) {
                        self.doc.markup.lift();
                    }
                }
                // Drag across the score to select beats of one track.
                if !inking && resp.drag_started() {
                    if let Some(pp) = resp.interact_pointer_pos()
                        && let Some((page, rel)) = locate(pp)
                        && let Some((ti, b, j, _)) =
                            score::hit_test(lay, &self.doc.song, self.doc.cursor.voice, page, rel)
                    {
                        self.doc.cursor.track = ti;
                        self.doc.cursor.bar = b;
                        self.doc.cursor.beat = j;
                        self.clamp_cursor();
                        self.doc.cursor.sel_anchor =
                            Some((self.doc.cursor.bar, self.doc.cursor.beat));
                    }
                } else if !inking
                    && resp.dragged()
                    && let Some(pp) = resp.interact_pointer_pos()
                    && let Some((page, rel)) = locate(pp)
                    && let Some((ti, b, j, _)) =
                        score::hit_test(lay, &self.doc.song, self.doc.cursor.voice, page, rel)
                    && ti == self.doc.cursor.track
                {
                    self.doc.cursor.bar = b;
                    self.doc.cursor.beat = j;
                    self.clamp_cursor();
                }
                if !inking
                    && resp.clicked()
                    && let Some(pp) = resp.interact_pointer_pos()
                    && let Some((page, rel)) = locate(pp)
                {
                    if let Some((ti, b, j, s)) =
                        score::hit_test(lay, &self.doc.song, self.doc.cursor.voice, page, rel)
                    {
                        let shift = ui.input(|i| i.modifiers.shift);
                        if shift && ti == self.doc.cursor.track {
                            if self.doc.cursor.sel_anchor.is_none() {
                                self.doc.cursor.sel_anchor =
                                    Some((self.doc.cursor.bar, self.doc.cursor.beat));
                            }
                        } else {
                            self.doc.cursor.sel_anchor = None;
                        }
                        let was_playing = self.play.playing;
                        if was_playing {
                            // A click while playing sets a new starting point.
                            self.stop();
                        }
                        self.doc.cursor.track = ti;
                        self.doc.cursor.bar = b;
                        self.doc.cursor.beat = j;
                        match s {
                            Some(score::Hit::Tab(st)) => self.click_tab_row(st),
                            Some(score::Hit::Std(pos)) => self.doc.cursor.std = Some(pos),
                            _ => {}
                        }
                        self.clamp_cursor();
                        self.last_digit = None;
                        // Clicking a note plays it: the note on the clicked string of the
                        // tablature, or the beat's notes when the staff is clicked.
                        if !was_playing {
                            let notes = self.cur_beat().notes.clone();
                            let heard: Vec<crate::model::Note> = match s {
                                Some(score::Hit::Tab(st)) => self.notes_on_tab_row(st, notes),
                                Some(score::Hit::Std(_)) => notes,
                                _ => vec![],
                            };
                            for n in heard.iter().filter(|n| !n.tie) {
                                self.preview(n);
                            }
                        }
                        if was_playing {
                            self.play();
                        }
                        match s {
                            Some(score::Hit::Tempo) => self.open_automations(b),
                            Some(score::Hit::Head(part)) => {
                                if part == 0 {
                                    self.open_popup(super::popups::Popup::Clef);
                                } else if part == 1 {
                                    self.open_popup(super::popups::Popup::KeySig);
                                } else if part == 2 {
                                    self.open_popup(super::popups::Popup::TimeSig);
                                }
                            }
                            Some(score::Hit::Above(zone)) => {
                                let beat = self.cur_beat().clone();
                                if zone == 0
                                    && self.doc.song.master[self.doc.cursor.bar].marker.is_some()
                                {
                                    self.open_popup(super::popups::Popup::Section);
                                } else if beat.chord.is_some() {
                                    self.open_chord_tool();
                                } else if beat.text.is_some() {
                                    self.open_popup(super::popups::Popup::Text);
                                }
                            }
                            _ => {}
                        }
                    } else if let Some(zone) = score::header_zone(lay, page, rel) {
                        // Clicking the title, tunings or tempo opens their settings.
                        self.show_panel(super::dock::Pane::Inspector);
                        if zone == 2 {
                            // The tempo marking at the top of the score.
                            self.open_automations(0);
                        } else {
                            self.inspector = if zone == 1 {
                                InspectorTab::Track
                            } else {
                                InspectorTab::Song
                            };
                        }
                    }
                }
                if !inking
                    && resp.secondary_clicked()
                    && let Some(pp) = resp.interact_pointer_pos()
                    && let Some((page, rel)) = locate(pp)
                    && let Some((ti, b, j, s)) =
                        score::hit_test(lay, &self.doc.song, self.doc.cursor.voice, page, rel)
                {
                    let inside = ti == self.doc.cursor.track
                        && self
                            .selection()
                            .map(|(a, z)| (b, j) >= a && (b, j) <= z)
                            .unwrap_or(false);
                    if !inside {
                        self.doc.cursor.sel_anchor = None;
                        self.doc.cursor.track = ti;
                        self.doc.cursor.bar = b;
                        self.doc.cursor.beat = j;
                        if let Some(score::Hit::Tab(st)) = s {
                            self.click_tab_row(st);
                        }
                        self.clamp_cursor();
                    }
                }
                if !inking {
                    resp.context_menu(|ui| self.score_context_menu(ui));
                }
                if self.demo.ctx_menu
                    && active
                    && let Some((page, r)) = lay.beat_rect(
                        &self.doc.song,
                        self.doc.cursor.bar,
                        self.doc.cursor.beat,
                        self.doc.cursor.voice,
                    )
                {
                    let o = lay.page_origin(page, left, rect.top());
                    let at = r.translate(o.to_vec2()).right_bottom();
                    let style = ui.style().clone();
                    egui::Area::new(egui::Id::new("ctx-menu-demo"))
                        .order(egui::Order::Foreground)
                        .fixed_pos(at)
                        .show(ui.ctx(), |ui| {
                            egui::Frame::menu(&style).show(ui, |ui| {
                                ui.style_mut().visuals.button_frame = false;
                                ui.set_max_width(230.0);
                                self.score_context_menu(ui)
                            });
                        });
                }
                let following = self.play.playing && self.view.follow;
                if following && active {
                    // Follow playback: keep the whole line of music being played in
                    // view (every track, with its section name above). When playback
                    // reaches a new line low in the window, that line moves to the
                    // top so the music coming next is visible below it.
                    self.view.scroll_to_cursor = false;
                    if let Some((pb, _)) = self.play.beat
                        && let Some(&(si, bi)) = lay.bar_pos.get(pb)
                        && let Some(sys) = lay.systems.get(si)
                        && let Some(bl) = sys.bars.get(bi)
                    {
                        let o = lay.page_origin(sys.page, left, rect.top());
                        let target = Rect::from_min_max(
                            Pos2::new(o.x + bl.x - 12.0, o.y + sys.y - 24.0 * lay.z),
                            Pos2::new(o.x + bl.x + bl.w + 12.0, o.y + sys.y + sys.h),
                        );
                        let fully = clip.contains_rect(target);
                        let new_line = self.play.follow_sys != Some(si);
                        let low = target.top() > clip.top() + clip.height() * 0.45;
                        if !fully || (new_line && low) {
                            ui.scroll_to_rect(target, Some(egui::Align::Min));
                        }
                        self.play.follow_sys = Some(si);
                    }
                } else if !following {
                    self.play.follow_sys = None;
                }
                if self.view.scroll_to_cursor && active {
                    self.view.scroll_to_cursor = false;
                    let target = (self.doc.cursor.bar, self.doc.cursor.beat);
                    if let Some((page, r)) =
                        lay.beat_rect(&self.doc.song, target.0, target.1, self.doc.cursor.voice)
                    {
                        let o = lay.page_origin(page, left, rect.top());
                        ui.scroll_to_rect(r.translate(o.to_vec2()).expand(20.0), None);
                    }
                }
            });
    }
}

/// The name of the preset in EQ_PRESETS that suits an instrument.
fn suggested_eq(i: crate::model::Instrument) -> &'static str {
    use crate::audio::Timbre as T;
    match T::of(i) {
        T::Steel | T::Uke | T::Banjo | T::Mandolin => "Open strum",
        T::Nylon => "Warm fingerpicking",
        T::Clean => "Glassy",
        T::Overdrive | T::Distortion => "Crunch body",
        T::Bass => "Finger growl",
        T::Piano => "Clear piano",
        T::EPiano => "Soft electric piano",
        T::Organ | T::Synth => "Full organ",
        T::Drum => "Punchy kit",
        T::Voice | T::Bowed | T::Brass | T::Reed | T::Flute => "Clear lead",
        T::ClickHigh | T::ClickLow => "Flat",
    }
}

/// A knob's value as text: "+3.5 dB", "367 Hz", "1.2 kHz", "Q 1.20".
fn eq_value_text(k: usize, pos: f32) -> String {
    use crate::model::{EQ_KNOBS, EqUnit, eq_knob_value};
    let x = eq_knob_value(k, pos);
    match EQ_KNOBS[k].1 {
        EqUnit::Db => format!("{x:+.1} dB"),
        EqUnit::Hz if x >= 1000.0 => format!("{:.1} kHz", x / 1000.0),
        EqUnit::Hz => format!("{x:.0} Hz"),
        EqUnit::Q => format!("{x:.2}"),
    }
}

/// One equalizer knob: drag up or right to turn it, double-click for the default.
fn eq_knob(ui: &mut Ui, k: usize, pos: &mut f32) -> bool {
    use crate::model::{EQ_KNOBS, EqUnit};
    let mut changed = false;
    ui.vertical(|ui| {
        ui.set_width(52.0);
        let unit = match EQ_KNOBS[k].1 {
            EqUnit::Db => "dB",
            EqUnit::Hz => "Hz",
            EqUnit::Q => "Q",
        };
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(unit).small());
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click_and_drag());
            if resp.dragged() {
                let d = resp.drag_delta();
                *pos = (*pos + (d.x - d.y) / 150.0).clamp(0.0, 1.0);
                changed = true;
            }
            if resp.double_clicked() {
                *pos = 0.5;
                changed = true;
            }
            knob(ui.painter(), rect.center(), 11.0, *pos * 2.0 - 1.0);
            resp.on_hover_text(format!(
                "{} {}\nDrag up or right to turn it; double-click for the default.",
                EQ_KNOBS[k].0,
                eq_value_text(k, *pos)
            ));
            ui.label(RichText::new(eq_value_text(k, *pos)).small());
        });
    });
    changed
}

impl App {
    /// The equalizer window for one track, laid out like Guitar Pro 8's: an On switch,
    /// presets, and Low, Low Medium, Medium, High Medium and High knobs.
    fn eq_window(&mut self, ctx: &egui::Context) {
        use crate::model::{EQ_PRESETS, eq_preset};
        let Some(ti) = self.mixer.eq_track else {
            return;
        };
        let Some(track) = self.doc.song.tracks.get(ti).filter(|t| !t.plays_midi) else {
            self.mixer.eq_track = None;
            return;
        };
        let mut e = track.equalizer;
        let suggested = suggested_eq(track.instrument);
        let mut open = true;
        egui::Window::new(format!("Equalizer: {}", track.name))
            .id(egui::Id::new("track-eq"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut e.on, "On");
                    ui.add_space(12.0);
                    // By name while the knobs are where a preset put them.
                    let current = EQ_PRESETS
                        .iter()
                        .find(|(_, _, v)| {
                            let at = eq_preset(*v).knobs;
                            at.iter().zip(e.knobs).all(|(a, b)| (a - b).abs() < 0.002)
                        })
                        .map_or("Custom", |(_, name, _)| *name);
                    ui.menu_button(format!("{current}  \u{25BE}"), |ui| {
                        let mut offer = |ui: &mut Ui, name: &str, values: [f32; 9]| {
                            let label = if name == suggested {
                                format!("{name} (suggested)")
                            } else {
                                name.to_string()
                            };
                            if ui.selectable_label(current == name, label).clicked() {
                                e = eq_preset(values);
                                ui.close();
                            }
                        };
                        let mut groups: Vec<&str> = vec![];
                        for (group, name, values) in EQ_PRESETS {
                            if group.is_empty() {
                                offer(ui, name, values);
                            } else if !groups.contains(&group) {
                                groups.push(group);
                            }
                        }
                        for group in groups {
                            ui.menu_button(group, |ui| {
                                for (_, name, values) in EQ_PRESETS.iter().filter(|p| p.0 == group)
                                {
                                    offer(ui, name, *values);
                                }
                            });
                        }
                    })
                    .response
                    .on_hover_text("Presets");
                    if ui
                        .button("Flat")
                        .on_hover_text("Every knob back to its default")
                        .clicked()
                    {
                        e.knobs = [0.5; 9];
                    }
                });
                ui.add_space(6.0);
                let mut turned = false;
                ui.horizontal(|ui| {
                    let groups: [(&str, &[usize]); 5] = [
                        ("Low", &[0]),
                        ("Low Medium", &[1, 2]),
                        ("Medium", &[3, 4, 5]),
                        ("High Medium", &[6, 7]),
                        ("High", &[8]),
                    ];
                    for (gi, (name, ks)) in groups.iter().enumerate() {
                        if gi > 0 {
                            ui.separator();
                        }
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                for &k in *ks {
                                    turned |= eq_knob(ui, k, &mut e.knobs[k]);
                                }
                            });
                            ui.label(*name);
                        });
                    }
                });
                // Turning a knob while the equalizer is off switches it on.
                if turned {
                    e.on = true;
                }
                if !e.on {
                    ui.label(RichText::new("Off: the track plays without the equalizer.").weak());
                }
            });
        if !open {
            self.mixer.eq_track = None;
        }
        // The player picks the change up in sync_track_mix.
        if e != self.doc.song.tracks[ti].equalizer {
            self.doc.song.tracks[ti].equalizer = e;
            self.doc.dirty = true;
        }
    }
}
