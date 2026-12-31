//! The menu bar, laid out like the original's menus.

use super::App;
use super::popups::Popup;
use super::shortcuts::{Act, sc};
use crate::model::*;
use crate::num;
use egui::{Key, Modifiers, Response, Ui};

fn item(ui: &mut Ui, label: &str, sc: &str) -> Response {
    ui.add(egui::Button::new(label).shortcut_text(sc))
}

/// A menu item that can be greyed out; true when clicked.
pub(super) fn item_if(ui: &mut Ui, on: bool, label: &str, sc: &str) -> bool {
    ui.add_enabled(on, egui::Button::new(label).shortcut_text(sc))
        .clicked()
}

/// The left margin of a menu with on/off items, where their ticks go.
const TICK_COLUMN: f32 = 20.0;

/// Called first in a menu that has `check` items, so that all its items line up: each gets the
/// same left margin, ticked or not.
fn tick_column(ui: &mut Ui) {
    ui.spacing_mut().button_padding.x = TICK_COLUMN;
}

/// A menu item for something that is on or off, with a tick in the margin while it is on.
fn check(ui: &mut Ui, on: bool, label: &str, sc: &str) -> Response {
    let resp = item(ui, label, sc);
    if on {
        let at = egui::pos2(resp.rect.left() + TICK_COLUMN * 0.5, resp.rect.center().y);
        let font = egui::TextStyle::Button.resolve(ui.style());
        ui.painter().text(
            at,
            egui::Align2::CENTER_CENTER,
            "\u{2714}",
            font,
            ui.style().interact(&resp).text_color(),
        );
    }
    resp
}

impl App {
    /// File > Import: song files from other programs, as in Guitar Pro 8.
    pub(super) fn import_menu(&mut self, ui: &mut Ui) {
        if ui
            .button("ChordPro...")
            .on_hover_text("A song as words and chords, opened as a chord chart")
            .clicked()
        {
            self.import_chordpro_dialog();
            ui.close();
        }
        if ui.button("MIDI...").clicked() {
            self.import_midi_dialog();
            ui.close();
        }
        if ui
            .button("MusicXML...")
            .on_hover_text(".musicxml, .xml or compressed .mxl")
            .clicked()
        {
            self.import_musicxml_dialog();
            ui.close();
        }
        if ui
            .button("ASCII...")
            .on_hover_text("Text tab, added to the song as a new track")
            .clicked()
        {
            self.import_ascii_dialog();
            ui.close();
        }
        if ui
            .button("PowerTab...")
            .on_hover_text("Power Tab 1.5 and 1.7 files (.ptb)")
            .clicked()
        {
            self.import_powertab_dialog();
            ui.close();
        }
        if ui
            .button("TablEdit...")
            .on_hover_text("TablEdit files (.tef), version 3 (TablEdit 2.x and later)")
            .clicked()
        {
            self.import_tabledit_dialog();
            ui.close();
        }
    }

    /// File > Export: the song in other formats, as in Guitar Pro 8.
    pub(super) fn export_menu(&mut self, ui: &mut Ui) {
        if ui.button("GPX...").on_hover_text("Guitar Pro 6").clicked() {
            self.export_gpx();
            ui.close();
        }
        if ui.button("GP5...").on_hover_text("Guitar Pro 5").clicked() {
            self.export_gp5();
            ui.close();
        }
        if ui.button("MIDI...").clicked() {
            self.export_midi();
            ui.close();
        }
        if ui
            .button("ASCII...")
            .on_hover_text("Text tab of the selected track")
            .clicked()
        {
            self.export_ascii();
            ui.close();
        }
        if ui.button("MusicXML...").clicked() {
            self.export_musicxml();
            ui.close();
        }
        if ui.button("PDF...").clicked() {
            self.open_export(super::printing::ExportKind::Pdf);
            ui.close();
        }
        if ui.button("SVG...").clicked() {
            self.open_export(super::printing::ExportKind::Svg);
            ui.close();
        }
        if ui.button("PNG...").clicked() {
            self.open_export(super::printing::ExportKind::Png);
            ui.close();
        }
        if ui
            .button("Audio...")
            .on_hover_text("A WAV recording of the song, played by Adua")
            .clicked()
        {
            self.export_wav();
            ui.close();
        }
    }

