//! Small popup dialogs for bar and beat settings (key and time signature,
//! section, tempo, repeats, endings, text, bend, trill, grace note), opened from
//! the menus, the palette, shortcuts or by clicking on the score.

use super::App;
use crate::model::{BarClef, ClefSign, Note};
use crate::num;
use egui::{Align2, Key, RichText, Vec2};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Popup {
    TimeSig,
    KeySig,
    Section,
    Tempo,
    Repeat,
    Endings,
    Text,
    Bend,
    Whammy,
    Trill,
    Grace,
    ArpeggioUp,
    ArpeggioDown,
    Clef,
}

impl Popup {
    fn title(self) -> &'static str {
        match self {
            Popup::TimeSig => "Time Signature",
            Popup::KeySig => "Key Signature",
            Popup::Section => "Section",
            Popup::Tempo => "Tempo",
            Popup::Repeat => "Repeat Close",
            Popup::Endings => "Alternate Endings",
            Popup::Text => "Text",
            Popup::Bend => "Bend",
            Popup::Whammy => "Whammy Bar",
            Popup::Trill => "Trill",
            Popup::Grace => "Grace Note",
            Popup::ArpeggioUp | Popup::ArpeggioDown => "Arpeggio",
            Popup::Clef => "Clef",
        }
    }
    fn needs_note(self) -> bool {
        matches!(
            self,
            Popup::Bend | Popup::Trill | Popup::Grace | Popup::ArpeggioUp | Popup::ArpeggioDown
        )
    }
}

pub fn key_name(k: i8) -> String {
    const SHARP: [&str; 8] = [
        "C major / A minor",
        "G major / E minor",
        "D major / B minor",
        "A major / F\u{266F} minor",
        "E major / C\u{266F} minor",
        "B major / G\u{266F} minor",
        "F\u{266F} major / D\u{266F} minor",
        "C\u{266F} major / A\u{266F} minor",
    ];
    const FLAT: [&str; 8] = [
        "C major / A minor",
        "F major / D minor",
        "B\u{266D} major / G minor",
        "E\u{266D} major / C minor",
        "A\u{266D} major / F minor",
        "D\u{266D} major / B\u{266D} minor",
        "G\u{266D} major / E\u{266D} minor",
        "C\u{266D} major / A\u{266D} minor",
    ];
    if k >= 0 {
        SHARP[k.min(7) as usize].to_string()
    } else {
        FLAT[(-k).min(7) as usize].to_string()
    }
}

fn bend_name(q: u8) -> String {
    match q {
        0 => "None".into(),
        1 => "\u{00BC} tone".into(),
        2 => "\u{00BD} tone".into(),
        4 => "Full".into(),
        6 => "1\u{00BD} tones".into(),
        8 => "2 tones".into(),
        q => format!("{} tones", q as f32 / 4.0),
    }
}

/// The Bend window's graph, with the shapes and sizes to start from.
fn bend_body(ui: &mut egui::Ui, curve: &mut Vec<(u8, i16)>) {
    use super::curveedit::{curve_editor, scaled};
    use crate::model::{plain_bend_kind, plain_bend_points};
    let peak = curve.iter().map(|p| p.1).max().unwrap_or(0).max(0);
    let amount = u8::try_from((peak + 12) / 25).unwrap_or(0);
    curve_editor(ui, egui::Id::new("bend-curve"), curve, 0, 300);
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label("Shape:");
        let kind = plain_bend_kind(curve);
        for (k, label) in [
            (0u8, "Bend"),
            (1, "Bend + release"),
            (2, "Pre-bend"),
            (3, "Pre-bend + release"),
        ] {
            if ui
                .selectable_label(
                    kind == Some(k) && *curve == plain_bend_points(amount, k),
                    label,
                )
                .clicked()
            {
                *curve = plain_bend_points(amount.max(1), k);
            }
        }
        if ui.button("Bend, release, bend").clicked() {
            let v = i16::from(amount.max(1)) * 25;
            *curve = vec![(0, 0), (15, v), (30, 0), (45, v), (60, v)];
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Amount:");
        for q in [1u8, 2, 4, 6, 8] {
            if ui.selectable_label(amount == q, bend_name(q)).clicked() {
                *curve = scaled(curve, i16::from(q) * 25);
            }
        }
    });
}

