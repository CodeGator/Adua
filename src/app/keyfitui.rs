//! The Key & Capo window of a chord chart (Edit > Key & Capo): capo frets that
//! give easier chord shapes for the same sound, and keys that put the melody
//! inside the singer's range. The range's notes are chosen from a list or sung
//! into the microphone, which is open only while a note is being asked for.

use super::App;
use super::stylesheet::BLUE;
use crate::chart::{self, ChordChart, Spelling};
use crate::keyfit::{self, Choice};
use crate::model::pitch_name;
use crate::num;
use crate::tuner::Tuner;
use egui::{Align2, Color32, RichText, Ui, Vec2};

const GOLD: Color32 = Color32::from_rgb(255, 217, 120);
const DIM: Color32 = Color32::from_rgb(165, 170, 180);
/// The notes offered: C2 to C6.
const LOWEST: u8 = 36;
const HIGHEST: u8 = 84;
/// How long a sung note must stay the same to be taken, in seconds.
const HOLD_SECS: f64 = 0.6;
/// Below this level the microphone hears nothing (the tuner's own limit).
const SILENT: f32 = 0.004;
/// After this long with nothing heard, the microphone is probably not set up.
const QUIET_SECS: f64 = 4.0;
/// Windows' Settings pages.
const SOUND_SETTINGS: &str = "ms-settings:sound";
const PRIVACY_SETTINGS: &str = "ms-settings:privacy-microphone";

/// One of the four notes asked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    VoiceLow,
    VoiceHigh,
    MelodyLow,
    MelodyHigh,
}

impl Slot {
    fn ask(self) -> &'static str {
        match self {
            Slot::VoiceLow => "Sing your lowest comfortable note and hold it.",
            Slot::VoiceHigh => "Sing your highest comfortable note and hold it.",
            Slot::MelodyLow => "Sing the melody's lowest note, in the song's key, and hold it.",
            Slot::MelodyHigh => "Sing the melody's highest note, in the song's key, and hold it.",
        }
    }
}

/// The lowest and highest notes of a chart's melody, as it sounded in the key
/// they were given in. They move with the chart when it is transposed.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Melody {
    low: Option<u8>,
    high: Option<u8>,
    /// The root of the key it sounded in then.
    root: i32,
}

impl Melody {
    /// The notes for the song sounding in the key on `root`.
    pub fn at(self, root: i32) -> (Option<u8>, Option<u8>) {
        let moved = keyfit::nearest(root - self.root);
        let go = |n: Option<u8>| n.map(|n| (n as i32 + moved).clamp(0, 127) as u8);
        (go(self.low), go(self.high))
    }

    /// Gives one of the two notes, with the song sounding in the key on `root`.
    pub fn set(&mut self, high: bool, note: Option<u8>, root: i32) {
        let (low, top) = self.at(root);
        *self = Melody {
            low,
            high: top,
            root,
        };
        if high {
            self.high = note;
        } else {
            self.low = note;
        }
    }
}

/// A note being sung for one of the slots.
pub struct Listen {
    slot: Slot,
    engine: Option<Tuner>,
    error: Option<String>,
    /// The note heard now, and since when.
    heard: Option<(u8, f64)>,
    /// The last note held long enough.
    held: Option<u8>,
    /// The input level now, when listening began, and whether any sound has come.
    level: f32,
    since: Option<f64>,
    sound: bool,
}

impl Listen {
    fn new(slot: Slot, engine: Result<Tuner, String>) -> Listen {
        let (engine, error) = match engine {
            Ok(e) => (Some(e), None),
            Err(e) => (None, Some(e)),
        };
        Listen {
            slot,
            engine,
            error,
            heard: None,
            held: None,
            level: 0.0,
            since: None,
            sound: false,
        }
    }

    /// Nothing at all has come from the microphone for some time.
    fn quiet(&self, now: f64) -> bool {
        !self.sound && self.since.is_some_and(|s| now - s >= QUIET_SECS)
    }

