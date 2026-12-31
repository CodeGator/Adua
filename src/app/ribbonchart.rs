//! The ribbon while a chord chart shows: the groups of the chart's tabs, and the chart's File
//! backstage. A chart has only some of the score's tabs, and its own commands in them.

use super::ribbon::{Groups, big, big_menu};
use super::{App, Pending};
use crate::chart::{self, Kind};
use crate::chartnum::ChordsAs;
use egui::{RichText, Ui};
use egui_phosphor::regular as ph;

impl App {
    /// The chart's Edit tab.
    pub(super) fn chart_edit_groups(&mut self, ui: &mut Ui, g: &mut Groups) {
        let (can_undo, can_redo) = self
            .doc
            .chart
            .as_ref()
            .map(|s| (!s.undo.is_empty(), !s.redo.is_empty()))
            .unwrap_or((false, false));
        g.group(ui, "Undo", ph::ARROW_U_UP_LEFT, |ui| {
            if big(ui, ph::ARROW_U_UP_LEFT, "Undo", can_undo).clicked() {
                self.chart_undo();
            }
            if big(ui, ph::ARROW_U_UP_RIGHT, "Redo", can_redo).clicked() {
                self.chart_redo();
            }
        });
        g.group(ui, "Transpose", ph::ARROWS_DOWN_UP, |ui| {
            if big(ui, ph::ARROWS_DOWN_UP, "Transpose...", true).clicked() {
                self.open_transpose(None);
            }
            if big(ui, ph::KEY, "Key & Capo...", true).clicked() {
                self.open_keyfit();
            }
            if big(ui, ph::CARET_UP, "Half Step Up", true).clicked() {
                self.transpose_step(1);
            }
            if big(ui, ph::CARET_DOWN, "Half Step Down", true).clicked() {
                self.transpose_step(-1);
            }
        });
    }

    /// The chart's Section tab.
    pub(super) fn chart_section_groups(&mut self, ui: &mut Ui, g: &mut Groups) {
        let blocked = self.suggest_blocked();
        g.group(ui, "Sections", ph::BOOKMARK_SIMPLE, |ui| {
            big_menu(ui, ph::PLUS_SQUARE, "Add", true, |ui| {
                for k in Kind::ALL {
                    if ui.button(format!("Add {}", k.label())).clicked() {
                        self.chart_add_section(k);
                        ui.close();
                    }
                }
            });
            if big(ui, ph::COPY_SIMPLE, "Duplicate", true).clicked() {
                self.chart_duplicate();
            }
            if big(ui, ph::MINUS_SQUARE, "Delete", true).clicked() {
                self.chart_delete();
            }
            if big(ui, ph::LIST_PLUS, "Add to Map", true).clicked() {
                self.chart_map_add();
            }
        });
        g.group(ui, "Chords", ph::LIGHTBULB, |ui| {
            let r = big(ui, ph::LIGHTBULB, "Suggest Chords", blocked.is_none());
            if r.on_disabled_hover_text(blocked.unwrap_or_default())
                .clicked()
            {
                self.open_suggest_chords();
            }
        });
    }

    /// The chart's View tab.
    pub(super) fn chart_view_groups(&mut self, ui: &mut Ui, g: &mut Groups) {
        g.group(ui, "Show", ph::EYE, |ui| {
            if big(ui, ph::PRESENTATION, "Stage Mode", true).clicked() {
                let ctx = ui.ctx().clone();
                self.stage_open_chart(&ctx);
            }
            if big(ui, ph::GAUGE, "Tempo...", true).clicked()
                && let Some(st) = &mut self.doc.chart
            {
                st.tempo_open = true;
            }
            if big(ui, ph::GUITAR, "Chord Diagrams", true).clicked()
                && let Some(st) = &mut self.doc.chart
            {
                st.diagrams_open = true;
            }
        });
        g.group(ui, "Layout", ph::COLUMNS, |ui| {
            big_menu(ui, ph::MUSIC_NOTES, "Chords Shown As", true, |ui| {
                if let Some(st) = &mut self.doc.chart {
                    for how in ChordsAs::ALL {
                        if ui.radio(st.doc.chords_as == how, how.label()).clicked() {
                            st.doc.chords_as = how;
                            ui.close();
                        }
                    }
                    if chart::split_key(&st.doc.key).is_none() {
                        ui.label(RichText::new("Numbers need a key (CHART tab).").weak());
                    }
                }
            });
            big_menu(ui, ph::COLUMNS, "Columns", true, |ui| {
                if let Some(st) = &mut self.doc.chart {
                    for c in 1..=chart::MAX_COLUMNS {
                        let lab = if c == 1 {
                            "1 Column".to_string()
                        } else {
                            format!("{c} Columns")
                        };
                        if ui.radio(st.doc.look.columns == c, lab).clicked() {
                            st.doc.look.columns = c;
                            ui.close();
                        }
                    }
                }
            });
        });
        g.group(ui, "Zoom", ph::MAGNIFYING_GLASS_PLUS, |ui| {
            if let Some(st) = &mut self.doc.chart {
                if big(ui, ph::MAGNIFYING_GLASS_PLUS, "Zoom In", true).clicked() {
                    st.zoom = (st.zoom * 1.1).min(3.0);
                }
                if big(ui, ph::MAGNIFYING_GLASS_MINUS, "Zoom Out", true).clicked() {
                    st.zoom = (st.zoom / 1.1).max(0.4);
                }
            }
        });
    }