/// The Whammy Bar window's graph, with the shapes and depths to start from.
fn whammy_body(ui: &mut egui::Ui, curve: &mut Vec<(u8, i16)>) {
    use super::curveedit::{curve_editor, scaled, tones};
    use crate::model::WHAMMY_DIP;
    // Four tones down and two up, or as far as a shape read from a file goes.
    let lowest = curve.iter().map(|p| p.1).min().unwrap_or(0);
    let highest = curve.iter().map(|p| p.1).max().unwrap_or(0);
    let (floor, top) = (
        (lowest.div_euclid(100) * 100).min(-400),
        (highest + 99).div_euclid(100) * 100,
    );
    curve_editor(
        ui,
        egui::Id::new("whammy-curve"),
        curve,
        floor,
        top.max(200),
    );
    ui.add_space(4.0);
    let shapes: [(&str, Vec<(u8, i16)>); 5] = [
        ("Dip", WHAMMY_DIP.to_vec()),
        ("Dive", vec![(0, 0), (60, -200)]),
        ("Pre-dive", vec![(0, -100), (60, -400)]),
        ("Dive and hold", vec![(0, 0), (15, -200), (60, -200)]),
        (
            "Shake",
            (0..=12u8)
                .map(|i| (i * 5, if i % 2 == 0 { 0 } else { -100 }))
                .collect(),
        ),
    ];
    ui.horizontal_wrapped(|ui| {
        ui.label("Shape:");
        for (label, points) in shapes {
            if ui.button(label).clicked() {
                *curve = points;
            }
        }
    });
    let deepest = curve.iter().map(|p| p.1).min().unwrap_or(0);
    ui.horizontal_wrapped(|ui| {
        ui.label("Depth:");
        for h in [50i16, 100, 150, 200, 300] {
            if ui
                .selectable_label(
                    deepest == -h,
                    format!("{} tone{}", tones(h), if h > 100 { "s" } else { "" }),
                )
                .clicked()
            {
                *curve = scaled(curve, -h);
            }
        }
    });
}

impl App {
    /// Opens a popup with a copy of the current bar, beat and note to edit.
    pub(super) fn open_popup(&mut self, kind: Popup) {
        let beat = self.cur_beat().clone();
        let note = if self.doc.cursor.std.is_some() {
            self.note_at_std()
        } else {
            beat.note_on(num::fit::<u8>(self.doc.cursor.string))
                .cloned()
        }
        .or_else(|| beat.notes.first().cloned());
        if kind.needs_note() && note.is_none() {
            self.refuse("Put a note on this beat first.");
            return;
        }
        let mut note = note.unwrap_or_default();
        match kind {
            Popup::Bend if note.bend == 0 => {
                note.bend = 4;
                note.bend_kind = 0;
                note.bend_points.clear();
            }
            Popup::Trill if note.trill == 0 => note.trill = (note.fret + 2).min(30),
            Popup::Grace if note.grace.is_none() => note.grace = Some(note.fret.saturating_sub(2)),
            _ => {}
        }
        if kind == Popup::Clef {
            if let Some(why) = self.clef_refusal() {
                self.refuse(why);
                return;
            }
            let t = self.tr();
            self.pop.clef = t.bars[self.doc.cursor.bar]
                .clef
                .unwrap_or_else(|| t.usual_bar_clef());
            self.pop.transpose = true;
        }
        let mut mb = self.doc.song.master[self.doc.cursor.bar].clone();
        if kind == Popup::Tempo && self.doc.cursor.bar == 0 && mb.tempo.is_none() {
            mb.tempo = Some(self.doc.song.tempo);
        }
        if kind == Popup::Repeat && mb.repeat_close == 0 {
            mb.repeat_close = 2;
        }
        self.pop.text = match kind {
            Popup::Section => mb.marker.clone().unwrap_or_else(|| {
                let k = self
                    .doc
                    .song
                    .master
                    .iter()
                    .filter(|m| m.marker.is_some())
                    .count();
                format!("Section {}", (b'A' + num::fit::<u8>(k % 26)) as char)
            }),
            Popup::Text => beat.text.clone().unwrap_or_default(),
            _ => String::new(),
        };
        let mut beat = beat;
        // A new arpeggio (or one turned the other way) starts from the usual settings.
        let dir = match kind {
            Popup::ArpeggioDown => 1,
            Popup::ArpeggioUp => 2,
            _ => 0,
        };
        if dir != 0 && beat.fx.arpeggio == 0 {
            beat.fx.arp_len = 0;
            beat.fx.arp_falls = 0.0;
        }
        self.pop.curve = match kind {
            Popup::Bend => note.bend_shape(),
            _ if beat.fx.whammy => beat.fx.whammy_shape(),
            _ => crate::model::WHAMMY_DIP.to_vec(),
        };
        self.pop.bar = mb;
        self.pop.beat = beat;
        self.pop.note = note;
        self.pop.until_next = true;
        self.pop.which = Some(kind);
    }

