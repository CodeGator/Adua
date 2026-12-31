//! Tools > Add Harmony: a harmony to one part of a score, as a new track under
//! it or written into a voice of a track that exists, for all of it or for the
//! selected beats (see `harmony.rs`).

use super::App;
use super::stylesheet::BLUE;
use crate::harmony::{self, Harmony, Interval, Place, Span};
use crate::model::{InstrumentType, Track, VOICES};
use egui::{Align, Align2, Color32, Layout, RichText, Vec2};

/// The window's state.
pub struct HarmonyDlg {
    /// The track harmonized.
    pub source: usize,
    /// The track the harmony goes into (none: a new one).
    pub into: Option<usize>,
    /// The voice harmonized and the voice written, when it goes into a track.
    pub from_voice: usize,
    pub voice: usize,
    pub interval: Interval,
    /// Only the selected beats (otherwise the whole track).
    pub selected: bool,
    /// Fit the score's chord names as well as the key.
    pub chords: bool,
}

fn pitched(t: &Track) -> bool {
    t.kind() != InstrumentType::Drums
}

fn used(t: &Track, v: usize) -> bool {
    t.bars.iter().any(|b| b.voice_used(v))
}

impl HarmonyDlg {
    /// The voice to harmonize: the first with notes.
    fn choose_from(&mut self, tracks: &[Track]) {
        self.from_voice = (0..VOICES)
            .find(|&v| used(&tracks[self.source], v))
            .unwrap_or(0);
    }

    /// The voice to write: the first free one that isn't the one harmonized, or
    /// else the first that isn't.
    fn choose_voice(&mut self, tracks: &[Track]) {
        let Some(into) = self.into else { return };
        let (same, from) = (into == self.source, self.from_voice);
        let possible = move |v: &usize| !(same && *v == from);
        let free = (0..VOICES)
            .filter(possible)
            .find(|&v| !used(&tracks[into], v));
        self.voice = free.or_else(|| (0..VOICES).find(possible)).unwrap_or(0);
    }
}

impl App {
    pub(super) fn open_harmony(&mut self) {
        if self.browse.show || self.doc.chart.is_some() {
            return;
        }
        // The cursor's track, or the first with pitches.
        let tracks = &self.doc.song.tracks;
        let source = Some(self.doc.cursor.track)
            .filter(|&t| pitched(&tracks[t]))
            .or_else(|| tracks.iter().position(pitched));
        let Some(source) = source else {
            self.refuse("Drum tracks have no pitches to harmonize.");
            return;
        };
        let mut dlg = HarmonyDlg {
            source,
            into: None,
            from_voice: 0,
            voice: 1,
            interval: self.harm.last,
            selected: self.selection().is_some(),
            chords: !self.harm.key_only,
        };
        dlg.choose_from(tracks);
        self.harm.open = Some(dlg);
    }

    /// The beats selected, as a stretch of time. The selection is made in the
    /// cursor's voice; the stretch takes in every voice.
    fn selected_span(&self) -> Option<Span> {
        let ((b0, j0), (b1, j1)) = self.selection()?;
        let bars = &self.tr().bars;
        let from = bars.get(b0)?.beat_start(self.doc.cursor.voice, j0);
        let last = bars.get(b1)?;
        let to = last.beat_start(self.doc.cursor.voice, j1)
            + last.voice(self.doc.cursor.voice).get(j1)?.ticks();
        Some(Span {
            from: (b0, from),
            to: (b1, to),
        })
    }

    /// The harmony the window asks for, worked out but not yet written.
    fn harmony_of(&self, d: &HarmonyDlg) -> Harmony {
        let span = if d.selected {
            self.selected_span()
        } else {
            None
        };
        let chords = d.chords && harmony::has_chords(&self.doc.song);
        match d.into {
            Some(track) => {
                let place = Place {
                    from_voice: d.from_voice,
                    track,
                    voice: d.voice,
                };
                harmony::add(&self.doc.song, d.source, place, d.interval, span, chords)
            }
            None => harmony::make(&self.doc.song, d.source, d.interval, span, chords),
        }
    }

