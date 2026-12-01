//! Tools > Add Harmony: a new track under the one at the cursor, singing or
//! playing a harmony to all of it or to the selected beats (see `harmony.rs`).

use super::App;
use super::stylesheet::BLUE;
use crate::harmony::{self, Interval, Span};
use crate::model::InstrumentType;
use egui::{Align, Align2, Color32, Layout, RichText, Vec2};

/// The window's state.
pub struct HarmonyDlg {
    pub interval: Interval,
    /// Only the selected beats (otherwise the whole track).
    pub selected: bool,
    /// Fit the score's chord names as well as the key.
    pub chords: bool,
}

impl App {
    pub(super) fn open_harmony(&mut self) {
        if self.show_home || self.chart.is_some() {
            return;
        }
        if self.tr().kind() == InstrumentType::Drums {
            self.refuse("Drum tracks have no pitches to harmonize.");
            return;
        }
        let selected = self.selection().is_some();
        let chords = !self.harmony_key_only;
        self.harmony_open = Some(HarmonyDlg { interval: self.harmony_last, selected, chords });
    }

    /// The beats selected, as a stretch of time. The selection is made in the
    /// cursor's voice; the stretch takes in every voice.
    fn selected_span(&self) -> Option<Span> {
        let ((b0, j0), (b1, j1)) = self.selection()?;
        let bars = &self.tr().bars;
        let from = bars.get(b0)?.beat_start(self.voice, j0);
        let last = bars.get(b1)?;
        let to = last.beat_start(self.voice, j1) + last.voice(self.voice).get(j1)?.ticks();
        Some(Span { from: (b0, from), to: (b1, to) })
    }

    pub(super) fn add_harmony(&mut self, interval: Interval, selected: bool, chords: bool) {
        let ti = self.track;
        let span = if selected { self.selected_span() } else { None };
        let made = harmony::make(&self.song, ti, interval, span, chords);
        if made.notes == 0 {
            self.refuse(if made.left_out > 0 { "None of the harmony notes fit on this instrument." } else { "There are no notes there to harmonize." });
            return;
        }
        let (name, left_out, moved) = (made.track.name.clone(), made.left_out, made.moved);
        self.edit(move |s, _, _, _, _| s.tracks.insert(ti + 1, made.track));
        self.track = ti + 1;
        self.sel_anchor = None;
        self.clamp_cursor();
        self.scroll_to_cursor = true;
        let fitted = match moved {
            0 => String::new(),
            1 => " The chords moved one note.".into(),
            n => format!(" The chords moved {n} notes."),
        };
        self.status = match left_out {
            0 => format!("Added {name}.{fitted} Edit > Undo takes it back."),
            1 => format!("Added {name}.{fitted} One note didn't fit on the instrument and was left out."),
            n => format!("Added {name}.{fitted} {n} notes didn't fit on the instrument and were left out."),
        };
    }

    pub(super) fn harmony_window(&mut self, ctx: &egui::Context) {
        let Some(mut dlg) = self.harmony_open.take() else { return };
        let span = self.selected_span();
        dlg.selected &= span.is_some();
        let name = self.tr().name.clone();
        let named = harmony::has_chords(&self.song);
        let (mut open, mut ok, mut cancel) = (true, false, false);
        egui::Window::new("Add Harmony")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(super::widgets::DIALOG_W);
                ui.label(format!("A new track in harmony with {name}."));
                ui.add_space(6.0);
                ui.label(RichText::new("HARMONY").strong());
                egui::Grid::new("harmony-intervals").spacing(Vec2::new(28.0, 6.0)).show(ui, |ui| {
                    for pair in Interval::ALL.chunks(2) {
                        for &i in pair {
                            ui.radio_value(&mut dlg.interval, i, i.label());
                        }
                        ui.end_row();
                    }
                });
                ui.add_space(6.0);
                ui.label(RichText::new("FOR").strong());
                ui.radio_value(&mut dlg.selected, false, "The whole track");
                let selected = match span {
                    Some(s) if s.from.0 == s.to.0 => format!("The selected beats (bar {})", s.from.0 + 1),
                    Some(s) => format!("The selected beats (bars {} to {})", s.from.0 + 1, s.to.0 + 1),
                    None => "The selected beats".to_string(),
                };
                ui.add_enabled_ui(span.is_some(), |ui| ui.radio_value(&mut dlg.selected, true, selected))
                    .response
                    .on_disabled_hover_text("Select some beats first");
                ui.add_space(6.0);
                ui.label(RichText::new("FOLLOW").strong());
                // With no chords named there is only the key.
                let mut chords = dlg.chords && named;
                ui.radio_value(&mut chords, false, "The key signature only");
                ui.add_enabled_ui(named, |ui| ui.radio_value(&mut chords, true, "The key and the chord names"))
                    .response
                    .on_disabled_hover_text("The score names no chords");
                if named {
                    dlg.chords = chords;
                }
                ui.add_space(6.0);
                ui.label(RichText::new("It is a first draft: listen through and change any note you don\u{2019}t like.").size(12.0).color(Color32::from_gray(170)));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        cancel = ui.button("Cancel").clicked();
                        ok = ui.add(egui::Button::new(RichText::new("Add Harmony").color(Color32::WHITE)).fill(BLUE)).clicked();
                    });
                });
            });
        if ok {
            self.harmony_last = dlg.interval;
            self.harmony_key_only = !dlg.chords;
            self.add_harmony(dlg.interval, dlg.selected, dlg.chords && named);
        } else if open && !cancel && !super::widgets::escape_pressed(ctx) {
            self.harmony_open = Some(dlg);
        }
    }
}