    pub(super) fn popup_window(&mut self, ctx: &egui::Context) {
        let Some(kind) = self.pop.which else { return };
        let mut ok = false;
        let mut cancel = false;
        let mut remove = false;
        let mut hear = false;
        let bar_no = self.doc.cursor.bar + 1;
        egui::Window::new(kind.title())
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 140.0))
            .show(ctx, |ui| {
                ui.set_min_width(super::widgets::DIALOG_W);
                match kind {
                    Popup::TimeSig => {
                        ui.label(RichText::new(format!("Bar {bar_no}")).weak());
                        time_sig_body(ui, &mut self.pop.bar.num, &mut self.pop.bar.den);
                        ui.checkbox(&mut self.pop.until_next, "Until the next change");
                    }
                    Popup::Clef => {
                        ui.label(RichText::new("CLEF").strong().size(16.0));
                        ui.label(
                            RichText::new(format!("From bar {bar_no} to the next change")).weak(),
                        );
                        clef_body(
                            ui,
                            &mut self.pop.clef,
                            &mut self.pop.transpose,
                            self.music_font,
                        );
                    }
                    Popup::KeySig => {
                        ui.label(RichText::new("KEY SIGNATURE").strong().size(16.0));
                        ui.label(RichText::new(format!("Bar {bar_no}")).weak());
                        // The key on a staff, as it will look in the score.
                        let bass = self.doc.song.tracks[self.doc.cursor.track]
                            .instrument
                            .is_bass();
                        key_sig_body(
                            ui,
                            &mut self.pop.bar.key,
                            &mut self.pop.bar.key_minor,
                            bass,
                            self.music_font,
                        );
                        ui.checkbox(&mut self.pop.until_next, "Until the next change");
                    }
                    Popup::Section => {
                        ui.label(RichText::new(format!("Section starting at bar {bar_no}")).weak());
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut self.pop.text).desired_width(280.0),
                        );
                        r.request_focus();
                        ui.horizontal_wrapped(|ui| {
                            for s in [
                                "Intro",
                                "Verse",
                                "Pre-Chorus",
                                "Chorus",
                                "Bridge",
                                "Solo",
                                "Interlude",
                                "Outro",
                            ] {
                                if ui.small_button(s).clicked() {
                                    self.pop.text = s.to_string();
                                }
                            }
                        });
                        ui.label(
                            RichText::new("Write the name in [brackets] to show it in a frame.")
                                .small()
                                .weak(),
                        );
                    }
                    Popup::Tempo => {
                        if self.doc.cursor.bar == 0 {
                            ui.label(RichText::new("Tempo of the song").weak());
                            let mut t = self.pop.bar.tempo.unwrap_or(self.doc.song.tempo);
                            ui.add(egui::DragValue::new(&mut t).range(20..=400).suffix(" bpm"));
                            self.pop.bar.tempo = Some(t);
                        } else {
                            ui.label(RichText::new(format!("Tempo change at bar {bar_no}")).weak());
                            let mut on = self.pop.bar.tempo.is_some();
                            ui.horizontal(|ui| {
                                if ui.checkbox(&mut on, "Change to").changed() {
                                    self.pop.bar.tempo = if on {
                                        Some(self.doc.song.tempo_at(self.doc.cursor.bar))
                                    } else {
                                        None
                                    };
                                }
                                if let Some(t) = &mut self.pop.bar.tempo {
                                    ui.add(egui::DragValue::new(t).range(20..=400).suffix(" bpm"));
                                }
                            });
                        }
                    }
                    Popup::Repeat => {
                        ui.label(RichText::new(format!("Repeat closing at bar {bar_no}")).weak());
                        ui.horizontal(|ui| {
                            ui.label("Play");
                            ui.add(
                                egui::DragValue::new(&mut self.pop.bar.repeat_close).range(2..=16),
                            );
                            ui.label("times");
                        });
                        if ui.button("Remove the repeat").clicked() {
                            remove = true;
                        }
                    }
                    Popup::Endings => {
                        ui.label(
                            RichText::new(format!("Bar {bar_no} is played on these passes:"))
                                .weak(),
                        );
                        ui.horizontal_wrapped(|ui| {
                            for k in 0..8u8 {
                                let mut on = self.pop.bar.endings & (1 << k) != 0;
                                if ui.checkbox(&mut on, format!("{}.", k + 1)).changed() {
                                    self.pop.bar.endings ^= 1 << k;
                                }
                            }
                        });
                    }
                    Popup::Text => {
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut self.pop.text)
                                .desired_width(280.0)
                                .hint_text("e.g. rit., a tempo, slowly"),
                        );
                        r.request_focus();
                    }
                    Popup::Bend => {
                        ui.label(
                            RichText::new(format!(
                                "String {}, fret {}",
                                self.pop.note.string + 1,
                                self.pop.note.fret
                            ))
                            .weak(),
                        );
                        bend_body(ui, &mut self.pop.curve);
                        ui.horizontal(|ui| {
                            hear |= ui.button("Hear it").clicked();
                            remove |= ui.button("Remove the bend").clicked();
                        });
                    }
                    Popup::Whammy => {
                        ui.label(
                            RichText::new(format!(
                                "Bar {bar_no}, beat {}",
                                self.doc.cursor.beat + 1
                            ))
                            .weak(),
                        );
                        whammy_body(ui, &mut self.pop.curve);
                        ui.horizontal(|ui| {
                            hear |= ui.button("Hear it").clicked();
                            remove |= ui.button("Remove the whammy bar").clicked();
                        });
                    }
                    Popup::Trill => {
                        ui.label(
                            RichText::new(format!(
                                "String {}, fret {}",
                                self.pop.note.string + 1,
                                self.pop.note.fret
                            ))
                            .weak(),
                        );
                        ui.horizontal(|ui| {
                            ui.label("Trill with fret");
                            ui.add(egui::DragValue::new(&mut self.pop.note.trill).range(1..=30));
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Speed");
                            for (period, name) in [
                                (5, "Quarter"),
                                (4, "Eighth"),
                                (1, "Sixteenth"),
                                (0, "Thirty-second"),
                                (3, "Sixty-fourth"),
                            ] {
                                let now = self.pop.note.trill_period;
                                let on = now == period || (period == 0 && now == 2);
                                if ui.selectable_label(on, name).clicked() {
                                    self.pop.note.trill_period = period;
                                }
                            }
                        });
                        if ui.button("Remove the trill").clicked() {
                            remove = true;
                        }
                    }
                    Popup::ArpeggioUp | Popup::ArpeggioDown => {
                        arpeggio_editor(ui, kind == Popup::ArpeggioUp, &mut self.pop.beat.fx);
                    }
                    Popup::Grace => {
                        ui.label(
                            RichText::new(format!(
                                "Before string {}, fret {}",
                                self.pop.note.string + 1,
                                self.pop.note.fret
                            ))
                            .weak(),
                        );
                        let mut g = self.pop.note.grace.unwrap_or(0);
                        ui.horizontal(|ui| {
                            ui.label("Grace note on fret");
                            ui.add(egui::DragValue::new(&mut g).range(0..=30));
                        });
                        self.pop.note.grace = Some(g);
                        if ui.button("Remove the grace note").clicked() {
                            remove = true;
                        }
                    }
                }
                ui.add_space(6.0);
                if matches!(kind, Popup::ArpeggioUp | Popup::ArpeggioDown) {
                    // As in the original: Remove on the left, OK and Cancel on the right.
                    ui.horizontal(|ui| {
                        if ui
                            .add(egui::Button::new("Remove").min_size(Vec2::new(60.0, 24.0)))
                            .clicked()
                        {
                            remove = true;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(egui::Button::new("Cancel").min_size(Vec2::new(56.0, 24.0)))
                                .clicked()
                            {
                                cancel = true;
                            }
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("OK").color(egui::Color32::WHITE),
                                    )
                                    .fill(super::panels::BLUE)
                                    .min_size(Vec2::new(36.0, 24.0)),
                                )
                                .clicked()
                            {
                                ok = true;
                            }
                        });
                    });
                } else {
                    ui.horizontal(|ui| {
                        if ui.button(RichText::new("  OK  ").strong()).clicked() {
                            ok = true;
                        }
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                    });
                }
            });
        if ctx.input(|i| i.key_pressed(Key::Enter)) {
            ok = true;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            cancel = true;
        }
        if hear {
            self.hear_curve(kind == Popup::Whammy);
        }
        if remove {
            self.remove_popup_item(kind);
            self.pop.which = None;
        } else if ok {
            self.apply_popup(kind);
            self.pop.which = None;
        } else if cancel {
            self.pop.which = None;
        }
    }

    /// Plays the note with the curve in the window (a bend, or the beat's whammy bar), as drawn.
    fn hear_curve(&mut self, whammy: bool) {
        use crate::model::BendCurve;
        const SECS: f32 = 1.5;
        if self.play.playing || !self.play.sound_allowed {
            return;
        }
        let mut note = self.pop.note.clone();
        let bar = if whammy {
            BendCurve::of(&self.pop.curve)
        } else {
            note.set_bend_points(&self.pop.curve);
            None
        };
        self.ensure_audio();
        let track = self.doc.song.tracks[self.doc.cursor.track].as_heard_at(self.doc.cursor.bar);
        let sr = self
            .play
            .audio
            .as_ref()
            .filter(|a| a.error.is_none())
            .map(|a| a.sample_rate());
        let ev = crate::audio::curve_preview(
            &track,
            self.doc.cursor.track,
            &note,
            bar,
            sr.unwrap_or(48_000.0),
            SECS,
        );
        if self.midi.output_open() {
            let channels = crate::midi::playing(&self.doc.song.tracks)[self.doc.cursor.track];
            let curve = crate::midi::pitch_curve(
                ev.bend,
                ev.bend_shape,
                ev.bend_curve.as_ref(),
                ev.whammy.as_ref(),
                0.0,
                0.0,
                None,
                SECS,
            );
            self.midi.preview_bent(
                channels.of(note.string, false),
                &track.patch(),
                track.sound(&note),
                num::whole::<u8>(0.8 * track.volume.max(0.3) * 127.0),
                num::whole::<u64>(SECS * 1000.0),
                (!curve.is_empty()).then(|| curve.into()),
            );
        }
        if !self.device_plays(self.doc.cursor.track)
            && sr.is_some()
            && let Some(a) = &self.play.audio
        {
            a.preview(vec![ev]);
        }
    }

    fn remove_popup_item(&mut self, kind: Popup) {
        let s = self.pop.note.string;
        match kind {
            Popup::Repeat => self.bar_edit(|m| m.repeat_close = 0),
            Popup::Bend => self.edit(move |so, t, b, j, _| {
                if let Some(n) = so.tracks[t].bars[b].beats[j].note_on_mut(s) {
                    n.bend = 0;
                    n.bend_points.clear();
                }
            }),
            Popup::Whammy => self.beat_edit(|b| {
                b.fx.whammy = false;
                b.fx.whammy_points.clear();
            }),
            Popup::Trill => self.edit(move |so, t, b, j, _| {
                if let Some(n) = so.tracks[t].bars[b].beats[j].note_on_mut(s) {
                    n.trill = 0;
                    n.trill_period = 0;
                }
            }),
            Popup::Grace => self.edit(move |so, t, b, j, _| {
                if let Some(n) = so.tracks[t].bars[b].beats[j].note_on_mut(s) {
                    n.grace = None;
                }
            }),
            Popup::ArpeggioUp | Popup::ArpeggioDown => self.beat_edit(|b| {
                b.fx.arpeggio = 0;
                b.fx.arp_len = 0;
                b.fx.arp_falls = 0.0;
            }),
            _ => {}
        }
    }

    fn apply_popup(&mut self, kind: Popup) {
        let mb = self.pop.bar.clone();
        let bar = self.doc.cursor.bar;
        let until = self.pop.until_next;
        let text = self.pop.text.trim().to_string();
        let note = self.pop.note.clone();
        if matches!(kind, Popup::ArpeggioUp | Popup::ArpeggioDown) {
            let dir = if kind == Popup::ArpeggioDown { 1 } else { 2 };
            let (len, falls) = (self.pop.beat.fx.arp_len, self.pop.beat.fx.arp_falls);
            self.beat_edit(move |b| {
                b.fx.arpeggio = dir;
                b.fx.arp_len = len;
                b.fx.arp_falls = falls;
            });
            return;
        }
        if kind == Popup::Whammy {
            let points = self.pop.curve.clone();
            self.beat_edit(move |b| b.fx.set_whammy_points(&points));
            return;
        }
        match kind {
            Popup::TimeSig => self.edit(move |s, _, _, _, _| {
                let old = (s.master[bar].num, s.master[bar].den);
                let mut i = bar;
                while i < s.master.len()
                    && (i == bar || (until && (s.master[i].num, s.master[i].den) == old))
                {
                    s.master[i].num = mb.num;
                    s.master[i].den = mb.den;
                    i += 1;
                }
            }),
            Popup::KeySig => {
                self.edit(move |s, _, _, _, _| set_key(s, bar, mb.key, mb.key_minor, until))
            }
            Popup::Section => {
                self.bar_edit(move |m| m.marker = if text.is_empty() { None } else { Some(text) })
            }
            Popup::Tempo => {
                if bar == 0 {
                    let t = mb.tempo.unwrap_or(120);
                    self.edit(move |s, _, _, _, _| {
                        s.tempo = t;
                        s.master[0].tempo = None;
                    });
                } else {
                    self.bar_edit(move |m| m.tempo = mb.tempo);
                }
                self.play.total_secs = self.song_seconds();
            }
            Popup::Repeat => self.bar_edit(move |m| m.repeat_close = mb.repeat_close.max(2)),
            Popup::Endings => self.bar_edit(move |m| m.endings = mb.endings),
            Popup::Text => self.edit(move |s, t, b, j, _| {
                s.tracks[t].bars[b].beats[j].text = if text.is_empty() { None } else { Some(text) }
            }),
            // Handled above.
            Popup::ArpeggioUp | Popup::ArpeggioDown => {}
            Popup::Clef => self.change_clef(self.pop.clef, self.pop.transpose),
            Popup::Whammy => {}
            Popup::Bend | Popup::Trill | Popup::Grace => {
                let s = note.string;
                // What the curve drawn makes of the bend: its amount, its kind and its points.
                let mut shaped = Note::default();
                shaped.set_bend_points(&self.pop.curve);
                self.edit(move |so, t, b, j, _| {
                    if let Some(n) = so.tracks[t].bars[b].beats[j].note_on_mut(s) {
                        match kind {
                            Popup::Bend => {
                                n.bend = shaped.bend;
                                n.bend_kind = shaped.bend_kind;
                                n.bend_points = std::mem::take(&mut shaped.bend_points);
                            }
                            Popup::Trill => {
                                (n.trill, n.trill_period) = (note.trill, note.trill_period)
                            }
                            _ => n.grace = note.grace,
                        }
                    }
                });
            }
        }
    }
}

