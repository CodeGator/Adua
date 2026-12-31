//! The edition palette (left) and the settings panel (right).

use super::panels::BLUE;
use super::{App, InspectorTab};
use crate::model::*;
use crate::num;
use adua_formats::gpeffects::ChainSlot;
use adua_model::effects::{Effect, EffectKind};
use egui::{Align2, Color32, FontFamily, FontId, Pos2, Rect, RichText, Sense, Ui, Vec2};

/// The ground of a sound's card.
const CARD: Color32 = Color32::from_rgb(58, 62, 74);

fn heading(ui: &mut Ui, t: &str) {
    ui.add_space(6.0);
    ui.label(
        RichText::new(t)
            .size(15.0)
            .family(FontFamily::Name("bold".into()))
            .color(Color32::from_gray(235)),
    );
    ui.add_space(2.0);
}

fn field_label(ui: &mut Ui, t: &str) {
    ui.label(RichText::new(t).size(12.5).color(Color32::from_gray(215)));
}

impl App {
    /// Applies a change to the note under the cursor (or every note of the beat).
    pub(super) fn note_edit(&mut self, f: impl Fn(&mut Note)) {
        // With a selection, every selected note changes.
        if let Some((sa, sb)) = self.selection() {
            self.edit(|s, t, _, _, _| {
                for (bi, bar) in s.tracks[t]
                    .bars
                    .iter_mut()
                    .enumerate()
                    .take(sb.0 + 1)
                    .skip(sa.0)
                {
                    let beats = &mut bar.beats;
                    let from = if bi == sa.0 { sa.1 } else { 0 };
                    let to = if bi == sb.0 {
                        sb.1
                    } else {
                        beats.len().saturating_sub(1)
                    };
                    for beat in beats.iter_mut().take(to + 1).skip(from) {
                        for n in &mut beat.notes {
                            f(n);
                        }
                    }
                }
            });
            return;
        }
        if self.cur_beat().is_rest() {
            self.refuse("Put a note on this beat first.");
            return;
        }
        let on_string = self
            .cur_beat()
            .note_on(num::fit::<u8>(self.doc.cursor.string))
            .is_some()
            && (self.doc.cursor.std.is_none() || self.note_at_std().is_some());
        self.edit(|s, t, b, j, st| {
            let beat = &mut s.tracks[t].bars[b].beats[j];
            if on_string {
                if let Some(n) = beat.note_on_mut(num::fit::<u8>(st)) {
                    f(n);
                }
            } else {
                for n in &mut beat.notes {
                    f(n);
                }
            }
        });
    }

    pub(super) fn beat_edit(&mut self, f: impl Fn(&mut Beat)) {
        // With a selection, every selected beat changes.
        if let Some((sa, sb)) = self.selection() {
            self.edit(|s, t, _, _, _| {
                for (bi, bar) in s.tracks[t]
                    .bars
                    .iter_mut()
                    .enumerate()
                    .take(sb.0 + 1)
                    .skip(sa.0)
                {
                    let beats = &mut bar.beats;
                    let from = if bi == sa.0 { sa.1 } else { 0 };
                    let to = if bi == sb.0 {
                        sb.1
                    } else {
                        beats.len().saturating_sub(1)
                    };
                    for beat in beats.iter_mut().take(to + 1).skip(from) {
                        f(beat);
                    }
                }
            });
            return;
        }
        self.edit(|s, t, b, j, _| f(&mut s.tracks[t].bars[b].beats[j]));
    }

    /// Forces a stem direction (0 automatic, 1 up, 2 down) on the selected beats, or the current one.
    /// As in Guitar Pro, a beamed group shares it, so every beat of a group a chosen beat is in takes it.
    pub(super) fn stem_edit(&mut self, v: u8) {
        let sel = self.selection();
        self.edit(move |s, t, b, j, _| {
            let spans: Vec<(usize, usize, usize)> = match sel {
                Some((sa, sb)) => (sa.0..=sb.0)
                    .map(|bi| {
                        (
                            bi,
                            if bi == sa.0 { sa.1 } else { 0 },
                            if bi == sb.0 { sb.1 } else { usize::MAX },
                        )
                    })
                    .collect(),
                None => vec![(b, j, j)],
            };
            for (bi, from, to) in spans {
                let mb = s.master[bi].clone();
                force_stem(&mut s.tracks[t].bars[bi], &mb, from, to, v);
            }
        });
    }

    pub(super) fn bar_edit(&mut self, f: impl FnOnce(&mut MasterBar)) {
        self.edit(|s, _, b, _, _| f(&mut s.master[b]));
    }

    /// Force Break Line, for the view being shown (a track shown alone has its own lines).
    pub(super) fn toggle_line_break(&mut self) {
        self.edit(|s, _, b, _, _| {
            s.edit_layout(|s| s.master[b].line_break = !s.master[b].line_break)
        });
    }

