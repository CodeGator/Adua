//! Commands used by the menus and shortcuts, plus the small dialogs and the keyboard view.

use super::App;
use super::panels::BLUE;
use crate::audio;
use crate::model::*;
use crate::num;
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Ui, Vec2};

impl App {
    pub(super) fn dialog_open(&self) -> bool {
        self.goto.open
            || self.xpose.open
            || self.cmdbar.open
            || self.tools.add_track.open
            || self.tools.chord_open
            || self.pop.which.is_some()
            || self.voice_ui.open
            || self.harm.open.is_some()
            || self.refinger.is_some()
            || self.autom.open
            || self.tools.special_paste.is_some()
            || self.tools.export_dlg.is_some()
            || self.tools.print_preview.is_some()
            || self.tools.style_dlg.is_some()
            || self.tools.prefs_dlg.is_some()
            || self.view.zoom_custom.is_some()
    }

    pub(super) fn check_bar_duration(&mut self) {
        let tr = &self.doc.song.tracks[self.doc.cursor.track];
        let n = self.doc.song.bar_count();
        let found = (1..=n).map(|k| (self.doc.cursor.bar + k) % n).find(|&b| {
            let bar = &tr.bars[b];
            bar.wrong_length(self.doc.song.master[b].ticks())
        });
        match found {
            Some(b) => {
                self.goto_bar(b);
                self.refuse(format!(
                    "Bar {} doesn't add up to its time signature.",
                    b + 1
                ));
            }
            None => self.status = "Every bar in this track has the right length.".into(),
        }
    }

    pub(super) fn toggle_fullscreen(&mut self) {
        self.win.fullscreen = !self.win.fullscreen;
        self.win.fullscreen_changed = true;
    }

    pub(super) fn play_from_start(&mut self) {
        self.stop();
        self.goto_bar(0);
        self.play();
    }

    pub(super) fn move_track(&mut self, dir: i32) {
        let i = num::fit::<i32>(self.doc.cursor.track);
        let j = i + dir;
        if j < 0 || j >= num::fit::<i32>(self.doc.song.tracks.len()) {
            return;
        }
        self.edit(|s, _, _, _, _| s.tracks.swap(i as usize, j as usize));
        self.doc.cursor.track = j as usize;
    }

    pub(super) fn duplicate_track(&mut self) {
        let ti = self.doc.cursor.track;
        self.edit(|s, _, _, _, _| {
            let mut t = s.tracks[ti].clone();
            t.id = Default::default();
            t.name = format!("{} (copy)", t.name);
            t.solo = false;
            // The copy gets channels of its own.
            t.midi = None;
            s.tracks.insert(ti + 1, t);
        });
        self.doc.cursor.track = ti + 1;
        self.clamp_cursor();
    }

    /// Moves the note under the cursor up (+1) or down (-1) to the next line or
    /// space of the staff: the next note of the bar's key, on the same string.
    pub(super) fn move_on_staff(&mut self, dir: i32) {
        let beat = self.cur_beat();
        let Some(n) = beat
            .note_on(num::fit::<u8>(self.doc.cursor.string))
            .or_else(|| beat.notes.first())
        else {
            return;
        };
        let pitch = self.tr().pitch(n) as i32;
        let tonic = (self.doc.song.master[self.doc.cursor.bar].key as i32 * 7).rem_euclid(12);
        let in_key = |q: i32| [0, 2, 4, 5, 7, 9, 11].contains(&(q - tonic).rem_euclid(12));
        let mut d = dir;
        while !in_key(pitch + d) && d.abs() < 3 {
            d += dir;
        }
        self.note_edit(move |x| x.fret = (x.fret as i32 + d).clamp(0, 30) as u8);
    }

    pub(super) fn goto_section(&mut self, dir: i32) {
        let marks: Vec<usize> = self
            .doc
            .song
            .master
            .iter()
            .enumerate()
            .filter(|(_, m)| m.marker.is_some())
            .map(|(i, _)| i)
            .collect();
        let target = if dir > 0 {
            marks.iter().find(|&&b| b > self.doc.cursor.bar)
        } else {
            marks.iter().rev().find(|&&b| b < self.doc.cursor.bar)
        };
        if let Some(&b) = target {
            self.goto_bar(b);
        }
    }