/// Sets a bar's key signature, and with `until` that of the bars after it that
/// were in the same key.
pub(super) fn set_key(s: &mut crate::model::Song, bar: usize, key: i8, minor: bool, until: bool) {
    let old = (s.master[bar].key, s.master[bar].key_minor);
    let mut i = bar;
    while i < s.master.len()
        && (i == bar || (until && (s.master[i].key, s.master[i].key_minor) == old))
    {
        s.master[i].key = key;
        s.master[i].key_minor = minor;
        i += 1;
    }
}

/// A clef's name with the letters Guitar Pro gives it.
pub(super) fn clef_name(sign: ClefSign) -> &'static str {
    match sign {
        ClefSign::G2 => "G2  Treble",
        ClefSign::F4 => "F4  Bass",
        ClefSign::C3 => "C3  Alto",
        ClefSign::C4 => "C4  Tenor",
    }
}

/// The octave signs a clef can carry, as Guitar Pro lists them.
const CLEF_OCTAVES: [(i8, &str); 5] = [
    (0, "Regular"),
    (1, "8va"),
    (2, "15ma"),
    (-1, "8vb"),
    (-2, "15mb"),
];

/// The clef window's controls, laid out as Guitar Pro 8's: the clef on a staff, the clef, its
/// octave sign, and Transpose.
fn clef_body(ui: &mut egui::Ui, clef: &mut BarClef, transpose: &mut bool, music_font: bool) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(220.0, 100.0), egui::Sense::hover());
    let p = ui.painter();
    let ink = egui::Color32::from_gray(235);
    let ls = 10.0;
    let top = r.center().y - 2.0 * ls;
    for line in 0..5 {
        let y = top + line as f32 * ls;
        p.line_segment(
            [
                egui::pos2(r.left() + 60.0, y),
                egui::pos2(r.right() - 60.0, y),
            ],
            egui::Stroke::new(1.0, egui::Color32::from_gray(150)),
        );
    }
    // The glyph, and the line (from the top) it is centred on.
    let (glyph, letter, line, size) = match clef.sign {
        ClefSign::G2 => ("\u{1D11E}", "G", 2.2, 5.6),
        ClefSign::F4 => ("\u{1D122}", "F", 1.0, 4.2),
        ClefSign::C3 => ("\u{1D121}", "C", 2.0, 4.2),
        ClefSign::C4 => ("\u{1D121}", "C", 1.0, 4.2),
    };
    let family = egui::FontFamily::Name(if music_font { "music" } else { "bold" }.into());
    let at = egui::pos2(r.center().x, top + line * ls);
    p.text(
        at,
        Align2::CENTER_CENTER,
        if music_font { glyph } else { letter },
        egui::FontId::new(ls * size, family),
        ink,
    );
    if clef.ottava != 0 {
        let y = if clef.ottava > 0 {
            top - 22.0
        } else {
            top + 4.0 * ls + 22.0
        };
        let label = if clef.ottava.abs() == 1 { "8" } else { "15" };
        p.text(
            egui::pos2(r.center().x, y),
            Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(14.0),
            ink,
        );
    }
    egui::Grid::new("clefg").num_columns(2).spacing(Vec2::new(10.0, 8.0)).show(ui, |ui| {
        ui.label("Clef:");
        egui::ComboBox::from_id_salt("clef-sign").width(120.0).selected_text(clef_name(clef.sign)).show_ui(ui, |ui| {
            for sign in ClefSign::ALL {
                ui.selectable_value(&mut clef.sign, sign, clef_name(sign));
            }
        });
        ui.end_row();
        ui.label("Octave:");
        let now = CLEF_OCTAVES.iter().find(|o| o.0 == clef.ottava).map_or("Regular", |o| o.1);
        egui::ComboBox::from_id_salt("clef-octave").width(120.0).selected_text(now).show_ui(ui, |ui| {
            for (value, name) in CLEF_OCTAVES {
                ui.selectable_value(&mut clef.ottava, value, name);
            }
        });
        ui.end_row();
        ui.label("Transpose:");
        // The switch writes On or Off beside itself.
        ui.horizontal(|ui| super::stylesheet::switch_of(ui, transpose, Vec2::new(34.0, 18.0)))
        .response
        .on_hover_text("On: the notes keep their pitch and move on the staff. Off: they keep their places and change pitch.");
        ui.end_row();
    });
}