    pub(super) fn inspector_ui(&mut self, ui: &mut Ui) {
        // Tabs across the top.
        let tabs = [(InspectorTab::Song, "SONG"), (InspectorTab::Track, "TRACK")];
        let full = ui.available_rect_before_wrap();
        let tw = full.width() / tabs.len() as f32;
        let (tr, _) = ui.allocate_exact_size(Vec2::new(full.width(), 26.0), Sense::hover());
        for (i, (t, lab)) in tabs.iter().enumerate() {
            let r = Rect::from_min_size(
                Pos2::new(tr.left() + i as f32 * tw, tr.top()),
                Vec2::new(tw, 26.0),
            );
            let resp = ui.interact(r, ui.id().with(("insp_tab", i)), Sense::click());
            let sel = self.inspector == *t;
            ui.painter().rect_filled(
                r,
                0.0,
                if sel {
                    BLUE
                } else if resp.hovered() {
                    Color32::from_rgb(66, 70, 80)
                } else {
                    Color32::from_rgb(54, 58, 67)
                },
            );
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                *lab,
                FontId::new(11.5, FontFamily::Name("bold".into())),
                Color32::WHITE,
            );
            if resp.clicked() {
                self.inspector = *t;
            }
        }
        egui::ScrollArea::vertical().id_salt("insp").show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(10, 4))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.inspector_body(ui);
                });
        });
    }

    fn inspector_body(&mut self, ui: &mut Ui) {
        let before = self.doc.song.clone();
        let mut changed = false;
        let fw = ui.available_width();
        match self.inspector {
            InspectorTab::Song => {
                changed |= self.inspector_song(ui, fw);
            }
            InspectorTab::Track => {
                changed |= self.inspector_track(ui, fw);
            }
        }
        if changed {
            self.doc.history.undo.push(before);
            self.doc.history.redo.clear();
            self.doc.dirty = true;
            self.doc.song.normalize();
            self.clamp_cursor();
            self.play.total_secs = self.song_seconds();
        }
    }

    /// The Track tab: information, sounds, interpretation and MIDI.
    fn inspector_track(&mut self, ui: &mut Ui, fw: f32) -> bool {
        let mut changed = false;
        let ti = self.doc.cursor.track;
        let mut play_tune = false;
        let t = &mut self.doc.song.tracks[ti];
        let (old_tuning, old_capo) = (t.tuning.clone(), t.capo);
        changed |= Self::track_information(t, ui, fw, self.demo.icon_menu_open);
        ui.horizontal(|ui| {
            field_label(ui, "Instrument:");
            egui::ComboBox::from_id_salt("inst")
                .width(fw - 90.0)
                .selected_text(t.instrument.name())
                .show_ui(ui, |ui| {
                    for k in InstrumentType::ALL {
                        ui.label(
                            RichText::new(k.name().to_uppercase())
                                .small()
                                .color(Color32::from_gray(140)),
                        );
                        for i in k.instruments() {
                            if ui
                                .selectable_label(t.instrument == i, format!("   {}", i.name()))
                                .clicked()
                                && t.instrument != i
                            {
                                t.set_instrument(i);
                                changed = true;
                            }
                        }
                    }
                });
        });
        heading(ui, "MUSICAL NOTATION");
        let kind = t.kind();
        ui.horizontal(|ui| {
            field_label(ui, "Notation:");
            ui.spacing_mut().item_spacing.x = 2.0;
            let strings = kind == InstrumentType::Stringed;
            // Tablature, standard notation, then the kinds not built yet.
            let drums = kind == InstrumentType::Drums;
            let tab = if drums {
                // A drum track's tab button is Guitar Pro 8's picture: three lines with a 5.
                super::icons::notation_button(
                    ui,
                    t.drum_tab(),
                    true,
                    32.0,
                    super::icons::icon_drum_tab,
                )
            } else {
                ui.add_enabled(
                    strings,
                    egui::Button::selectable(t.has_tab(), "TAB").frame_when_inactive(true),
                )
            };
            if tab
                .on_hover_text(if drums {
                    "Drum tab: each drum's number on a line"
                } else {
                    "Tablature"
                })
                .on_disabled_hover_text("Only stringed instruments and drums have tablature")
                .clicked()
            {
                t.show_tab = !t.show_tab;
                if !t.show_std && !t.show_tab && !t.show_num {
                    t.show_std = true;
                }
                changed = true;
            }
            let std_on = crate::score::staves(t, crate::score::Notation::Both).0;
            if super::icons::notation_button(ui, std_on, true, 30.0, super::icons::icon_standard)
                .on_hover_text(if kind == InstrumentType::Drums {
                    "Percussion staff"
                } else {
                    "Standard notation"
                })
                .clicked()
                && (strings || crate::score::has_numbered(t))
            {
                t.show_std = !std_on;
                if !t.show_std && !t.has_tab() && !t.show_num {
                    t.show_tab = true;
                }
                changed = true;
            }
            super::icons::notation_button(ui, false, false, 30.0, super::icons::icon_slash)
                .on_disabled_hover_text("Slash notation isn't available yet");
            // Drums have neither numbered notation nor a grand staff, so their buttons are not shown.
            if !drums
                && ui
                    .add(
                        egui::Button::selectable(t.show_num, "2")
                            .frame_when_inactive(true)
                            .min_size(Vec2::new(18.0, 0.0)),
                    )
                    .on_hover_text("Numbered (jianpu) notation")
                    .clicked()
            {
                t.show_num = !t.show_num;
                // One kind of notation always stays on.
                if !t.show_num && !t.show_std && !t.has_tab() {
                    t.show_std = true;
                }
                changed = true;
            }
            if drums {
                return;
            }
            ui.add_space(4.0);
            // One staff or a grand staff (keyboards).
            let keys = kind == InstrumentType::Keyboard;
            if ui
                .add(
                    egui::Button::selectable(!t.grand(), "\u{25AD}")
                        .frame_when_inactive(true)
                        .min_size(Vec2::new(20.0, 0.0)),
                )
                .on_hover_text("Single staff")
                .clicked()
                && t.grand_staff
            {
                t.grand_staff = false;
                changed = true;
            }
            let g = ui.add_enabled(
                keys,
                egui::Button::selectable(t.grand(), "\u{2630}")
                    .frame_when_inactive(true)
                    .min_size(Vec2::new(20.0, 0.0)),
            );
            if g.on_hover_text("Grand staff: two staves joined by a brace")
                .on_disabled_hover_text("Only keyboards use a grand staff")
                .clicked()
                && !t.grand_staff
            {
                t.grand_staff = true;
                changed = true;
            }
        });
        let mut open_tuning = false;
        if kind == InstrumentType::Stringed {
            ui.horizontal(|ui| {
                field_label(ui, "Tuning:");
                let names: String = t
                    .tuning
                    .iter()
                    .rev()
                    .map(|&n| pitch_name(n, t.tuning_flat))
                    .collect::<Vec<_>>()
                    .join(" ");
                let label = if t.capo > 0 {
                    format!("\u{2699}  {names}   capo {}", t.capo)
                } else {
                    format!("\u{2699}  {names}")
                };
                if ui
                    .add(egui::Button::new(label).min_size(Vec2::new(fw - 100.0, 0.0)))
                    .on_hover_text("Tuning and capo")
                    .clicked()
                {
                    open_tuning = true;
                }
                if ui
                    .button("\u{25B6}")
                    .on_hover_text("Play the open strings")
                    .clicked()
                {
                    play_tune = true;
                }
            });
        }
        if kind != InstrumentType::Drums {
            if self.show_transposition {
                changed |= transposition_rows(ui, t);
            }
            ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                let label = if self.show_transposition {
                    "Less \u{25B4}"
                } else {
                    "More \u{25BE}"
                };
                if ui
                    .button(label)
                    .on_hover_text("Transposition tonality")
                    .clicked()
                {
                    self.show_transposition = !self.show_transposition;
                }
            });
        }
        if self.keep_pitch && (t.tuning != old_tuning || t.capo != old_capo) {
            super::actions::refit_track(t, &old_tuning, old_capo);
        }
        changed |= sounds_heading(ui, t, &mut self.tools.sound_changes_open);
        changed |= engine_switch(ui, t);
        changed |= sound_rows(ui, t, fw, &mut self.open_sound);
        heading(ui, "INTERPRETATION");
        egui::Grid::new("interp")
            .num_columns(2)
            .spacing(Vec2::new(8.0, 6.0))
            .show(ui, |ui| {
                field_label(ui, "Playing style:");
                let cur = (t.playing_style as usize).min(PLAYING_STYLES.len() - 1);
                egui::ComboBox::from_id_salt("style")
                    .width(90.0)
                    .selected_text(PLAYING_STYLES[cur].0)
                    .show_ui(ui, |ui| {
                        for (k, (name, _)) in PLAYING_STYLES.iter().enumerate() {
                            if ui.selectable_label(cur == k, *name).clicked() && cur != k {
                                t.playing_style = num::fit::<u8>(k);
                                changed = true;
                            }
                        }
                    });
                ui.end_row();
                field_label(ui, "Palm mute:");
                changed |= ui
                    .add(egui::Slider::new(&mut t.palm_mute, 0.0..=1.0).show_value(false))
                    .on_hover_text("Mute every note of this track (past halfway)")
                    .changed();
                ui.end_row();
                field_label(ui, "Accentuation:");
                changed |= ui
                    .add(
                        egui::Slider::new(&mut t.accentuation, 0.0..=1.0).show_value(false),
                    )
                    .on_hover_text("Play the first beat of every bar louder")
                    .changed();
                ui.end_row();
                field_label(ui, "Show diagrams:");
                let mut show = !t.hide_diagrams;
                if toggle_switch(ui, &mut show) {
                    t.hide_diagrams = !show;
                    changed = true;
                }
                ui.end_row();
                field_label(ui, "Auto let ring:");
                changed |= toggle_switch(ui, &mut t.auto_let_ring);
                ui.end_row();
                field_label(ui, "Auto brush:");
                changed |= toggle_switch(ui, &mut t.auto_brush);
                ui.end_row();
                field_label(ui, "Stringed:");
                let strings = t.kind() == InstrumentType::Stringed;
                let mut off = false;
                ui.add_enabled_ui(strings, |ui| changed |= toggle_switch(ui, if strings { &mut t.stringed } else { &mut off }))
                    .response
                    .on_hover_text("A note stops when another starts on its string. Off: notes ring on until the same pitch sounds again.")
                    .on_disabled_hover_text("Only stringed instruments");
                ui.end_row();
            });
        // Only a MIDI device has any use for these.
        if self.doc.song.tracks[ti].plays_midi {
            heading(ui, "MIDI SETTINGS");
            changed |= midi_rows(ui, &mut self.doc.song.tracks, ti);
        }
        if play_tune {
            self.play_tuning();
        }
        if open_tuning {
            self.open_tuning();
        }
        changed
    }

    fn track_information(t: &mut Track, ui: &mut Ui, fw: f32, icon_menu_open: bool) -> bool {
        let mut changed = false;
        heading(ui, "INFORMATION");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            // Colour swatch: click to pick the next colour.
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
            ui.painter().rect_filled(
                r,
                3.0,
                Color32::from_rgb(t.color[0], t.color[1], t.color[2]),
            );
            if resp
                .on_hover_text("Track colour (click to change)")
                .clicked()
            {
                let i = TRACK_COLORS
                    .iter()
                    .position(|c| *c == t.color)
                    .map(|i| (i + 1) % TRACK_COLORS.len())
                    .unwrap_or(0);
                t.color = TRACK_COLORS[i];
                changed = true;
            }
            let (ir, iresp) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), Sense::click());
            ui.painter().rect_filled(
                ir,
                3.0,
                if iresp.hovered() {
                    Color32::from_gray(80)
                } else {
                    Color32::from_gray(62)
                },
            );
            super::trackicons::draw(
                ui.painter(),
                Rect::from_center_size(ir.center(), Vec2::new(10.0, 15.0)),
                Color32::from_gray(225),
                super::trackicons::icon_of(t),
            );
            let iresp = iresp.on_hover_text("Track icon");
            let mut pop =
                egui::Popup::menu(&iresp).close_behavior(egui::PopupCloseBehavior::CloseOnClick);
            if icon_menu_open {
                pop = pop.open(true);
            }
            pop.show(|ui| {
                let cur = super::trackicons::icon_of(t);
                for (group, list) in super::trackicons::GROUPS {
                    ui.label(
                        RichText::new(group)
                            .strong()
                            .size(14.0)
                            .color(Color32::WHITE),
                    );
                    for row in list.chunks(7) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            for (id, name) in row {
                                let (r, resp) =
                                    ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                                let on = *id == cur;
                                if on {
                                    ui.painter().rect_filled(r, 4.0, BLUE);
                                } else if resp.hovered() {
                                    ui.painter().rect_filled(r, 4.0, Color32::from_gray(70));
                                }
                                super::trackicons::draw(
                                    ui.painter(),
                                    Rect::from_center_size(r.center(), Vec2::new(13.0, 18.0)),
                                    Color32::from_gray(235),
                                    *id,
                                );
                                if resp.on_hover_text(*name).clicked() {
                                    t.icon = *id;
                                    changed = true;
                                }
                            }
                        });
                    }
                }
            });
            changed |= ui
                .add(egui::TextEdit::singleline(&mut t.name).desired_width(fw - 112.0))
                .on_hover_text("Track name")
                .changed();
            let auto = crate::score::short_name(&t.name);
            changed |= ui
                .add(
                    egui::TextEdit::singleline(&mut t.short_name)
                        .hint_text(auto)
                        .desired_width(52.0),
                )
                .on_hover_text("Short name beside the staves")
                .changed();
        });
        changed
    }

    /// The Song tab: information and notation.
    fn inspector_song(&mut self, ui: &mut Ui, fw: f32) -> bool {
        let mut changed = false;
        heading(ui, "INFORMATION");
        // Title and artist; More shows the other fields, Less hides them again.
        let more = self.song_more;
        let s = &mut self.doc.song;
        let mut fields: Vec<(&str, &mut String)> =
            vec![("Title:", &mut s.title), ("Artist:", &mut s.artist)];
        if more {
            fields.extend([
                ("Subtitle:", &mut s.subtitle),
                ("Album:", &mut s.album),
                ("Words:", &mut s.words),
                ("Music:", &mut s.music_by),
                ("Copyright:", &mut s.copyright),
                ("Transcriber:", &mut s.tabbed_by),
                ("Notice:", &mut s.notice),
                ("Instructions:", &mut s.instructions),
            ]);
        }
        for (lab, v) in fields {
            field_label(ui, lab);
            // Enter finishes the field; Ctrl+Return starts a new line.
            let edit = egui::TextEdit::multiline(v)
                .desired_width(fw)
                .desired_rows(1)
                .return_key(Some(egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    egui::Key::Enter,
                )));
            changed |= ui.add(edit).changed();
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Ctrl+Return for new line.").color(Color32::from_gray(120)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let lab = if more {
                    "Less \u{25B4}"
                } else {
                    "More \u{25BE}"
                };
                if ui
                    .add(egui::Button::new(lab).fill(Color32::from_rgb(70, 74, 84)))
                    .clicked()
                {
                    self.song_more = !more;
                }
            });
        });
        heading(ui, "MUSICAL NOTATION");
        ui.horizontal(|ui| {
            field_label(ui, "Stylesheet:");
            if ui
                .add(egui::Button::new("Open...").fill(Color32::from_rgb(70, 74, 84)))
                .on_hover_text(super::shortcuts::tip(
                    "How the score looks: page, staves, header and footer, fonts",
                    super::shortcuts::Act::Stylesheet,
                ))
                .clicked()
            {
                self.open_stylesheet();
            }
        });
        changed
    }
}