    pub(super) fn edit_section(&mut self) {
        self.open_popup(super::popups::Popup::Section);
    }

    pub(super) fn shift_octave(&mut self, dir: i32) {
        let maxf = self.tr().frets as i32;
        let ok = self
            .cur_beat()
            .notes
            .iter()
            .all(|n| (0..=maxf).contains(&(n.fret as i32 + 12 * dir)));
        if !ok {
            self.refuse("That would go past the end of the fretboard.");
            return;
        }
        self.transpose(12 * dir);
    }

    /// Deletes the selected beats, or the beat under the cursor.
    pub(super) fn delete_beats(&mut self) {
        if self.selection().is_some() {
            self.delete_at_cursor();
            return;
        }
        if self.doc.song.tracks[self.doc.cursor.track].bars[self.doc.cursor.bar]
            .voice(self.doc.cursor.voice)
            .len()
            > 1
        {
            self.edit(|s, t, b, j, _| {
                s.tracks[t].bars[b].beats.remove(j);
            });
        } else {
            self.edit(|s, t, b, _, _| {
                let clef = s.tracks[t].bars[b].clef;
                s.tracks[t].bars[b] = Bar {
                    clef,
                    ..Bar::empty()
                };
            });
        }
    }

    fn bar_range(&self) -> (usize, usize) {
        match self.selection() {
            Some((a, b)) => (a.0, b.0),
            None => (self.doc.cursor.bar, self.doc.cursor.bar),
        }
    }

    /// Copies whole bars of every track.
    pub(super) fn all_track_copy(&mut self) {
        let (a, b) = self.bar_range();
        self.clip.bars = (a..=b)
            .map(|i| {
                (
                    self.doc.song.master[i].clone(),
                    self.doc
                        .song
                        .tracks
                        .iter()
                        .map(|t| t.bars[i].clone())
                        .collect(),
                )
            })
            .collect();
        if !self.prefs.copy_diagrams {
            for (_, bars) in &mut self.clip.bars {
                for bar in bars.iter_mut() {
                    for b in bar.all_beats_mut() {
                        b.chord_diagram = false;
                    }
                }
            }
        }
        self.status = format!("Copied {} bar(s) of every track.", b - a + 1);
    }

    pub(super) fn all_track_cut(&mut self) {
        self.all_track_copy();
        let (a, b) = self.bar_range();
        if b - a + 1 >= self.doc.song.bar_count() {
            self.refuse("A song needs at least one bar.");
            return;
        }
        self.edit(|s, _, _, _, _| {
            s.master.drain(a..=b);
            for t in &mut s.tracks {
                t.bars.drain(a..=b);
            }
        });
        self.doc.cursor.sel_anchor = None;
        self.goto_bar(a.min(self.doc.song.bar_count() - 1));
    }

    /// Inserts copied bars before the current bar.
    pub(super) fn all_track_paste(&mut self) {
        if self.clip.bars.is_empty() {
            return;
        }
        let clip = self.clip.bars.clone();
        let at = self.doc.cursor.bar;
        let n = clip.len();
        self.edit(|s, _, _, _, _| {
            for (k, (mb, bars)) in clip.into_iter().enumerate() {
                s.master.insert(at + k, mb);
                for (ti, t) in s.tracks.iter_mut().enumerate() {
                    t.bars
                        .insert(at + k, bars.get(ti).cloned().unwrap_or_else(Bar::empty));
                }
            }
        });
        self.status = format!("Pasted {n} bar(s).");
    }

    /// Fills bars that are too short with rests and trims bars that are too long.
    pub(super) fn complete_bars(&mut self) {
        self.edit(|s, t, _, _, _| {
            for (bi, bar) in s.tracks[t].bars.iter_mut().enumerate() {
                let need = s.master[bi].ticks();
                if bar.beats.len() == 1 && bar.is_empty() {
                    continue;
                }
                while bar.ticks() > need
                    && bar.beats.len() > 1
                    && bar.beats.last().map(|b| b.is_rest()).unwrap_or(false)
                {
                    bar.beats.pop();
                }
                let mut left = need.saturating_sub(bar.ticks());
                for d in Dur::ALL {
                    while left >= d.ticks() {
                        bar.beats.push(Beat::rest(d));
                        left -= d.ticks();
                    }
                }
            }
        });
        self.status = "Short bars were filled with rests.".into();
    }