    /// Takes what the microphone hears at the time `now`: its level, and a pitch in
    /// Hz when there is a note.
    fn hear(&mut self, level: f32, pitch: Option<f32>, now: f64) {
        self.since.get_or_insert(now);
        self.level = level;
        self.sound |= level >= SILENT;
        let note = pitch
            .map(|f| (69.0 + 12.0 * (f / 440.0).log2()).round())
            .filter(|n| (LOWEST as f32..=HIGHEST as f32).contains(n))
            .map(num::whole::<u8>);
        match (note, self.heard) {
            (Some(n), Some((was, since))) if n == was => {
                if now - since >= HOLD_SECS {
                    self.held = Some(n);
                }
            }
            (Some(n), _) => self.heard = Some((n, now)),
            (None, _) => self.heard = None,
        }
    }
}

/// The window's state.
#[derive(Default)]
pub struct KeyFit {
    pub open: bool,
    /// Fitting the singer's voice (otherwise the sound stays as it is).
    pub voice: bool,
    listen: Option<Listen>,
    /// The window showed in the last frame: the microphone closes when it didn't.
    drawn: bool,
}

impl KeyFit {
    /// A note is being asked of the microphone.
    #[cfg(test)]
    pub fn listening(&self) -> bool {
        self.listen.is_some()
    }

    /// Closes the microphone when the window is no longer showing. Call once a frame,
    /// before the window is drawn.
    pub fn new_frame(&mut self) {
        if !std::mem::take(&mut self.drawn) {
            self.listen = None;
        }
    }
}

/// What the window asks the app to do.
enum Act {
    Use(Choice),
    Hear(u8),
    Sing(Slot),
    Take(Slot, u8),
    StopListening,
    Settings(&'static str),
}

/// How loud the microphone's sound is, as a short bar.
fn level_bar(ui: &mut Ui, level: f32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(90.0, 10.0), egui::Sense::hover());
    let db = (20.0 * level.max(1e-5).log10()).clamp(-60.0, 0.0);
    ui.painter()
        .rect_filled(r, 2.0, Color32::from_rgb(12, 13, 16));
    ui.painter().rect_filled(
        egui::Rect::from_min_size(r.min, Vec2::new(r.width() * (db + 60.0) / 60.0, r.height())),
        2.0,
        BLUE,
    );
}

/// Opens one of Windows' Settings pages. False when it couldn't be started.
fn open_settings(page: &str) -> bool {
    // Tests open nothing.
    !crate::surroundings::is_the_persons_app()
        || std::process::Command::new(crate::programs::opener())
            .arg(page)
            .spawn()
            .is_ok()
}

/// "C#4": middle C is C4.
fn note_name(n: u8) -> String {
    format!("{}{}", pitch_name(n % 12, false), n as i32 / 12 - 1)
}

/// The root of the key the chart sounds in: its key's (or its first chord's) with
/// the capo on.
fn sounding_root(doc: &ChordChart) -> i32 {
    let written = chart::split_key(&doc.key)
        .map(|k| k.0)
        .or_else(|| {
            doc.chords_used()
                .iter()
                .find_map(|c| chart::split_chord(c).map(|c| c.0))
        })
        .unwrap_or(0);
    written + keyfit::capo_fret(&doc.capo).unwrap_or(0) as i32
}

/// What a choice sounds like: its key, or how far it moves when the chart has none.
fn sounds_in(doc: &ChordChart, c: &Choice) -> String {
    match chart::split_key(&doc.key) {
        Some((root, minor)) => {
            let fret = keyfit::capo_fret(&doc.capo).unwrap_or(0) as i32;
            let name = keyfit::key_name(root + fret + c.shift, minor);
            match name.strip_suffix('m') {
                Some(n) => format!("{n} minor"),
                None => format!("{name} major"),
            }
        }
        None => match c.shift {
            0 => "As now".into(),
            n if n > 0 => format!("{n} up"),
            n => format!("{} down", -n),
        },
    }
}

fn capo_name(fret: u8) -> String {
    if fret == 0 {
        "None".into()
    } else {
        format!("Fret {fret}")
    }
}

/// The chart as a choice would play it.
fn applied(doc: &ChordChart, c: &Choice) -> ChordChart {
    let mut out = doc.clone();
    if c.delta != 0 {
        out.transpose(c.delta, Spelling::Auto, None);
    }
    // A field that already says this fret keeps its words.
    if keyfit::capo_fret(&out.capo) != Some(c.capo) {
        out.capo = if c.capo == 0 {
            "None".into()
        } else {
            c.capo.to_string()
        };
    }
    out
}