/// The note a written C sounds as, in the order Guitar Pro lists them.
const PLAYED_AS: [&str; 12] = [
    "C",
    "D\u{266D}",
    "D",
    "E\u{266D}",
    "E",
    "F",
    "G\u{266D}",
    "G",
    "A\u{266D}",
    "A",
    "B\u{266D}",
    "B",
];
/// And the octave it sounds in, counting from the written C.
const PLAYED_OCTAVE: [(i32, &str); 5] = [
    (2, "Two octaves higher"),
    (1, "One octave higher"),
    (0, "Same octave"),
    (-1, "One octave lower"),
    (-2, "Two octaves lower"),
];

/// More > Transposition tonality, as in Guitar Pro 8. Returns whether it was changed.
fn transposition_rows(ui: &mut Ui, t: &mut Track) -> bool {
    let now = t.transposition() as i32;
    let (mut note, mut octave) = (now.rem_euclid(12), now.div_euclid(12));
    ui.label("Transposition tonality");
    ui.horizontal(|ui| {
        field_label(ui, "C played as:");
        egui::ComboBox::from_id_salt("played-as")
            .width(60.0)
            .selected_text(PLAYED_AS[note as usize])
            .show_ui(ui, |ui| {
                for (i, name) in PLAYED_AS.iter().enumerate() {
                    ui.selectable_value(&mut note, num::fit::<i32>(i), *name);
                }
            });
    });
    ui.horizontal(|ui| {
        field_label(ui, "Octave:");
        let shown = PLAYED_OCTAVE
            .iter()
            .find(|o| o.0 == octave)
            .map_or("", |o| o.1);
        egui::ComboBox::from_id_salt("played-octave")
            .width(150.0)
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for (value, name) in PLAYED_OCTAVE {
                    ui.selectable_value(&mut octave, value, name);
                }
            });
    });
    let new = note + 12 * octave;
    if new != now {
        t.set_transposition(num::fit::<i8>(new));
    }
    new != now
}

