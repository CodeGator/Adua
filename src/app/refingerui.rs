//! Tools > Re-finger: new strings and frets for the selected beats or the whole
//! part, shown before and after, then taken as one step (see `refinger.rs`).

use super::App;
use super::stylesheet::BLUE;
use crate::model::{Instrument, Track};
use crate::refinger::{self, Options, Refingered};
use egui::{Align, Align2, Color32, Layout, RichText, Vec2};

/// The window's state.
pub struct RefingerDlg {
    /// Only the selected beats (otherwise the whole part).
    pub selected: bool,
    /// Whether the hand is to stay near `fret`.
    pub near: bool,
    pub fret: u8,
    pub open_strings: bool,
    /// Alternating notes on different strings.
    pub apart: bool,
    /// The last result worked out, and what it was worked out from.
    made: Option<(Key, Refingered)>,
}

type Key = (bool, Option<u8>, bool, bool);

/// The most changed bars drawn in the preview.
const SHOWN: usize = 24;

/// The lines of tab of one bar, highest string first, the beats of `made` in
/// their new places.
fn tab(t: &Track, voice: usize, bar: usize, made: Option<&Refingered>) -> String {
    let mut lines = vec![String::from("|"); t.strings()];
    for (j, beat) in t.bars[bar].voice(voice).iter().enumerate() {
        let notes = made
            .and_then(|m| m.changes.iter().find(|c| c.bar == bar && c.beat == j))
            .map_or(&beat.notes, |c| &c.notes);
        for (s, line) in lines.iter_mut().enumerate() {
            let fret = notes.iter().find(|n| usize::from(n.string) == s);
            let text = fret.map_or_else(String::new, |n| n.fret.to_string());
            line.push_str(&format!("-{text:-<2}"));
        }
    }
    for line in &mut lines {
        line.push_str("-|");
    }
    lines.join("\n")
}

impl App {
    pub(super) fn open_refinger(&mut self) {
        if self.browse.show || self.doc.chart.is_some() {
            return;
        }
        if !self.tr().has_strings() {
            let name = self.tr().instrument.name();
            self.refuse(format!(
                "Re-finger needs tablature, which this track doesn\u{2019}t have ({name})."
            ));
            return;
        }
        self.refinger = Some(RefingerDlg {
            selected: self.selection().is_some(),
            near: false,
            fret: 5,
            open_strings: true,
            apart: self.tr().instrument == Instrument::Mandolin,
            made: None,
        });
    }

    pub(super) fn refingered(&self, d: &RefingerDlg) -> Refingered {
        refinger::refinger(
            self.tr(),
            Options {
                voice: self.doc.cursor.voice,
                span: d.selected.then(|| self.selection()).flatten(),
                around: d.near.then_some(d.fret),
                open_strings: d.open_strings,
                apart: d.apart,
            },
        )
    }

    pub(super) fn apply_refinger(&mut self, made: Refingered) {
        if made.moved == 0 {
            self.refuse("Nothing to move.");
            return;
        }
        let moved = made.moved;
        self.edit(move |s, t, _, _, _| {
            for c in made.changes {
                s.tracks[t].bars[c.bar].beats[c.beat].notes = c.notes;
            }
        });
        let notes = if moved == 1 {
            "one note".to_string()
        } else {
            format!("{moved} notes")
        };
        self.status = format!("Re-fingered: moved {notes}. Edit > Undo takes it back.");
    }

    pub(super) fn refinger_window(&mut self, ctx: &egui::Context) {
        let Some(mut dlg) = self.refinger.take() else {
            return;
        };
        let can_select = self.selection().is_some();
        dlg.selected &= can_select;
        // The window takes all input while it is open, so the score can't change
        // under it: the choices alone say when to work it out again.
        let key = (
            dlg.selected,
            dlg.near.then_some(dlg.fret),
            dlg.open_strings,
            dlg.apart,
        );
        let made = match dlg.made.take() {
            Some((k, made)) if k == key => made,
            _ => self.refingered(&dlg),
        };
        let t = self.tr();
        let voice = self.doc.cursor.voice;
        let mut bars: Vec<usize> = made.changes.iter().map(|c| c.bar).collect();
        bars.dedup();
        let (mut open, mut ok, mut cancel) = (true, false, false);
        egui::Window::new("Re-finger")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(super::widgets::DIALOG_W);
                ui.label(RichText::new("FOR").strong());
                ui.radio_value(&mut dlg.selected, false, format!("All of {}", t.name));
                ui.add_enabled_ui(can_select, |ui| ui.radio_value(&mut dlg.selected, true, "The selected beats"))
                    .response
                    .on_disabled_hover_text("Select some beats first");
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.checkbox(&mut dlg.near, "Stay around fret");
                    ui.add_enabled(dlg.near, egui::DragValue::new(&mut dlg.fret).range(1..=t.frets.max(1)));
                });
                ui.checkbox(&mut dlg.open_strings, "Use open strings freely");
                ui.checkbox(&mut dlg.apart, "Keep alternating notes apart")
                    .on_hover_text("Where a line keeps coming back to one note, play it on a different string from the others, so both can ring");
                ui.add_space(6.0);
                let found = match (made.moved, bars.len()) {
                    (0, _) => "Nothing to move: it is already placed this way.".to_string(),
                    (n, 1) => format!("Notes that move: {n}, in 1 bar."),
                    (n, b) => format!("Notes that move: {n}, in {b} bars."),
                };
                ui.label(RichText::new(found).strong());
                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    for &bar in bars.iter().take(SHOWN) {
                        ui.label(format!("Bar {}", bar + 1));
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(tab(t, voice, bar, None)).monospace().size(14.0).color(Color32::from_gray(160)));
                            ui.label("\u{2192}");
                            ui.label(RichText::new(tab(t, voice, bar, Some(&made))).monospace().size(14.0));
                        });
                    }
                    if bars.len() > SHOWN {
                        ui.label(format!("And {} more bars.", bars.len() - SHOWN));
                    }
                });
                ui.add_space(6.0);
                ui.label(RichText::new("The pitches stay the same. Slides, hammer-ons, bends and harmonics stay where they are.").size(12.0).color(Color32::from_gray(170)));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        cancel = ui.button("Cancel").clicked();
                        let go = egui::Button::new(RichText::new("Re-finger").color(Color32::WHITE)).fill(BLUE);
                        ok = ui.add_enabled(made.moved > 0, go).clicked();
                    });
                });
            });
        if ok {
            self.apply_refinger(made);
        } else if open && !cancel && !super::widgets::escape_pressed(ctx) {
            dlg.made = Some((key, made));
            self.refinger = Some(dlg);
        }
    }
}