/// "G (#)", "Bb (bb)", "F#m (######)": the key's tonic and its accidentals, like the original's list.
/// The time signature editor's controls (the score's popup and the chord
/// chart's): beats, beat value and the common signatures.
pub(super) fn time_sig_body(ui: &mut egui::Ui, num: &mut u8, den: &mut u8) {
    ui.horizontal(|ui| {
        let r = ui.add(egui::DragValue::new(num).range(1..=32));
        if ui.memory(|m| m.focused().is_none()) {
            r.request_focus();
        }
        ui.label(RichText::new("/").size(18.0));
        egui::ComboBox::from_id_salt("pop_den")
            .width(50.0)
            .selected_text(format!("{den}"))
            .show_ui(ui, |ui| {
                for d in [1u8, 2, 4, 8, 16, 32] {
                    ui.selectable_value(den, d, format!("{d}"));
                }
            });
    });
    ui.horizontal_wrapped(|ui| {
        for (n, d) in [
            (2u8, 4u8),
            (3, 4),
            (4, 4),
            (5, 4),
            (6, 8),
            (7, 8),
            (9, 8),
            (12, 8),
        ] {
            if ui
                .selectable_label(*num == n && *den == d, format!("{n}/{d}"))
                .clicked()
            {
                *num = n;
                *den = d;
            }
        }
    });
}