    pub(super) fn open_containing_folder(&mut self) {
        let Some(p) = self.doc.path.clone() else {
            self.refuse("Save the song first.");
            return;
        };
        #[cfg(target_os = "windows")]
        let r = std::process::Command::new(crate::programs::opener())
            .arg(format!("/select,{}", p.display()))
            .spawn();
        #[cfg(target_os = "macos")]
        let r = std::process::Command::new("open").arg("-R").arg(&p).spawn();
        #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
        let r = std::process::Command::new("xdg-open")
            .arg(p.parent().unwrap_or(&p))
            .spawn();
        if let Err(e) = r {
            self.status = super::notice::failed(format!("Couldn't open the folder: {e}"));
        }
    }

    /// Plays the open strings from lowest to highest.
    pub(super) fn play_tuning(&mut self) {
        if !self.play.sound_allowed {
            return;
        }
        self.ensure_audio();
        let Some(a) = &self.play.audio else { return };
        if a.error.is_some() {
            return;
        }
        let sr = a.sample_rate();
        let tr = self.doc.song.tracks[self.doc.cursor.track].clone();
        let notes = (0..tr.strings()).rev().enumerate().map(|(k, s)| {
            let mut ev = audio::note_preview(
                &tr,
                self.doc.cursor.track,
                &Note::new(num::fit::<u8>(s), 0),
                sr,
            );
            ev.start = num::whole::<u64>(k as f32 * sr * 0.35);
            ev.len = num::whole::<u64>(sr * 0.9);
            ev
        });
        a.preview(notes.collect());
    }

    pub(super) fn transpose_song(&mut self, semis: i32, all_tracks: bool) {
        let cur = self.doc.cursor.track;
        let mut clipped = false;
        let range = if self.xpose.sel_only {
            self.selection()
                .map(|(a, b)| (a.0, b.0))
                .unwrap_or((self.doc.cursor.bar, self.doc.cursor.bar))
        } else {
            (0, self.doc.song.bar_count() - 1)
        };
        let diatonic = self.xpose.diatonic;
        let change_key = self.xpose.key && !diatonic;
        self.edit(|s, _, _, _, _| {
            let keys: Vec<i8> = s.master.iter().map(|m| m.key).collect();
            for (ti, t) in s.tracks.iter_mut().enumerate() {
                if !all_tracks && ti != cur {
                    continue;
                }
                let maxf = t.frets as i32;
                let nstr = t.tuning.len();
                // Each string's open pitch, with any capo on it.
                let open: Vec<i32> = (0..nstr)
                    .map(|s| t.tuning[s] as i32 + t.capo_at(s) as i32)
                    .collect();
                for (bi, bar) in t.bars.iter_mut().enumerate() {
                    if bi < range.0 || bi > range.1 {
                        continue;
                    }
                    let key = keys[bi];
                    for beat in bar.all_beats_mut() {
                        let mut out: Vec<Note> = vec![];
                        for n in beat.notes.drain(..) {
                            let from = open[n.string as usize] + n.fret as i32;
                            let target = if diatonic {
                                diatonic_shift(from, key, semis)
                            } else {
                                from + semis
                            };
                            // Same string if possible, otherwise the nearest free string.
                            let mut placed = None;
                            let mut order: Vec<usize> = (0..nstr).collect();
                            order.sort_by_key(|&s| (num::fit::<i32>(s) - n.string as i32).abs());
                            for s in order {
                                let f = target - open[s];
                                if (0..=maxf).contains(&f)
                                    && !out.iter().any(|o| o.string as usize == s)
                                {
                                    placed = Some((s, f));
                                    break;
                                }
                            }
                            match placed {
                                Some((s, f)) => {
                                    let mut m = n;
                                    m.string = num::fit::<u8>(s);
                                    m.fret = num::fit::<u8>(f);
                                    out.push(m);
                                }
                                None => clipped = true,
                            }
                        }
                        out.sort_by_key(|n| n.string);
                        beat.notes = out;
                    }
                }
            }
            if change_key {
                for m in &mut s.master[range.0..=range.1] {
                    let k = (m.key as i32 + semis * 7).rem_euclid(12);
                    m.key = if k > 6 {
                        num::fit::<i8>(k - 12)
                    } else {
                        num::fit::<i8>(k)
                    };
                }
            }
        });
        if clipped {
            self.refuse("Transposed. Some notes didn't fit on the fretboard and were removed.");
        } else {
            self.status = format!("Transposed by {semis:+} semitone(s).");
        }
    }

