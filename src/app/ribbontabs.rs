//! What each ribbon tab holds: its groups of buttons. They call what the old menus called.

use super::App;
use super::InspectorTab;
use super::dock::Pane;
use super::popups::Popup;
use super::ribbon::{Groups, big, big_lit};
use crate::model::*;
use crate::num;
use crate::score::Notation;
use egui::{Key, Modifiers, Ui};
use egui_phosphor::regular as ph;

impl App {
    /// The Edit tab's groups.
    pub(super) fn edit_groups(&mut self, ui: &mut Ui, g: &mut Groups) {
        g.group(ui, "Undo", ph::ARROW_U_UP_LEFT, |ui| {
            if big(
                ui,
                ph::ARROW_U_UP_LEFT,
                "Undo",
                !self.doc.history.undo.is_empty(),
            )
            .clicked()
            {
                self.do_undo();
            }
            if big(
                ui,
                ph::ARROW_U_UP_RIGHT,
                "Redo",
                !self.doc.history.redo.is_empty(),
            )
            .clicked()
            {
                self.do_redo();
            }
        });
        g.group(ui, "Clipboard", ph::CLIPBOARD_TEXT, |ui| {
            if big(ui, ph::CLIPBOARD_TEXT, "Paste", self.has_clipboard()).clicked() {
                self.paste_any();
            }
            if big(ui, ph::SCISSORS, "Cut", true).clicked() {
                self.copy();
                self.clip.last_copy_all = false;
                self.delete_at_cursor();
            }
            if big(ui, ph::COPY, "Copy", true).clicked() {
                self.copy();
                self.clip.last_copy_all = false;
            }
            if big(ui, ph::CLIPBOARD, "Special Paste", self.has_clipboard()).clicked() {
                self.open_special_paste();
            }
        });
        g.group(ui, "Select", ph::SELECTION_ALL, |ui| {
            if big(ui, ph::SELECTION_ALL, "Select All", true).clicked() {
                self.key(Key::A, Modifiers::COMMAND, 0.0);
            }
            if big(ui, ph::ARROW_BEND_DOWN_RIGHT, "Go to...", true).clicked() {
                self.goto.text = format!("{}", self.doc.cursor.bar + 1);
                self.goto.open = true;
            }
            if big(ui, ph::CHART_LINE, "Automations", true).clicked() {
                self.open_automations(self.doc.cursor.bar);
            }
        });
        g.group(ui, "Voices", ph::USERS, |ui| {
            for v in 0..VOICES {
                if big_lit(
                    ui,
                    ph::NUMBER_SQUARE_ONE,
                    &format!("Voice {}", v + 1),
                    true,
                    self.doc.cursor.voice == v,
                )
                .clicked()
                {
                    self.set_voice(v);
                }
            }
            super::ribbon::big_menu(ui, ph::ARROW_SQUARE_RIGHT, "Move Note to", true, |ui| {
                for v in 0..VOICES {
                    if ui
                        .add_enabled(
                            v != self.doc.cursor.voice,
                            egui::Button::new(format!("Voice {}", v + 1)),
                        )
                        .clicked()
                    {
                        self.move_to_voice(v);
                        ui.close();
                    }
                }
            });
        });
    }

    /// The Track tab's groups.
    pub(super) fn track_groups(&mut self, ui: &mut Ui, g: &mut Groups) {
        let tracks = self.doc.song.tracks.len();
        let at = self.doc.cursor.track;
        g.group(ui, "Tracks", ph::GUITAR, |ui| {
            if big(ui, ph::PLUS_CIRCLE, "Add...", true).clicked() {
                self.open_add_track(false);
            }
            if big(ui, ph::MINUS_CIRCLE, "Delete", tracks > 1).clicked() {
                self.remove_track();
            }
            if big(ui, ph::COPY_SIMPLE, "Duplicate", true).clicked() {
                self.duplicate_track();
            }
        });
        g.group(ui, "Order", ph::ARROWS_DOWN_UP, |ui| {
            if big(ui, ph::ARROW_FAT_UP, "Move Up", at > 0).clicked() {
                self.move_track(-1);
            }
            if big(ui, ph::ARROW_FAT_DOWN, "Move Down", at + 1 < tracks).clicked() {
                self.move_track(1);
            }
        });
        g.group(ui, "Go to", ph::ARROW_BEND_DOWN_RIGHT, |ui| {
            if big(ui, ph::CARET_UP, "Previous", at > 0).clicked() {
                self.doc.cursor.track -= 1;
                self.clamp_cursor();
            }
            if big(ui, ph::CARET_DOWN, "Next", at + 1 < tracks).clicked() {
                self.doc.cursor.track += 1;
                self.clamp_cursor();
            }
            super::ribbon::big_menu(ui, ph::LIST, "Track List", true, |ui| {
                for i in 0..self.doc.song.tracks.len() {
                    let name = format!("{} {}", i + 1, self.doc.song.tracks[i].name);
                    if ui
                        .selectable_label(self.doc.cursor.track == i, name)
                        .clicked()
                    {
                        self.doc.cursor.track = i;
                        self.clamp_cursor();
                        ui.close();
                    }
                }
            });
        });
        g.group(ui, "Settings", ph::SLIDERS, |ui| {
            if big(ui, ph::SLIDERS, "Track Settings", true).clicked() {
                self.inspector = InspectorTab::Track;
                self.show_panel(Pane::Inspector);
            }
            if big(ui, ph::TEXT_AA, "Lyrics", true).clicked() {
                self.lyrics.open = true;
            }
        });
    }