/// The key signature editor's controls (the score's popup and the chord
/// chart's): the key on a staff, major or minor, and the key note.
pub(super) fn key_sig_body(
    ui: &mut egui::Ui,
    key: &mut i8,
    key_minor: &mut bool,
    bass: bool,
    music_font: bool,
) {
    key_staff(ui, *key, bass, music_font);
    egui::Grid::new("keysig")
        .num_columns(2)
        .spacing(Vec2::new(10.0, 8.0))
        .show(ui, |ui| {
            ui.label("Mode:");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (minor, lab) in [(true, "Minor"), (false, "Major")] {
                    let on = *key_minor == minor;
                    let b = egui::Button::new(RichText::new(lab).color(if on {
                        egui::Color32::WHITE
                    } else {
                        egui::Color32::from_gray(200)
                    }))
                    .fill(if on {
                        super::panels::BLUE
                    } else {
                        egui::Color32::from_rgb(60, 64, 74)
                    })
                    .min_size(Vec2::new(54.0, 24.0));
                    if ui.add(b).clicked() {
                        *key_minor = minor;
                    }
                }
            });
            ui.end_row();
            ui.label("Note:");
            let minor = *key_minor;
            egui::ComboBox::from_id_salt("pop_key")
                .width(150.0)
                .selected_text(key_label(*key, minor))
                .show_ui(ui, |ui| {
                    for k in -7i8..=7 {
                        ui.selectable_value(key, k, key_label(k, minor));
                    }
                });
            ui.end_row();
        });
    ui.label(RichText::new(key_name(*key)).weak());
}