    pub(super) fn bar_menu(&mut self, ui: &mut Ui) {
        tick_column(ui);
        let mb = self.doc.song.master[self.doc.cursor.bar].clone();
        if item(ui, "Insert Bar", &sc(Act::InsertBar)).clicked() {
            self.insert_bar(self.doc.cursor.bar);
            ui.close();
        }
        if item_if(
            ui,
            self.doc.song.bar_count() > 1,
            "Delete Bar",
            &sc(Act::DeleteBar),
        ) {
            self.delete_bar(self.doc.cursor.bar);
            ui.close();
        }
        if item(ui, "Multirest", &sc(Act::Multirest)).clicked() {
            self.toggle_multirest();
            ui.close();
        }
        ui.separator();
        if item(ui, "Key Signature...", &sc(Act::KeySig)).clicked() {
            self.open_popup(Popup::KeySig);
            ui.close();
        }
        if item(ui, "Time Signature...", &sc(Act::TimeSig)).clicked() {
            self.open_popup(Popup::TimeSig);
            ui.close();
        }
        if item(ui, "Tempo...", &sc(Act::Automations)).clicked() {
            self.open_automations(self.doc.cursor.bar);
            ui.close();
        }
        if check(ui, mb.triplet_feel, "Triplet Feel", &sc(Act::TripletFeel)).clicked() {
            self.bar_edit(|m| m.triplet_feel = !m.triplet_feel);
            ui.close();
        }
        if check(ui, mb.double_bar, "Double Barline", "").clicked() {
            self.bar_edit(|m| m.double_bar = !m.double_bar);
            ui.close();
        }
        ui.separator();
        if check(ui, mb.repeat_open, "Repeat Open", &sc(Act::RepeatOpen)).clicked() {
            self.bar_edit(|m| m.repeat_open = !m.repeat_open);
            ui.close();
        }
        if check(ui, mb.endings != 0, "Alternate Endings...", "").clicked() {
            self.open_popup(Popup::Endings);
            ui.close();
        }
        if check(
            ui,
            mb.repeat_close > 0,
            "Repeat Close...",
            &sc(Act::RepeatClose),
        )
        .clicked()
        {
            self.open_popup(Popup::Repeat);
            ui.close();
        }
        if check(
            ui,
            mb.direction_target != DirTarget::None || mb.direction_jump != DirJump::None,
            "Directions...",
            "D",
        )
        .clicked()
        {
            self.tools.directions_open = true;
            ui.close();
        }
        ui.separator();
        let breaks = self.doc.song.layout_at(self.doc.cursor.bar).line_break;
        if check(ui, breaks, "Force Break Line", &sc(Act::ForceBreak)).clicked() {
            self.toggle_line_break();
            ui.close();
        }
    }

