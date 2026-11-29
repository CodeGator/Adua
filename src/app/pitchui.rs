//! Tools > Pitch Trainer: Adua plays one note and the person names it, with large buttons
//! or by clicking it on the fretboard.

use super::App;
use super::earui::{RIGHT, WRONG, big, enlarge, zoom};
use crate::ear::{self, Dice};
use crate::fretboard::{FretAction, fretboard_sized};
use crate::model::{Instrument, STANDARD_GUITAR, Track};
use crate::pitch;
use egui::{Align2, Color32, Context, RichText, Ui, Vec2};

/// The room the contents take at their usual size.
const BASE: Vec2 = Vec2::new(760.0, 520.0);

/// The tool's state, kept while the window is closed. What is practised is in the settings.
#[derive(Default)]
pub struct PitchTrainer {
    pub open: bool,
    /// The note to be named (a MIDI number).
    pub question: Option<u8>,
    /// The note answered (0 for C to 11 for B), once there is an answer.
    pub given: Option<u8>,
    pub right: u32,
    pub asked: u32,
    dice: Option<Dice>,
}

impl PitchTrainer {
    /// Takes a note of any octave as the answer; only the first one to a question counts.
    pub fn answer(&mut self, note: u8) {
        let Some(q) = self.question else { return };
        if self.given.is_some() {
            return;
        }
        self.given = Some(note % 12);
        self.asked += 1;
        if note % 12 == q % 12 {
            self.right += 1;
        }
    }
}

/// What a click in the window asks for.
enum Act {
    Next,
    Play,
    Answer(u8),
}

impl App {
    pub(super) fn open_pitch_trainer(&mut self) {
        self.pitch.open = true;
    }

    pub(super) fn pitch_next(&mut self) {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
        let last = self.pitch.question;
        self.pitch.question = pitch::ask(self.prefs.pitch_notes, last, self.pitch.dice.get_or_insert_with(|| Dice::new(seed)));
        self.pitch.given = None;
        self.pitch_play();
    }

    fn pitch_play(&mut self) {
        let Some(q) = self.pitch.question else { return };
        self.play_training_notes(&[(0.0, 1.8, q)]);
    }

