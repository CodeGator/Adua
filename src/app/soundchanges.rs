//! The Sound Changes window: the bars where the current track changes to another of its
//! sounds, after Guitar Pro 8's Sound Automations window.

use crate::num;
use super::App;
use crate::model::InstrumentType;
use egui::{Align2, Context, RichText, Vec2};

const TITLE: &str = "Sound Changes";

/// What a click in the window asks for. Bars count from 0.
#[derive(Clone, Copy)]
enum Act {
    Start(usize),
    Set(usize, usize),
    Move(usize, usize),
    Remove(usize),
}

impl App {
    pub(super) fn sound_changes_window(&mut self, ctx: &Context) {
        if !self.tools.sound_changes_open {
            return;
        }
        let Some(t) = self.file.song.tracks.get(self.cursor.track).filter(|t| t.kind() != InstrumentType::Drums) else {
            self.tools.sound_changes_open = false;
            return;
        };
        let names: Vec<String> = (0..t.sound_count()).map(|k| format!("{}. {}", k + 1, crate::gm::name(t.sound_patch(k).program))).collect();
        let changes: Vec<(usize, usize)> = t.bars.iter().enumerate().skip(1).filter_map(|(i, b)| b.sound.map(|k| (i, k as usize))).filter(|c| c.1 < names.len()).collect();
        let (track, first, bars, cursor) = (t.name.clone(), t.first_sound(), t.bars.len(), self.cursor.bar);
        // A new change goes to the sound after the one playing there.
        let next = (t.sound_at(cursor) + 1) % names.len();
        let (mut open, mut act) = (true, None);
        // A list of the track's sounds; returns the one newly chosen.
        let choose = |ui: &mut egui::Ui, id: usize, now: usize| {
            let mut k = now;
            egui::ComboBox::from_id_salt(("sound-change", id)).width(260.0).selected_text(&names[now]).show_ui(ui, |ui| {
                for (i, name) in names.iter().enumerate() {
                    ui.selectable_value(&mut k, i, name);
                }
            });
            (k != now).then_some(k)
        };
        egui::Window::new(TITLE)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show(ctx, |ui| {
                ui.set_width(440.0);
                ui.label(RichText::new(format!("Change the sound of \u{201C}{track}\u{201D} during the song. A change begins with its bar and lasts until the next.")).size(13.0));
                ui.add_space(6.0);
                if names.len() < 2 {
                    ui.label(RichText::new("First give the track a second sound: Add Sound, under SOUNDS in the TRACK settings.").size(15.0));
                    return;
                }
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    egui::Grid::new("sound-changes").num_columns(3).spacing(Vec2::new(16.0, 8.0)).show(ui, |ui| {
                        ui.label(RichText::new("Bar").strong());
                        ui.label(RichText::new("Sound").strong());
                        ui.end_row();
                        ui.label("1 (start)");
                        if let Some(k) = choose(ui, 0, first) {
                            act = Some(Act::Start(k));
                        }
                        ui.end_row();
                        for &(bar, k) in &changes {
                            let mut shown = bar + 1;
                            if ui.add(egui::DragValue::new(&mut shown).range(2..=bars)).on_hover_text("Drag, or double-click and type").changed() {
                                act = Some(Act::Move(bar, shown - 1));
                            }
                            if let Some(k) = choose(ui, bar, k) {
                                act = Some(Act::Set(bar, k));
                            }
                            if ui.button("Remove").clicked() {
                                act = Some(Act::Remove(bar));
                            }
                            ui.end_row();
                        }
                    });
                });
                ui.add_space(8.0);
                let free = cursor > 0 && !changes.iter().any(|c| c.0 == cursor);
                let add = egui::Button::new(RichText::new(format!("+  Add a Change at Bar {}", cursor + 1)).size(15.0)).min_size(Vec2::new(0.0, 28.0));
                let why = if cursor == 0 { "Click a later bar in the score, or change the start above" } else { "That bar already has a change" };
                if ui.add_enabled(free, add).on_disabled_hover_text(why).clicked() {
                    act = Some(Act::Set(cursor, next));
                }
                ui.label(RichText::new("Click a bar in the score to choose where.").size(12.0).weak());
            });
        self.tools.sound_changes_open = open && !super::widgets::escape_pressed(ctx);
        let Some(act) = act else { return };
        // A change moved onto another's bar would swallow it.
        if let Act::Move(_, to) = act
            && changes.iter().any(|c| c.0 == to)
        {
            return;
        }
        self.edit(move |s, t, _, _, _| {
            let track = &mut s.tracks[t];
            match act {
                Act::Start(k) => track.set_start_sound(k),
                Act::Set(bar, k) => {
                    if let Some(b) = track.bars.get_mut(bar) {
                        b.sound = Some(num::fit::<u8>(k));
                    }
                }
                Act::Move(from, to) => {
                    let sound = track.bars.get_mut(from).and_then(|b| b.sound.take());
                    if let Some(b) = track.bars.get_mut(to) {
                        b.sound = sound;
                    }
                }
                Act::Remove(bar) => {
                    if let Some(b) = track.bars.get_mut(bar) {
                        b.sound = None;
                    }
                }
            }
        });
    }
}
