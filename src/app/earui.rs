//! Tools > Ear Training: Adua plays an interval or a chord and the person names it, with
//! large buttons or, for an interval, by clicking its second note on the fretboard. Its
//! third tab, Pitch, names single notes (`pitchui`).

use super::App;
use crate::ear::{self, Dice, Direction, Kind, Question};
use crate::fretboard::{FretAction, fretboard_sized};
use crate::model::{Instrument, Note, STANDARD_GUITAR, Track};
use crate::num;
use egui::{Align2, Color32, Context, RichText, Ui, Vec2};

pub(super) const RIGHT: Color32 = Color32::from_rgb(52, 140, 80);
pub(super) const WRONG: Color32 = Color32::from_rgb(180, 66, 66);
const FIRST_NOTE: Color32 = Color32::from_rgb(61, 123, 224);
/// The room the contents take at their usual size.
const BASE: Vec2 = Vec2::new(760.0, 650.0);

/// How many times their usual size (`base`) the contents are drawn in `space`: as large as
/// fits both ways, up to two and a half times, and never smaller (a short window scrolls).
pub(super) fn zoom(space: Vec2, base: Vec2) -> f32 {
    (space.x / base.x).min(space.y / base.y).clamp(1.0, 2.5)
}

/// Makes what egui draws by itself (radio buttons, spacing, plain text) `k` times larger.
pub(super) fn enlarge(style: &mut egui::Style, k: f32) {
    style.text_styles.values_mut().for_each(|f| f.size *= k);
    let s = &mut style.spacing;
    s.item_spacing *= k;
    s.button_padding *= k;
    s.interact_size *= k;
    s.icon_width *= k;
    s.icon_width_inner *= k;
    s.icon_spacing *= k;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Given {
    /// A choice named with its button, or the interval a clicked note makes.
    Choice(usize),
    /// A note clicked on the fretboard that makes no interval asked about.
    OtherNote,
}

/// The tool's state, kept while the window is closed. What is practised is in the settings.
#[derive(Default)]
pub struct Ear {
    pub open: bool,
    /// The Pitch tab is the one shown.
    pub pitch_tab: bool,
    /// What the Intervals or Chords tab asks, whichever was shown last.
    pub kind: Kind,
    pub question: Option<Question>,
    /// The answer given to the question, once there is one.
    pub given: Option<Given>,
    pub right: u32,
    pub asked: u32,
    dice: Option<Dice>,
}

impl Ear {
    /// Takes an answer; only the first one to a question counts.
    pub fn answer(&mut self, given: Given) {
        let Some(q) = self.question else { return };
        if self.given.is_some() {
            return;
        }
        self.given = Some(given);
        self.asked += 1;
        if given == Given::Choice(q.answer) {
            self.right += 1;
        }
    }

    /// A note clicked on the fretboard, as the answer to an interval.
    pub fn answer_note(&mut self, pitch: u8) {
        let Some(q) = self.question.filter(|q| q.kind == Kind::Intervals) else {
            return;
        };
        if pitch == q.second() {
            self.answer(Given::Choice(q.answer));
            return;
        }
        // The interval that note would make, in the direction asked.
        let steps = if q.direction == Direction::Down {
            q.root as i32 - pitch as i32
        } else {
            pitch as i32 - q.root as i32
        };
        match steps {
            // The first note again is no answer.
            0 => {}
            1..=12 => self.answer(Given::Choice(steps as usize - 1)),
            _ => self.answer(Given::OtherNote),
        }
    }
}

/// What a click in the window asks for.
enum Act {
    Next,
    Play { apart: bool },
    Answer(usize),
    Note(u8),
}

pub(super) fn big(text: impl Into<String>, size: Vec2, k: f32) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).size(16.0 * k).strong()).min_size(size * k)
}

impl App {
    pub(super) fn open_ear_training(&mut self) {
        self.tools.ear.open = true;
    }

    /// The choices practised in the kind shown, one bit each.
    fn ear_bits(&self) -> u16 {
        match self.tools.ear.kind {
            Kind::Intervals => self.prefs.ear_intervals,
            Kind::Chords => self.prefs.ear_chords,
        }
    }