    pub(super) fn small_dialogs(&mut self, ctx: &egui::Context) {
        if self.goto.open {
            let mut open = true;
            let mut go = false;
            egui::Window::new("Go to")
                .collapsible(false)
                .resizable(false)
                .open(&mut open)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.set_min_width(super::widgets::DIALOG_W);
                    ui.horizontal(|ui| {
                        ui.label(format!("Bar (1\u{2013}{}):", self.doc.song.bar_count()));
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut self.goto.text).desired_width(60.0),
                        );
                        r.request_focus();
                        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            go = true;
                        }
                    });
                    let marks: Vec<(usize, String)> = self
                        .doc
                        .song
                        .master
                        .iter()
                        .enumerate()
                        .filter_map(|(i, m)| m.marker.clone().map(|n| (i, n)))
                        .collect();
                    if !marks.is_empty() {
                        ui.label(RichText::new("Or a section:").weak());
                        ui.horizontal_wrapped(|ui| {
                            for (i, n) in marks {
                                if ui.button(n).clicked() {
                                    self.goto.text = format!("{}", i + 1);
                                    go = true;
                                }
                            }
                        });
                    }
                    if ui.button("Go").clicked() {
                        go = true;
                    }
                });
            if go {
                if let Ok(b) = self.goto.text.trim().parse::<usize>() {
                    self.goto_bar(b.saturating_sub(1));
                }
                open = false;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                open = false;
            }
            self.goto.open = open;
        }
        if self.xpose.open {
            let mut open = true;
            let mut apply = false;
            egui::Window::new("Transpose").collapsible(false).resizable(false).open(&mut open).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                ui.set_min_width(super::widgets::DIALOG_W);
                ui.horizontal(|ui| {
                    ui.label("Semitones:");
                    ui.add(egui::DragValue::new(&mut self.xpose.amt).range(-24..=24));
                });
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.xpose.diatonic, false, "Semitones");
                    ui.radio_value(&mut self.xpose.diatonic, true, "Steps of the key's scale");
                });
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.xpose.all, false, "This track");
                    ui.radio_value(&mut self.xpose.all, true, "Every track");
                });
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.xpose.sel_only, false, "All bars");
                    ui.radio_value(&mut self.xpose.sel_only, true, "Selected bars");
                });
                ui.add_enabled(!self.xpose.diatonic, egui::Checkbox::new(&mut self.xpose.key, "Change the key signature too"));
                ui.label(RichText::new("Notes keep their string where they fit, otherwise they move to a nearby string.").small().weak());
                ui.horizontal(|ui| {
                    if ui.button("Transpose").clicked() {
                        apply = true;
                    }
                    if ui.button("Cancel").clicked() {
                        self.xpose.open = false;
                    }
                });
            });
            if apply && self.xpose.amt != 0 {
                let (a, all) = (self.xpose.amt, self.xpose.all);
                self.transpose_song(a, all);
                open = false;
            }
            self.xpose.open = open && self.xpose.open;
        }
    }

    /// The piano keyboard view: shows the notes of the current beat (or what is playing) and adds notes when clicked.
    pub(super) fn keyboard_panel(&mut self, ui: &mut Ui, sounding: &[(usize, u8, u8)]) {
        let full = ui.max_rect();
        let p = ui.painter().clone();
        let side = Rect::from_min_size(full.min, Vec2::new(56.0, full.height()));
        p.rect_filled(side, 0.0, Color32::from_rgb(40, 43, 50));
        let tr = self.doc.song.tracks[self.doc.cursor.track].clone();
        let mut lit: Vec<(u8, Color32)> = vec![];
        if self.play.playing {
            for &(t, s, f) in sounding {
                if t == self.doc.cursor.track {
                    lit.push((tr.pitch(&Note::new(s, f)), Color32::from_rgb(240, 130, 20)));
                }
            }
        } else {
            for n in &self.cur_beat().notes {
                lit.push((tr.pitch(n), BLUE));
            }
        }
        // Octave buttons.
        for (k, lab) in [(-1i32, "<"), (1, ">")] {
            let r = Rect::from_min_size(
                Pos2::new(
                    side.left() + 6.0 + if k > 0 { 22.0 } else { 0.0 },
                    side.top() + 8.0,
                ),
                Vec2::new(20.0, 20.0),
            );
            let resp = ui
                .interact(r, ui.id().with(("kbo", k)), Sense::click())
                .on_hover_text("Shift the keyboard by an octave");
            p.rect_filled(
                r,
                3.0,
                if resp.hovered() {
                    Color32::from_gray(90)
                } else {
                    Color32::from_gray(70)
                },
            );
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                lab,
                FontId::proportional(14.0),
                Color32::WHITE,
            );
            if resp.clicked() {
                self.kb_octave = (self.kb_octave + k).clamp(0, 5);
            }
        }
        p.text(
            Pos2::new(side.center().x, side.top() + 44.0),
            Align2::CENTER_CENTER,
            format!("C{}", self.kb_octave + 1),
            FontId::proportional(11.0),
            Color32::from_gray(180),
        );
        let area = Rect::from_min_max(
            Pos2::new(side.right() + 2.0, full.top() + 2.0),
            full.max - Vec2::new(2.0, 2.0),
        );
        // As many keys as fit, up to a full 88-key piano (52 white keys).
        let max_white = 52 - (self.kb_octave - 1).max(0) * 7;
        let n_white = num::whole::<i32>(area.width() / 17.0).clamp(14, max_white.max(14));
        let ww = area.width() / n_white as f32;
        let start = 12 * (self.kb_octave + 1) + 12; // C of the chosen octave
        let is_black = |m: i32| matches!(m.rem_euclid(12), 1 | 3 | 6 | 8 | 10);
        let lit_col = |m: i32| lit.iter().find(|(x, _)| *x as i32 == m).map(|(_, c)| *c);
        let mut whites = vec![];
        let mut m = start;
        while whites.len() < n_white as usize {
            if !is_black(m) {
                whites.push(m);
            }
            m += 1;
        }
        let mut keys: Vec<(i32, Rect)> = vec![];
        for (i, &w) in whites.iter().enumerate() {
            let r = Rect::from_min_size(
                Pos2::new(area.left() + i as f32 * ww, area.top()),
                Vec2::new(ww - 1.0, area.height()),
            );
            p.rect_filled(r, 2.0, lit_col(w).unwrap_or(Color32::from_gray(245)));
            if w % 12 == 0 {
                p.text(
                    Pos2::new(r.center().x, r.bottom() - 9.0),
                    Align2::CENTER_CENTER,
                    format!("C{}", w / 12 - 1),
                    FontId::proportional(9.0),
                    Color32::from_gray(120),
                );
            }
            keys.push((w, r));
        }
        let mut blacks: Vec<(i32, Rect)> = vec![];
        for (i, &w) in whites.iter().enumerate() {
            if is_black(w + 1) && i + 1 < whites.len() {
                let r = Rect::from_min_size(
                    Pos2::new(area.left() + (i as f32 + 1.0) * ww - ww * 0.32, area.top()),
                    Vec2::new(ww * 0.62, area.height() * 0.6),
                );
                p.rect_filled(
                    r,
                    2.0,
                    lit_col(w + 1).unwrap_or(Color32::from_rgb(28, 30, 34)),
                );
                blacks.push((w + 1, r));
            }
        }
        let resp = ui.interact(area, ui.id().with("kbd"), Sense::click());
        if resp.clicked()
            && let Some(pp) = resp.interact_pointer_pos()
        {
            let hit = blacks
                .iter()
                .find(|(_, r)| r.contains(pp))
                .or_else(|| keys.iter().find(|(_, r)| r.contains(pp)))
                .map(|(m, _)| *m);
            if let Some(m) = hit {
                self.place_pitch(m);
            }
        }
    }

    /// Takes the notes of this pitch off the current beat.
    pub(super) fn remove_pitch(&mut self, pitch: u8) {
        self.edit(move |so, t, b, j, _| {
            let track = &mut so.tracks[t];
            let strings: Vec<u8> = track.bars[b].beats[j]
                .notes
                .iter()
                .filter(|n| track.pitch(n) == pitch)
                .map(|n| n.string)
                .collect();
            track.bars[b].beats[j]
                .notes
                .retain(|n| !strings.contains(&n.string));
        });
    }

    /// Puts a note of this pitch on the current beat, choosing a string it fits on.
    pub(super) fn place_pitch(&mut self, pitch: i32) {
        let tr = self.tr().clone();
        let fret_on = |s: usize| pitch - tr.tuning[s] as i32 - tr.capo_at(s) as i32;
        let fits = |s: usize| (0..=tr.frets as i32).contains(&fret_on(s));
        let mut choice = if fits(self.doc.cursor.string) {
            Some(self.doc.cursor.string)
        } else {
            None
        };
        if choice.is_none() {
            choice = (0..tr.strings())
                .filter(|&s| fits(s))
                .min_by_key(|&s| fret_on(s));
        }
        match choice {
            Some(s) => {
                self.doc.cursor.string = s;
                self.set_fret(s, num::fit::<u8>(fret_on(s)));
            }
            None => self.refuse(format!(
                "{} can't be played on this instrument.",
                note_name_oct(pitch.clamp(0, 127) as u8)
            )),
        }
    }
}