    /// The Bar tab's groups.
    pub(super) fn bar_groups(&mut self, ui: &mut Ui, g: &mut Groups) {
        let mb = self.doc.song.master[self.doc.cursor.bar].clone();
        let breaks = self.doc.song.layout_at(self.doc.cursor.bar).line_break;
        let bars = self.doc.song.bar_count();
        g.group(ui, "Bars", ph::SQUARES_FOUR, |ui| {
            if big(ui, ph::PLUS_SQUARE, "Insert", true).clicked() {
                self.insert_bar(self.doc.cursor.bar);
            }
            if big(ui, ph::MINUS_SQUARE, "Delete", bars > 1).clicked() {
                self.delete_bar(self.doc.cursor.bar);
            }
            if big(ui, ph::ARROWS_HORIZONTAL, "Multirest", true).clicked() {
                self.toggle_multirest();
            }
            if big_lit(ui, ph::ARROW_ELBOW_DOWN_LEFT, "Break Line", true, breaks).clicked() {
                self.toggle_line_break();
            }
        });
        g.group(ui, "Signatures", ph::MUSIC_NOTES, |ui| {
            if big(ui, ph::MUSIC_NOTES, "Key", true).clicked() {
                self.open_popup(Popup::KeySig);
            }
            if big(ui, ph::CLOCK, "Time", true).clicked() {
                self.open_popup(Popup::TimeSig);
            }
            if big(ui, ph::GAUGE, "Tempo", true).clicked() {
                self.open_automations(self.doc.cursor.bar);
            }
            if big_lit(ui, ph::WAVES, "Triplet Feel", true, mb.triplet_feel).clicked() {
                self.bar_edit(|m| m.triplet_feel = !m.triplet_feel);
            }
        });
        g.group(ui, "Repeats", ph::REPEAT, |ui| {
            if big_lit(ui, ph::REPEAT, "Repeat Open", true, mb.repeat_open).clicked() {
                self.bar_edit(|m| m.repeat_open = !m.repeat_open);
            }
            if big_lit(
                ui,
                ph::REPEAT_ONCE,
                "Repeat Close",
                true,
                mb.repeat_close > 0,
            )
            .clicked()
            {
                self.open_popup(Popup::Repeat);
            }
            if big_lit(ui, ph::GIT_FORK, "Endings", true, mb.endings != 0).clicked() {
                self.open_popup(Popup::Endings);
            }
            let dir = mb.direction_target != DirTarget::None || mb.direction_jump != DirJump::None;
            if big_lit(ui, ph::SIGNPOST, "Directions", true, dir).clicked() {
                self.tools.directions_open = true;
            }
            if big_lit(ui, ph::LINE_VERTICAL, "Double Bar", true, mb.double_bar).clicked() {
                self.bar_edit(|m| m.double_bar = !m.double_bar);
            }
        });
    }

