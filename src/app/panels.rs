//! Window layout: menus, toolbar, title strip, dialogs and panel arrangement.

use super::dock::Pane;
use super::widgets::*;
use super::{App, Pending};
use crate::model::{Dur, fmt_time};
use crate::num;
use crate::score::Notation;
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Ui, Vec2};
use egui_phosphor::regular as ph;

pub const TOOLBAR_BG: Color32 = Color32::from_rgb(58, 63, 76);
pub const PANEL_BG: Color32 = Color32::from_rgb(42, 45, 53);
pub const STRIP_BG: Color32 = Color32::from_rgb(136, 148, 176);
pub const BLUE: Color32 = Color32::from_rgb(61, 123, 224);
/// The orange of the note in the icon (`assets/app-icon/icon.svg`, the middle of its shading):
/// the colour of the name wherever it is drawn large.
pub const LOGO_ORANGE: Color32 = Color32::from_rgb(242, 155, 66);

/// The app's name as drawn large, on the start screen and in the About window.
pub(super) fn name_galley(p: &egui::Painter) -> std::sync::Arc<egui::Galley> {
    let font = egui::FontId::new(40.0, egui::FontFamily::Name("bold".into()));
    p.layout_no_wrap("Adua".into(), font, LOGO_ORANGE)
}