    pub(super) fn note_menu(&mut self, ui: &mut Ui) {
        tick_column(ui);
        let cur = self.cur_beat().clone();
        let has = !cur.is_rest();
        let n = cur
            .note_on(num::fit::<u8>(self.doc.cursor.string))
            .or(cur.notes.first())
            .cloned()
            .unwrap_or_default();
        if item(ui, "Insert a Beat", &sc(Act::InsertBeat)).clicked() {
            self.insert_beat();
            ui.close();
        }
        if item(ui, "Delete the Beats", &sc(Act::DeleteBeats)).clicked() {
            self.delete_beats();
            ui.close();
        }
        if item(ui, "Audio Note Settings...", &sc(Act::AudioNoteSettings)).clicked() {
            self.open_audio_notes();
            ui.close();
        }
        ui.separator();
        ui.menu_button("Duration", |ui| {
            tick_column(ui);
            for d in Dur::ALL {
                if check(ui, cur.dur == d, d.name(), "").clicked() {
                    self.set_duration(d);
                    ui.close();
                }
            }
            ui.separator();
            if check(ui, cur.dotted, "Dotted", &sc(Act::Dotted)).clicked() {
                self.beat_edit(|b| {
                    b.dotted = !b.dotted;
                    b.double_dot = false;
                });
            }
            if check(ui, cur.double_dot, "Double Dotted", "").clicked() {
                self.beat_edit(|b| {
                    b.double_dot = !b.double_dot;
                    b.dotted = false;
                });
            }
            ui.separator();
            for k in [3u8, 5, 6, 7, 9] {
                if check(ui, cur.tuplet == k, &format!("Tuplet {k}"), "").clicked() {
                    self.beat_edit(|b| b.tuplet = if b.tuplet == k { 0 } else { k });
                }
            }
        });
        ui.menu_button("Dynamic", |ui| {
            tick_column(ui);
            for d in Dynamic::ALL {
                if check(ui, cur.dynamic == d, d.label(), "").clicked() {
                    self.beat_edit(|b| b.dynamic = d);
                    ui.close();
                }
            }
        });
        ui.separator();
        ui.add_enabled_ui(has, |ui| {
            if check(ui, n.ghost, "Ghost Note", &sc(Act::Ghost)).clicked() {
                self.toggle_note_flag("Ghost note", |n| &mut n.ghost);
                ui.close();
            }
            if check(ui, n.accent, "Accented Note", &sc(Act::Accent)).clicked() {
                self.toggle_note_flag("Accent", |n| &mut n.accent);
                ui.close();
            }
            if check(
                ui,
                n.heavy_accent,
                "Heavily Accented Note",
                &sc(Act::HeavyAccent),
            )
            .clicked()
            {
                self.toggle_note_flag("Heavy accent", |n| &mut n.heavy_accent);
                ui.close();
            }
            if check(ui, n.staccato, "Staccato", &sc(Act::Staccato)).clicked() {
                self.toggle_note_flag("Staccato", |n| &mut n.staccato);
                ui.close();
            }
            ui.separator();
            if check(ui, n.tie, "Tie Note", &sc(Act::TieNote)).clicked() {
                self.toggle_note_flag("Tie", |n| &mut n.tie);
                ui.close();
            }
        });
        if item(ui, "Rest", &sc(Act::Rest)).clicked() {
            self.key(Key::R, Modifiers::NONE, 0.0);
            ui.close();
        }
        if check(ui, cur.fermata, "Fermata", &sc(Act::Fermata)).clicked() {
            self.beat_edit(|b| b.fermata = !b.fermata);
            ui.close();
        }
        // A fermata's sign and how long it holds, as Guitar Pro keeps them.
        ui.add_enabled_ui(cur.fermata, |ui| {
            ui.menu_button("Fermata Length", |ui| {
                tick_column(ui);
                for (label, kind, len) in [
                    ("Short", 1u8, 0.0f32),
                    ("Medium", 0, Beat::FERMATA_MEDIUM),
                    ("Long", 2, 1.0),
                ] {
                    if check(ui, cur.fermata_kind() == kind, label, "").clicked() {
                        self.beat_edit(|b| b.fermata_len = len);
                        ui.close();
                    }
                }
            });
        });
        ui.separator();
        ui.add_enabled_ui(has, |ui| {
            ui.menu_button("Accidentals", |ui| {
                tick_column(ui);
                for (v, l) in [
                    (0u8, "Automatic"),
                    (1, "Sharps (\u{266F})"),
                    (2, "Flats (\u{266D})"),
                ] {
                    if check(ui, n.spell == v, l, "").clicked() {
                        self.note_edit(|x| x.spell = v);
                        ui.close();
                    }
                }
            });
            if item(ui, "One Semitone Down", &sc(Act::SemitoneDown)).clicked() {
                self.transpose(-1);
                ui.close();
            }
            if item(ui, "One Semitone Up", &sc(Act::SemitoneUp)).clicked() {
                self.transpose(1);
                ui.close();
            }
            if item(ui, "One Octave Down", &sc(Act::OctaveDown)).clicked() {
                self.shift_octave(-1);
                ui.close();
            }
            if item(ui, "One Octave Up", &sc(Act::OctaveUp)).clicked() {
                self.shift_octave(1);
                ui.close();
            }
        });
        ui.separator();
        if check(
            ui,
            cur.pick == PickStroke::Down,
            "Pickstroke Down",
            &sc(Act::PickDown),
        )
        .clicked()
        {
            self.beat_edit(|b| {
                b.pick = if b.pick == PickStroke::Down {
                    PickStroke::None
                } else {
                    PickStroke::Down
                }
            });
            ui.close();
        }
        if check(
            ui,
            cur.pick == PickStroke::Up,
            "Pickstroke Up",
            &sc(Act::PickUp),
        )
        .clicked()
        {
            self.beat_edit(|b| {
                b.pick = if b.pick == PickStroke::Up {
                    PickStroke::None
                } else {
                    PickStroke::Up
                }
            });
            ui.close();
        }
        ui.separator();
        if item(ui, "Chord...", &sc(Act::Chord)).clicked() {
            self.open_chord_tool();
            ui.close();
        }
        if item(ui, "Text...", &sc(Act::Text)).clicked() {
            self.open_popup(Popup::Text);
            ui.close();
        }
        ui.separator();
        ui.menu_button("Octave Sign", |ui| {
            tick_column(ui);
            for (v, l) in [
                (0i8, "None"),
                (1, "8va"),
                (2, "15ma"),
                (-1, "8vb"),
                (-2, "15mb"),
            ] {
                if check(ui, cur.ottava == v, l, "").clicked() {
                    self.beat_edit(|b| b.ottava = v);
                    ui.close();
                }
            }
        });
    }