    /// The Note tab's groups.
    pub(super) fn note_groups(&mut self, ui: &mut Ui, g: &mut Groups) {
        let cur = self.cur_beat().clone();
        let has = !cur.is_rest();
        let n = cur
            .note_on(num::fit::<u8>(self.doc.cursor.string))
            .or(cur.notes.first())
            .cloned()
            .unwrap_or_default();
        g.group(ui, "Beats", ph::MUSIC_NOTE, |ui| {
            if big(ui, ph::PLUS_SQUARE, "Insert Beat", true).clicked() {
                self.insert_beat();
            }
            if big(ui, ph::MINUS_SQUARE, "Delete Beats", true).clicked() {
                self.delete_beats();
            }
            if big(ui, ph::PAUSE, "Rest", true).clicked() {
                self.key(Key::R, Modifiers::NONE, 0.0);
            }
            if big_lit(ui, ph::HAND_PALM, "Fermata", true, cur.fermata).clicked() {
                self.beat_edit(|b| b.fermata = !b.fermata);
            }
            super::ribbon::big_menu(ui, ph::TIMER, "Fermata Length", cur.fermata, |ui| {
                for (label, kind, len) in [
                    ("Short", 1u8, 0.0f32),
                    ("Medium", 0, Beat::FERMATA_MEDIUM),
                    ("Long", 2, 1.0),
                ] {
                    if ui
                        .selectable_label(cur.fermata_kind() == kind, label)
                        .clicked()
                    {
                        self.beat_edit(|b| b.fermata_len = len);
                        ui.close();
                    }
                }
            });
        });
        g.group(ui, "Duration", ph::TIMER, |ui| {
            if big_lit(ui, ph::DOT_OUTLINE, "Dotted", true, cur.dotted).clicked() {
                self.beat_edit(|b| {
                    b.dotted = !b.dotted;
                    b.double_dot = false;
                });
            }
            if big_lit(ui, ph::DOTS_THREE, "Double Dot", true, cur.double_dot).clicked() {
                self.beat_edit(|b| {
                    b.double_dot = !b.double_dot;
                    b.dotted = false;
                });
            }
            super::ribbon::big_menu(ui, ph::MUSIC_NOTE, "Duration", true, |ui| {
                for d in Dur::ALL {
                    if ui.selectable_label(cur.dur == d, d.name()).clicked() {
                        self.set_duration(d);
                        ui.close();
                    }
                }
            });
            super::ribbon::big_menu(ui, ph::NUMBER_CIRCLE_THREE, "Tuplet", true, |ui| {
                for k in [3u8, 5, 6, 7, 9] {
                    if ui
                        .selectable_label(cur.tuplet == k, format!("Tuplet {k}"))
                        .clicked()
                    {
                        self.beat_edit(|b| b.tuplet = if b.tuplet == k { 0 } else { k });
                        ui.close();
                    }
                }
            });
            super::ribbon::big_menu(ui, ph::SPEAKER_SIMPLE_HIGH, "Dynamic", true, |ui| {
                for d in Dynamic::ALL {
                    if ui.selectable_label(cur.dynamic == d, d.label()).clicked() {
                        self.beat_edit(|b| b.dynamic = d);
                        ui.close();
                    }
                }
            });
        });
        g.group(ui, "Articulation", ph::CARET_RIGHT, |ui| {
            if big_lit(ui, ph::GHOST, "Ghost", has, n.ghost).clicked() {
                self.toggle_note_flag("Ghost note", |n| &mut n.ghost);
            }
            if big_lit(ui, ph::CARET_RIGHT, "Accent", has, n.accent).clicked() {
                self.toggle_note_flag("Accent", |n| &mut n.accent);
            }
            if big_lit(
                ui,
                ph::CARET_DOUBLE_RIGHT,
                "Heavy Accent",
                has,
                n.heavy_accent,
            )
            .clicked()
            {
                self.toggle_note_flag("Heavy accent", |n| &mut n.heavy_accent);
            }
            if big_lit(ui, ph::DOT, "Staccato", has, n.staccato).clicked() {
                self.toggle_note_flag("Staccato", |n| &mut n.staccato);
            }
            if big_lit(ui, ph::LINK_SIMPLE, "Tie", has, n.tie).clicked() {
                self.toggle_note_flag("Tie", |n| &mut n.tie);
            }
        });
        g.group(ui, "Pitch", ph::ARROWS_DOWN_UP, |ui| {
            if big(ui, ph::ARROW_LINE_DOWN, "Semitone Down", has).clicked() {
                self.transpose(-1);
            }
            if big(ui, ph::ARROW_LINE_UP, "Semitone Up", has).clicked() {
                self.transpose(1);
            }
            if big(ui, ph::CARET_DOUBLE_DOWN, "Octave Down", has).clicked() {
                self.shift_octave(-1);
            }
            if big(ui, ph::CARET_DOUBLE_UP, "Octave Up", has).clicked() {
                self.shift_octave(1);
            }
            super::ribbon::big_menu(ui, ph::MUSIC_NOTES_SIMPLE, "Accidentals", has, |ui| {
                for (v, l) in [
                    (0u8, "Automatic"),
                    (1, "Sharps (\u{266F})"),
                    (2, "Flats (\u{266D})"),
                ] {
                    if ui.selectable_label(n.spell == v, l).clicked() {
                        self.note_edit(|x| x.spell = v);
                        ui.close();
                    }
                }
            });
            super::ribbon::big_menu(
                ui,
                ph::ARROWS_OUT_LINE_VERTICAL,
                "Octave Sign",
                true,
                |ui| {
                    for (v, l) in [
                        (0i8, "None"),
                        (1, "8va"),
                        (2, "15ma"),
                        (-1, "8vb"),
                        (-2, "15mb"),
                    ] {
                        if ui.selectable_label(cur.ottava == v, l).clicked() {
                            self.beat_edit(|b| b.ottava = v);
                            ui.close();
                        }
                    }
                },
            );
        });
        g.group(ui, "Pick", ph::ARROW_FAT_DOWN, |ui| {
            let down = cur.pick == PickStroke::Down;
            let up = cur.pick == PickStroke::Up;
            if big_lit(ui, ph::ARROW_FAT_DOWN, "Down", true, down).clicked() {
                self.beat_edit(|b| {
                    b.pick = if down {
                        PickStroke::None
                    } else {
                        PickStroke::Down
                    }
                });
            }
            if big_lit(ui, ph::ARROW_FAT_UP, "Up", true, up).clicked() {
                self.beat_edit(|b| b.pick = if up { PickStroke::None } else { PickStroke::Up });
            }
        });
        g.group(ui, "Insert", ph::PLUS_SQUARE, |ui| {
            if big(ui, ph::PIANO_KEYS, "Chord...", true).clicked() {
                self.open_chord_tool();
            }
            if big(ui, ph::TEXT_T, "Text...", true).clicked() {
                self.open_popup(Popup::Text);
            }
            if big(ui, ph::WAVEFORM, "Audio Note", true).clicked() {
                self.open_audio_notes();
            }
        });
    }

