//! The Sound Automations window: where the current track changes to another of its sounds,
//! after Guitar Pro 8's Sound Automations window (a table of bar, position in ticks and sound, with
//! OK and Cancel). Edits go to a draft that OK puts on the track.

use super::App;
use egui::{Align, Align2, Context, Layout, RichText, Vec2};

const TITLE: &str = "Sound Automations";

/// Guitar Pro counts the position in 480ths of a quarter note, from 1; a tick here is a 960th.
const PER_SHOWN: u32 = 2;

/// The window's changes while it is open: the sound at the start and each change as (bar from 0,
/// ticks into the bar, sound).
pub(super) struct Draft {
    track: usize,
    start: usize,
    rows: Vec<(usize, u32, usize)>,
}

enum Done {
    Ok,
    Cancel,
}

impl App {
    pub(super) fn sound_changes_window(&mut self, ctx: &Context) {
        if !self.tools.sound_changes_open {
            self.tools.sound_draft = None;
            return;
        }
        let ti = self.doc.cursor.track;
        let Some(t) = self.doc.song.tracks.get(ti) else {
            self.tools.sound_changes_open = false;
            return;
        };
        let names: Vec<String> = (0..t.sound_count())
            .map(|k| format!("{}. {}", k + 1, t.sound_name(k)))
            .collect();
        let bars = t.bars.len();
        let lengths: Vec<u32> = (0..bars).map(|b| t.bar_ticks(b).max(2)).collect();
        // Where the cursor is. At the song's very start, which is the starting sound, the next beat.
        let mut cursor = (
            self.doc.cursor.bar,
            t.beat_start(self.doc.cursor.bar, self.doc.cursor.beat),
        );
        if cursor == (0, 0) {
            cursor.1 = t.beat_start(0, 1).clamp(PER_SHOWN, lengths[0] - 1);
        }
        let (was_start, was_rows) = (t.first_sound(), t.change_list());
        let mut draft = match self.tools.sound_draft.take() {
            Some(d) if d.track == ti => d,
            _ => Draft {
                track: ti,
                start: was_start,
                rows: was_rows.clone(),
            },
        };
        let (mut open, mut done) = (true, None);
        egui::Window::new(TITLE)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show(ctx, |ui| {
                ui.set_width(540.0);
                ui.label(RichText::new("SOUND AUTOMATIONS").strong().size(16.0));
                ui.label("Automatically change the track\u{2019}s sound during the song.");
                ui.add_space(6.0);
                if names.len() < 2 {
                    ui.label(RichText::new("First give the track a second sound: the + button, under SOUNDS in the TRACK settings.").size(15.0));
                    return;
                }
                // A list of the track's sounds, for the sound in `k`.
                let choose = |ui: &mut egui::Ui, id: usize, k: &mut usize| {
                    egui::ComboBox::from_id_salt(("sound-change", id)).width(300.0).selected_text(&names[(*k).min(names.len() - 1)]).show_ui(ui, |ui| {
                        for (i, name) in names.iter().enumerate() {
                            ui.selectable_value(k, i, name);
                        }
                    });
                };
                let mut remove = None;
                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    egui::Grid::new("sound-changes").num_columns(5).spacing(Vec2::new(14.0, 8.0)).show(ui, |ui| {
                        ui.label("");
                        ui.label(RichText::new("Bar").strong());
                        ui.label(RichText::new("Position (ticks)").strong());
                        ui.label(RichText::new("Sound").strong());
                        ui.label("");
                        ui.end_row();
                        // The first row is the sound the song starts with, at its very start.
                        ui.label("1.");
                        ui.add_enabled(false, egui::DragValue::new(&mut 1));
                        ui.add_enabled(false, egui::DragValue::new(&mut 1));
                        choose(ui, 0, &mut draft.start);
                        ui.label("");
                        ui.end_row();
                        for (i, (bar, tick, k)) in draft.rows.iter_mut().enumerate() {
                            ui.label(format!("{}.", i + 2));
                            let mut shown = *bar + 1;
                            if ui.add(egui::DragValue::new(&mut shown).range(1..=bars)).changed() {
                                *bar = shown - 1;
                            }
                            // Nothing before the song's start, nor past the end of the bar.
                            let lowest = if *bar == 0 { 2 } else { 1 };
                            let most = (lengths[*bar] - 1) / PER_SHOWN + 1;
                            let mut at = *tick / PER_SHOWN + 1;
                            if ui.add(egui::DragValue::new(&mut at).range(lowest..=most.max(lowest))).changed() {
                                *tick = (at - 1) * PER_SHOWN;
                            }
                            *tick = (*tick).min(lengths[*bar] - 1).max(if *bar == 0 { PER_SHOWN } else { 0 });
                            choose(ui, i + 1, k);
                            if ui.button("\u{2715}").on_hover_text("Take this change away").clicked() {
                                remove = Some(i);
                            }
                            ui.end_row();
                        }
                    });
                });
                if let Some(i) = remove {
                    draft.rows.remove(i);
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    // A new change goes where the cursor is, to the sound chosen from the list.
                    ui.menu_button("+  Add an automation at the cursor", |ui| {
                        for (k, name) in names.iter().enumerate() {
                            if ui.button(name).clicked() {
                                draft.rows.push((cursor.0, cursor.1, k));
                                draft.rows.sort_by_key(|r| (r.0, r.1));
                                ui.close();
                            }
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Cancel").clicked() {
                            done = Some(Done::Cancel);
                        }
                        if ui.button(RichText::new("  OK  ").strong()).clicked() {
                            done = Some(Done::Ok);
                        }
                    });
                });
            });
        let closed = !open || done.is_some() || super::widgets::escape_pressed(ctx);
        self.tools.sound_changes_open = !closed;
        if !closed {
            self.tools.sound_draft = Some(draft);
            return;
        }
        // Closing any way but OK drops what was changed.
        if !matches!(done, Some(Done::Ok)) {
            return;
        }
        draft.rows.sort_by_key(|r| (r.0, r.1));
        if (draft.start, &draft.rows) == (was_start, &was_rows) {
            return;
        }
        let Draft { start, rows, .. } = draft;
        self.edit(move |s, t, _, _, _| s.tracks[t].set_changes(start, &rows));
    }
}