    pub(super) fn pitch_window(&mut self, ctx: &Context) {
        if !self.pitch.open {
            return;
        }
        let before = self.prefs.pitch_notes;
        let (mut open, mut act) = (true, None);
        let screen = ctx.content_rect();
        egui::Window::new("Pitch Trainer")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size(Vec2::new(BASE.x + 20.0, BASE.y + 40.0).min(screen.size() - Vec2::splat(60.0)))
            .min_width(BASE.x + 20.0)
            .min_height(300.0)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(screen.center())
            .constrain(true)
            .show(ctx, |ui| {
                // The contents grow with the window.
                let k = zoom(ui.available_size(), BASE);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    enlarge(ui.style_mut(), k);
                    self.pitch_ui(ui, k, &mut act);
                });
            });
        // Changing what is practised starts a new question.
        if self.prefs.pitch_notes != before {
            self.pitch.question = None;
            self.pitch.given = None;
            if self.screenshot.is_none() {
                self.prefs.save();
            }
        }
        self.pitch.open = open && !super::widgets::escape_pressed(ctx);
        match act {
            Some(Act::Next) => self.pitch_next(),
            Some(Act::Play) => self.pitch_play(),
            Some(Act::Answer(note)) => self.pitch.answer(note),
            None => {}
        }
    }

    fn pitch_ui(&mut self, ui: &mut Ui, k: f32, act: &mut Option<Act>) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Practise (at least two):").size(13.0 * k).color(Color32::from_gray(175)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(self.pitch.asked > 0, egui::Button::new("Start Over")).on_hover_text("Set the score back to nothing").clicked() {
                    (self.pitch.right, self.pitch.asked) = (0, 0);
                }
                ui.label(RichText::new(format!("{} right of {}", self.pitch.right, self.pitch.asked)).size(18.0 * k).strong());
            });
        });
        ui.horizontal_wrapped(|ui| {
            for (i, note) in pitch::NOTES.iter().enumerate() {
                let on = self.prefs.pitch_notes & (1 << i) != 0;
                if ui.selectable_label(on, RichText::new(*note).size(14.0 * k)).clicked() {
                    self.prefs.pitch_notes ^= 1 << i;
                }
            }
        });
        ui.separator();

        let (question, given) = (self.pitch.question, self.pitch.given);
        let enough = self.prefs.pitch_notes.count_ones() >= ear::FEWEST;
        ui.horizontal(|ui| {
            let size = Vec2::new(190.0, 40.0);
            match question {
                None => {
                    if ui.add_enabled(enough, big("\u{25B6}  Start", size, k).fill(super::panels::BLUE)).clicked() {
                        *act = Some(Act::Next);
                    }
                }
                Some(_) => {
                    if ui.add(big("\u{25B6}  Play Again", size, k)).clicked() {
                        *act = Some(Act::Play);
                    }
                    if given.is_some() && ui.add(big("Next  \u{25B6}", size, k).fill(super::panels::BLUE)).clicked() {
                        *act = Some(Act::Next);
                    }
                }
            }
        });

        // How the answer went.
        ui.add_space(4.0);
        let (words, colour) = match (question, given) {
            (None, _) if !enough => ("Choose at least two to practise.".to_string(), Color32::from_rgb(240, 180, 90)),
            (None, _) => ("Press Start to hear the first one.".to_string(), Color32::from_gray(200)),
            (Some(_), None) => ("Which note is it? Name it, or click it on the fretboard.".to_string(), Color32::from_gray(235)),
            (Some(q), Some(g)) if g == q % 12 => (format!("Right: {}.", pitch::name(q)), Color32::from_rgb(120, 220, 140)),
            (Some(q), Some(g)) => (format!("It was {}. You answered {}.", pitch::name(q), pitch::name(g)), Color32::from_rgb(255, 140, 130)),
        };
        ui.label(RichText::new(words).size(18.0 * k).color(colour));
        ui.add_space(4.0);

        // The answers, four to a row.
        let choices = ear::chosen(self.prefs.pitch_notes, pitch::NOTES.len());
        egui::Grid::new("pitch-answers").spacing(Vec2::splat(8.0 * k)).show(ui, |ui| {
            for (n, &i) in choices.iter().enumerate() {
                let note = i as u8;
                let mut button = big(pitch::NOTES[i], Vec2::new(180.0, 38.0), k);
                if let (Some(q), Some(g)) = (question, given) {
                    if note == q % 12 {
                        button = button.fill(RIGHT);
                    } else if g == note {
                        button = button.fill(WRONG);
                    }
                }
                if ui.add_enabled(question.is_some(), button).clicked() && given.is_none() {
                    *act = Some(Act::Answer(note));
                }
                if n % 4 == 3 {
                    ui.end_row();
                }
            }
        });

        // The neck, to answer on, and after the answer where the note is.
        ui.add_space(8.0);
        let mut guitar = Track::of_instrument(Instrument::SteelGuitar, "Pitch trainer");
        guitar.tuning = STANDARD_GUITAR.to_vec();
        let mut marks = vec![];
        if let (Some(q), Some(_)) = (question, given) {
            // Every place the note can be played, in the octave heard.
            marks.extend(STANDARD_GUITAR.iter().enumerate().filter_map(|(s, &open)| q.checked_sub(open).filter(|&f| f <= guitar.frets).map(|f| (s as u8, f, RIGHT))));
        }
        // No string is the cursor's.
        if let FretAction::Toggle(s, f) = fretboard_sized(ui, &guitar, &marks, usize::MAX, 190.0 * k, k)
            && let Some(&open) = STANDARD_GUITAR.get(s as usize)
        {
            *act = Some(Act::Answer(open + f));
        }
        ui.label(RichText::new("After your answer, green shows where the note you heard can be played.").size(12.0 * k).color(Color32::from_gray(160)));
    }
}