impl App {
    /// Pastes beats, or whole bars after an all-track copy.
    pub(super) fn paste_any(&mut self) {
        if self.clip.last_copy_all && !self.clip.bars.is_empty() {
            self.all_track_paste();
        } else {
            self.paste();
        }
    }

    /// Moves one beat and plays it, without starting playback.
    pub(super) fn step(&mut self, dir: i32) {
        if dir < 0 {
            self.move_left(false);
        } else {
            let nb = self.doc.song.tracks[self.doc.cursor.track].bars[self.doc.cursor.bar]
                .voice(self.doc.cursor.voice)
                .len();
            if self.doc.cursor.beat + 1 < nb {
                self.doc.cursor.beat += 1;
            } else if self.doc.cursor.bar + 1 < self.doc.song.bar_count() {
                self.doc.cursor.bar += 1;
                self.doc.cursor.beat = 0;
            }
            self.view.scroll_to_cursor = true;
        }
        for n in self.cur_beat().notes.clone() {
            if !n.tie {
                self.preview(&n);
            }
        }
    }

    /// Moves the drum note under the cursor to the line of the drum tab above (`dir` is -1) or below
    /// it. Only the line it is written on changes, not the sound.
    fn move_drum_line(&mut self, dir: i32) {
        let slot = num::fit::<u8>(self.doc.cursor.string);
        let tr = self.tr().clone();
        let Some(n) = self.cur_beat().note_on(slot).cloned() else {
            return;
        };
        let to = i32::from(tr.drum_line(&n)) - dir;
        if !(0..num::fit::<i32>(crate::model::DRUM_TAB_LINES)).contains(&to) {
            return;
        }
        // The line its sound usually has is kept as none, as a file without one has it.
        let usual = i32::from(crate::drums::tab_line(crate::drums::file_number(
            tr.pitch(&n),
        )));
        let own = if to == usual {
            0
        } else {
            num::fit::<u8>(to) + 1
        };
        self.edit(move |so, t, b, j, _| {
            if let Some(x) = so.tracks[t].bars[b].beats[j].note_on_mut(slot) {
                x.fx.drum_line = own;
            }
        });
    }