/// The chords as played, the open shapes in white and the rest in gold.
fn shapes(ui: &mut Ui, doc: &ChordChart, c: &Choice) {
    const SHOWN: usize = 6;
    let names: Vec<String> = applied(doc, c)
        .chords_used()
        .into_iter()
        .filter(|n| chart::split_chord(n).is_some())
        .collect();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        for n in names.iter().take(SHOWN) {
            ui.label(RichText::new(n).size(14.5).color(if keyfit::is_open(n) {
                Color32::WHITE
            } else {
                GOLD
            }));
        }
        if names.len() > SHOWN {
            ui.label(RichText::new(format!("+{}", names.len() - SHOWN)).color(DIM))
                .on_hover_text(names[SHOWN..].join("  "));
        }
    });
}

/// The choices as a table, each with its button.
fn table(ui: &mut Ui, doc: &ChordChart, choices: &[Choice], act: &mut Option<Act>) {
    let voice = choices.iter().any(|c| c.room.is_some());
    egui::Grid::new(("keyfit-table", voice))
        .striped(true)
        .spacing(Vec2::new(16.0, 7.0))
        .show(ui, |ui| {
            let head = |ui: &mut Ui, t: &str| {
                ui.label(RichText::new(t).strong().color(DIM));
            };
            head(ui, "Sounds in");
            head(ui, "Capo");
            head(ui, "You play");
            head(ui, "Open");
            if voice {
                head(ui, "Room below / above");
            }
            ui.end_row();
            for c in choices {
                ui.label(RichText::new(sounds_in(doc, c)).size(14.5));
                ui.label(RichText::new(capo_name(c.capo)).size(14.5));
                shapes(ui, doc, c);
                ui.label(format!("{} of {}", c.open, c.chords));
                if let Some((below, above)) = c.room {
                    ui.label(format!("{below} / {above} half steps"));
                }
                let now = c.shift == 0 && Some(c.capo) == keyfit::capo_fret(&doc.capo);
                if now {
                    ui.label(RichText::new("As now").color(DIM));
                } else if ui.button("Use this").clicked() {
                    *act = Some(Act::Use(*c));
                }
                ui.end_row();
            }
        });
}

/// A note's list, with buttons to hear it and to sing it.
fn note_row(ui: &mut Ui, slot: Slot, note: &mut Option<u8>, act: &mut Option<Act>) {
    ui.horizontal(|ui| {
        let shown = note.map(note_name).unwrap_or_else(|| "Choose".into());
        egui::ComboBox::from_id_salt(("keyfit-note", slot as u8))
            .selected_text(shown)
            .width(72.0)
            .show_ui(ui, |ui| {
                for n in (LOWEST..=HIGHEST).rev() {
                    ui.selectable_value(note, Some(n), note_name(n));
                }
            });
        if ui
            .add_enabled(note.is_some(), egui::Button::new("\u{25B6}"))
            .on_hover_text("Hear this note")
            .clicked()
            && let Some(n) = *note
        {
            *act = Some(Act::Hear(n));
        }
        if ui
            .button("Sing")
            .on_hover_text("Give the note by singing it into the microphone")
            .clicked()
        {
            *act = Some(Act::Sing(slot));
        }
    });
}

impl App {
    /// Opens Key & Capo on the chord chart showing.
    pub(super) fn open_keyfit(&mut self) {
        if self.doc.chart.is_some() {
            self.tools.keyfit.open = true;
        }
    }