/// A key's name without its sharps or flats: "E", "C#m".
pub fn key_short(k: i8, minor: bool) -> String {
    key_label(k, minor)
        .split(' ')
        .next()
        .unwrap_or("")
        .to_string()
}

pub fn key_label(k: i8, minor: bool) -> String {
    const MAJOR: [&str; 15] = [
        "Cb", "Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#",
    ];
    const MINOR: [&str; 15] = [
        "Abm", "Ebm", "Bbm", "Fm", "Cm", "Gm", "Dm", "Am", "Em", "Bm", "F#m", "C#m", "G#m", "D#m",
        "A#m",
    ];
    let i = (k.clamp(-7, 7) + 7) as usize;
    let name = if minor { MINOR[i] } else { MAJOR[i] };
    match k {
        0 => name.to_string(),
        k if k > 0 => format!("{name} ({})", "#".repeat(k as usize)),
        k => format!("{name} ({})", "b".repeat((-k) as usize)),
    }
}

/// A staff with a clef and the sharps or flats of a key, drawn light on the dialog.
fn key_staff(ui: &mut egui::Ui, key: i8, bass: bool, music_font: bool) {
    use egui::{Color32, FontFamily, FontId, Pos2, Sense, Stroke};
    let (r, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(240.0), 78.0),
        Sense::hover(),
    );
    let p = ui.painter();
    let ls = 8.0;
    let top = r.top() + 22.0;
    let ink = Color32::from_gray(235);
    let width = 120.0;
    let left = r.center().x - width * 0.5;
    for i in 0..5 {
        let y = top + i as f32 * ls;
        p.line_segment(
            [Pos2::new(left, y), Pos2::new(left + width, y)],
            Stroke::new(1.0, Color32::from_gray(200)),
        );
    }
    let bottom = top + 4.0 * ls;
    let music = |s: f32| FontId::new(s, FontFamily::Name("music".into()));
    if music_font {
        if bass {
            p.text(
                Pos2::new(left + 16.0, top + ls),
                Align2::CENTER_CENTER,
                "\u{1D122}",
                music(ls * 4.2),
                ink,
            );
        } else {
            p.text(
                Pos2::new(left + 16.0, top + 2.2 * ls),
                Align2::CENTER_CENTER,
                "\u{1D11E}",
                music(ls * 5.6),
                ink,
            );
        }
    } else {
        p.text(
            Pos2::new(left + 16.0, top + 2.0 * ls),
            Align2::CENTER_CENTER,
            if bass { "F" } else { "G" },
            FontId::proportional(ls * 3.5),
            ink,
        );
    }
    let glyph = if key > 0 { "\u{266F}" } else { "\u{266D}" };
    for (i, pos) in crate::score::key_positions(key).iter().enumerate() {
        let pos = if bass { pos - 2 } else { *pos };
        let y = bottom - pos as f32 * ls * 0.5;
        p.text(
            Pos2::new(left + 38.0 + i as f32 * 10.0, y),
            Align2::CENTER_CENTER,
            glyph,
            music(ls * 2.4),
            ink,
        );
    }
}