    /// Moves the note under the cursor to the neighbouring string, keeping its pitch.
    pub(super) fn move_note_string(&mut self, dir: i32) {
        if self.tr().instrument == crate::model::Instrument::Drums {
            self.move_drum_line(dir);
            return;
        }
        let s = num::fit::<i32>(self.doc.cursor.string);
        let to = s + dir;
        let tr = self.tr().clone();
        if to < 0 || to >= num::fit::<i32>(tr.strings()) {
            return;
        }
        let Some(n) = self.cur_beat().note_on(num::fit::<u8>(s)).cloned() else {
            return;
        };
        if self.cur_beat().note_on(num::fit::<u8>(to)).is_some() {
            self.refuse("That string already has a note.");
            return;
        }
        let open = |s: i32| tr.tuning[s as usize] as i32 + tr.capo_at(s as usize) as i32;
        let f = open(s) + n.fret as i32 - open(to);
        if !(0..=tr.frets as i32).contains(&f) {
            self.refuse("The note doesn't fit on that string.");
            return;
        }
        self.edit(|so, t, b, j, _| {
            let beat = &mut so.tracks[t].bars[b].beats[j];
            if let Some(x) = beat.note_on_mut(num::fit::<u8>(s)) {
                x.string = num::fit::<u8>(to);
                x.fret = num::fit::<u8>(f);
            }
            beat.notes.sort_by_key(|n| n.string);
        });
        self.doc.cursor.string = to as usize;
    }