impl App {
    fn toolbar(&mut self, ui: &mut Ui) {
        let full_w = ui.available_width();
        let left_x = ui.cursor().min.x;
        // In markup mode the panels can't be changed, but the transport, zoom and layout work.
        let marking = self.marking();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            ui.add_enabled_ui(!marking, |ui| {
                if glyph_toggle(ui, self.browse.show, "Start screen", ph::HOUSE).clicked() {
                    self.browse.show = !self.browse.show;
                }
                ui.add_space(6.0);
                if glyph_toggle(
                    ui,
                    self.panel_shown(Pane::Palette),
                    "Edition palette",
                    ph::SIDEBAR_SIMPLE,
                )
                .clicked()
                {
                    self.toggle_panel(Pane::Palette);
                }
            });
            // The tracks and mixer stay in reach in markup mode, for playing.
            if glyph_toggle(
                ui,
                self.panel_shown(Pane::Tracks),
                "Tracks and mixer",
                ph::ROWS,
            )
            .clicked()
            {
                self.toggle_panel(Pane::Tracks);
            }
            ui.add_enabled_ui(!marking, |ui| {
                if glyph_toggle(
                    ui,
                    self.panel_shown(Pane::Inspector),
                    "Song and track settings",
                    ph::SIDEBAR,
                )
                .clicked()
                {
                    self.toggle_panel(Pane::Inspector);
                }
            });
            ui.add_space(6.0);
            self.zoom_box(ui);
            // The page layout, as in View (the order of `view_mode`): icons only, with the name
            // as a tip, so the list stays small.
            let mode = usize::from(self.view.mode).min(super::prefs::LAYOUTS.len() - 1);
            let combo = egui::ComboBox::from_id_salt("view-mode")
                .width(48.0)
                .selected_text("")
                .show_ui(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    // Each layout's icon with its name beside it.
                    for (v, label) in super::prefs::LAYOUTS.iter().enumerate() {
                        let (r, resp) =
                            ui.allocate_exact_size(Vec2::new(178.0, 28.0), Sense::click());
                        let p = ui.painter();
                        if v == mode {
                            p.rect_filled(r.shrink(1.0), 4.0, BLUE);
                        } else if resp.hovered() {
                            p.rect_filled(r.shrink(1.0), 4.0, Color32::from_gray(80));
                        }
                        super::icons::LAYOUT_ICONS[v](
                            p,
                            Rect::from_center_size(
                                Pos2::new(r.left() + 18.0, r.center().y),
                                Vec2::splat(16.0),
                            ),
                            Color32::from_gray(235),
                        );
                        p.text(
                            Pos2::new(r.left() + 38.0, r.center().y),
                            Align2::LEFT_CENTER,
                            *label,
                            FontId::proportional(13.5),
                            Color32::from_gray(235),
                        );
                        if resp.clicked() {
                            self.view.mode = num::fit::<u8>(v);
                            ui.close();
                        }
                    }
                });
            // The chosen layout's icon in the closed box.
            let at = combo.response.rect;
            ui.painter().text(
                Pos2::new(at.left() + 14.0, at.center().y),
                Align2::CENTER_CENTER,
                ph::BROWSERS,
                FontId::proportional(20.0),
                Color32::from_gray(228),
            );
            combo
                .response
                .on_hover_text(format!("Layout: {}", super::prefs::LAYOUTS[mode]));
            // Centre the transport and display.
            let block_w = 5.0 * 33.0 + 392.0 + 140.0;
            let target = left_x + full_w * 0.5 - block_w * 0.5;
            let here = ui.cursor().min.x;
            if target > here {
                ui.add_space(target - here);
            }
            let first = glyph_toggle(ui, false, "Go to the first bar", ph::SKIP_BACK_CIRCLE);
            self.tour.anchor(super::tour::Target::Transport, first.rect);
            if first.clicked() {
                self.stop();
                self.goto_bar(0);
            }
            if glyph_toggle(ui, false, "Previous bar", ph::REWIND).clicked() {
                self.goto_bar(self.doc.cursor.bar.saturating_sub(1));
            }
            if play_button(ui, self.play.playing)
                .on_hover_text("Play / pause (Space)")
                .clicked()
            {
                self.toggle_play();
            }
            if glyph_toggle(ui, false, "Next bar", ph::FAST_FORWARD).clicked() {
                self.goto_bar(self.doc.cursor.bar + 1);
            }
            if glyph_toggle(ui, false, "Go to the last bar", ph::SKIP_FORWARD_CIRCLE).clicked() {
                self.stop();
                self.goto_bar(self.doc.song.bar_count() - 1);
            }
            ui.add_space(4.0);
            self.lcd(ui);
            ui.add_space(6.0);
            if glyph_toggle(
                ui,
                self.play.looping,
                "Loop the selected bars (or the whole song)",
                ph::REPEAT,
            )
            .clicked()
            {
                self.play.looping = !self.play.looping;
            }
            if glyph_toggle(ui, self.play.metronome, "Metronome", ph::METRONOME).clicked() {
                self.play.metronome = !self.play.metronome;
            }
            if glyph_toggle(
                ui,
                self.play.count_in,
                "Count-in: one bar of clicks before playing",
                ph::NUMBER_FOUR,
            )
            .clicked()
            {
                self.play.count_in = !self.play.count_in;
            }
            let sp = ui
                .add(
                    egui::Button::selectable(
                        (self.play.speed - 100.0).abs() > 0.5 || self.trainer.on,
                        format!("{}%", num::whole::<i32>(self.play.speed.round())),
                    )
                    .frame_when_inactive(true)
                    .min_size(Vec2::new(52.0, 28.0)),
                )
                .on_hover_text("Playback speed");
            self.tour.anchor(super::tour::Target::Transport, sp.rect);
            egui::Popup::menu(&sp).show(|ui| {
                ui.label(egui::RichText::new("Relative speed").strong());
                for v in [25.0f32, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0] {
                    if ui
                        .selectable_label(
                            (self.play.speed - v).abs() < 0.5,
                            format!("{}%", num::whole::<i32>(v)),
                        )
                        .clicked()
                    {
                        self.play.speed = v;
                        ui.close();
                    }
                }
                ui.add(egui::Slider::new(&mut self.play.speed, 10.0..=300.0).suffix("%"));
                ui.separator();
                if ui
                    .checkbox(&mut self.trainer.on, "Speed trainer (faster on each loop)")
                    .changed()
                    && self.trainer.on
                {
                    self.play.looping = true;
                }
                if ui.button("Speed trainer settings...").clicked() {
                    self.trainer.open = true;
                    ui.close();
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(4.0);
                egui::ComboBox::from_id_salt("notation")
                    .width(96.0)
                    .selected_text(match self.notation {
                        Notation::Both => "Score + Tab",
                        Notation::TabOnly => "Tab only",
                        Notation::StandardOnly => "Score only",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.notation, Notation::Both, "Score + Tab");
                        ui.selectable_value(&mut self.notation, Notation::TabOnly, "Tab only");
                        ui.selectable_value(
                            &mut self.notation,
                            Notation::StandardOnly,
                            "Score only",
                        );
                    });
            });
        });
    }

    fn lcd(&mut self, ui: &mut Ui) {
        let (all, _) = ui.allocate_exact_size(Vec2::new(392.0, 40.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(all, 4.0, Color32::from_rgb(26, 28, 33));
        let r = Rect::from_min_size(all.min, Vec2::new(330.0, 40.0));
        let txt = Color32::from_gray(235);
        let dim = Color32::from_gray(150);
        let (bar, _) = self
            .play
            .beat
            .unwrap_or((self.doc.cursor.bar, self.doc.cursor.beat));
        let mb = &self.doc.song.master[bar];
        let tr = &self.doc.song.tracks[self.doc.cursor.track];
        super::trackicons::draw(
            p,
            Rect::from_min_size(r.min + Vec2::new(7.0, 4.0), Vec2::new(13.0, 16.0)),
            Color32::from_gray(230),
            super::trackicons::icon_of(tr),
        );
        p.text(
            r.min + Vec2::new(26.0, 3.0),
            Align2::LEFT_TOP,
            format!("{}. {}", self.doc.cursor.track + 1, tr.name),
            FontId::new(13.5, egui::FontFamily::Name("bold".into())),
            txt,
        );
        p.text(
            r.right_top() + Vec2::new(-8.0, 5.0),
            Align2::RIGHT_TOP,
            if self.play.playing { "PLAY" } else { "STOP" },
            FontId::monospace(10.0),
            dim,
        );
        let y2 = r.top() + 23.0;
        p.text(
            Pos2::new(r.left() + 8.0, y2),
            Align2::LEFT_TOP,
            format!("{}/{}", bar + 1, self.doc.song.bar_count()),
            FontId::proportional(11.5),
            txt,
        );
        // Bar length: filled beats against the time signature, with a light that is
        // green when the bar is complete and orange otherwise (and flashes on each beat).
        let cur_bar = &self.doc.song.tracks[self.doc.cursor.track].bars[bar];
        let unit = (crate::model::QUARTER * 4 / mb.den.max(1) as u32) as f32;
        let vb = cur_bar.voice(self.doc.cursor.voice);
        let fill = if vb.len() == 1 && vb[0].is_rest() && vb[0].dur == Dur::Whole {
            0
        } else {
            cur_bar.voice_ticks(self.doc.cursor.voice)
        };
        let complete = fill == mb.ticks();
        let errors = cur_bar.length_errors(mb.ticks());
        let lit = self.play.playing && self.play.metro_flash;
        let light = if lit {
            Color32::from_rgb(255, 230, 120)
        } else if !errors.is_empty() {
            Color32::from_rgb(225, 55, 55)
        } else if complete {
            Color32::from_rgb(80, 200, 110)
        } else {
            Color32::from_rgb(240, 150, 40)
        };
        let dot = Pos2::new(r.left() + 62.0, y2 + 7.0);
        if !errors.is_empty() && !lit {
            p.circle_filled(dot, 5.0, light);
            p.text(
                dot,
                Align2::CENTER_CENTER,
                "!",
                FontId::new(9.0, egui::FontFamily::Name("bold".into())),
                Color32::WHITE,
            );
        } else {
            p.circle_filled(dot, if lit { 4.5 } else { 3.8 }, light);
        }
        let fill_col = if fill > mb.ticks() {
            Color32::from_rgb(255, 110, 100)
        } else {
            txt
        };
        let dur_rect = p.text(
            Pos2::new(r.left() + 70.0, y2),
            Align2::LEFT_TOP,
            format!("{:.1}:{:.1}", fill as f32 / unit, mb.num as f32),
            FontId::proportional(11.5),
            fill_col,
        );
        // Hovering explains the bar's length, and what to add or remove when it is wrong.
        let hover = Rect::from_min_max(
            Pos2::new(dot.x - 6.0, dur_rect.top() - 2.0),
            dur_rect.right_bottom() + Vec2::new(2.0, 2.0),
        );
        let mut tip = String::from("Bar current duration");
        if errors.is_empty() {
            if !complete && fill > 0 {
                tip.push_str(&format!(
                    "\nStill to fill: {}",
                    crate::model::beats_words(mb.ticks().saturating_sub(fill), mb.den)
                ));
            }
        } else {
            tip.push_str("\nErrors found in bar completion:");
            for (v, d) in &errors {
                tip.push_str(&format!(
                    "\n{}",
                    crate::model::length_advice(*v, *d, mb.den)
                ));
            }
        }
        ui.interact(hover, ui.id().with("lcd_duration"), Sense::hover())
            .on_hover_text(tip);
        p.text(
            Pos2::new(r.left() + 128.0, y2),
            Align2::LEFT_TOP,
            format!(
                "{} / {}",
                fmt_time(self.play.secs),
                fmt_time(self.play.total_secs)
            ),
            FontId::proportional(11.5),
            txt,
        );
        let tempo = num::whole::<u32>(
            (self.doc.song.tempo_at(bar) as f32 * self.play.speed / 100.0).round(),
        );
        let tr_rect = p.text(
            Pos2::new(r.left() + 228.0, y2),
            Align2::LEFT_TOP,
            format!("\u{2669} = {tempo}"),
            FontId::proportional(11.5),
            txt,
        );
        let tempo_resp = ui
            .interact(
                tr_rect.expand(4.0),
                ui.id().with("lcd_tempo"),
                Sense::click(),
            )
            .on_hover_text(super::shortcuts::tip(
                "Edit the tempo",
                super::shortcuts::Act::Automations,
            ));
        if tempo_resp.hovered() {
            ui.painter().rect_stroke(
                tr_rect.expand(3.0),
                3.0,
                egui::Stroke::new(1.0, Color32::from_rgb(90, 150, 240)),
                egui::StrokeKind::Outside,
            );
        }
        if tempo_resp.clicked() {
            self.open_automations(bar);
        }
        p.text(
            Pos2::new(r.right() - 8.0, y2),
            Align2::RIGHT_TOP,
            format!("{}%", num::whole::<i32>(self.play.speed.round())),
            FontId::proportional(11.5),
            dim,
        );
        // The name of the note under the cursor.
        let nr = Rect::from_min_max(Pos2::new(r.right(), all.top()), all.max);
        p.line_segment(
            [
                Pos2::new(nr.left(), nr.top() + 6.0),
                Pos2::new(nr.left(), nr.bottom() - 6.0),
            ],
            egui::Stroke::new(1.0, Color32::from_gray(60)),
        );
        if !self.play.playing
            && let Some(name) = self.cursor_note_name()
        {
            // A long name (a drum sound) goes on two lines, as small as it needs to fit.
            let mut size = 19.0f32;
            let text = if p
                .layout_no_wrap(name.clone(), FontId::proportional(size), Color32::WHITE)
                .size()
                .x
                > nr.width() - 8.0
            {
                size = 13.0;
                name.replacen(" (", "\n(", 1)
            } else {
                name
            };
            let grey = Color32::from_gray(170);
            let lay = |size: f32| {
                let mut job = egui::text::LayoutJob::simple(
                    text.clone(),
                    FontId::proportional(size),
                    grey,
                    f32::INFINITY,
                );
                job.halign = egui::Align::Center;
                p.layout_job(job)
            };
            let mut galley = lay(size);
            while galley.size().x > nr.width() - 6.0 && size > 9.0 {
                size -= 0.5;
                galley = lay(size);
            }
            p.galley(
                Pos2::new(nr.center().x, nr.center().y - galley.size().y * 0.5),
                galley,
                grey,
            );
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        self.set_list_window(ctx);
        self.ear_window(ctx);
        // A message is answered before anything else is asked.
        let busy = super::notice::show(ctx);
        if !busy && let Some(p) = self.pending {
            // Quitting asks about each file with changes, one after another.
            let n = self.dirty_count();
            let more = if matches!(p, Pending::Quit | Pending::CloseAll) && n > 1 {
                format!("{n} files have unsaved changes: you will be asked about each one.")
            } else {
                String::new()
            };
            let choice = match super::notice::unsaved(ctx, &self.doc_label(), &more) {
                Some(super::notice::Unsaved::Save) => Some(0),
                Some(super::notice::Unsaved::DontSave) => Some(1),
                Some(super::notice::Unsaved::Cancel) => Some(2),
                None => None,
            };
            match choice {
                Some(0) => {
                    self.pending = None;
                    self.save(false);
                    if !self.doc.dirty {
                        // Quitting goes on to the next file with changes before closing.
                        if matches!(p, Pending::Quit | Pending::CloseAll)
                            && let Some(i) = self.other_dirty_tab()
                        {
                            self.switch_to(i);
                            self.pending = Some(p);
                        } else {
                            self.run_pending(p);
                            if p == Pending::Quit {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                    }
                }
                Some(1) => {
                    self.pending = None;
                    self.doc.dirty = false;
                    // Quitting asks about every file with changes, one after another.
                    if matches!(p, Pending::Quit | Pending::CloseAll)
                        && let Some(i) = self.other_dirty_tab()
                    {
                        self.switch_to(i);
                        self.pending = Some(p);
                    } else {
                        self.run_pending(p);
                        if p == Pending::Quit {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                }
                Some(_) => self.pending = None,
                None => {}
            }
        }
        if self.help.show_help {
            egui::Window::new("Keyboard shortcuts")
                .open(&mut self.help.show_help)
                .resizable(false)
                .default_width(520.0)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .min_scrolled_height(
                            (ctx.content_rect().height() - 140.0).clamp(240.0, 640.0),
                        )
                        .show(ui, |ui| {
                            super::actions::shortcut_rows(ui);
                        });
                });
        }
        self.about_window(ctx);
        self.update_window(ctx);
        // These need no song on show, so their menu items work on every screen.
        self.guide_window(ctx);
        self.tuner_window(ctx);
        self.circle_window(ctx);
        self.batch_window(ctx);
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let name = match &self.doc.chart {
            Some(st) => st.doc.title.clone(),
            None => self.doc.song.title.clone(),
        };
        let t = format!(
            "{}{} - Adua",
            if self.doc.dirty { "* " } else { "" },
            if name.is_empty() { "Untitled" } else { &name }
        );
        if t != self.title_cache {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(t.clone()));
            self.title_cache = t;
        }
    }

    fn toast_ui(&mut self, ctx: &egui::Context, area: Rect) {
        let now = ctx.input(|i| i.time);
        if self.status != self.toast.0 {
            self.toast = (self.status.clone(), now);
        }
        let age = now - self.toast.1;
        if self.toast.0.is_empty() || age > 5.0 {
            return;
        }
        let alpha = if age > 4.0 {
            num::single(5.0 - age)
        } else {
            1.0
        };
        let p = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("toast"),
        ));
        let gal = p.layout_no_wrap(
            self.toast.0.clone(),
            FontId::proportional(13.0),
            Color32::WHITE.gamma_multiply(alpha),
        );
        let r = Rect::from_min_size(
            Pos2::new(area.left() + 14.0, area.bottom() - gal.size().y - 26.0),
            gal.size() + Vec2::new(20.0, 12.0),
        );
        p.rect_filled(
            r,
            6.0,
            Color32::from_rgba_unmultiplied(30, 32, 38, num::whole::<u8>(220.0 * alpha)),
        );
        p.galley(r.min + Vec2::new(10.0, 6.0), gal, Color32::WHITE);
        ctx.request_repaint();
    }
}

impl eframe::App for App {
    // Runs even while the window is hidden, unlike `ui`, so a minimised Adua still answers.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_link(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.frame_ui(ui);
    }
}