    fn ear_direction(&self) -> Direction {
        Direction::ALL
            .get(self.prefs.ear_direction as usize)
            .copied()
            .unwrap_or(Direction::Up)
    }

    pub(super) fn ear_next(&mut self) {
        let (kind, bits, direction) = (self.tools.ear.kind, self.ear_bits(), self.ear_direction());
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| num::fit::<u64>(d.as_nanos()))
            .unwrap_or(1);
        let last = self.tools.ear.question;
        let q = ear::ask(
            kind,
            bits,
            direction,
            last,
            self.tools.ear.dice.get_or_insert_with(|| Dice::new(seed)),
        );
        self.tools.ear.question = q;
        self.tools.ear.given = None;
        self.ear_play(false);
    }

    fn ear_play(&mut self, apart: bool) {
        let Some(q) = self.tools.ear.question else {
            return;
        };
        self.play_training_notes(&q.notes(apart));
    }

    /// Plays a training tool's notes on a piano: (when in seconds, how long, pitch).
    pub(super) fn play_training_notes(&mut self, notes: &[(f32, f32, u8)]) {
        if !self.play.sound_allowed {
            return;
        }
        // Whatever still rings from the last question goes quiet.
        self.stop();
        self.ensure_audio();
        let Some(a) = &self.play.audio else { return };
        if a.error.is_some() {
            return;
        }
        let sr = a.sample_rate();
        // A piano with a "string" tuned to each note.
        let mut piano = Track::of_instrument(Instrument::Piano, "Training");
        piano.tuning = notes.iter().map(|n| n.2).collect();
        piano.capo = 0;
        let ti = self.doc.cursor.track;
        let events = notes.iter().enumerate().map(|(string, &(at, secs, _))| {
            let mut ev =
                crate::audio::note_preview(&piano, ti, &Note::new(num::fit::<u8>(string), 0), sr);
            ev.start = num::whole::<u64>(at * sr);
            ev.len = num::whole::<u64>(sr * secs);
            ev
        });
        a.preview(events.collect());
    }

    pub(super) fn ear_window(&mut self, ctx: &Context) {
        if !self.tools.ear.open {
            return;
        }
        let before = (
            self.tools.ear.kind,
            self.ear_bits(),
            self.prefs.ear_direction,
        );
        let notes_before = self.prefs.pitch_notes;
        let (mut open, mut act, mut pitch_act) = (true, None, None);
        let screen = ctx.content_rect();
        egui::Window::new("Ear Training")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size(
                Vec2::new(BASE.x + 20.0, BASE.y + 40.0).min(screen.size() - Vec2::splat(60.0)),
            )
            .min_width(BASE.x + 20.0)
            .min_height(300.0)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(screen.center())
            .constrain(true)
            .show(ctx, |ui| {
                // The contents grow with the window.
                let k = zoom(ui.available_size(), BASE);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        enlarge(ui.style_mut(), k);
                        self.ear_tabs(ui, k);
                        ui.separator();
                        if self.tools.ear.pitch_tab {
                            self.pitch_ui(ui, k, &mut pitch_act);
                        } else {
                            self.ear_ui(ui, k, &mut act);
                        }
                    });
            });
        // Changing what is practised starts a new question.
        if (
            self.tools.ear.kind,
            self.ear_bits(),
            self.prefs.ear_direction,
        ) != before
        {
            self.tools.ear.question = None;
            self.tools.ear.given = None;
            if (self.tools.ear.kind == before.0) && self.demo.screenshot.is_none() {
                self.prefs.save();
            }
        }
        self.tools.ear.open = open && !super::widgets::escape_pressed(ctx);
        self.pitch_after(notes_before, pitch_act);
        match act {
            Some(Act::Next) => self.ear_next(),
            Some(Act::Play { apart }) => self.ear_play(apart),
            Some(Act::Answer(i)) => self.tools.ear.answer(Given::Choice(i)),
            Some(Act::Note(p)) => self.tools.ear.answer_note(p),
            None => {}
        }
    }

    /// The tabs, and the score of the one shown: Intervals and Chords share a score, Pitch
    /// has its own.
    fn ear_tabs(&mut self, ui: &mut Ui, k: f32) {
        ui.horizontal(|ui| {
            let size = Vec2::new(130.0, 32.0);
            for (kind, label) in [(Kind::Intervals, "Intervals"), (Kind::Chords, "Chords")] {
                if ui
                    .add(
                        big(label, size, k)
                            .selected(!self.tools.ear.pitch_tab && self.tools.ear.kind == kind),
                    )
                    .clicked()
                {
                    (self.tools.ear.pitch_tab, self.tools.ear.kind) = (false, kind);
                }
            }
            if ui
                .add(big("Pitch", size, k).selected(self.tools.ear.pitch_tab))
                .clicked()
            {
                self.tools.ear.pitch_tab = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (right, asked) = if self.tools.ear.pitch_tab {
                    (&mut self.tools.pitch.right, &mut self.tools.pitch.asked)
                } else {
                    (&mut self.tools.ear.right, &mut self.tools.ear.asked)
                };
                if ui
                    .add_enabled(*asked > 0, egui::Button::new("Start Over"))
                    .on_hover_text("Set the score back to nothing")
                    .clicked()
                {
                    (*right, *asked) = (0, 0);
                }
                ui.label(
                    RichText::new(format!("{right} right of {asked}"))
                        .size(18.0 * k)
                        .strong(),
                );
            });
        });
    }

    fn ear_ui(&mut self, ui: &mut Ui, k: f32, act: &mut Option<Act>) {
        let kind = self.tools.ear.kind;
        let count = match kind {
            Kind::Intervals => ear::INTERVALS.len(),
            Kind::Chords => ear::CHORDS.len(),
        };
        ui.label(
            RichText::new("Practise (at least two):")
                .size(13.0 * k)
                .color(Color32::from_gray(175)),
        );
        let bits = match kind {
            Kind::Intervals => &mut self.prefs.ear_intervals,
            Kind::Chords => &mut self.prefs.ear_chords,
        };
        ui.horizontal_wrapped(|ui| {
            for i in 0..count {
                let on = *bits & (1 << i) != 0;
                if ui
                    .selectable_label(on, RichText::new(ear::choice_name(kind, i)).size(14.0 * k))
                    .clicked()
                {
                    *bits ^= 1 << i;
                }
            }
        });
        if kind == Kind::Intervals {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Notes played:")
                        .size(13.0 * k)
                        .color(Color32::from_gray(175)),
                );
                for (i, d) in Direction::ALL.iter().enumerate() {
                    ui.radio_value(&mut self.prefs.ear_direction, num::fit::<u8>(i), d.label());
                }
            });
        }
        ui.separator();

        let (question, given) = (self.tools.ear.question, self.tools.ear.given);
        let enough = self.ear_bits().count_ones() >= ear::FEWEST;
        ui.horizontal(|ui| {
            let size = Vec2::new(190.0, 40.0);
            match question {
                None => {
                    if ui
                        .add_enabled(
                            enough,
                            big("\u{25B6}  Start", size, k).fill(super::panels::BLUE),
                        )
                        .clicked()
                    {
                        *act = Some(Act::Next);
                    }
                }
                Some(_) => {
                    if ui.add(big("\u{25B6}  Play Again", size, k)).clicked() {
                        *act = Some(Act::Play { apart: false });
                    }
                    if kind == Kind::Chords && ui.add(big("One Note at a Time", size, k)).clicked()
                    {
                        *act = Some(Act::Play { apart: true });
                    }
                    if given.is_some()
                        && ui
                            .add(big("Next  \u{25B6}", size, k).fill(super::panels::BLUE))
                            .clicked()
                    {
                        *act = Some(Act::Next);
                    }
                }
            }
        });

        // How the answer went.
        ui.add_space(4.0);
        let (words, colour) = match (question, given) {
            (None, _) if !enough => (
                "Choose at least two to practise.".to_string(),
                Color32::from_rgb(240, 180, 90),
            ),
            (None, _) => (
                "Press Start to hear the first one.".to_string(),
                Color32::from_gray(200),
            ),
            (Some(q), None) => {
                let ask = match q.kind {
                    Kind::Intervals => {
                        "Which interval is it? Name it, or click the second note on the fretboard."
                    }
                    Kind::Chords => "Which chord is it?",
                };
                (ask.to_string(), Color32::from_gray(235))
            }
            (Some(q), Some(g)) if g == Given::Choice(q.answer) => (
                format!("Right: {}.", q.name()),
                Color32::from_rgb(120, 220, 140),
            ),
            (Some(q), Some(g)) => {
                let yours = match g {
                    Given::Choice(i) => format!(" You answered {}.", ear::choice_name(q.kind, i)),
                    Given::OtherNote => String::new(),
                };
                (
                    format!("It was a {}.{yours}", q.name()),
                    Color32::from_rgb(255, 140, 130),
                )
            }
        };
        ui.label(RichText::new(words).size(18.0 * k).color(colour));
        ui.add_space(4.0);

        // The answers, four to a row.
        let choices = ear::chosen(self.ear_bits(), count);
        egui::Grid::new("ear-answers")
            .spacing(Vec2::splat(8.0 * k))
            .show(ui, |ui| {
                for (n, &i) in choices.iter().enumerate() {
                    let mut button = big(ear::choice_name(kind, i), Vec2::new(180.0, 38.0), k);
                    if let (Some(q), Some(g)) = (question, given) {
                        if i == q.answer {
                            button = button.fill(RIGHT);
                        } else if g == Given::Choice(i) {
                            button = button.fill(WRONG);
                        }
                    }
                    if ui.add_enabled(question.is_some(), button).clicked() && given.is_none() {
                        *act = Some(Act::Answer(i));
                    }
                    if n % 4 == 3 {
                        ui.end_row();
                    }
                }
            });

        // The neck, for intervals: the first note, and after the answer the second.
        if kind == Kind::Intervals {
            ui.add_space(8.0);
            let mut guitar = Track::of_instrument(Instrument::SteelGuitar, "Ear training");
            guitar.tuning = STANDARD_GUITAR.to_vec();
            let mut marks = vec![];
            if let Some(q) = question {
                // Every place a note can be played.
                let places = |pitch: u8| {
                    STANDARD_GUITAR
                        .iter()
                        .enumerate()
                        .filter_map(move |(s, &open)| {
                            pitch
                                .checked_sub(open)
                                .filter(|&f| f <= guitar.frets)
                                .map(|f| (num::fit::<u8>(s), f))
                        })
                };
                marks.extend(places(q.root).map(|(s, f)| (s, f, FIRST_NOTE)));
                if given.is_some() {
                    marks.extend(places(q.second()).map(|(s, f)| (s, f, RIGHT)));
                }
            }
            // No string is the cursor's.
            if let FretAction::Toggle(s, f) =
                fretboard_sized(ui, &guitar, &marks, usize::MAX, 190.0 * k, k)
                && let Some(&open) = STANDARD_GUITAR.get(s as usize)
            {
                *act = Some(Act::Note(open + f));
            }
            ui.label(RichText::new("Blue is the first note, wherever it can be played; green shows the second after your answer.").size(12.0 * k).color(Color32::from_gray(160)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_contents_grow_with_the_window_as_far_as_both_ways_allow() {
        let zoom = |space| zoom(space, BASE);
        assert_eq!(zoom(BASE), 1.0);
        assert_eq!(zoom(BASE * 1.5), 1.5);
        // Wide but no taller: nothing grows past the height.
        assert_eq!(zoom(Vec2::new(BASE.x * 2.0, BASE.y)), 1.0);
        assert_eq!(zoom(Vec2::new(300.0, 200.0)), 1.0, "a small window scrolls");
        assert_eq!(zoom(BASE * 10.0), 2.5);
    }
}