    pub(super) fn add_harmony(&mut self, d: &HarmonyDlg) {
        let made = self.harmony_of(d);
        if made.notes == 0 {
            self.refuse(if made.left_out > 0 {
                "None of the harmony notes fit on that instrument."
            } else {
                "There are no notes there to harmonize."
            });
            return;
        }
        let (name, into) = (made.track.name.clone(), d.into);
        let at = into.unwrap_or(d.source + 1);
        let track = made.track;
        self.edit(move |s, _, _, _, _| match into {
            Some(t) => s.tracks[t] = track,
            None => s.tracks.insert(at, track),
        });
        self.doc.cursor.track = at;
        if into.is_some() {
            self.doc.cursor.voice = d.voice;
        }
        self.doc.cursor.sel_anchor = None;
        self.clamp_cursor();
        self.view.scroll_to_cursor = true;
        let mut said = match into {
            Some(_) => format!("Added a harmony to voice {} of {name}.", d.voice + 1),
            None => format!("Added {name}."),
        };
        let count = |n: usize| {
            if n == 1 {
                "one note".to_string()
            } else {
                format!("{n} notes")
            }
        };
        if made.replaced > 0 {
            said += &format!(" It replaced {}.", count(made.replaced));
        }
        if made.moved > 0 {
            said += &format!(" The chords moved {}.", count(made.moved));
        }
        if made.left_out > 0 {
            said += &format!(
                " Left out, as they didn't fit on the instrument: {}.",
                count(made.left_out)
            );
        }
        self.status = said + " Edit > Undo takes it back.";
    }

    pub(super) fn harmony_window(&mut self, ctx: &egui::Context) {
        let Some(mut dlg) = self.harm.open.take() else {
            return;
        };
        let span = self.selected_span();
        dlg.selected &= span.is_some();
        let named = harmony::has_chords(&self.doc.song);
        let tracks = &self.doc.song.tracks;
        let title = |i: usize| format!("{}. {}", i + 1, tracks[i].name);
        // What would be lost, worked out only when writing into a track.
        let replaced = dlg
            .into
            .map(|_| self.harmony_of(&dlg).replaced)
            .unwrap_or(0);
        let (mut open, mut ok, mut cancel) = (true, false, false);
        egui::Window::new("Add Harmony")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(super::widgets::DIALOG_W);
                let before = (dlg.source, dlg.into, dlg.from_voice);
                egui::Grid::new("harmony-tracks").spacing(Vec2::new(10.0, 6.0)).show(ui, |ui| {
                    ui.label(RichText::new("FROM").strong());
                    egui::ComboBox::from_id_salt("harmony-from").selected_text(title(dlg.source)).width(200.0).show_ui(ui, |ui| {
                        for (i, t) in tracks.iter().enumerate() {
                            if pitched(t) {
                                ui.selectable_value(&mut dlg.source, i, title(i));
                            }
                        }
                    });
                    // Which voice, when it matters.
                    let many = (0..VOICES).filter(|&v| used(&tracks[dlg.source], v)).count() > 1;
                    if dlg.into.is_some() && many {
                        ui.horizontal(|ui| {
                            ui.label("Voice");
                            for v in 0..VOICES {
                                let has = used(&tracks[dlg.source], v);
                                if ui.add_enabled(has, egui::Button::selectable(dlg.from_voice == v, format!("{}", v + 1))).clicked() {
                                    dlg.from_voice = v;
                                }
                            }
                        });
                    }
                    ui.end_row();
                    ui.label(RichText::new("INTO").strong());
                    let chosen = dlg.into.map(title).unwrap_or_else(|| "A new track".into());
                    egui::ComboBox::from_id_salt("harmony-into").selected_text(chosen).width(200.0).show_ui(ui, |ui| {
                        ui.selectable_value(&mut dlg.into, None, "A new track");
                        for (i, t) in tracks.iter().enumerate() {
                            if pitched(t) {
                                ui.selectable_value(&mut dlg.into, Some(i), title(i));
                            }
                        }
                    });
                    if let Some(into) = dlg.into {
                        ui.horizontal(|ui| {
                            ui.label("Voice");
                            for v in 0..VOICES {
                                let possible = !(into == dlg.source && v == dlg.from_voice);
                                if ui.add_enabled(possible, egui::Button::selectable(dlg.voice == v, format!("{}", v + 1))).clicked() {
                                    dlg.voice = v;
                                }
                            }
                        });
                    }
                    ui.end_row();
                });
                // A new choice of tracks picks the voices again.
                if dlg.source != before.0 {
                    dlg.choose_from(tracks);
                }
                if (dlg.source, dlg.into, dlg.from_voice) != before {
                    dlg.choose_voice(tracks);
                }
                if replaced > 0 {
                    let notes = if replaced == 1 { "a note".to_string() } else { format!("{replaced} notes") };
                    ui.colored_label(Color32::from_rgb(255, 217, 120), format!("This writes over {notes} already in that voice."));
                }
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
            self.harm.last = dlg.interval;
            self.harm.key_only = !dlg.chords;
            self.add_harmony(&dlg);
        } else if open && !cancel && !super::widgets::escape_pressed(ctx) {
            self.harm.open = Some(dlg);
        }
    }
}