/// The menu of every General MIDI sound by family, on a button `width` wide naming sound
/// `number` of the track. Returns the program chosen, if another.
fn sound_menu(ui: &mut Ui, number: usize, now: u8, width: f32) -> Option<u8> {
    let mut chosen = None;
    let title = egui::Button::new(format!("{number}. {}", crate::gm::name(now)))
        .truncate()
        .right_text("\u{25BE}")
        .min_size(Vec2::new(width, 22.0));
    let button = ui
        .add(title)
        .on_hover_text(format!("General MIDI sound {now}"));
    egui::Popup::menu(&button).show(|ui| {
        for (f, family) in crate::gm::FAMILIES.iter().enumerate() {
            let first = num::fit::<u8>(f) * 8;
            ui.menu_button(
                format!("[{:03}-{:03}] {family}", first, first as u16 + 8),
                |ui| {
                    for program in first..=first + 7 {
                        if ui
                            .selectable_label(
                                now == program,
                                format!("{program:03} - {}", crate::gm::name(program)),
                            )
                            .clicked()
                        {
                            chosen = Some(program).filter(|&p| p != now);
                            ui.close();
                        }
                    }
                },
            );
        }
    });
    chosen
}

/// The SOUNDS heading with, at its right, the buttons to add a sound (+) and to change between
/// them during the song (A, which opens the window: `changes_open`). Returns whether the track
/// was changed.
fn sounds_heading(ui: &mut Ui, t: &mut Track, changes_open: &mut bool) -> bool {
    let mut changed = false;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("SOUNDS").size(15.0).family(FontFamily::Name("bold".into())).color(Color32::from_gray(235)));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let drums = t.kind() == InstrumentType::Drums;
            let (hover, off) = if drums { ("Sound Automations: choose where the kit changes", "Add a second kit first") } else { ("Sound Automations: choose where the sound changes", "Add a second sound first") };
            if ui.add_enabled(!t.sounds.is_empty(), egui::Button::new(RichText::new("A").strong())).on_hover_text(hover).on_disabled_hover_text(off).clicked() {
                *changes_open = true;
            }
            // As in Guitar Pro 8: a copy of one of the track's sounds. (Its library of sounds isn't here:
            // a drum track gets our own kits instead, the others a sound of their own to choose.)
            let plus = ui.menu_button(RichText::new("+").strong(), |ui| {
                ui.add_enabled(false, egui::Button::new("User Track Sounds").frame(false));
                for k in 0..t.sound_count() {
                    if ui.button(format!("Copy sound from {} - {}", k + 1, t.sound_name(k))).clicked() {
                        t.copy_sound(k);
                        changed = true;
                        ui.close();
                    }
                }
                if drums {
                    ui.separator();
                    for kit in crate::drums::DrumKit::ALL.into_iter().filter(|k| *k != crate::drums::DrumKit::Standard) {
                        if ui.button(format!("{} kit", kit.name())).on_hover_text("Our own voicing of the built-in drums; Guitar Pro 8 plays a kit of this name as its standard kit").clicked() {
                            t.add_kit(kit);
                            changed = true;
                            ui.close();
                        }
                    }
                } else {
                    ui.separator();
                    if ui.button("A new sound").on_hover_text("Another sound to choose, starting from an overdriven guitar (or a piano on a track that plays one)").clicked() {
                        t.add_sound(if t.program() == 29 { 0 } else { 29 });
                        changed = true;
                        ui.close();
                    }
                }
            });
            plus.response.on_hover_text("Another sound for the track to change to during the song");
        });
    });
    ui.add_space(2.0);
    changed
}