    /// The Effects tab's groups.
    pub(super) fn effects_groups(&mut self, ui: &mut Ui, g: &mut Groups) {
        let cur = self.cur_beat().clone();
        let has = !cur.is_rest();
        let n = cur
            .note_on(num::fit::<u8>(self.doc.cursor.string))
            .or(cur.notes.first())
            .cloned()
            .unwrap_or_default();
        g.group(ui, "Ornaments", ph::SPARKLE, |ui| {
            if big_lit(ui, ph::SPARKLE, "Grace Note", has, n.grace.is_some()).clicked() {
                self.note_edit(|x| {
                    x.grace = if x.grace.is_some() {
                        None
                    } else {
                        Some(x.fret.saturating_sub(2))
                    }
                });
            }
            if big(ui, ph::HASH, "Grace Fret...", has).clicked() {
                self.open_popup(Popup::Grace);
            }
            if big_lit(ui, ph::WAVE_SINE, "Trill...", has, n.trill > 0).clicked() {
                self.open_popup(Popup::Trill);
            }
            if big_lit(ui, ph::LIST_DASHES, "Tremolo Picking", true, cur.tremolo).clicked() {
                self.beat_edit(|b| b.tremolo = !b.tremolo);
            }
        });
        g.group(ui, "Pitch Bends", ph::ARROW_ELBOW_RIGHT_UP, |ui| {
            if big_lit(ui, ph::ARROW_ELBOW_RIGHT_UP, "Bend...", has, n.bend > 0).clicked() {
                self.open_popup(Popup::Bend);
            }
            if big_lit(ui, ph::CARET_LINE_DOWN, "Whammy Bar...", has, cur.fx.whammy).clicked() {
                self.open_popup(Popup::Whammy);
            }
            super::ribbon::big_menu(ui, ph::TREND_UP, "Slide", has, |ui| {
                for (on, label, what) in [
                    (n.slide, "Legato Slide", 0),
                    (n.slide_in, "Slide In from Below", 1),
                    (n.slide_out, "Slide Out Downwards", 2),
                ] {
                    if ui.selectable_label(on, label).clicked() {
                        match what {
                            0 => self.toggle_note_flag("Slide", |n| &mut n.slide),
                            1 => self.toggle_note_flag("Slide in", |n| &mut n.slide_in),
                            _ => self.toggle_note_flag("Slide out", |n| &mut n.slide_out),
                        }
                        ui.close();
                    }
                }
            });
            super::ribbon::big_menu(ui, ph::WAVE_TRIANGLE, "Vibrato", has, |ui| {
                if ui.selectable_label(n.vibrato, "Slight").clicked() {
                    self.toggle_note_flag("Vibrato", |n| &mut n.vibrato);
                    ui.close();
                }
                if ui.selectable_label(n.wide_vibrato, "Wide").clicked() {
                    self.toggle_note_flag("Wide vibrato", |n| &mut n.wide_vibrato);
                    ui.close();
                }
            });
        });
        g.group(ui, "Technique", ph::HAND_POINTING, |ui| {
            if big_lit(ui, ph::INFINITY, "Let Ring", has, n.let_ring).clicked() {
                self.toggle_note_flag("Let ring", |n| &mut n.let_ring);
            }
            if big_lit(ui, ph::ARROW_ARC_RIGHT, "Hammer / Pull", has, n.hammer).clicked() {
                self.toggle_note_flag("Hammer-on / pull-off", |n| &mut n.hammer);
            }
            let tech = cur.technique;
            for (t, icon, label) in [
                (Technique::Tap, ph::HAND_POINTING, "Tapping"),
                (Technique::Slap, ph::HAND_PALM, "Slap"),
                (Technique::Pop, ph::HAND_GRABBING, "Pop"),
            ] {
                if big_lit(ui, icon, label, true, tech == t).clicked() {
                    self.beat_edit(|b| b.technique = if tech == t { Technique::None } else { t });
                }
            }
            if big_lit(ui, ph::X, "Dead Note", has, n.dead).clicked() {
                self.toggle_note_flag("Dead note", |n| &mut n.dead);
            }
            if big_lit(ui, ph::HAND_FIST, "Palm Mute", has, n.palm_mute).clicked() {
                self.toggle_note_flag("Palm mute", |n| &mut n.palm_mute);
            }
        });
        g.group(ui, "Harmonics", ph::BELL, |ui| {
            if big_lit(ui, ph::BELL, "Natural", has, n.harmonic).clicked() {
                self.toggle_note_flag("Natural harmonic", |n| &mut n.harmonic);
            }
            super::ribbon::big_menu(ui, ph::BELL_RINGING, "Other", has, |ui| {
                for (kind, name) in [
                    (1u8, "Artificial"),
                    (2, "Tapped"),
                    (9, "Pinch"),
                    (3, "Semi"),
                ] {
                    let on = if kind == 9 {
                        n.pinch_harmonic
                    } else {
                        n.fx.art_harmonic == kind
                    };
                    if ui
                        .selectable_label(on, format!("{name} Harmonic"))
                        .clicked()
                    {
                        self.toggle_art_harmonic(kind);
                        ui.close();
                    }
                }
            });
        });
        g.group(ui, "Strokes", ph::ARROW_DOWN, |ui| {
            let down = cur.stroke == Stroke::Down;
            let up = cur.stroke == Stroke::Up;
            if big_lit(ui, ph::ARROW_DOWN, "Brush Down", true, down).clicked() {
                self.beat_edit(|b| b.stroke = if down { Stroke::None } else { Stroke::Down });
            }
            if big_lit(ui, ph::ARROW_UP, "Brush Up", true, up).clicked() {
                self.beat_edit(|b| b.stroke = if up { Stroke::None } else { Stroke::Up });
            }
            if big_lit(ui, ph::SPEAKER_LOW, "Fade In", true, cur.fade_in).clicked() {
                self.beat_edit(|b| b.fade_in = !b.fade_in);
            }
        });
    }