    pub(super) fn keyfit_window(&mut self, ctx: &egui::Context) {
        if !self.tools.keyfit.open {
            self.tools.keyfit.listen = None;
            return;
        }
        let Some(st) = &mut self.doc.chart else {
            return;
        };
        self.tools.keyfit.drawn = true;
        let now = ctx.input(|i| i.time);
        if let Some(l) = &mut self.tools.keyfit.listen
            && let Some(engine) = &l.engine
        {
            let (level, pitch) = engine
                .readout
                .lock()
                .map(|r| (r.level, r.mono))
                .unwrap_or_default();
            l.hear(level, pitch, now);
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let doc = &st.doc;
        let chords = doc.chords_used();
        let capo = keyfit::capo_fret(&doc.capo);
        let fret = capo.unwrap_or(0);
        let root = sounding_root(doc);
        let mut voice = (self.prefs.voice_low, self.prefs.voice_high);
        let mut melody = st.melody.at(root);
        let before = (voice, melody);
        let fit = &mut self.tools.keyfit;
        let mut act: Option<Act> = None;
        let mut open = true;
        egui::Window::new("Key & Capo")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .constrain(true)
            .show(ctx, |ui| {
                ui.set_min_width(640.0);
                ui.horizontal(|ui| {
                    for (mine, label) in [(false, "Easier shapes"), (true, "Fit my voice")] {
                        let fill = if fit.voice == mine { BLUE } else { ui.visuals().widgets.inactive.weak_bg_fill };
                        let button = egui::Button::new(RichText::new(label).size(15.0).color(Color32::WHITE)).fill(fill).min_size(Vec2::new(150.0, 30.0));
                        if ui.add(button).clicked() && fit.voice != mine {
                            fit.voice = mine;
                            fit.listen = None;
                        }
                    }
                });
                ui.add_space(6.0);
                ui.label(if fit.voice {
                    "Change the key so the melody suits your voice, with the capo that gives the easiest shapes."
                } else {
                    "The song sounds the same. Pick the capo fret that gives the easiest shapes."
                });
                if capo.is_none() {
                    ui.colored_label(GOLD, format!("The chart's capo, \u{201C}{}\u{201D}, isn't a fret number, so it counts as none.", doc.capo.trim()));
                }
                if !doc.tuning.trim().is_empty() {
                    ui.colored_label(GOLD, format!("The tuning note, \u{201C}{}\u{201D}, isn\u{2019}t counted: the keys here are for standard tuning.", doc.tuning.trim()));
                }
                if keyfit::open_count(&chords, 0).1 == 0 {
                    ui.add_space(8.0);
                    ui.label("This chart has no chords yet.");
                    return;
                }
                if fit.voice {
                    ui.add_space(8.0);
                    egui::Grid::new("keyfit-notes").spacing(Vec2::new(18.0, 6.0)).show(ui, |ui| {
                        ui.label("");
                        ui.label(RichText::new("Lowest").strong().color(DIM));
                        ui.label(RichText::new("Highest").strong().color(DIM));
                        ui.end_row();
                        ui.label("Your voice");
                        note_row(ui, Slot::VoiceLow, &mut voice.0, &mut act);
                        note_row(ui, Slot::VoiceHigh, &mut voice.1, &mut act);
                        ui.end_row();
                        ui.label("This song\u{2019}s melody");
                        note_row(ui, Slot::MelodyLow, &mut melody.0, &mut act);
                        note_row(ui, Slot::MelodyHigh, &mut melody.1, &mut act);
                        ui.end_row();
                    });
                    ui.label(RichText::new("Middle C is C4. Give the melody\u{2019}s notes as the song sounds now.").size(12.0).color(DIM));
                    if let Some(l) = &fit.listen {
                        ui.add_space(4.0);
                        egui::Frame::new().fill(Color32::from_rgb(30, 32, 38)).corner_radius(4.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            match &l.error {
                                Some(e) => {
                                    ui.colored_label(Color32::from_rgb(230, 120, 100), format!("Can't listen: {e}"));
                                }
                                None => {
                                    ui.label(RichText::new(l.slot.ask()).size(14.5));
                                }
                            }
                            if let Some(e) = &l.engine {
                                ui.label(RichText::new(format!("Listening on {}. The input is chosen in Tools \u{25B8} Tuner.", e.device)).size(12.0).color(DIM));
                            }
                            // A microphone that can't be used, or that gives nothing.
                            if l.error.is_some() || l.quiet(now) {
                                ui.add_space(4.0);
                                if l.error.is_none() {
                                    ui.colored_label(GOLD, "No sound is coming from the microphone.");
                                }
                                ui.label("Check that it is plugged in, chosen as the input and not muted, and that Windows lets apps use it. Then try again.");
                                ui.horizontal(|ui| {
                                    if cfg!(windows) {
                                        if ui.button("\u{2699} Microphone settings").clicked() {
                                            act = Some(Act::Settings(SOUND_SETTINGS));
                                        }
                                        if ui.button("Privacy settings").on_hover_text("Whether Windows lets apps use the microphone").clicked() {
                                            act = Some(Act::Settings(PRIVACY_SETTINGS));
                                        }
                                    }
                                    if ui.button("Try again").clicked() {
                                        act = Some(Act::Sing(l.slot));
                                    }
                                });
                                ui.add_space(4.0);
                            }
                            ui.horizontal(|ui| {
                                // Nothing is heard when the microphone couldn't be opened.
                                if l.error.is_none() {
                                    let hearing = l.heard.map(|h| note_name(h.0)).unwrap_or_else(|| "\u{2014}".into());
                                    ui.label(RichText::new(format!("Hearing: {hearing}")).size(18.0));
                                    level_bar(ui, l.level);
                                    ui.add_space(16.0);
                                    let take = match l.held {
                                        Some(n) => format!("Use {}", note_name(n)),
                                        None => "Use".into(),
                                    };
                                    if ui.add_enabled(l.held.is_some(), egui::Button::new(take)).clicked()
                                        && let Some(n) = l.held
                                    {
                                        act = Some(Act::Take(l.slot, n));
                                    }
                                }
                                if ui.button("Cancel").clicked() {
                                    act = Some(Act::StopListening);
                                }
                            });
                        });
                    }
                }
                ui.add_space(8.0);
                ui.separator();
                if !fit.voice {
                    table(ui, doc, &keyfit::capo_choices(&chords, fret), &mut act);
                } else if let ((Some(a), Some(b)), (Some(c), Some(d))) = (voice, melody) {
                    // Either way round will do.
                    let (singer, tune) = ((a.min(b), a.max(b)), (c.min(d), c.max(d)));
                    let keys = keyfit::key_choices(&chords, fret, singer, tune);
                    if keys.is_empty() {
                        let over = keyfit::too_wide(singer, tune);
                        ui.label(format!("No key fits: the melody is {over} half step{} wider than your range.", if over == 1 { "" } else { "s" }));
                    } else {
                        // The microphone's panel takes room from the list.
                        let taken = if fit.listen.is_some() { 540.0 } else { 380.0 };
                        egui::ScrollArea::vertical().max_height((ctx.content_rect().height() - taken).max(160.0)).show(ui, |ui| table(ui, doc, &keys, &mut act));
                    }
                } else {
                    ui.label("Give all four notes to see the keys that fit.");
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Chords in gold have no common open shape.").size(12.0).color(DIM));
                    // Out of the way, at the bottom right.
                    if fit.voice && cfg!(windows) {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(RichText::new("\u{2699}").size(16.0)).on_hover_text("Microphone settings in Windows").clicked() {
                                act = Some(Act::Settings(SOUND_SETTINGS));
                            }
                        });
                    }
                });
            });
        // ----- what changed, and what was asked for
        match act {
            Some(Act::Take(Slot::VoiceLow, n)) => voice.0 = Some(n),
            Some(Act::Take(Slot::VoiceHigh, n)) => voice.1 = Some(n),
            Some(Act::Take(Slot::MelodyLow, n)) => melody.0 = Some(n),
            Some(Act::Take(Slot::MelodyHigh, n)) => melody.1 = Some(n),
            _ => {}
        }
        if melody.0 != before.1.0 {
            st.melody.set(false, melody.0, root);
        }
        if melody.1 != before.1.1 {
            st.melody.set(true, melody.1, root);
        }
        if voice != before.0 {
            (self.prefs.voice_low, self.prefs.voice_high) = voice;
            if self.demo.screenshot.is_none() {
                self.prefs.save();
            }
        }
        match act {
            Some(Act::Use(c)) => {
                let name = sounds_in(&st.doc, &c);
                // The change becomes one undo step (see `chart_screen`).
                st.doc = applied(&st.doc, &c);
                let capo = if c.capo == 0 {
                    "no capo".to_string()
                } else {
                    format!("the capo on fret {}", c.capo)
                };
                let sound = if c.shift == 0 {
                    "The song sounds as before".to_string()
                } else {
                    format!("The song is now in {name}")
                };
                self.status = format!("{sound}, with {capo}. Edit > Undo takes it back.");
            }
            Some(Act::Hear(n)) => self.play_training_notes(&[(0.0, 1.5, n)]),
            Some(Act::Sing(slot)) => {
                // The old microphone closes before the next opens.
                self.tools.keyfit.listen = None;
                self.tools.keyfit.listen = Some(Listen::new(
                    slot,
                    Tuner::start(self.tools.tuner.device.as_deref()),
                ));
            }
            Some(Act::Take(..) | Act::StopListening) => self.tools.keyfit.listen = None,
            Some(Act::Settings(page)) if !open_settings(page) => {
                self.status = super::notice::failed("Couldn't open Windows Settings.".to_string());
            }
            Some(Act::Settings(_)) | None => {}
        }
        if !open || super::widgets::escape_pressed(ctx) {
            self.tools.keyfit.open = false;
            self.tools.keyfit.listen = None;
        }
    }

    /// The window with made-up notes, for pictures.
    pub(super) fn show_keyfit(&mut self) {
        self.open_keyfit();
        self.tools.keyfit.voice = true;
        (self.prefs.voice_low, self.prefs.voice_high) = (Some(45), Some(64));
        if let Some(st) = &mut self.doc.chart {
            let root = sounding_root(&st.doc);
            // From the third above the key's root to the sixth above the next one.
            let base = 60 + keyfit::nearest(root);
            st.melody.set(false, Some(num::fit::<u8>(base - 3)), root);
            st.melody.set(true, Some(num::fit::<u8>(base + 14)), root);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_taken_when_it_is_held() {
        let mut l = Listen::new(Slot::VoiceLow, Err("no microphone".into()));
        l.hear(0.1, Some(110.0), 1.0);
        assert_eq!((l.heard.map(|h| h.0), l.held), (Some(45), None));
        l.hear(0.1, Some(111.0), 1.3);
        assert_eq!(l.held, None, "not long enough");
        l.hear(0.1, Some(110.0), 1.7);
        assert_eq!(l.held, Some(45));
        // Silence and a passing note leave it.
        l.hear(0.0, None, 1.8);
        l.hear(0.1, Some(220.0), 1.9);
        assert_eq!((l.heard.map(|h| h.0), l.held), (Some(57), Some(45)));
        // A hum far below any voice is nothing.
        l.hear(0.1, Some(30.0), 2.0);
        assert_eq!(l.heard, None);
    }

    #[test]
    fn a_silent_microphone_is_noticed() {
        let mut l = Listen::new(Slot::VoiceLow, Err("no microphone".into()));
        l.hear(0.0, None, 10.0);
        assert!(!l.quiet(10.0 + QUIET_SECS - 0.1), "give it time");
        l.hear(0.001, None, 10.0 + QUIET_SECS);
        assert!(l.quiet(10.0 + QUIET_SECS));
        // Any real sound shows that it works, and later silence is only silence.
        l.hear(0.05, None, 20.0);
        l.hear(0.0, None, 40.0);
        assert!(!l.quiet(40.0));
    }

    #[test]
    fn the_melody_moves_with_the_chart() {
        let mut m = Melody::default();
        m.set(false, Some(59), 7);
        m.set(true, Some(76), 7);
        assert_eq!(m.at(7), (Some(59), Some(76)));
        // Down a half step, and up two.
        assert_eq!(m.at(6), (Some(58), Some(75)));
        assert_eq!(m.at(9), (Some(61), Some(78)));
        // A note given after a move leaves the other where the song is now.
        m.set(true, Some(70), 6);
        assert_eq!(m.at(6), (Some(58), Some(70)));
        assert_eq!(note_name(60), "C4");
    }

    #[test]
    fn using_a_choice_rewrites_the_shapes_and_the_capo() {
        let mut doc = ChordChart::new_blank();
        doc.key = "Bb".into();
        doc.sections[0].text = "[Bb]one [Eb]two\n| F | Gm |".into();
        doc.sync_sections();
        let best = keyfit::capo_choices(&doc.chords_used(), 0)[0];
        let out = applied(&doc, &best);
        assert_eq!((out.key.as_str(), out.capo.as_str()), ("G", "3"));
        assert_eq!(out.sections[0].text, "[G]one [C]two\n| D | Em |");
        // The same sound as before.
        assert_eq!(
            sounding_root(&out).rem_euclid(12),
            sounding_root(&doc).rem_euclid(12)
        );
        assert_eq!(sounds_in(&doc, &best), "Bb major");
        // The chart's own words for its fret stay.
        let mut worded = out;
        worded.capo = "3rd fret".into();
        let stay = Choice {
            shift: 0,
            capo: 3,
            delta: 0,
            open: 4,
            chords: 4,
            room: None,
        };
        assert_eq!(applied(&worded, &stay).capo, "3rd fret");
    }
}