/// What plays the track, as Guitar Pro 8's RSE and MIDI buttons: the built-in sound, with its
/// equalizer and effects, or a MIDI device, with its channels and banks. Returns whether it was
/// changed.
fn engine_switch(ui: &mut Ui, t: &mut Track) -> bool {
    let was = t.plays_midi;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.selectable_value(&mut t.plays_midi, false, "Built-in")
            .on_hover_text("The built-in sound plays the track, with its equalizer and effects");
        ui.selectable_value(&mut t.plays_midi, true, "MIDI").on_hover_text(
            "The MIDI device chosen in Preferences plays the track (with none, the built-in sound, without equalizer or effects)",
        );
    });
    ui.add_space(2.0);
    t.plays_midi != was
}

/// The track's sounds, as in Guitar Pro 8: a card for each, with its choice and its chain of
/// effects, which opens (one at a time: `open`) on the chain's slots and, for the first sound,
/// its score label and bank. A MIDI track's cards have no effects, and only its bank and label
/// to open. Returns whether the track was changed.
fn sound_rows(ui: &mut Ui, t: &mut Track, width: f32, open: &mut Option<usize>) -> bool {
    // Each sound's chain as it would be saved.
    let chains = adua_formats::gpeffects::chains(t);
    // What each sound starts with when its first pedal is added.
    let usual: Vec<Vec<Effect>> = (0..t.sound_count())
        .map(|k| adua_formats::gpeffects::usual_pedals(t, k))
        .collect();
    let drums = t.kind() == InstrumentType::Drums;
    let inner = width - 30.0;
    let mut changed = false;
    let mut remove = None;
    for k in 0..t.sound_count() {
        let chain = chains.get(k).map_or(&[][..], Vec::as_slice);
        let is_open = *open == Some(k);
        egui::Frame::new()
            .fill(CARD)
            .corner_radius(4.0)
            .inner_margin(6.0)
            .show(ui, |ui| {
                ui.set_width(inner);
                ui.horizontal(|ui| {
                    changed |= sound_choice(ui, t, k, inner);
                    if k > 0
                        && ui
                            .small_button("\u{2715}")
                            .on_hover_text("Take this sound and its changes off the track")
                            .clicked()
                    {
                        remove = Some(k);
                    }
                });
                if t.plays_midi {
                    if k == 0 && !drums {
                        if card_heading(ui, "Label and bank", "", inner, is_open) {
                            *open = if is_open { None } else { Some(k) };
                        }
                        if is_open {
                            changed |= label_and_bank(ui, t, inner);
                        }
                    }
                    return;
                }
                let effects = match k.checked_sub(1) {
                    None => &t.effects,
                    Some(i) => match t.sounds.get(i) {
                        Some(s) => &s.effects,
                        None => return,
                    },
                };
                if effects_heading(ui, chain, effects, inner, is_open) {
                    *open = if is_open { None } else { Some(k) };
                }
                if !is_open {
                    return;
                }
                if k == 0 && !drums {
                    changed |= label_and_bank(ui, t, inner);
                }
                let effects = match k.checked_sub(1) {
                    None => Some(&mut t.effects),
                    Some(i) => t.sounds.get_mut(i).map(|s| &mut s.effects),
                };
                if let Some(effects) = effects {
                    let usual = usual.get(k).map_or(&[][..], Vec::as_slice);
                    changed |= effect_slots(ui, effects, chain, usual, inner, k);
                }
            });
        ui.add_space(2.0);
    }
    if let Some(k) = remove {
        t.remove_sound(k);
        *open = None;
        changed = true;
    }
    changed
}

/// The top of a sound's card: its number and name, on a menu where it can be chosen (a drum
/// track's kits are not). Returns whether another was chosen.
fn sound_choice(ui: &mut Ui, t: &mut Track, k: usize, width: f32) -> bool {
    let room = if k == 0 { width } else { width - 28.0 };
    if t.kind() == InstrumentType::Drums {
        ui.add_sized(
            Vec2::new(room, 22.0),
            egui::Label::new(format!("{}. {}", k + 1, t.sound_name(k))).truncate(),
        )
        .on_hover_text(
            "The kit the built-in sound plays; a MIDI device plays the one kit on channel 10",
        );
        return false;
    }
    let now = t.sound_patch(k).program;
    let Some(program) = sound_menu(ui, k + 1, now, room) else {
        return false;
    };
    match k.checked_sub(1) {
        None => {
            let mut patch = t.patch();
            patch.program = program;
            // The label belongs to the sound it was typed for.
            patch.label.clear();
            t.set_patch(patch);
        }
        Some(i) => {
            if let Some(sound) = t.sounds.get_mut(i) {
                // Another sound altogether: Guitar Pro's name for the old one goes. Its
                // pedals stay.
                *sound = crate::sounds::TrackSound {
                    effects: std::mem::take(&mut sound.effects),
                    patch: Patch {
                        program,
                        ..Patch::default()
                    },
                    ..Default::default()
                };
            }
        }
    }
    true
}