    /// The Section tab's groups.
    pub(super) fn section_groups(&mut self, ui: &mut Ui, g: &mut Groups) {
        let has = self.doc.song.master[self.doc.cursor.bar].marker.is_some();
        let marks: Vec<(usize, String)> = self
            .doc
            .song
            .master
            .iter()
            .enumerate()
            .filter_map(|(i, m)| m.marker.clone().map(|n| (i, n)))
            .collect();
        g.group(ui, "Section", ph::BOOKMARK_SIMPLE, |ui| {
            if big_lit(
                ui,
                ph::BOOKMARK_SIMPLE,
                if has { "Edit..." } else { "Add..." },
                true,
                has,
            )
            .clicked()
            {
                self.edit_section();
            }
            if big(ui, ph::BOOKMARK_SIMPLE, "Remove", has).clicked() {
                self.bar_edit(|m| m.marker = None);
            }
        });
        g.group(ui, "Go to", ph::ARROW_BEND_DOWN_RIGHT, |ui| {
            if big(ui, ph::CARET_LEFT, "Previous", true).clicked() {
                self.goto_section(-1);
            }
            if big(ui, ph::CARET_RIGHT, "Next", true).clicked() {
                self.goto_section(1);
            }
            super::ribbon::big_menu(ui, ph::LIST, "Sections", !marks.is_empty(), |ui| {
                for (i, n) in &marks {
                    if ui.button(n).clicked() {
                        self.goto_bar(*i);
                        ui.close();
                    }
                }
            });
        });
    }