/// Arpeggio duration slider range, 480 to the quarter note: a 32nd note to a half note.
const ARP_MIN: f32 = 60.0;
const ARP_MAX: f32 = 960.0;

/// The Arpeggio window's settings, laid out like the original's: the
/// duration slider with note values above it, and the start time slider.
fn arpeggio_editor(ui: &mut egui::Ui, up: bool, fx: &mut crate::model::BeatFx) {
    use egui::{Color32, FontFamily, FontId, Pos2, Sense, Stroke};
    ui.set_width(300.0);
    ui.label(
        RichText::new(if up { "ARPEGGIO UP" } else { "ARPEGGIO DOWN" })
            .size(16.0)
            .family(FontFamily::Name("bold".into()))
            .color(Color32::WHITE),
    );
    ui.add_space(6.0);
    ui.label(
        RichText::new("Duration")
            .size(14.0)
            .color(Color32::from_gray(230)),
    );
    // Note values above the slider, each over its length.
    let (r, _) = ui.allocate_exact_size(Vec2::new(300.0, 26.0), Sense::hover());
    // Lined up with the slider below (270 wide, its handle 8 from each end).
    let track_x = |v: f32| r.left() + 8.0 + (v - ARP_MIN) / (ARP_MAX - ARP_MIN) * (270.0 - 16.0);
    let p = ui.painter();
    let ink = Color32::from_gray(235);
    for (ticks, flags, filled) in [
        (60.0, 3usize, true),
        (240.0, 1, true),
        (480.0, 0, true),
        (960.0, 0, false),
    ] {
        let c = Pos2::new(track_x(ticks) - 1.0, r.bottom() - 5.0);
        if filled {
            p.add(egui::Shape::ellipse_filled(c, Vec2::new(3.6, 2.6), ink));
        } else {
            p.add(egui::Shape::ellipse_stroke(
                c,
                Vec2::new(3.6, 2.6),
                Stroke::new(1.2, ink),
            ));
        }
        let top = c + Vec2::new(3.2, -17.0);
        p.line_segment([c + Vec2::new(3.2, 0.0), top], Stroke::new(1.2, ink));
        for f in 0..flags {
            let y = f as f32 * 3.0;
            p.line_segment(
                [top + Vec2::new(0.0, y), top + Vec2::new(4.5, y + 5.0)],
                Stroke::new(1.3, ink),
            );
        }
    }
    let mut len = if fx.arp_len == 0 {
        480.0
    } else {
        fx.arp_len as f32
    };
    ui.spacing_mut().slider_width = 270.0;
    if ui
        .add(
            egui::Slider::new(&mut len, ARP_MIN..=ARP_MAX)
                .show_value(false)
                .trailing_fill(true)
                .handle_shape(egui::style::HandleShape::Circle),
        )
        .on_hover_text(format!("{:.2} beats", len / 480.0))
        .changed()
    {
        fx.arp_len = num::whole::<u16>(len.round());
    }
    ui.add_space(4.0);
    ui.label(
        RichText::new("Start time")
            .size(14.0)
            .color(Color32::from_gray(230)),
    );
    ui.horizontal(|ui| {
        ui.label("Falls on time");
        let mut start = 1.0 - fx.arp_falls;
        ui.spacing_mut().slider_width = 140.0;
        if ui
            .add(
                egui::Slider::new(&mut start, 0.0..=1.0)
                    .show_value(false)
                    .trailing_fill(true)
                    .handle_shape(egui::style::HandleShape::Circle),
            )
            .changed()
        {
            fx.arp_falls = (1.0 - start).clamp(0.0, 1.0);
        }
        ui.label("Starts on time");
    });
    let _ = FontId::default();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_labels() {
        assert_eq!(key_label(1, false), "G (#)");
        assert_eq!(key_label(-2, false), "Bb (bb)");
        assert_eq!(key_label(0, false), "C");
        assert_eq!(key_label(0, true), "Am");
        assert_eq!(key_label(-7, false), "Cb (bbbbbbb)");
    }
}