/// The heading of a sound's effects, with how many there are, which opens or closes the card.
/// Returns whether it was clicked.
fn effects_heading(
    ui: &mut Ui,
    chain: &[ChainSlot],
    effects: &[Effect],
    width: f32,
    open: bool,
) -> bool {
    let mut names: Vec<&str> = chain
        .iter()
        .filter_map(|slot| match slot {
            ChainSlot::NotPlayed(name) => Some(name.as_str()),
            ChainSlot::Pedal(i) => effects.get(*i).map(|e| e.kind.name()),
        })
        .collect();
    // Those just added aren't in the chain until the next frame.
    names.extend(
        effects
            .iter()
            .enumerate()
            .filter(|(i, _)| !chain.contains(&ChainSlot::Pedal(*i)))
            .map(|(_, e)| e.kind.name()),
    );
    let list = if names.is_empty() {
        "No effects yet".to_string()
    } else {
        names.join("\n")
    };
    let title = format!("Effects ({})", names.len());
    card_heading(ui, &title, &list, width, open)
}

/// A line of a sound's card that opens or closes it. Returns whether it was clicked.
fn card_heading(ui: &mut Ui, title: &str, hover: &str, width: f32, open: bool) -> bool {
    let arrow = if open { "\u{25BE}" } else { "\u{25B8}" };
    // No button's ground, so that it doesn't pass for a choice like the one above.
    let button = ui
        .add(
            egui::Button::new(
                RichText::new(format!("{arrow}  {title}"))
                    .size(13.0)
                    .color(Color32::from_gray(225)),
            )
            .frame(false)
            .min_size(Vec2::new(width, 22.0))
            .right_text(""),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if hover.is_empty() {
        button.clicked()
    } else {
        button.on_hover_text(hover).clicked()
    }
}

/// The first sound's score label and, on a MIDI track, bank. Returns whether they were changed.
fn label_and_bank(ui: &mut Ui, t: &mut Track, width: f32) -> bool {
    let was = t.patch();
    let mut new = was.clone();
    field_label(ui, "Label displayed on the score");
    ui.add(egui::TextEdit::singleline(&mut new.label).desired_width(width - 10.0));
    // Only a MIDI device has banks.
    let banks = [("MSB:", &mut new.msb), ("LSB:", &mut new.lsb)];
    for (label, number) in banks.into_iter().filter(|_| t.plays_midi) {
        ui.horizontal(|ui| {
            field_label(ui, label);
            if let (Some(n), _, _) =
                super::audionotes::spin_box(ui, label, *number as i32, 0..=127, number.to_string())
            {
                *number = num::fit::<u8>(n);
            }
        });
    }
    if new == was {
        return false;
    }
    t.set_patch(new);
    true
}

/// The slots of sound number `sound` (from 0), in the order of its `chain` as saved: Adua's
/// pedals, which open on their knobs and have a switch and a menu to move them or take them
/// off; Guitar Pro's others by name; and an empty slot to add to. Returns whether they were
/// changed.
fn effect_slots(
    ui: &mut Ui,
    effects: &mut Vec<Effect>,
    chain: &[ChainSlot],
    usual: &[Effect],
    width: f32,
    sound: usize,
) -> bool {
    let mut changed = false;
    let mut wanted = None;
    let count = effects.len();
    let used: Vec<EffectKind> = effects.iter().map(|e| e.kind).collect();
    // Those just added aren't in the chain until the next frame.
    let new = (0..count)
        .filter(|i| !chain.contains(&ChainSlot::Pedal(*i)))
        .map(ChainSlot::Pedal);
    for (i, slot) in chain.iter().cloned().chain(new).enumerate() {
        ui.push_id(("effect", sound, i), |ui| match slot {
            ChainSlot::NotPlayed(name) => {
                ui.add_enabled(
                    false,
                    egui::Button::new(RichText::new(name).italics())
                        .truncate()
                        .right_text(RichText::new("not played").size(11.0))
                        .min_size(Vec2::new(width, 22.0)),
                )
                .on_disabled_hover_text(
                    "A Guitar Pro effect that Adua doesn't have. It is kept in the file.",
                );
            }
            ChainSlot::Pedal(k) => {
                if let Some(effect) = effects.get_mut(k) {
                    changed |= pedal_slot(ui, effect, width, (k, count), &used, &mut wanted);
                }
            }
        });
    }
    if let Some((k, change)) = wanted {
        match change {
            PedalChange::Up if k > 0 => effects.swap(k, k - 1),
            PedalChange::Down if k + 1 < effects.len() => effects.swap(k, k + 1),
            PedalChange::Off if k < effects.len() => {
                effects.remove(k);
            }
            _ => return changed,
        }
        changed = true;
    }
    // One of each kind to a sound.
    let absent: Vec<EffectKind> = EffectKind::ALL
        .into_iter()
        .filter(|kind| !effects.iter().any(|e| e.kind == *kind))
        .collect();
    if !absent.is_empty() {
        let add = ui.add(
            egui::Button::new(RichText::new("+ Add effect").color(Color32::from_gray(170)))
                .min_size(Vec2::new(width, 22.0)),
        );
        egui::Popup::menu(&add).show(|ui| {
            for kind in absent {
                if ui.button(kind.name()).clicked() {
                    if effects.is_empty() {
                        effects.extend_from_slice(usual);
                    }
                    if !effects.iter().any(|e| e.kind == kind) {
                        effects.push(Effect::new(kind));
                    }
                    changed = true;
                }
            }
        });
    }
    changed
}

/// What a pedal's menu asks for.
#[derive(Clone, Copy)]
enum PedalChange {
    Up,
    Down,
    Off,
}

/// One pedal's slot, laid out as Guitar Pro 8's: its picture, which opens the pedal itself;
/// its name, on a list to change it for another of those not `used`; its power button; and its
/// menu, which sets `wanted`. `place` is its place among the pedals and how many there are.
/// Returns whether it was changed.
fn pedal_slot(
    ui: &mut Ui,
    effect: &mut Effect,
    width: f32,
    place: (usize, usize),
    used: &[EffectKind],
    wanted: &mut Option<(usize, PedalChange)>,
) -> bool {
    let (k, count) = place;
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        let (r, picture) = ui.allocate_exact_size(Vec2::new(24.0, 22.0), Sense::click());
        ui.painter().rect_filled(
            r,
            3.0,
            Color32::from_gray(if picture.hovered() { 85 } else { 62 }),
        );
        let body = Rect::from_center_size(r.center(), Vec2::new(12.0, 17.0));
        ui.painter()
            .rect_filled(body, 2.0, pedal_colour(effect.kind));
        for x in [-2.5, 2.5] {
            ui.painter().circle_filled(
                body.center() + Vec2::new(x, -4.5),
                1.6,
                Color32::from_gray(235),
            );
        }
        ui.painter().rect_filled(
            Rect::from_center_size(body.center() + Vec2::new(0.0, 4.0), Vec2::new(6.0, 4.0)),
            1.0,
            Color32::from_gray(40),
        );
        let picture = picture.on_hover_text("Show the pedal");
        egui::Popup::menu(&picture)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| changed |= pedal_face(ui, effect));

        let name = ui
            .add(
                egui::Button::new(RichText::new(effect.kind.name()).strong())
                    .right_text("\u{25BE}")
                    .min_size(Vec2::new(width - 76.0, 22.0)),
            )
            .on_hover_text("Change it for another effect");
        egui::Popup::menu(&name).show(|ui| {
            for kind in EffectKind::ALL {
                let now = kind == effect.kind;
                let free = now || !used.contains(&kind);
                if ui
                    .add_enabled(free, egui::Button::selectable(now, kind.name()))
                    .on_disabled_hover_text("Already on this sound")
                    .clicked()
                    && !now
                {
                    *effect = Effect::new(kind);
                    changed = true;
                }
            }
        });

        let (r, power) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
        ui.painter().rect_filled(
            r,
            3.0,
            if effect.on {
                BLUE
            } else {
                Color32::from_gray(62)
            },
        );
        let ink = egui::Stroke::new(1.6, Color32::from_gray(235));
        ui.painter().circle_stroke(r.center(), 6.0, ink);
        ui.painter()
            .line_segment([r.center() - Vec2::new(0.0, 9.0), r.center()], ink);
        if power.on_hover_text("On or off").clicked() {
            effect.on = !effect.on;
            changed = true;
        }
        // Three dots, one above the other.
        let (r, more) = ui.allocate_exact_size(Vec2::new(18.0, 22.0), Sense::click());
        ui.painter().rect_filled(r, 3.0, Color32::from_gray(62));
        for y in [-5.0, 0.0, 5.0] {
            ui.painter().circle_filled(
                r.center() + Vec2::new(0.0, y),
                1.7,
                Color32::from_gray(235),
            );
        }
        let more = more.on_hover_text("Move or take off");
        egui::Popup::menu(&more).show(|ui| {
            for (label, possible, change) in [
                ("Move up", k > 0, PedalChange::Up),
                ("Move down", k + 1 < count, PedalChange::Down),
                ("Take off", true, PedalChange::Off),
            ] {
                if ui.add_enabled(possible, egui::Button::new(label)).clicked() {
                    *wanted = Some((k, change));
                }
            }
        });
    });
    changed
}