    /// The View tab's groups.
    pub(super) fn view_groups(&mut self, ui: &mut Ui, g: &mut Groups) {
        g.group(ui, "Panels", ph::SIDEBAR, |ui| {
            for (pane, icon, label) in [
                (Pane::Palette, ph::SIDEBAR_SIMPLE, "Palette"),
                (Pane::Inspector, ph::SIDEBAR, "Inspector"),
                (Pane::Tracks, ph::ROWS, "Global View"),
                (Pane::Ai, ph::ROBOT, "AI Assistant"),
            ] {
                let unusable = self.view_unusable(pane);
                let lit = self.panel_shown(pane);
                if big_lit(ui, icon, label, unusable.is_none(), lit).clicked() {
                    self.toggle_panel(pane);
                }
            }
            super::ribbon::big_menu(ui, ph::GUITAR, "Instruments", true, |ui| {
                for (pane, label) in [
                    (Pane::Fretboard, "Fretboard"),
                    (Pane::Bass, "Bass"),
                    (Pane::Mandolin, "Mandolin"),
                    (Pane::Banjo, "Banjo"),
                    (Pane::Violin, "Violin"),
                    (Pane::Keyboard, "Keyboard"),
                    (Pane::Kit, "Drum Kit"),
                    (Pane::Drums, "Drum Staff"),
                ] {
                    let unusable = self.view_unusable(pane);
                    let shown = self.panel_shown(pane);
                    let r =
                        ui.add_enabled(unusable.is_none(), egui::Button::selectable(shown, label));
                    if r.on_disabled_hover_text(unusable.unwrap_or_default())
                        .clicked()
                    {
                        self.toggle_panel(pane);
                    }
                }
            });
            super::ribbon::big_menu(ui, ph::LAYOUT, "Layout", true, |ui| {
                if ui
                    .add_enabled(
                        !self.layout.popped.is_empty(),
                        egui::Button::new("Dock All Panels"),
                    )
                    .clicked()
                {
                    for pane in std::mem::take(&mut self.layout.popped) {
                        self.show_panel(pane);
                    }
                    ui.close();
                }
                if ui.button("Reset Panel Layout").clicked() {
                    self.reset_panel_layout();
                    ui.close();
                }
            });
        });
        g.group(ui, "Score", ph::FILE_TEXT, |ui| {
            super::ribbon::big_menu(ui, ph::FILE_TEXT, "Notation", true, |ui| {
                for (v, l) in [
                    (Notation::Both, "Standard + Tablature"),
                    (Notation::TabOnly, "Tablature Only"),
                    (Notation::StandardOnly, "Standard Only"),
                ] {
                    if ui.selectable_label(self.notation == v, l).clicked() {
                        self.notation = v;
                        ui.close();
                    }
                }
            });
            super::ribbon::big_menu(ui, ph::BROWSERS, "Page Layout", true, |ui| {
                for (v, l) in [
                    (0u8, "Page - Vertical"),
                    (1, "Page - Horizontal"),
                    (2, "Page - Grid"),
                    (3, "Screen - Vertical"),
                    (4, "Screen - Horizontal"),
                ] {
                    if ui.selectable_label(self.view.mode == v, l).clicked() {
                        self.view.mode = v;
                        ui.close();
                    }
                }
                ui.separator();
                let split = ui.add_enabled(
                    matches!(self.view.mode, 0 | 3),
                    egui::Button::selectable(self.prefs.split_score, "Split Score View"),
                );
                if split
                    .on_disabled_hover_text(
                        "Available in the Page - Vertical and Screen - Vertical layouts",
                    )
                    .clicked()
                {
                    self.prefs.split_score = !self.prefs.split_score;
                    self.prefs.save();
                    ui.close();
                }
            });
            let multi = !self.single_track;
            if big_lit(ui, ph::STACK, "Multitrack", true, multi).clicked() {
                self.single_track = !self.single_track;
            }
            let falling = self.falling_unusable();
            if big_lit(
                ui,
                ph::ARROW_FAT_LINES_DOWN,
                "Falling Notes",
                falling.is_none(),
                self.falling_on(),
            )
            .clicked()
                && falling.is_none()
            {
                self.set_falling(!self.falling_on());
            }
            if big_lit(
                ui,
                ph::PLAY_CIRCLE,
                "Follow Playback",
                true,
                self.view.follow,
            )
            .clicked()
            {
                self.view.follow = !self.view.follow;
            }
            if big_lit(ui, ph::RULER, "Design Mode", true, self.view.design).clicked() {
                self.toggle_design();
            }
            let any = crate::score::design::any_changed(&self.doc.song);
            if big(ui, ph::ARROWS_IN_LINE_HORIZONTAL, "Reset Spacing", any).clicked() {
                self.reset_design_spacing();
            }
        });
        g.group(ui, "Zoom", ph::MAGNIFYING_GLASS_PLUS, |ui| {
            if big(ui, ph::MAGNIFYING_GLASS_PLUS, "Zoom In", true).clicked() {
                self.zoom_step(1);
            }
            if big(ui, ph::MAGNIFYING_GLASS_MINUS, "Zoom Out", true).clicked() {
                self.zoom_step(-1);
            }
            if big_lit(ui, ph::ARROWS_OUT, "Full Screen", true, self.win.fullscreen).clicked() {
                self.toggle_fullscreen();
            }
        });
    }