    /// Next or previous visible track staff, same bar.
    pub(super) fn next_staff(&mut self, dir: i32) {
        let shown = self.shown_tracks();
        if shown.len() < 2 {
            return;
        }
        let i = num::fit::<i32>(
            shown
                .iter()
                .position(|&t| t == self.doc.cursor.track)
                .unwrap_or(0),
        );
        let j = (i + dir).rem_euclid(num::fit::<i32>(shown.len())) as usize;
        self.doc.cursor.track = shown[j];
        self.clamp_cursor();
        self.view.scroll_to_cursor = true;
    }

    /// Copies the previous beat onto the cursor's beat and moves on.
    pub(super) fn copy_last_beat(&mut self) {
        let prev = if self.doc.cursor.beat > 0 {
            Some(
                self.doc.song.tracks[self.doc.cursor.track].bars[self.doc.cursor.bar]
                    .voice(self.doc.cursor.voice)[self.doc.cursor.beat - 1]
                    .clone(),
            )
        } else if self.doc.cursor.bar > 0 {
            self.doc.song.tracks[self.doc.cursor.track].bars[self.doc.cursor.bar - 1]
                .voice(self.doc.cursor.voice)
                .last()
                .cloned()
        } else {
            None
        };
        if let Some(p) = prev {
            self.edit(move |s, t, b, j, _| s.tracks[t].bars[b].beats[j] = p);
            self.move_right(false);
        }
    }

    /// Ties every note of the beat to the same note in the previous beat.
    pub(super) fn tie_beat(&mut self) {
        let prev = if self.doc.cursor.beat > 0 {
            Some(
                self.doc.song.tracks[self.doc.cursor.track].bars[self.doc.cursor.bar]
                    .voice(self.doc.cursor.voice)[self.doc.cursor.beat - 1]
                    .clone(),
            )
        } else if self.doc.cursor.bar > 0 {
            self.doc.song.tracks[self.doc.cursor.track].bars[self.doc.cursor.bar - 1]
                .voice(self.doc.cursor.voice)
                .last()
                .cloned()
        } else {
            None
        };
        let Some(p) = prev else { return };
        if p.is_rest() {
            return;
        }
        self.beat_edit(move |b| {
            b.notes = p
                .notes
                .iter()
                .map(|n| {
                    let mut x = Note::new(n.string, n.fret);
                    x.tie = true;
                    x
                })
                .collect();
        });
    }
}

/// After a tuning or capo change, moves notes so they keep sounding the same.
pub fn refit_track(t: &mut Track, old_tuning: &[u8], old_capo: u8) {
    refit_notes(t, old_tuning, old_capo);
}

/// Every keyboard shortcut, by heading, from the one list in `shortcuts.rs`.
pub fn shortcut_rows(ui: &mut Ui) {
    use super::shortcuts::{ACTIONS, Group, all_keys};
    for g in Group::ALL {
        ui.add_space(6.0);
        ui.label(RichText::new(g.title()).strong().size(14.0));
        egui::Grid::new(("keys", g.title()))
            .striped(true)
            .min_col_width(170.0)
            .show(ui, |ui| {
                for x in ACTIONS.iter().filter(|x| x.group == g) {
                    ui.label(RichText::new(all_keys(x.act)).strong());
                    ui.label(x.name);
                    ui.end_row();
                }
            });
    }
}

/// Moves a pitch by steps of the major scale of a key (sharps > 0, flats < 0).
pub fn diatonic_shift(pitch: i32, key: i8, steps: i32) -> i32 {
    const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
    let root = (key as i32 * 7).rem_euclid(12);
    let rel = pitch - root;
    let oct = rel.div_euclid(12);
    let pc = rel.rem_euclid(12);
    // Nearest scale degree at or below the note; keep any chromatic offset.
    let deg = num::fit::<i32>(MAJOR.iter().rposition(|&d| d <= pc).unwrap_or(0));
    let extra = pc - MAJOR[deg as usize];
    let nd = deg + steps;
    let noct = oct + nd.div_euclid(7);
    root + noct * 12 + MAJOR[nd.rem_euclid(7) as usize] + extra
}