/// The colour a pedal is painted.
fn pedal_colour(kind: EffectKind) -> Color32 {
    match kind {
        EffectKind::Reverb => Color32::from_rgb(52, 92, 140),
        EffectKind::Delay => Color32::from_rgb(130, 74, 86),
        EffectKind::GraphicEq => Color32::from_rgb(70, 112, 82),
        EffectKind::Compressor => Color32::from_rgb(140, 104, 48),
    }
}

/// The pedal itself: its knobs, its name and its On/Off switch. Returns whether it was changed.
fn pedal_face(ui: &mut Ui, effect: &mut Effect) -> bool {
    let mut changed = false;
    egui::Frame::new()
        .fill(pedal_colour(effect.kind))
        .corner_radius(10.0)
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_width(186.0);
            let names = effect.kind.knob_names();
            let start = effect.kind.knob_defaults();
            // Rows of two or three, the last one as long as is left.
            let across = if names.len() == 4 { 2 } else { 3 };
            for (row, names) in names.chunks(across).enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let cell = 186.0 / num::fit::<u8>(across) as f32;
                    ui.add_space(cell * num::fit::<u8>(across - names.len()) as f32 / 2.0);
                    for (i, name) in names.iter().enumerate() {
                        let at = row * across + i;
                        changed |= rotary(ui, name, &mut effect.knobs[at], start[at], cell);
                    }
                });
            }
            ui.vertical_centered(|ui| {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(effect.kind.name().to_uppercase())
                        .size(18.0)
                        .family(FontFamily::Name("bold".into()))
                        .color(Color32::WHITE),
                );
                ui.add_space(4.0);
                let label = if effect.on { "On" } else { "Off" };
                if ui
                    .add(egui::Button::selectable(effect.on, label).min_size(Vec2::new(70.0, 24.0)))
                    .clicked()
                {
                    effect.on = !effect.on;
                    changed = true;
                }
            });
        });
    changed
}

/// A pedal's knob, `width` wide with its name over it, turned by dragging up or right and back
/// by dragging down or left; a double click puts it at `start`. Returns whether it was turned.
fn rotary(ui: &mut Ui, name: &str, value: &mut u8, start: u8, width: f32) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(width, 66.0), Sense::click_and_drag());
    let was = *value;
    // The part of a step a drag has made so far.
    let id = resp.id.with("turn");
    if resp.drag_started() {
        ui.data_mut(|d| d.insert_temp(id, f32::from(was)));
    }
    if resp.dragged() {
        let d = resp.drag_delta();
        let turned = (ui.data(|d| d.get_temp(id)).unwrap_or(f32::from(was)) + (d.x - d.y) * 0.7)
            .clamp(0.0, 100.0);
        ui.data_mut(|d| d.insert_temp(id, turned));
        *value = num::whole::<u8>(turned.round());
    }
    if resp.double_clicked() {
        *value = start;
    }
    let p = ui.painter();
    p.text(
        Pos2::new(r.center().x, r.top() + 8.0),
        Align2::CENTER_CENTER,
        name,
        FontId::proportional(13.0),
        Color32::WHITE,
    );
    let c = Pos2::new(r.center().x, r.top() + 40.0);
    p.circle_filled(c, 18.0, Color32::from_gray(28));
    p.circle_stroke(c, 18.0, egui::Stroke::new(1.5, Color32::from_gray(200)));
    // From seven o'clock round to five.
    let angle = (f32::from(*value) / 100.0 * 270.0 - 135.0).to_radians();
    let to = Vec2::new(angle.sin(), -angle.cos());
    p.line_segment(
        [c + to * 6.0, c + to * 16.0],
        egui::Stroke::new(3.0, Color32::WHITE),
    );
    resp.on_hover_text(format!("{name}: {value}"));
    *value != was
}