    /// The Sound tab's groups.
    pub(super) fn sound_groups(&mut self, ui: &mut Ui, g: &mut Groups) {
        g.group(ui, "Play", ph::PLAY, |ui| {
            let playing = self.play.playing;
            let (icon, label) = if playing {
                (ph::PAUSE, "Pause")
            } else {
                (ph::PLAY, "Play")
            };
            if big_lit(ui, icon, label, true, playing).clicked() {
                self.toggle_play();
            }
            if big(ui, ph::SKIP_BACK, "From Start", true).clicked() {
                self.play_from_start();
            }
            if big(ui, ph::STOP, "Stop", true).clicked() {
                self.stop();
            }
        });
        g.group(ui, "Move", ph::FAST_FORWARD, |ui| {
            if big(ui, ph::SKIP_BACK_CIRCLE, "First Bar", true).clicked() {
                self.stop();
                self.goto_bar(0);
            }
            if big(ui, ph::REWIND, "Rewind", true).clicked() {
                self.goto_bar(self.doc.cursor.bar.saturating_sub(1));
            }
            if big(ui, ph::FAST_FORWARD, "Fast Forward", true).clicked() {
                self.goto_bar(self.doc.cursor.bar + 1);
            }
            if big(ui, ph::SKIP_FORWARD_CIRCLE, "Last Bar", true).clicked() {
                self.stop();
                self.goto_bar(self.doc.song.bar_count() - 1);
            }
            if big(ui, ph::CARET_LEFT, "Step Back", true).clicked() {
                self.step(-1);
            }
            if big(ui, ph::CARET_RIGHT, "Step Forward", true).clicked() {
                self.step(1);
            }
        });
        g.group(ui, "Options", ph::SLIDERS_HORIZONTAL, |ui| {
            if big_lit(ui, ph::REPEAT, "Loop", true, self.play.looping).clicked() {
                self.play.looping = !self.play.looping;
            }
            if big_lit(ui, ph::NUMBER_FOUR, "Count-in", true, self.play.count_in).clicked() {
                self.play.count_in = !self.play.count_in;
            }
            if big_lit(ui, ph::METRONOME, "Metronome", true, self.play.metronome).clicked() {
                self.play.metronome = !self.play.metronome;
            }
            if big_lit(
                ui,
                ph::PENCIL_LINE,
                "Play While Editing",
                true,
                self.play.while_editing,
            )
            .clicked()
            {
                self.play.while_editing = !self.play.while_editing;
            }
        });
        g.group(ui, "Speed", ph::GAUGE, |ui| {
            super::ribbon::big_menu(ui, ph::GAUGE, "Relative Speed", true, |ui| {
                for v in [25.0f32, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0] {
                    let on = (self.play.speed - v).abs() < 0.5;
                    if ui
                        .selectable_label(on, format!("{}%", num::whole::<i32>(v)))
                        .clicked()
                    {
                        self.play.speed = v;
                        ui.close();
                    }
                }
                ui.separator();
                ui.add(
                    egui::Slider::new(&mut self.play.speed, 10.0..=300.0)
                        .suffix("%")
                        .text("Speed"),
                );
                ui.add(egui::Slider::new(&mut self.play.master_volume, 0.0..=1.0).text("Volume"));
            });
            if big(ui, ph::GRADUATION_CAP, "Speed Trainer", true).clicked() {
                self.trainer.open = true;
            }
        });
    }