impl App {
    /// One frame of the whole window (tests drive it directly).
    pub(super) fn frame_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.handle_screenshot(&ctx);
        self.set_shown_view();
        self.poll_job();
        self.drop_keys_while_busy(&ctx);
        self.job_cover(&ctx);
        // Only text fields keep the keyboard: a clicked button (like Loop) mustn't
        // be pressed again by Space, which plays and pauses.
        if !ctx.egui_wants_keyboard_input()
            && let Some(id) = ctx.memory(|m| m.focused())
        {
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
        self.fix_cursor_mode();
        self.ensure_tab();
        self.sync_track_mix();
        // Next / Previous Tab (Ctrl+Tab, Ctrl+Shift+Tab) work on every screen, so they
        // are taken here before the other keys. Keys with more modifiers are tried
        // first: Ctrl would also match Ctrl+Shift.
        let cycle = if self.tools.prefs_dlg.is_some() || self.stage.is_some() {
            0
        } else {
            use super::shortcuts::{Act, Trigger, keys_of};
            let mut tab_keys: Vec<(super::shortcuts::Binding, i32)> = keys_of(Act::PrevTab)
                .into_iter()
                .map(|b| (b, -1))
                .chain(keys_of(Act::NextTab).into_iter().map(|b| (b, 1)))
                .collect();
            tab_keys.sort_by_key(|(b, _)| {
                std::cmp::Reverse(b.ctrl as u8 + b.alt as u8 + b.shift as u8)
            });
            ctx.input_mut(|i| {
                for (b, dir) in tab_keys {
                    if let Trigger::Key(k) = b.trigger {
                        let m = egui::Modifiers {
                            alt: b.alt,
                            ctrl: b.ctrl,
                            shift: b.shift,
                            mac_cmd: false,
                            command: b.ctrl,
                        };
                        if i.consume_key(m, k) {
                            return dir;
                        }
                    }
                }
                0
            })
        };
        if cycle != 0 {
            self.cycle_tab(cycle);
        }
        self.autosave(&ctx);
        // Remember the open files for Preferences > Open last session's documents.
        let mut closing = ctx.input(|i| i.viewport().close_requested());
        if closing && self.job_holds_close() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            closing = false;
        }
        if closing && self.demo.screenshot.is_none() && crate::surroundings::is_the_persons_app() {
            super::prefs::save_session(&self.open_paths());
        }
        if closing && !self.win.quitting && self.any_dirty() && self.demo.screenshot.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            // The question is asked about a file that has changes.
            if !self.doc.dirty
                && let Some(i) = self.other_dirty_tab()
            {
                self.switch_to(i);
            }
            self.pending = Some(Pending::Quit);
        } else if closing {
            if self.install_waiting_update() {
                self.finish_recovery();
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
        }
        if self.job.is_none() {
            self.handle_midi_input(&ctx);
        }
        self.tools.keyfit.new_frame();
        if self.stage.is_some() {
            // A question about unsaved changes needs the usual screen.
            if self.pending.is_some() {
                self.leave_stage(&ctx);
            } else {
                self.stage_ui(ui);
                return;
            }
        }
        self.link_window(&ctx);
        if self.tour.is_on() {
            self.tour_keys(&ctx);
        } else if !self.browse.show && self.doc.chart.is_some() {
            self.handle_chart_keys(&ctx);
        } else if !self.browse.show && self.marking() {
            self.handle_markup_keys(&ctx);
        } else if !self.browse.show {
            self.handle_keys(&ctx);
        } else {
            self.handle_global_keys(&ctx);
        }
        self.play.sounding = self.poll_playback();
        if self.play.playing || !self.play.sounding.is_empty() {
            ctx.request_repaint();
        }
        self.update_title(&ctx);
        if self.win.fullscreen_changed {
            self.win.fullscreen_changed = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.win.fullscreen));
        }

        let menu = egui::Panel::top("menu")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(32, 34, 40))
                    .inner_margin(egui::Margin::symmetric(6, 2)),
            )
            .show(ui, |ui| self.ribbon_ui(ui));
        self.tour
            .anchor(super::tour::Target::Ribbon, menu.response.rect);
        self.backstage_ui(&ctx, menu.response.rect.bottom());
        if self.browse.show {
            // The open files stay in their tabs while the start screen shows.
            if !self.open.tabs.is_empty() {
                self.tab_panel(ui);
            }
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| self.home_ui(ui));
            self.dialogs(&ctx);
            // Tools > Chords & Scales and Preferences need no song, so they work here too.
            self.chord_scales_window(&ctx);
            self.prefs_window(&ctx);
            self.tour_overlay(&ctx);
            return;
        }
        if self.doc.chart.is_some() {
            // A chord chart: its own screen, without the score's tools.
            let area = ctx.content_rect();
            self.chart_screen(ui);
            self.toast_ui(&ctx, area);
            self.dialogs(&ctx);
            self.export_window(&ctx);
            self.print_preview_window(&ctx);
            self.chord_scales_window(&ctx);
            self.prefs_window(&ctx);
            self.tour_overlay(&ctx);
            return;
        }
        let toolbar = egui::Panel::top("toolbar")
            .frame(
                egui::Frame::new()
                    .fill(TOOLBAR_BG)
                    .inner_margin(egui::Margin::symmetric(8, 5)),
            )
            .show(ui, |ui| self.toolbar(ui));
        self.tab_panel(ui);
        let score_rect = self.dock_ui(ui);
        if self.marking() {
            // The toolbar below the ribbon stays live for playing.
            self.markup_mode_ui(&ctx, toolbar.response.rect.bottom(), score_rect);
        }
        self.popped_panels(&ctx);
        self.toast_ui(&ctx, score_rect);
        self.dialogs(&ctx);
        self.small_dialogs(&ctx);
        self.tool_windows(&ctx);
        self.popup_window(&ctx);
        self.zoom_custom_window(&ctx);
        self.voices_window(&ctx);
        self.harmony_window(&ctx);
        self.refinger_window(&ctx);
        self.sound_changes_window(&ctx);
        self.automation_window(&ctx);
        self.tour_overlay(&ctx);
        if let Some(id) = self.win.focus_request.take() {
            ctx.memory_mut(|m| m.request_focus(egui::Id::new(id)));
        }
    }
}
