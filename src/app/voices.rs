//! Moving, copying and swapping notes between voices.

use super::App;
use crate::model::*;
use crate::num;
use egui::{Align2, RichText, Vec2};

/// What the Move/Swap Voices assistant does.
#[derive(Clone, Copy, PartialEq)]
pub enum VoiceAction {
    Move,
    Copy,
    Swap,
}

/// Which bars it works on.
#[derive(Clone, Copy, PartialEq)]
pub enum VoiceRange {
    Selection,
    Bar,
    Track,
}

impl App {
    /// Alt+1..4: moves the note under the cursor, or every note of the selected
    /// beats, into another voice at the same place in the bar.
    pub(super) fn move_to_voice(&mut self, target: usize) {
        if target == self.doc.cursor.voice {
            self.refuse(format!("The notes are already in voice {}.", target + 1));
            return;
        }
        // (bar, beat, strings to move) in the current voice.
        let mut items: Vec<(usize, usize, Vec<u8>)> = vec![];
        if let Some((a, b)) = self.selection() {
            for bi in a.0..=b.0 {
                let n = self.doc.song.tracks[self.doc.cursor.track].bars[bi]
                    .voice(self.doc.cursor.voice)
                    .len();
                let from = if bi == a.0 { a.1 } else { 0 };
                let to = if bi == b.0 { b.1 } else { n.saturating_sub(1) };
                for j in from..=to.min(n.saturating_sub(1)) {
                    let strings: Vec<u8> = self.doc.song.tracks[self.doc.cursor.track].bars[bi]
                        .voice(self.doc.cursor.voice)[j]
                        .notes
                        .iter()
                        .map(|x| x.string)
                        .collect();
                    if !strings.is_empty() {
                        items.push((bi, j, strings));
                    }
                }
            }
        } else {
            let beat = self.cur_beat();
            let under = if self.doc.cursor.std.is_some() {
                self.note_at_std()
            } else {
                beat.note_on(num::fit::<u8>(self.doc.cursor.string))
                    .cloned()
            };
            let strings: Vec<u8> = match under {
                Some(n) => vec![n.string],
                None => beat.notes.iter().map(|x| x.string).collect(),
            };
            if strings.is_empty() {
                self.refuse("There is no note here to move.");
                return;
            }
            items.push((self.doc.cursor.bar, self.doc.cursor.beat, strings));
        }
        let (moved, blocked) = self.transfer(self.doc.cursor.voice, target, &items, false);
        self.report(moved, blocked, target, "Moved");
        if self.selection().is_none() && moved > 0 && self.cur_beat().is_rest() {
            // Follow the note into its new voice.
            let t = self.doc.song.tracks[self.doc.cursor.track].bars[self.doc.cursor.bar]
                .beat_start(self.doc.cursor.voice, self.doc.cursor.beat);
            self.doc.cursor.voice = target;
            self.doc.cursor.beat = self.beat_at_tick(self.doc.cursor.bar, t);
            self.clamp_cursor();
        }
    }

    fn report(&mut self, moved: usize, blocked: usize, target: usize, verb: &str) {
        match (moved, blocked) {
            (0, 0) => self.refuse("Nothing to do."),
            (m, 0) => self.status = format!("{verb} {m} note(s) to voice {}.", target + 1),
            (0, b) => self.refuse(format!(
                "Voice {} already has notes there ({b} note(s) not moved).",
                target + 1
            )),
            (m, b) => self.refuse(format!(
                "{verb} {m} note(s) to voice {}; {b} didn't fit because voice {} already plays there.",
                target + 1,
                target + 1
            )),
        }
    }

    /// Index of the beat of the current voice that starts at or covers a tick.
    fn beat_at_tick(&self, bar: usize, t: u32) -> usize {
        let beats =
            self.doc.song.tracks[self.doc.cursor.track].bars[bar].voice(self.doc.cursor.voice);
        let mut acc = 0;
        for (j, b) in beats.iter().enumerate() {
            if acc + b.ticks() > t {
                return j;
            }
            acc += b.ticks();
        }
        beats.len().saturating_sub(1)
    }

    /// Moves (or copies) notes of the given beats from voice `from` to voice `to`.
    /// Returns how many notes were placed and how many didn't fit.
    fn transfer(
        &mut self,
        from: usize,
        to: usize,
        items: &[(usize, usize, Vec<u8>)],
        copy: bool,
    ) -> (usize, usize) {
        let mut moved = 0;
        let mut blocked = 0;
        let items = items.to_vec();
        // Work on the real voices, without the editing swap.
        let keep = self.doc.cursor.voice;
        self.doc.cursor.voice = 0;
        let ti = self.doc.cursor.track;
        let mut placed: Vec<(usize, usize, Vec<u8>)> = vec![];
        self.edit(|s, _, _, _, _| {
            for (bi, j, strings) in &items {
                let need = s.master[*bi].ticks();
                let bar = &mut s.tracks[ti].bars[*bi];
                let Some(src) = bar.voice(from).get(*j).cloned() else {
                    continue;
                };
                let t = bar.beat_start(from, *j);
                let notes: Vec<Note> = src
                    .notes
                    .iter()
                    .filter(|n| strings.contains(&n.string))
                    .cloned()
                    .collect();
                if notes.is_empty() {
                    continue;
                }
                if bar.put_notes(to, t, &src, &notes, need) {
                    moved += notes.len();
                    placed.push((*bi, *j, notes.iter().map(|n| n.string).collect()));
                } else {
                    blocked += notes.len();
                }
            }
            if !copy {
                for (bi, j, strings) in &placed {
                    if let Some(b) = s.tracks[ti].bars[*bi].voice_mut(from).get_mut(*j) {
                        b.notes.retain(|n| !strings.contains(&n.string));
                    }
                }
            }
        });
        self.doc.cursor.voice = keep;
        if moved == 0 {
            // Nothing changed: drop the undo step.
            self.doc.history.undo.pop();
        }
        (moved, blocked)
    }

