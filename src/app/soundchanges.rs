//! The Sound Changes window: the bars where the current track changes to another of its
//! sounds, after Guitar Pro 8's Sound Automations window.

use super::App;
use crate::model::InstrumentType;
use egui::{Align2, Context, RichText, Vec2};

const TITLE: &str = "Sound Changes";

/// What a click in the window asks for. Bars and beats count from 0; a change is at (bar, beat),
/// beat 0 being the bar's own start.
#[derive(Clone, Copy)]
enum Act {
    Start(usize),
    Set(usize, usize, usize),
    Move((usize, usize), (usize, usize)),
    Remove(usize, usize),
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
        let changes = t.changes();
        let beats: Vec<usize> = t.bars.iter().map(|b| b.beats.len().max(1)).collect();
        let (track, first, bars, cursor) = (t.name.clone(), t.first_sound(), t.bars.len(), (self.cursor.bar, self.cursor.beat.min(beats.get(self.cursor.bar).map_or(0, |n| n - 1))));
        // A new change goes to the sound after the one playing there.
        let next = (t.sound_in(cursor.0, cursor.1) + 1) % names.len();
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
                ui.label(RichText::new(format!("Change the sound of \u{201C}{track}\u{201D} during the song. A change begins at its beat and lasts until the next.")).size(13.0));
                ui.add_space(6.0);
                if names.len() < 2 {
                    ui.label(RichText::new("First give the track a second sound: Add Sound, under SOUNDS in the TRACK settings.").size(15.0));
                    return;
                }
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    egui::Grid::new("sound-changes").num_columns(4).spacing(Vec2::new(16.0, 8.0)).show(ui, |ui| {
                        ui.label(RichText::new("Bar").strong());
                        ui.label(RichText::new("Beat").strong());
                        ui.label(RichText::new("Sound").strong());
                        ui.end_row();
                        ui.label("1 (start)");
                        ui.label("");
                        if let Some(k) = choose(ui, 0, first) {
                            act = Some(Act::Start(k));
                        }
                        ui.end_row();
                        for &(bar, beat, k) in &changes {
                            let mut shown = bar + 1;
                            // The first change of the song can't be on bar 1's first beat.
                            let lowest = if beat == 0 { 2 } else { 1 };
                            if ui.add(egui::DragValue::new(&mut shown).range(lowest..=bars)).on_hover_text("Drag, or double-click and type").changed() {
                                let to = shown - 1;
                                act = Some(Act::Move((bar, beat), (to, beat.min(beats[to] - 1))));
                            }
                            let mut b = beat + 1;
                            if ui.add(egui::DragValue::new(&mut b).range(1..=beats[bar])).on_hover_text("The beat of the bar").changed() {
                                act = Some(Act::Move((bar, beat), (bar, b - 1)));
                            }
                            if let Some(k) = choose(ui, bar * 1000 + beat, k) {
                                act = Some(Act::Set(bar, beat, k));
                            }
                            if ui.button("Remove").clicked() {
                                act = Some(Act::Remove(bar, beat));
                            }
                            ui.end_row();
                        }
                    });
                });
                ui.add_space(8.0);
                let free = cursor != (0, 0) && !changes.iter().any(|c| (c.0, c.1) == cursor);
                let add = egui::Button::new(RichText::new(format!("+  Add a Change at Bar {}, Beat {}", cursor.0 + 1, cursor.1 + 1)).size(15.0)).min_size(Vec2::new(0.0, 28.0));
                let why = if cursor == (0, 0) { "Click a later note in the score, or change the start above" } else { "That beat already has a change" };
                if ui.add_enabled(free, add).on_disabled_hover_text(why).clicked() {
                    act = Some(Act::Set(cursor.0, cursor.1, next));
                }
                ui.label(RichText::new("Click a note in the score to choose where.").size(12.0).weak());
            });
        self.tools.sound_changes_open = open && !super::widgets::escape_pressed(ctx);
        let Some(act) = act else { return };
        // A change moved onto another's place would swallow it.
        if let Act::Move(_, to) = act
            && changes.iter().any(|c| (c.0, c.1) == to)
        {
            return;
        }
        self.edit(move |s, t, _, _, _| {
            let track = &mut s.tracks[t];
            match act {
                Act::Start(k) => track.set_start_sound(k),
                Act::Set(bar, beat, k) => track.set_change(bar, beat, Some(k)),
                Act::Move(from, to) => {
                    let k = track.changes().iter().find(|c| (c.0, c.1) == from).map(|c| c.2);
                    track.set_change(from.0, from.1, None);
                    track.set_change(to.0, to.1, k);
                }
                Act::Remove(bar, beat) => track.set_change(bar, beat, None),
            }
        });
    }
}