impl App {
    /// The palette's flat, natural and sharp: the note is written with that sign on the same
    /// line or space of the staff, so its pitch (and fret) moves to match: a sharp on a G makes
    /// it G sharp, one fret higher. Only this note changes; the key signature is left alone.
    pub(super) fn set_accidental(&mut self, want: i8) {
        let stuck = self.edit_written_notes(|n, now| {
            let fret = n.fret as i32 + want as i32 - now as i32;
            if !(0..=30).contains(&fret) {
                return false;
            }
            n.fret = num::fit::<u8>(fret);
            n.spell = match want {
                1 => 1,
                -1 => 2,
                2 => 4,
                -2 => 3,
                _ => 0,
            };
            true
        });
        if stuck > 0 {
            self.refuse("That note can't go any lower or higher on its string.");
        }
    }

    /// The palette's sharp/flat swap: the same pitch, written the other way (F sharp becomes
    /// G flat and back). Natural notes have no other spelling here and are left as they are.
    pub(super) fn swap_accidental(&mut self) {
        // A natural note has nothing to swap; `f` reports that as "could not change".
        let stuck = self.edit_written_notes(|n, now| {
            if now == 0 {
                return false;
            }
            n.spell = if now > 0 { 2 } else { 1 };
            true
        });
        if stuck > 0 {
            self.refuse("Only a sharp or flat note can be written the other way.");
        }
    }

    /// Runs `f` on each note under the cursor (or in the selection) with the sign it is now
    /// written with. `f` returns false when it could not change that note; returns how many.
    fn edit_written_notes(&mut self, f: impl Fn(&mut Note, i8) -> bool) -> u32 {
        if self.cur_beat().is_rest() && self.selection().is_none() {
            self.refuse("Put a note on this beat first.");
            return 0;
        }
        if !self.tr().has_strings() || self.tr().clef() == Clef::Percussion {
            self.refuse("Accidentals are for notes on a string.");
            return 0;
        }
        let sel = self.selection();
        let cursor_string = num::fit::<u8>(self.doc.cursor.string);
        let on_string = self.cur_beat().note_on(cursor_string).is_some();
        let stuck = std::cell::Cell::new(0u32);
        let stuck_ref = &stuck;
        self.edit(move |s, t, b, j, st| {
            let change = |song: &mut Song, bi: usize, bj: usize, only: Option<u8>| {
                let key = song.master[bi].key;
                let track = song.tracks[t].clone();
                let beat = &mut song.tracks[t].bars[bi].beats[bj];
                let snapshot = beat.clone();
                for n in beat.notes.iter_mut() {
                    if only.is_some_and(|o| o != n.string) {
                        continue;
                    }
                    let Some(now) =
                        crate::score::written_alter(&track, track.clef_at(bi), &snapshot, key, n)
                    else {
                        continue;
                    };
                    if !f(n, now) {
                        stuck_ref.set(stuck_ref.get() + 1);
                    }
                }
            };
            match sel {
                Some((sa, sb)) => {
                    for bi in sa.0..=sb.0 {
                        let count = s.tracks[t].bars[bi].beats.len();
                        let from = if bi == sa.0 { sa.1 } else { 0 };
                        let to = if bi == sb.0 {
                            sb.1
                        } else {
                            count.saturating_sub(1)
                        };
                        for bj in from..=to.min(count.saturating_sub(1)) {
                            change(s, bi, bj, None);
                        }
                    }
                }
                None => change(
                    s,
                    b,
                    j,
                    if on_string {
                        Some(num::fit::<u8>(st))
                    } else {
                        None
                    },
                ),
            }
        });
        stuck.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diatonic_steps() {
        // C major: C -> E (3 degrees up as a third), G -> B.
        assert_eq!(diatonic_shift(60, 0, 2), 64);
        assert_eq!(diatonic_shift(67, 0, 2), 71);
        // G major: B -> D going up two steps.
        assert_eq!(diatonic_shift(59, 1, 2), 62);
        assert_eq!(diatonic_shift(60, 0, -1), 59);
    }
}