    pub(super) fn effects_menu(&mut self, ui: &mut Ui) {
        tick_column(ui);
        let cur = self.cur_beat().clone();
        let has = !cur.is_rest();
        let n = cur
            .note_on(num::fit::<u8>(self.doc.cursor.string))
            .or(cur.notes.first())
            .cloned()
            .unwrap_or_default();
        ui.add_enabled_ui(has, |ui| {
            ui.menu_button("Grace Note", |ui| {
                tick_column(ui);
                if check(ui, n.grace.is_none(), "None", "").clicked() {
                    self.note_edit(|x| x.grace = None);
                    ui.close();
                }
                if check(ui, n.grace.is_some(), "Before the Beat", "").clicked() {
                    self.note_edit(|x| x.grace = Some(x.fret.saturating_sub(2)));
                    ui.close();
                }
            });
            if item(ui, "Grace Note Fret...", "").clicked() {
                self.open_popup(Popup::Grace);
                ui.close();
            }
            if check(ui, n.trill > 0, "Trill...", &sc(Act::Trill)).clicked() {
                self.open_popup(Popup::Trill);
                ui.close();
            }
        });
        ui.menu_button("Tremolo", |ui| {
            tick_column(ui);
            if check(ui, cur.tremolo, "Tremolo Picking", "").clicked() {
                self.beat_edit(|b| b.tremolo = !b.tremolo);
                ui.close();
            }
        });
        ui.separator();
        ui.add_enabled_ui(has, |ui| {
            if check(ui, n.let_ring, "Let Ring", &sc(Act::LetRing)).clicked() {
                self.toggle_note_flag("Let ring", |n| &mut n.let_ring);
                ui.close();
            }
            if check(ui, n.hammer, "Hammer On / Pull Off", &sc(Act::Hammer)).clicked() {
                self.toggle_note_flag("Hammer-on / pull-off", |n| &mut n.hammer);
                ui.close();
            }
        });
        if check(
            ui,
            cur.technique == Technique::Tap,
            "Tapping",
            &sc(Act::Tapping),
        )
        .clicked()
        {
            self.beat_edit(|b| {
                b.technique = if b.technique == Technique::Tap {
                    Technique::None
                } else {
                    Technique::Tap
                }
            });
            ui.close();
        }
        ui.separator();
        if check(ui, cur.technique == Technique::Slap, "Slap", &sc(Act::Slap)).clicked() {
            self.beat_edit(|b| {
                b.technique = if b.technique == Technique::Slap {
                    Technique::None
                } else {
                    Technique::Slap
                }
            });
            ui.close();
        }
        if check(ui, cur.technique == Technique::Pop, "Pop", "").clicked() {
            self.beat_edit(|b| {
                b.technique = if b.technique == Technique::Pop {
                    Technique::None
                } else {
                    Technique::Pop
                }
            });
            ui.close();
        }
        ui.separator();
        ui.add_enabled_ui(has, |ui| {
            if check(ui, n.dead, "Dead Note", &sc(Act::DeadNote)).clicked() {
                self.toggle_note_flag("Dead note", |n| &mut n.dead);
                ui.close();
            }
            if check(ui, n.palm_mute, "Palm Mute on Note", &sc(Act::PalmMuteNote)).clicked() {
                self.toggle_note_flag("Palm mute", |n| &mut n.palm_mute);
                ui.close();
            }
            ui.separator();
            if check(ui, n.bend > 0, "Bend...", &sc(Act::Bend)).clicked() {
                self.open_popup(Popup::Bend);
                ui.close();
            }
            if check(ui, cur.fx.whammy, "Whammy Bar...", "").clicked() {
                self.open_popup(Popup::Whammy);
                ui.close();
            }
            ui.menu_button("Slide", |ui| {
                tick_column(ui);
                if check(ui, n.slide, "Legato Slide", &sc(Act::Slide)).clicked() {
                    self.toggle_note_flag("Slide", |n| &mut n.slide);
                    ui.close();
                }
                if check(ui, n.slide_in, "Slide In from Below", "").clicked() {
                    self.toggle_note_flag("Slide in", |n| &mut n.slide_in);
                    ui.close();
                }
                if check(ui, n.slide_out, "Slide Out Downwards", "").clicked() {
                    self.toggle_note_flag("Slide out", |n| &mut n.slide_out);
                    ui.close();
                }
            });
            ui.menu_button("Vibrato", |ui| {
                tick_column(ui);
                if check(ui, n.vibrato, "Slight", &sc(Act::Vibrato)).clicked() {
                    self.toggle_note_flag("Vibrato", |n| &mut n.vibrato);
                    ui.close();
                }
                if check(ui, n.wide_vibrato, "Wide", "").clicked() {
                    self.toggle_note_flag("Wide vibrato", |n| &mut n.wide_vibrato);
                    ui.close();
                }
            });
            ui.separator();
            if check(
                ui,
                n.harmonic,
                "Natural Harmonic",
                &sc(Act::NaturalHarmonic),
            )
            .clicked()
            {
                self.toggle_note_flag("Natural harmonic", |n| &mut n.harmonic);
                ui.close();
            }
            for (kind, name, shortcut) in [
                (1u8, "Artificial Harmonic", sc(Act::ArtificialHarmonic)),
                (2, "Tapped Harmonic", String::new()),
                (9, "Pinch Harmonic", String::new()),
                (3, "Semi Harmonic", String::new()),
            ] {
                let on = if kind == 9 {
                    n.pinch_harmonic
                } else {
                    n.fx.art_harmonic == kind
                };
                if check(ui, on, name, &shortcut).clicked() {
                    self.toggle_art_harmonic(kind);
                    ui.close();
                }
            }
        });
        ui.separator();
        if check(
            ui,
            cur.stroke == Stroke::Down,
            "Brush Downstroke",
            &sc(Act::BrushDown),
        )
        .clicked()
        {
            self.beat_edit(|b| {
                b.stroke = if b.stroke == Stroke::Down {
                    Stroke::None
                } else {
                    Stroke::Down
                }
            });
            ui.close();
        }
        if check(
            ui,
            cur.stroke == Stroke::Up,
            "Brush Upstroke",
            &sc(Act::BrushUp),
        )
        .clicked()
        {
            self.beat_edit(|b| {
                b.stroke = if b.stroke == Stroke::Up {
                    Stroke::None
                } else {
                    Stroke::Up
                }
            });
            ui.close();
        }
        ui.separator();
        if check(ui, cur.fade_in, "Fade In", &sc(Act::FadeIn)).clicked() {
            self.beat_edit(|b| b.fade_in = !b.fade_in);
            ui.close();
        }
    }
}