    /// The chart's Tools tab.
    pub(super) fn chart_tools_groups(&mut self, ui: &mut Ui, g: &mut Groups) {
        g.group(ui, "Music", ph::MUSIC_NOTES, |ui| {
            if big(ui, ph::PIANO_KEYS, "Chords & Scales", true).clicked() {
                self.open_chord_scales(super::chordscales::Mode::Chords);
            }
            if big(ui, ph::CIRCLE_DASHED, "Circle of Fifths", true).clicked() {
                self.open_circle();
            }
            if big(ui, ph::EAR, "Ear Training", true).clicked() {
                self.open_ear_training();
            }
            if big(ui, ph::LIST_NUMBERS, "Set List", true).clicked() {
                self.open_set_list(None);
            }
        });
    }

    /// The chart's File backstage list.
    pub(super) fn chart_backstage_list(
        &mut self,
        ui: &mut Ui,
        list: &mut super::ribbon::BackstageList,
    ) {
        if list.run(ui, "New Song", true) {
            self.request(Pending::New);
            list.done = true;
        }
        if list.run(ui, "New Chord Chart", true) {
            self.request(Pending::NewChart);
            list.done = true;
        }
        if list.run(ui, "Open...", true) {
            self.request(Pending::Open);
            list.done = true;
        }
        if list.run(ui, "Browse", true) {
            self.browse.show = true;
            list.done = true;
        }
        ui.separator();
        if list.run(ui, "Save", true) {
            self.save_chart(false);
            list.done = true;
        }
        if list.run(ui, "Save As...", true) {
            self.save_chart(true);
            list.done = true;
        }
        if list.run(ui, "Close", true) {
            self.request(Pending::Close);
            list.done = true;
        }
        ui.separator();
        list.show(ui, "Import", super::ribbon::Page::Import, true);
        list.show(ui, "Export", super::ribbon::Page::Export, true);
        if list.run(ui, "Print...", true) {
            self.print_song();
            list.done = true;
        }
        ui.separator();
        if list.run(ui, "Stylesheet...", true) {
            self.open_chart_style(0);
            list.done = true;
        }
        if list.run(ui, "Preferences...", true) {
            self.open_prefs();
            list.done = true;
        }
        if list.run(ui, "Quit", true) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// What the chart's Import and Export pages list.
    pub(super) fn chart_backstage_page(&mut self, ui: &mut Ui, page: super::ribbon::Page) {
        use super::ribbon::Page;
        match page {
            Page::Import => {
                if ui.button("ChordPro...").clicked() {
                    self.import_chordpro_dialog();
                }
            }
            Page::Export => {
                let tip = "Words and chords as text, for other song apps. Colours, the stylesheet and tempo changes aren't kept.";
                if ui.button("ChordPro...").on_hover_text(tip).clicked() {
                    self.export_chordpro();
                }
                if ui.button("PDF...").clicked() {
                    self.open_export(super::printing::ExportKind::Pdf);
                }
                if ui.button("PNG...").clicked() {
                    self.open_export(super::printing::ExportKind::Png);
                }
            }
            _ => {}
        }
    }
}