/// What a track's channel list says beside a channel of its port.
fn channel_name(tracks: &[Track], set: &[MidiSetup], port: u8, channel: u8) -> String {
    let users: Vec<String> = tracks
        .iter()
        .zip(set)
        .enumerate()
        .filter(|(_, (t, m))| {
            let drums = t.kind() == InstrumentType::Drums;
            let uses = if m.per_string && !drums {
                channel >= 10
            } else {
                m.channel == channel || m.effects == channel
            };
            m.port == port && uses
        })
        .map(|(i, _)| (i + 1).to_string())
        .collect();
    let n = channel + 1;
    match users.len() {
        _ if channel == crate::midi::DRUM_CHANNEL => format!("{n}: drum tracks only"),
        0 => format!("{n}: not used"),
        1 => format!("{n}: used by track {}", users[0]),
        _ => format!("{n}: used by tracks {}", users.join(", ")),
    }
}

/// The track's MIDI settings, as in Guitar Pro 8. Returns whether they were changed.
fn midi_rows(ui: &mut Ui, tracks: &mut [Track], ti: usize) -> bool {
    let set = crate::midi::connections(tracks);
    let kind = tracks[ti].kind();
    let drums = kind == InstrumentType::Drums;
    let mut new = set[ti];
    egui::Grid::new("midi-settings").num_columns(2).spacing(Vec2::new(8.0, 6.0)).show(ui, |ui| {
        field_label(ui, "Port:");
        egui::ComboBox::from_id_salt("midi-port")
            .width(90.0)
            .selected_text(format!("Port {}", new.port + 1))
            .show_ui(ui, |ui| {
                for port in 0..num::fit::<u8>(crate::midi::PORTS) {
                    ui.selectable_value(&mut new.port, port, format!("Port {}", port + 1));
                }
            })
            .response
            .on_hover_text("Saved with the file. Every port plays through the MIDI output chosen in Preferences.");
        ui.end_row();
        let own_channels = !drums && !new.per_string;
        for (label, id, second) in [("1st channel:", "midi-channel", false), ("2nd channel:", "midi-effects", true)] {
            field_label(ui, label);
            let port = new.port;
            let channel = if second { &mut new.effects } else { &mut new.channel };
            ui.add_enabled_ui(own_channels, |ui| {
                egui::ComboBox::from_id_salt(id)
                    .width(48.0)
                    .height(420.0)
                    .selected_text((*channel + 1).to_string())
                    .show_ui(ui, |ui| {
                        for c in 0..16u8 {
                            let name = channel_name(tracks, &set, port, c);
                            ui.add_enabled_ui(c != crate::midi::DRUM_CHANNEL, |ui| ui.selectable_value(channel, c, name));
                        }
                    })
                    .response
                    .on_hover_text(if second { "For notes whose pitch moves: bends, slides and vibrato" } else { "The track's notes" })
                    .on_disabled_hover_text(if drums { "Drum tracks play on channel 10" } else { "Force 11-16 is on" });
            });
            ui.end_row();
        }
        field_label(ui, "Force 11-16:");
        ui.horizontal(|ui| {
            ui.add_enabled_ui(kind == InstrumentType::Stringed, |ui| toggle_switch(ui, &mut new.per_string));
            ui.label(RichText::new("\u{2139}").size(15.0).color(Color32::from_gray(225))).on_hover_text("Use a channel by string");
        });
        ui.end_row();
    });
    if new == set[ti] {
        return false;
    }
    // The other tracks stay on the channels they have.
    for (t, m) in tracks.iter_mut().zip(set) {
        t.midi = Some(m);
    }
    tracks[ti].midi = Some(new);
    true
}

/// A small on/off switch with a label, like the original's settings toggles.
fn toggle_switch(ui: &mut Ui, on: &mut bool) -> bool {
    ui.horizontal(|ui| super::stylesheet::switch_of(ui, on, Vec2::new(30.0, 16.0)))
        .inner
}

/// Colours of voices 1-4, used for the cursor and markers.
pub(super) const VOICE_COLORS: [Color32; VOICES] = [
    Color32::from_rgb(240, 200, 80),
    Color32::from_rgb(110, 200, 120),
    Color32::from_rgb(230, 120, 180),
    Color32::from_rgb(160, 120, 230),
];

/// Forces stem direction `v` on the beats `from` to `to` of a bar, and on every beat of any beamed
/// group one of them is in.
fn force_stem(bar: &mut Bar, mb: &MasterBar, from: usize, to: usize, v: u8) {
    let groups = crate::score::beam_groups(bar, mb);
    let to = to.min(bar.beats.len().saturating_sub(1));
    for k in from..=to {
        bar.beats[k].fx.stem = v;
        if let Some(group) = groups.iter().find(|g| g.contains(&k)) {
            for &m in group {
                bar.beats[m].fx.stem = v;
            }
        }
    }
}

#[cfg(test)]
mod stem_tests {
    use super::*;

    #[test]
    fn a_forced_stem_takes_the_whole_beamed_group() {
        // Eight eighth notes in 4/4: four pairs.
        let mut bar = Bar::new(
            (0..8)
                .map(|_| Beat {
                    notes: vec![Note::new(0, 3)],
                    ..Beat::rest(Dur::Eighth)
                })
                .collect(),
        );
        let mb = MasterBar::default();
        force_stem(&mut bar, &mb, 4, 4, 2);
        let stems: Vec<u8> = bar.beats.iter().map(|b| b.fx.stem).collect();
        assert_eq!(stems, [0, 0, 0, 0, 2, 2, 0, 0], "the fifth note's pair");
        force_stem(&mut bar, &mb, 4, 4, 0);
        assert!(
            bar.beats.iter().all(|b| b.fx.stem == 0),
            "automatic again for the pair"
        );
        // A selection of two pairs' notes, and a single quarter note that has no group.
        force_stem(&mut bar, &mb, 1, 2, 1);
        assert_eq!(
            bar.beats.iter().map(|b| b.fx.stem).collect::<Vec<_>>(),
            [1, 1, 1, 1, 0, 0, 0, 0]
        );
    }
}