    /// The Tools tab's groups.
    pub(super) fn tools_groups(&mut self, ui: &mut Ui, g: &mut Groups) {
        let song = !self.browse.show;
        g.group(ui, "Music", ph::MUSIC_NOTES, |ui| {
            if big(ui, ph::VINYL_RECORD, "Tuner", true).clicked() {
                self.open_tuner();
            }
            if big(ui, ph::PIANO_KEYS, "Chords & Scales", true).clicked() {
                self.open_chord_scales(super::chordscales::Mode::Scales);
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
        g.group(ui, "Score", ph::FILE_TEXT, |ui| {
            if big(ui, ph::ARROWS_DOWN_UP, "Transpose", song).clicked() {
                self.xpose.open = true;
            }
            if big(ui, ph::USERS_THREE, "Add Harmony", song).clicked() {
                self.open_harmony();
            }
            if big(ui, ph::HAND, "Re-finger", song).clicked() {
                self.open_refinger();
            }
            if big(ui, ph::SHUFFLE, "Move / Swap Voices", song).clicked() {
                self.voice_ui.from = self.doc.cursor.voice;
                self.voice_ui.to = if self.doc.cursor.voice == 0 { 1 } else { 0 };
                self.voice_ui.range = if self.selection().is_some() {
                    super::voices::VoiceRange::Selection
                } else {
                    super::voices::VoiceRange::Bar
                };
                self.voice_ui.open = true;
            }
            if big(ui, ph::CHECK_SQUARE, "Check Bars", song).clicked() {
                self.check_bar_duration();
            }
            if big(ui, ph::TEXT_ALIGN_LEFT, "Complete Bars", song).clicked() {
                self.complete_bars();
            }
        });
        g.group(ui, "Commands", ph::TERMINAL_WINDOW, |ui| {
            if big(ui, ph::TERMINAL_WINDOW, "Command Palette", song).clicked() {
                self.cmdbar.open = true;
                self.cmdbar.text.clear();
                self.cmdbar.shown = false;
            }
            if big(ui, ph::LIST_BULLETS, "Action List", song).clicked() {
                self.open_palette_with("@");
            }
            if big(ui, ph::TEXT_T, "Expression Text", song).clicked() {
                self.open_palette_with(">");
            }
        });
    }

    /// The Window tab's groups.
    pub(super) fn window_groups(&mut self, ui: &mut Ui, g: &mut Groups) {
        let labels = self.tab_labels();
        let files = !labels.is_empty();
        g.group(ui, "Files", ph::FILES, |ui| {
            super::ribbon::big_menu(ui, ph::FILES, "Open Files", files, |ui| {
                for (i, (name, _)) in labels.iter().enumerate() {
                    let on = !self.browse.show && i == self.open.active;
                    if ui
                        .selectable_label(on, format!("{} {name}", i + 1))
                        .clicked()
                    {
                        self.switch_to(i);
                        ui.close();
                    }
                }
            });
            if big(ui, ph::CARET_LEFT, "Previous Tab", files).clicked() {
                self.cycle_tab(-1);
            }
            if big(ui, ph::CARET_RIGHT, "Next Tab", files).clicked() {
                self.cycle_tab(1);
            }
            if big_lit(ui, ph::HOUSE, "Start Screen", true, self.browse.show).clicked() {
                self.browse.show = true;
            }
        });
    }

    /// The Help tab's groups. A chord chart has its own help and no keyboard list or tour.
    pub(super) fn help_groups(&mut self, ui: &mut Ui, g: &mut Groups, chart: bool) {
        g.group(ui, "Help", ph::QUESTION, |ui| {
            if chart && big(ui, ph::LIGHTBULB, "Chart Help", true).clicked() {
                self.status = "Chords go in [brackets] before the syllable: [E]Let my heart. A line starting with | is bars: | E /// | B //// |.".into();
            }
            if big(ui, ph::BOOK_OPEN, "User Guide", true).clicked() {
                self.help.guide_open = true;
            }
            if !chart && big(ui, ph::KEYBOARD, "Shortcuts", true).clicked() {
                self.help.show_help = true;
            }
            if !chart && big(ui, ph::COMPASS, "Take the Tour", true).clicked() {
                self.start_tour();
            }
        });
        g.group(ui, "Adua", ph::INFO, |ui| {
            if big(ui, ph::INFO, "About", true).clicked() {
                self.help.show_about = true;
            }
            if big(ui, ph::ARROW_CIRCLE_DOWN, "Check for Updates", true).clicked() {
                let ctx = ui.ctx().clone();
                self.check_for_updates(&ctx);
            }
        });
    }
}