    /// The Move/Copy/Swap Voices assistant.
    pub(super) fn voices_window(&mut self, ctx: &egui::Context) {
        if !self.voice_ui.open {
            return;
        }
        let mut open = true;
        let mut apply = false;
        let has_sel = self.selection().is_some();
        if !has_sel && self.voice_ui.range == VoiceRange::Selection {
            self.voice_ui.range = VoiceRange::Bar;
        }
        egui::Window::new("Move/Swap Voices").collapsible(false).resizable(false).anchor(Align2::CENTER_TOP, Vec2::new(0.0, 140.0)).open(&mut open).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.voice_ui.action, VoiceAction::Move, "Move");
                ui.radio_value(&mut self.voice_ui.action, VoiceAction::Copy, "Copy");
                ui.radio_value(&mut self.voice_ui.action, VoiceAction::Swap, "Swap");
            });
            ui.horizontal(|ui| {
                ui.label(if self.voice_ui.action == VoiceAction::Swap { "Swap voice" } else { "From voice" });
                for v in 0..VOICES {
                    ui.selectable_value(&mut self.voice_ui.from, v, format!("{}", v + 1));
                }
            });
            ui.horizontal(|ui| {
                ui.label(if self.voice_ui.action == VoiceAction::Swap { "with voice" } else { "To voice    " });
                for v in 0..VOICES {
                    ui.selectable_value(&mut self.voice_ui.to, v, format!("{}", v + 1));
                }
            });
            ui.horizontal(|ui| {
                ui.label("In");
                ui.add_enabled_ui(has_sel, |ui| {
                    ui.radio_value(&mut self.voice_ui.range, VoiceRange::Selection, "the selection");
                });
                ui.radio_value(&mut self.voice_ui.range, VoiceRange::Bar, "this bar");
                ui.radio_value(&mut self.voice_ui.range, VoiceRange::Track, "the whole track");
            });
            ui.label(
                RichText::new(match self.voice_ui.action {
                    VoiceAction::Swap => "Swapping exchanges the two voices of each bar in the range.",
                    _ => "Notes go to the same place in the other voice; a note can't go where that voice already plays a note.",
                })
                .small()
                .weak(),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.add_enabled(self.voice_ui.from != self.voice_ui.to, egui::Button::new(RichText::new("  OK  ").strong())).clicked() {
                    apply = true;
                }
                if ui.button("Cancel").clicked() {
                    self.voice_ui.open = false;
                }
            });
        });
        if apply {
            self.run_voice_assistant();
            open = false;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            open = false;
        }
        self.voice_ui.open = open && self.voice_ui.open;
    }

    fn run_voice_assistant(&mut self) {
        let (from, to) = (self.voice_ui.from, self.voice_ui.to);
        // Beats in range, as (bar, first beat, last beat) of the source voice.
        let ranges: Vec<(usize, usize, usize)> = match self.voice_ui.range {
            VoiceRange::Selection => match self.selection() {
                Some((a, b)) => (a.0..=b.0)
                    .map(|bi| {
                        let n = self.doc.song.tracks[self.doc.cursor.track].bars[bi]
                            .voice(from)
                            .len();
                        let s = if bi == a.0 && from == self.doc.cursor.voice {
                            a.1
                        } else {
                            0
                        };
                        let e = if bi == b.0 && from == self.doc.cursor.voice {
                            b.1
                        } else {
                            n.saturating_sub(1)
                        };
                        (bi, s, e)
                    })
                    .collect(),
                None => vec![],
            },
            VoiceRange::Bar => vec![(self.doc.cursor.bar, 0, usize::MAX)],
            VoiceRange::Track => (0..self.doc.song.bar_count())
                .map(|b| (b, 0, usize::MAX))
                .collect(),
        };
        if self.voice_ui.action == VoiceAction::Swap {
            let bars: Vec<usize> = ranges.iter().map(|r| r.0).collect();
            let ti = self.doc.cursor.track;
            let keep = self.doc.cursor.voice;
            self.doc.cursor.voice = 0;
            self.edit(|s, _, _, _, _| {
                for bi in &bars {
                    let bar = &mut s.tracks[ti].bars[*bi];
                    let a = bar.voice_mut(from).clone();
                    let b = std::mem::replace(bar.voice_mut(to), a);
                    *bar.voice_mut(from) = b;
                }
            });
            self.doc.cursor.voice = keep;
            self.clamp_cursor();
            self.status = format!(
                "Swapped voices {} and {} in {} bar(s).",
                from + 1,
                to + 1,
                bars.len()
            );
            return;
        }
        let mut items = vec![];
        for (bi, s, e) in ranges {
            let beats = self.doc.song.tracks[self.doc.cursor.track].bars[bi].voice(from);
            for (j, b) in beats.iter().enumerate().skip(s) {
                if j > e {
                    break;
                }
                if !b.notes.is_empty() {
                    items.push((bi, j, b.notes.iter().map(|n| n.string).collect::<Vec<u8>>()));
                }
            }
        }
        let copy = self.voice_ui.action == VoiceAction::Copy;
        let (moved, blocked) = self.transfer(from, to, &items, copy);
        self.clamp_cursor();
        self.report(moved, blocked, to, if copy { "Copied" } else { "Moved" });
    }
}
