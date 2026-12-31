//! Tools > Circle of Fifths: the keys on a wheel, with the chosen key's
//! signature, notes and chords beside it.
//!
//! - The outer ring is the major keys, the inner ring their relative minors.
//!   The chords of the chosen key are the shaded block around it.
//! - Play the scale or a chord, open either in Chords & Scales, put a chord on
//!   the beat under the cursor, or set the key from the cursor's bar.
//! - The Progressions view plays ready-made chord progressions in the key,
//!   lighting each chord on the wheel, and builds one of your own to copy or
//!   add to a chord chart.

use super::App;
use super::chordedit;
use super::chordscales::{self, ChordScales, Mode};
use crate::chordshape;
use crate::num;
use crate::progressions::{self, Step};
use crate::strumming::{self, Per};
use crate::theory::{self, KeyChord};
use egui::{
    Align2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2,
};

const BLUE: Color32 = Color32::from_rgb(61, 123, 224);
const ORANGE: Color32 = Color32::from_rgb(240, 160, 48);
const GOLD: Color32 = Color32::from_rgb(255, 217, 120);
const DIM: Color32 = Color32::from_rgb(154, 160, 170);
const HEAD_BG: Color32 = Color32::from_rgb(30, 32, 38);
const ROW_BG: Color32 = Color32::from_rgb(44, 47, 54);
const BUTTON: Color32 = Color32::from_rgb(74, 79, 93);
/// The ring cells: major and minor, and each when its chord is in the chosen key.
const OUTER: Color32 = Color32::from_rgb(58, 62, 71);
const INNER: Color32 = Color32::from_rgb(46, 49, 58);
const OUTER_IN: Color32 = Color32::from_rgb(51, 85, 143);
const INNER_IN: Color32 = Color32::from_rgb(43, 69, 112);

/// The size of the window's contents.
const SIZE: Vec2 = Vec2::new(968.0, 584.0);
/// The wheel's centre in them.
const CENTRE: Vec2 = Vec2::new(268.0, 270.0);
/// The wheel's radii: the middle, between the rings, the outside.
const R1: f32 = 124.0;
const R2: f32 = 188.0;
const R3: f32 = 262.0;
/// The right-hand column.
const PANEL_X: f32 = 564.0;
const PANEL_W: f32 = 404.0;

const TITLE: &str = "Circle of Fifths";

/// How long each chord of a progression lasts, in seconds.
const CHORD_SECS: f64 = 1.1;
/// The most chords your own progression holds.
const MINE_MAX: usize = 8;

/// Which progression is playing.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Source {
    Preset(usize),
    Mine,
}

/// A progression being played, one chord after another.
struct Run {
    source: Source,
    steps: Vec<Step>,
    /// When the first chord sounded (none until it has).
    start: Option<f64>,
    /// How many chords have been reached.
    sent: usize,
}

/// The tool's state (kept while the window is closed).
pub struct Circle {
    pub open: bool,
    /// The chosen key: its signature, and major or minor.
    pub key: i8,
    pub minor: bool,
    /// The chosen chord: its place in the key, 0 to 6.
    pub chord: usize,
    pub sevenths: bool,
    /// A chord is heard as soon as it is clicked (otherwise on the second click).
    pub auto_strum: bool,
    /// The right-hand column shows progressions rather than the key.
    pub progressions: bool,
    /// Your own progression in a major key, and in a minor one.
    mine: [Vec<Step>; 2],
    run: Option<Run>,
    /// The choices for adding to the score are showing.
    pub add_open: bool,
    /// The strum pattern to write (its place in `strumming::PATTERNS`), or none for names only.
    pattern: Option<usize>,
    per: Per,
}

impl Default for Circle {
    fn default() -> Self {
        Circle {
            open: false,
            key: 0,
            minor: false,
            chord: 0,
            sevenths: false,
            auto_strum: true,
            progressions: false,
            mine: Default::default(),
            run: None,
            add_open: false,
            pattern: None,
            per: Per::Bar,
        }
    }
}

/// The key in force at the score's cursor.
#[derive(Clone, Copy)]
struct Cursor {
    bar: usize,
    key: i8,
    minor: bool,
    /// The bar's time signature.
    time: (u8, u8),
}

/// What the window needs to know about the song.
struct Env {
    /// Only while a score is showing.
    cursor: Option<Cursor>,
    /// The current track's tuning when it has six strings, else standard; lowest string first.
    tuning: [i32; 6],
    music_font: bool,
    /// The chosen section of the chord chart on show.
    section: Option<String>,
}

/// What the window asks the app to do.
enum Act {
    Play(Vec<(f32, u8, u8)>),
    Put {
        name: String,
        frets: [i8; 6],
    },
    SetKey {
        key: i8,
        minor: bool,
    },
    ScaleOnNeck {
        root: u8,
        name: String,
        scale: usize,
    },
    ChordOnNeck {
        root: u8,
        name: String,
        kind: usize,
    },
    AddToChart(String),
    /// Chords to write from the cursor's bar: each one's name and fingering.
    AddToScore {
        chords: Vec<(String, Option<[i8; 6]>)>,
        pattern: Option<usize>,
        per: Per,
    },
    Copy(String),
}

/// A key's name: "D major", "F♯ minor".
fn key_title(key: i8, minor: bool) -> String {
    format!(
        "{} {}",
        theory::key_scale(key, minor)[0].1,
        if minor { "minor" } else { "major" }
    )
}

/// A key signature in short: "2♯", "5♭", "0".
fn signs(key: i8) -> String {
    match key {
        0 => "0".into(),
        k if k > 0 => format!("{k}\u{266F}"),
        k => format!("{}\u{266D}", -k),
    }
}

/// A key signature in words: "2 sharps: F♯ C♯".
fn signature_text(key: i8) -> String {
    if key == 0 {
        return "No sharps or flats".into();
    }
    let n = key.unsigned_abs();
    let word = if key > 0 { "sharp" } else { "flat" };
    format!(
        "{n} {word}{}: {}",
        if n == 1 { "" } else { "s" },
        theory::signature_notes(key).join(" ")
    )
}

/// The ring cell at a point measured from the wheel's centre: the place on the
/// circle, and whether it is on the inner (minor) ring.
fn hit(d: Vec2) -> Option<(usize, bool)> {
    let r = d.length();
    if !(R1..=R3).contains(&r) {
        return None;
    }
    // Clockwise from the top, with C's cell straddling it.
    let degrees = d.x.atan2(-d.y).to_degrees();
    Some((
        num::whole::<usize>((degrees + 15.0).rem_euclid(360.0) / 30.0) % 12,
        r < R2,
    ))
}

/// A point on the wheel: `degrees` clockwise from the top.
fn on_wheel(c: Pos2, r: f32, degrees: f32) -> Pos2 {
    let a = degrees.to_radians();
    c + Vec2::new(a.sin(), -a.cos()) * r
}

/// The numeral of a ring cell's chord when it belongs to the key: the three
/// places around the key's own, on each ring.
fn numeral(key: i8, minor: bool, place: usize, inner: bool) -> Option<&'static str> {
    // One place anticlockwise, the key's place, one place clockwise.
    let k = (place + 13 - theory::circle_place(key)) % 12;
    let names = match (minor, inner) {
        (false, false) => ["IV", "I", "V"],
        (false, true) => ["ii", "vi", "iii"],
        (true, false) => ["VI", "III", "VII"],
        (true, true) => ["iv", "i", "v"],
    };
    names.get(k).copied()
}

/// The ring cell of a chord: its place on the circle, and whether it is on the
/// minor ring. Diminished chords have no cell.
fn cell_of(chord: &KeyChord) -> Option<(usize, bool)> {
    let suffix = theory::CHORDS[chord.kind].suffix;
    if suffix.contains("dim") || suffix.contains("b5") {
        return None;
    }
    let minor = suffix.starts_with('m') && !suffix.starts_with("maj");
    // A minor chord sits inside the major chord three half steps up.
    let major = chord.root as usize + if minor { 3 } else { 0 };
    Some((major * 7 % 12, minor))
}

/// The size that keeps a long chord name ("F\u{266F}m7\u{266D}5") inside its box.
fn name_size(name: &str) -> f32 {
    match name.chars().count() {
        0..=3 => 18.0,
        4 => 15.0,
        5 => 13.0,
        _ => 11.5,
    }
}

/// A chord's place in the key above its name, in a box.
fn chord_face(p: &Painter, r: Rect, chord: &KeyChord, numeral_col: Color32) {
    text(
        p,
        Pos2::new(r.center().x, r.top() + 11.0),
        Align2::CENTER_CENTER,
        chord.numeral,
        bold(12.0),
        numeral_col,
    );
    let size = name_size(&chord.shown).min(if r.width() < 50.0 { 15.0 } else { 16.0 });
    let size = if r.width() < 50.0 && chord.shown.chars().count() > 4 {
        11.0
    } else {
        size
    };
    text(
        p,
        Pos2::new(r.center().x, r.bottom() - 12.0),
        Align2::CENTER_CENTER,
        &chord.shown,
        plain(size),
        Color32::WHITE,
    );
}

fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

fn plain(size: f32) -> FontId {
    FontId::proportional(size)
}

fn text(p: &Painter, at: Pos2, align: Align2, s: impl ToString, font: FontId, col: Color32) {
    p.text(at, align, s, font, col);
}

/// The strip that names a part of the right-hand column.
fn heading(p: &Painter, r: Rect, s: &str) {
    p.rect_filled(r, 0.0, HEAD_BG);
    text(
        p,
        Pos2::new(r.left() + 8.0, r.center().y),
        Align2::LEFT_CENTER,
        s,
        bold(12.5),
        DIM,
    );
}

/// A button at a given place; `on` fills it blue.
fn button(
    ui: &mut Ui,
    r: Rect,
    id: impl std::hash::Hash + std::fmt::Debug,
    on: bool,
    enabled: bool,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let resp = ui.interact(r, ui.id().with(id), sense);
    let fill = if !enabled {
        Color32::from_rgb(52, 56, 64)
    } else if on {
        BLUE
    } else if resp.hovered() {
        Color32::from_rgb(92, 98, 114)
    } else {
        BUTTON
    };
    ui.painter().rect_filled(r, 5.0, fill);
    resp
}

/// The pop-up over a chord: its name and the diagram of the fingering that is
/// played and put on the beat, with the notes spelled as the key writes them.
fn diagram_card(ui: &mut Ui, chord: &KeyChord, tuning: &[i32; 6], spelled: &[(u8, String)]) {
    let (area, _) = ui.allocate_exact_size(Vec2::new(240.0, 226.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(area, 4.0, Color32::WHITE);
    text(
        p,
        Pos2::new(area.center().x, area.top() + 24.0),
        Align2::CENTER_CENTER,
        &chord.shown,
        bold(28.0),
        Color32::BLACK,
    );
    match Circle::fingering(chord, tuning) {
        Some(f) => {
            let (gap, fret) = (28.0, 24.0);
            let big = Some((tuning, chord.root as i32, true));
            chordedit::paint_fingering(
                p,
                area.center().x - 2.5 * gap,
                area.top() + 72.0,
                gap,
                fret,
                &f,
                Color32::BLACK,
                big,
                spelled,
            );
        }
        None => text(
            p,
            area.center(),
            Align2::CENTER_CENTER,
            "No playable fingering.",
            plain(14.0),
            Color32::from_gray(90),
        ),
    }
}

/// A button with its words at the left and a sign at the right.
fn labelled(ui: &mut Ui, r: Rect, label: &str, glyph: &str, enabled: bool) -> egui::Response {
    let resp = button(ui, r, label, false, enabled);
    let ink = if enabled {
        Color32::from_gray(238)
    } else {
        Color32::from_gray(110)
    };
    let p = ui.painter();
    text(
        p,
        Pos2::new(r.left() + 12.0, r.center().y),
        Align2::LEFT_CENTER,
        label,
        plain(14.0),
        ink,
    );
    text(
        p,
        Pos2::new(r.right() - 14.0, r.center().y),
        Align2::CENTER_CENTER,
        glyph,
        plain(15.0),
        ink,
    );
    resp
}

impl Circle {
    /// Chooses a key, and its tonic chord.
    fn choose(&mut self, key: i8, minor: bool) {
        self.key = key;
        self.minor = minor;
        self.chord = 0;
        self.run = None;
    }

    /// The Progressions view with a progression of your own, for pictures.
    pub fn show_progression(&mut self) {
        self.progressions = true;
        self.mine[self.minor as usize] =
            vec![Step::Own(0), Step::Own(4), Step::Own(5), Step::Own(3)];
    }

    /// Starts a progression, or stops it when it is the one playing.
    fn toggle_run(&mut self, source: Source, steps: &[Step]) {
        let same = self.run.as_ref().is_some_and(|r| r.source == source);
        self.run = (!same && !steps.is_empty()).then(|| Run {
            source,
            steps: steps.to_vec(),
            start: None,
            sent: 0,
        });
    }

    /// Moves the playing progression on to the time `now`: the chord to strum,
    /// when the next one is due.
    fn tick(&mut self, now: f64) -> Option<Step> {
        let run = self.run.as_mut()?;
        let start = *run.start.get_or_insert(now);
        let due = num::whole::<usize>((now - start) / CHORD_SECS);
        if due >= run.steps.len() {
            self.run = None;
            return None;
        }
        if due < run.sent {
            return None;
        }
        run.sent = due + 1;
        Some(run.steps[due])
    }

    /// The chord of the progression that is sounding, and its place in it.
    fn sounding(&self) -> Option<(Source, usize, Step)> {
        let run = self.run.as_ref()?;
        let i = run.sent.checked_sub(1)?;
        Some((run.source, i, run.steps[i]))
    }

    fn step_chord(&self, step: Step) -> KeyChord {
        progressions::chord(step, self.key, self.minor, self.sevenths)
    }

    fn strum(chord: &KeyChord, tuning: &[i32; 6]) -> Option<Act> {
        Self::fingering(chord, tuning).map(|f| Act::Play(chordscales::chord_notes_to_play(&f)))
    }

    /// A click on a ring cell. Where two keys share a place, clicking the chosen
    /// one again takes the other.
    fn click(&mut self, place: usize, inner: bool) {
        let keys = theory::keys_at(place);
        let here = theory::circle_place(self.key) == place;
        let key = if !here {
            keys[0]
        } else if inner == self.minor {
            *keys.iter().find(|&&k| k != self.key).unwrap_or(&self.key)
        } else {
            self.key
        };
        self.choose(key, inner);
    }

    /// The keys offered beside the chosen one: what it is to it, and the key.
    fn nearby(&self) -> Vec<(&'static str, i8, bool)> {
        let (key, minor) = (self.key as i32, self.minor);
        let parallel = if minor {
            ("Parallel major", theory::wrap_key(key + 3), false)
        } else {
            ("Parallel minor", theory::wrap_key(key - 3), true)
        };
        let mut out = vec![
            ("A fifth up", theory::wrap_key(key + 1), minor),
            ("A fifth down", theory::wrap_key(key - 1), minor),
            parallel,
        ];
        if let Some(&other) = theory::keys_at(theory::circle_place(self.key))
            .iter()
            .find(|&&k| k != self.key)
        {
            out.push(("Sounds the same", other, minor));
        }
        out
    }

    /// The scale going up from its tonic to the octave.
    fn scale_to_play(&self, tuning: &[i32; 6]) -> Vec<(f32, u8, u8)> {
        let mut cs = ChordScales::default();
        cs.mode = Mode::Scales;
        cs.root = theory::key_scale(self.key, self.minor)[0].0;
        // The first two scales are Major and Natural Minor.
        cs.scale = self.minor as usize;
        cs.pattern_notes(tuning)
    }

    /// The first fingering of a chord.
    fn fingering(chord: &KeyChord, tuning: &[i32; 6]) -> Option<[i8; 6]> {
        chordshape::voicings(
            tuning,
            chord.root as i32,
            theory::CHORDS[chord.kind].suffix,
            None,
            17,
        )
        .first()
        .copied()
    }

    fn ui(&mut self, ui: &mut Ui, env: &Env, act: &mut Option<Act>) {
        let (area, _) = ui.allocate_exact_size(SIZE, Sense::hover());
        let now = ui.input(|i| i.time);
        if let Some(step) = self.tick(now) {
            *act = Self::strum(&self.step_chord(step), &env.tuning);
        }
        self.wheel(ui, area.min, env);
        self.panel(ui, area.min, env, act);
        // Wake up for the next chord.
        if let Some(run) = &self.run {
            match run.start {
                Some(start) => {
                    let wait = (start + run.sent as f64 * CHORD_SECS - now).max(0.0);
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_secs_f64(wait));
                }
                None => ui.ctx().request_repaint(),
            }
        }
    }

    fn wheel(&mut self, ui: &mut Ui, origin: Pos2, env: &Env) {
        let c = origin + CENTRE;
        let resp = ui.interact(
            Rect::from_center_size(c, Vec2::splat(R3 * 2.0)),
            ui.id().with("wheel"),
            Sense::click(),
        );
        let hovered = resp.hover_pos().and_then(|p| hit(p - c));
        if resp.clicked()
            && let Some((place, inner)) = resp.interact_pointer_pos().and_then(|p| hit(p - c))
        {
            self.click(place, inner);
        }
        if hovered.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let p = ui.painter();
        // A dark disc behind the cells, which also shows between them: the plain
        // cells are close to the window's own colour.
        p.circle_filled(c, R3 + 3.0, HEAD_BG);
        let gap = Stroke::new(2.5, HEAD_BG);
        // The outline of a cell, `inset` inside its edges.
        let outline = |place: usize, inner: bool, inset: f32| -> Vec<Pos2> {
            let (r0, r1) = if inner {
                (R1 + inset, R2 - inset)
            } else {
                (R2 + inset, R3 - inset)
            };
            let mid = place as f32 * 30.0;
            let arc = |r: f32, k: usize| {
                let half = 15.0 - (inset / r).to_degrees();
                on_wheel(c, r, mid - half + k as f32 * half / 6.0)
            };
            (0..=12)
                .map(|k| arc(r1, k))
                .chain((0..=12).rev().map(|k| arc(r0, k)))
                .collect()
        };
        // A cell's colour, laid down as a strip of triangles between its two arcs.
        let fill = |place: usize, inner: bool, col: Color32| {
            let pts = outline(place, inner, 0.0);
            let mut mesh = egui::Mesh::default();
            for k in 0..13 {
                mesh.colored_vertex(pts[k], col);
                mesh.colored_vertex(pts[25 - k], col);
            }
            for k in 0..12u32 {
                let a = k * 2;
                mesh.add_triangle(a, a + 1, a + 2);
                mesh.add_triangle(a + 1, a + 3, a + 2);
            }
            p.add(Shape::mesh(mesh));
        };
        let place_of_key = theory::circle_place(self.key);
        for place in 0..12 {
            // The spelling shown first: the chosen one at the key's own place.
            let keys = theory::keys_at(place);
            let first = if place == place_of_key {
                self.key
            } else {
                keys[0]
            };
            let second = keys.iter().copied().find(|&k| k != first);
            for inner in [false, true] {
                let num = numeral(self.key, self.minor, place, inner);
                let chosen = place == place_of_key && inner == self.minor;
                let col = match (chosen, num.is_some(), inner) {
                    (true, ..) => BLUE,
                    (_, true, false) => OUTER_IN,
                    (_, true, true) => INNER_IN,
                    (_, false, false) => OUTER,
                    (_, false, true) => INNER,
                };
                fill(place, inner, col);
                if hovered == Some((place, inner)) {
                    fill(place, inner, Color32::from_white_alpha(18));
                }
                p.add(Shape::closed_line(outline(place, inner, 0.0), gap));
                let mut at = on_wheel(c, if inner { 156.0 } else { 226.0 }, place as f32 * 30.0);
                if let Some(num) = num {
                    // The chord's place in the key, above its name.
                    let up = if inner { 9.0 } else { 23.0 };
                    text(
                        p,
                        at - Vec2::new(0.0, up),
                        Align2::CENTER_CENTER,
                        num,
                        bold(if inner { 13.0 } else { 14.0 }),
                        GOLD,
                    );
                    at.y += if inner { 7.0 } else { 3.0 };
                }
                let name = |key: i8| {
                    format!(
                        "{}{}",
                        theory::key_scale(key, inner)[0].1,
                        if inner { "m" } else { "" }
                    )
                };
                let below = |dy: f32| at + Vec2::new(0.0, dy);
                match (second, inner) {
                    (None, false) => {
                        text(
                            p,
                            below(-4.0),
                            Align2::CENTER_CENTER,
                            name(first),
                            bold(26.0),
                            Color32::WHITE,
                        );
                        text(
                            p,
                            below(19.0),
                            Align2::CENTER_CENTER,
                            signs(first),
                            plain(12.0),
                            if chosen {
                                Color32::from_rgb(229, 238, 255)
                            } else {
                                DIM
                            },
                        );
                    }
                    (Some(other), false) => {
                        text(
                            p,
                            below(-10.0),
                            Align2::CENTER_CENTER,
                            name(first),
                            bold(19.0),
                            Color32::WHITE,
                        );
                        text(
                            p,
                            below(9.0),
                            Align2::CENTER_CENTER,
                            name(other),
                            plain(14.0),
                            Color32::from_gray(200),
                        );
                        text(
                            p,
                            below(25.0),
                            Align2::CENTER_CENTER,
                            format!("{} \u{00B7} {}", signs(first), signs(other)),
                            plain(11.5),
                            if chosen {
                                Color32::from_rgb(229, 238, 255)
                            } else {
                                DIM
                            },
                        );
                    }
                    (None, true) => text(
                        p,
                        at,
                        Align2::CENTER_CENTER,
                        name(first),
                        plain(17.0),
                        Color32::from_gray(235),
                    ),
                    (Some(other), true) => {
                        text(
                            p,
                            below(-7.0),
                            Align2::CENTER_CENTER,
                            name(first),
                            plain(14.0),
                            Color32::from_gray(235),
                        );
                        text(
                            p,
                            below(8.0),
                            Align2::CENTER_CENTER,
                            name(other),
                            plain(11.5),
                            Color32::from_gray(180),
                        );
                    }
                }
            }
        }
        // The key in force at the cursor.
        if let Some(cur) = env.cursor {
            p.add(Shape::closed_line(
                outline(theory::circle_place(cur.key), cur.minor, 3.0),
                Stroke::new(3.0, ORANGE),
            ));
        }
        // The chord of a progression as it sounds.
        if let Some((_, _, step)) = self.sounding()
            && let Some((place, inner)) = cell_of(&self.step_chord(step))
        {
            fill(place, inner, Color32::from_white_alpha(55));
            p.add(Shape::closed_line(
                outline(place, inner, 3.0),
                Stroke::new(4.0, Color32::WHITE),
            ));
        }
        self.centre(p, c, env.music_font);
        // What the colours mean.
        let y = origin.y + 576.0;
        let mut x = origin.x + 8.0;
        let swatch = |x: f32| Rect::from_min_size(Pos2::new(x, y - 7.0), Vec2::splat(14.0));
        if let Some(cur) = env.cursor {
            p.rect_stroke(
                swatch(x),
                3.0,
                Stroke::new(3.0, ORANGE),
                egui::StrokeKind::Middle,
            );
            let s = format!(
                "Key at the cursor (bar {}: {})",
                cur.bar + 1,
                key_title(cur.key, cur.minor)
            );
            text(
                p,
                Pos2::new(x + 22.0, y),
                Align2::LEFT_CENTER,
                s,
                plain(13.0),
                DIM,
            );
            x += 268.0;
        }
        p.rect_filled(swatch(x), 3.0, OUTER_IN);
        text(
            p,
            Pos2::new(x + 22.0, y),
            Align2::LEFT_CENTER,
            "Chords that belong to the chosen key",
            plain(13.0),
            DIM,
        );
    }

    /// The middle of the wheel: the chosen key's signature on a staff.
    fn centre(&self, p: &Painter, c: Pos2, music_font: bool) {
        let ink = Color32::from_gray(20);
        p.circle_filled(c, R1 - 6.0, Color32::from_rgb(244, 244, 242));
        text(
            p,
            c - Vec2::new(0.0, 62.0),
            Align2::CENTER_CENTER,
            key_title(self.key, self.minor),
            bold(20.0),
            ink,
        );
        let ls = 11.0;
        let (left, top) = (c.x - 78.0, c.y - 2.0 * ls);
        for line in 0..5 {
            let y = top + line as f32 * ls;
            p.line_segment(
                [Pos2::new(left, y), Pos2::new(left + 156.0, y)],
                Stroke::new(1.0, Color32::from_gray(90)),
            );
        }
        let music = |s: f32| {
            FontId::new(
                s,
                FontFamily::Name(if music_font { "music" } else { "bold" }.into()),
            )
        };
        if music_font {
            text(
                p,
                Pos2::new(left + 18.0, top + 2.2 * ls),
                Align2::CENTER_CENTER,
                "\u{1D11E}",
                music(ls * 5.6),
                ink,
            );
        } else {
            text(
                p,
                Pos2::new(left + 18.0, top + 2.0 * ls),
                Align2::CENTER_CENTER,
                "G",
                plain(ls * 3.5),
                ink,
            );
        }
        let sign = if self.key > 0 { "\u{266F}" } else { "\u{266D}" };
        let bottom = top + 4.0 * ls;
        for (i, pos) in crate::score::key_positions(self.key).iter().enumerate() {
            let at = Pos2::new(
                left + 46.0 + i as f32 * 14.0,
                bottom - *pos as f32 * ls * 0.5,
            );
            text(p, at, Align2::CENTER_CENTER, sign, music(ls * 2.4), ink);
        }
        let notes = if self.key == 0 {
            "No sharps or flats".to_string()
        } else {
            theory::signature_notes(self.key).join("  ")
        };
        text(
            p,
            c + Vec2::new(0.0, 62.0),
            Align2::CENTER_CENTER,
            notes,
            plain(14.0),
            Color32::from_gray(60),
        );
    }

    fn panel(&mut self, ui: &mut Ui, origin: Pos2, env: &Env, act: &mut Option<Act>) {
        let rect = |x: f32, y: f32, w: f32, h: f32| {
            Rect::from_min_size(origin + Vec2::new(PANEL_X + x, y), Vec2::new(w, h))
        };
        let half = (PANEL_W - 8.0) * 0.5;
        // ---- major or minor
        // The other of the pair shares the signature.
        let tonic = |minor: bool| theory::key_scale(self.key, minor)[0].1.clone();
        let tabs = [
            (
                false,
                if self.minor {
                    "Relative major"
                } else {
                    "Major"
                },
                tonic(false),
            ),
            (
                true,
                if self.minor {
                    "Minor"
                } else {
                    "Relative minor"
                },
                format!("{}m", tonic(true)),
            ),
        ];
        for (k, (minor, label, name)) in tabs.into_iter().enumerate() {
            let r = rect(k as f32 * (half + 8.0), 0.0, half, 34.0);
            if button(ui, r, ("tab", k), self.minor == minor, true).clicked() && self.minor != minor
            {
                self.choose(self.key, minor);
            }
            text(
                ui.painter(),
                r.center(),
                Align2::CENTER_CENTER,
                format!("{label}  \u{00B7}  {name}"),
                bold(14.0),
                Color32::WHITE,
            );
        }
        let title = rect(0.0, 42.0, PANEL_W, 34.0);
        text(
            ui.painter(),
            Pos2::new(title.left(), title.center().y),
            Align2::LEFT_CENTER,
            key_title(self.key, self.minor),
            bold(24.0),
            Color32::WHITE,
        );
        for (progressions, label, x, w) in [
            (false, "Key", 222.0, 62.0),
            (true, "Progressions", 288.0, 116.0),
        ] {
            let r = rect(x, 46.0, w, 26.0);
            if button(ui, r, label, self.progressions == progressions, true).clicked()
                && self.progressions != progressions
            {
                self.progressions = progressions;
                self.add_open = false;
                self.run = None;
            }
            text(
                ui.painter(),
                r.center(),
                Align2::CENTER_CENTER,
                label,
                plain(13.5),
                Color32::WHITE,
            );
        }
        if self.progressions {
            self.progressions_panel(ui, origin, env, act);
            return;
        }
        // ---- the scale
        let r = rect(0.0, 78.0, PANEL_W, 24.0);
        heading(ui.painter(), r, "Scale");
        text(
            ui.painter(),
            Pos2::new(r.right() - 8.0, r.center().y),
            Align2::RIGHT_CENTER,
            signature_text(self.key),
            plain(12.5),
            DIM,
        );
        for (i, (_, name)) in theory::key_scale(self.key, self.minor).iter().enumerate() {
            let r = rect(i as f32 * 46.5, 108.0, 42.0, 32.0);
            ui.painter().rect_filled(r, 5.0, ROW_BG);
            text(
                ui.painter(),
                r.center(),
                Align2::CENTER_CENTER,
                name,
                plain(15.0),
                Color32::WHITE,
            );
        }
        let r = rect(330.0, 108.0, 74.0, 32.0);
        if button(ui, r, "play-scale", false, true)
            .on_hover_text("Hear the scale")
            .clicked()
        {
            *act = Some(Act::Play(self.scale_to_play(&env.tuning)));
        }
        text(
            ui.painter(),
            r.center(),
            Align2::CENTER_CENTER,
            "\u{25B6} Play",
            plain(14.0),
            Color32::WHITE,
        );
        // ---- the chords
        let hint = if self.auto_strum {
            "click one to hear it"
        } else {
            "click twice to hear one"
        };
        heading(
            ui.painter(),
            rect(0.0, 154.0, PANEL_W, 24.0),
            &format!("Chords in this key \u{2013} {hint}"),
        );
        self.sevenths_switch(ui, rect(274.0, 156.0, 128.0, 20.0));
        let chords = theory::key_chords(self.key, self.minor, self.sevenths);
        let spelled = theory::key_scale(self.key, self.minor);
        for (i, chord) in chords.iter().enumerate() {
            let r = rect(i as f32 * 58.3, 184.0, 54.0, 58.0);
            let again = self.chord == i;
            let resp = button(ui, r, ("chord", i), again, true)
                .on_hover_ui(|ui| diagram_card(ui, chord, &env.tuning, &spelled));
            if resp.clicked() {
                self.chord = i;
                if (self.auto_strum || again)
                    && let Some(f) = Self::fingering(chord, &env.tuning)
                {
                    *act = Some(Act::Play(chordscales::chord_notes_to_play(&f)));
                }
            }
            let p = ui.painter();
            text(
                p,
                Pos2::new(r.center().x, r.top() + 15.0),
                Align2::CENTER_CENTER,
                chord.numeral,
                bold(13.0),
                if again { Color32::WHITE } else { GOLD },
            );
            text(
                p,
                Pos2::new(r.center().x, r.top() + 40.0),
                Align2::CENTER_CENTER,
                &chord.shown,
                plain(name_size(&chord.shown)),
                Color32::WHITE,
            );
        }
        let chord = &chords[self.chord.min(6)];
        // ---- nearby keys
        heading(ui.painter(), rect(0.0, 256.0, PANEL_W, 24.0), "Nearby keys");
        for (i, (what, key, minor)) in self.nearby().into_iter().enumerate() {
            let r = rect(0.0, 284.0 + i as f32 * 28.0, PANEL_W, 27.0);
            let resp = ui.interact(r, ui.id().with(("near", i)), Sense::click());
            let fill = if resp.hovered() {
                Color32::from_rgb(66, 70, 80)
            } else if i % 2 == 0 {
                ROW_BG
            } else {
                Color32::TRANSPARENT
            };
            let p = ui.painter();
            p.rect_filled(r, 0.0, fill);
            text(
                p,
                Pos2::new(r.left() + 10.0, r.center().y),
                Align2::LEFT_CENTER,
                what,
                plain(13.5),
                DIM,
            );
            text(
                p,
                Pos2::new(r.left() + 160.0, r.center().y),
                Align2::LEFT_CENTER,
                key_title(key, minor),
                plain(14.5),
                Color32::WHITE,
            );
            text(
                p,
                Pos2::new(r.right() - 10.0, r.center().y),
                Align2::RIGHT_CENTER,
                signs(key),
                plain(13.5),
                DIM,
            );
            if resp.clicked() {
                self.choose(key, minor);
            }
        }
        // ---- Chords & Scales
        heading(
            ui.painter(),
            rect(0.0, 402.0, PANEL_W, 24.0),
            "Open in Chords & Scales",
        );
        let (root, name) = theory::key_scale(self.key, self.minor)[0].clone();
        if labelled(
            ui,
            rect(0.0, 432.0, half, 34.0),
            &format!(
                "{name} {} scale",
                if self.minor { "minor" } else { "major" }
            ),
            "\u{27A6}",
            true,
        )
        .clicked()
        {
            *act = Some(Act::ScaleOnNeck {
                root,
                name,
                scale: self.minor as usize,
            });
        }
        if labelled(
            ui,
            rect(half + 8.0, 432.0, half, 34.0),
            &format!("{} chord", chord.shown),
            "\u{27A6}",
            true,
        )
        .clicked()
        {
            *act = Some(Act::ChordOnNeck {
                root: chord.root,
                name: chord.name.clone(),
                kind: chord.kind,
            });
        }
        // ---- the song
        heading(
            ui.painter(),
            rect(0.0, 480.0, PANEL_W, 24.0),
            "Use in the song",
        );
        let score = env.cursor.is_some();
        let fingering = Self::fingering(chord, &env.tuning);
        let put = labelled(
            ui,
            rect(0.0, 510.0, half, 34.0),
            &format!("Put {} on beat", chord.shown),
            "",
            score && fingering.is_some(),
        );
        if put.on_hover_text("Name the beat under the cursor and show its diagram (an empty beat gets the notes too)").clicked()
            && let Some(frets) = fingering
        {
            *act = Some(Act::Put { name: chord.written.clone(), frets });
        }
        // Nothing to set when the bar is in this key already.
        let differs = env
            .cursor
            .is_some_and(|c| (c.key, c.minor) != (self.key, self.minor));
        let set = match env.cursor {
            Some(c) => format!(
                "Set bar {} to {}",
                c.bar + 1,
                key_title(self.key, self.minor)
            ),
            None => "Set the key".into(),
        };
        if labelled(ui, rect(half + 8.0, 510.0, half, 34.0), &set, "", differs)
            .on_hover_text("Change the key signature from this bar to the next change. The notes stay as they are.")
            .clicked()
        {
            *act = Some(Act::SetKey { key: self.key, minor: self.minor });
        }
        if labelled(
            ui,
            rect(0.0, 550.0, half, 34.0),
            "Show the song\u{2019}s key",
            "",
            score,
        )
        .on_hover_text("Choose the key at the cursor on the wheel")
        .clicked()
            && let Some(c) = env.cursor
        {
            self.choose(c.key, c.minor);
        }
        let r = rect(half + 8.0, 550.0, half, 34.0);
        if button(ui, r, "auto-strum", false, true).clicked() {
            self.auto_strum = !self.auto_strum;
        }
        let p = ui.painter();
        text(
            p,
            Pos2::new(r.left() + 12.0, r.center().y),
            Align2::LEFT_CENTER,
            "Auto-strum",
            plain(14.0),
            Color32::from_gray(238),
        );
        // A little switch.
        let sw = Rect::from_center_size(
            Pos2::new(r.right() - 28.0, r.center().y),
            Vec2::new(32.0, 16.0),
        );
        p.rect_filled(
            sw,
            8.0,
            if self.auto_strum {
                BLUE
            } else {
                Color32::from_gray(30)
            },
        );
        let x = if self.auto_strum {
            sw.right() - 8.0
        } else {
            sw.left() + 8.0
        };
        p.circle_filled(
            Pos2::new(x, sw.center().y),
            6.0,
            if self.auto_strum {
                Color32::WHITE
            } else {
                Color32::from_gray(120)
            },
        );
    }

    /// The Triads and 7ths buttons, filling `r`.
    fn sevenths_switch(&mut self, ui: &mut Ui, r: Rect) {
        for (sevenths, label, x, w) in [(false, "Triads", 0.0, 66.0), (true, "7ths", 68.0, 60.0)] {
            let r = Rect::from_min_size(r.min + Vec2::new(x, 0.0), Vec2::new(w, r.height()));
            if button(ui, r, label, self.sevenths == sevenths, true).clicked() {
                self.sevenths = sevenths;
            }
            text(
                ui.painter(),
                r.center(),
                Align2::CENTER_CENTER,
                label,
                plain(12.0),
                Color32::WHITE,
            );
        }
    }

    /// How a progression is written into the score: what goes in each bar and how long
    /// each chord lasts. It covers the chords to add, over the bottom of the column.
    fn add_panel(
        &mut self,
        ui: &mut Ui,
        origin: Pos2,
        cursor: Cursor,
        env: &Env,
        act: &mut Option<Act>,
    ) {
        let rect = |x: f32, y: f32, w: f32, h: f32| {
            Rect::from_min_size(origin + Vec2::new(PANEL_X + x, y), Vec2::new(w, h))
        };
        let patterns = strumming::patterns_for(cursor.time.0, cursor.time.1);
        // A pattern chosen for another time signature does not apply here.
        let chosen = self.pattern.filter(|&i| {
            strumming::PATTERNS
                .get(i)
                .is_some_and(|p| (p.num, p.den) == cursor.time)
        });
        let which = self.minor as usize;
        // A click anywhere else puts the choices away (the button that opened them is theirs).
        let (panel, opener) = (
            rect(0.0, 262.0, PANEL_W, 278.0),
            rect(2.0 * 102.0, 546.0, 98.0, 34.0),
        );
        if ui.input(|i| {
            i.pointer.any_click()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|at| !panel.contains(at) && !opener.contains(at))
        }) {
            self.add_open = false;
            return;
        }
        // A click on the panel's empty parts must not reach the chords under it.
        ui.interact(panel, ui.id().with("add-panel"), Sense::click());
        ui.painter()
            .rect_filled(panel, 6.0, Color32::from_rgb(36, 39, 46));
        heading(
            ui.painter(),
            rect(0.0, 262.0, PANEL_W, 24.0),
            &format!("Add to the score from bar {}", cursor.bar + 1),
        );
        // The first choice is a whole row; the patterns share the rows below in two columns.
        let pick = |ui: &mut Ui, r: Rect, id: usize, label: &str, on: bool| {
            let hit = button(ui, r, ("how", id), on, true).clicked();
            text(
                ui.painter(),
                Pos2::new(r.left() + 8.0, r.center().y),
                Align2::LEFT_CENTER,
                label,
                plain(12.5),
                Color32::WHITE,
            );
            hit
        };
        if pick(
            ui,
            rect(8.0, 292.0, PANEL_W - 16.0, 24.0),
            0,
            "Chord names only, on the first beat of each bar",
            chosen.is_none(),
        ) {
            self.pattern = None;
        }
        for (n, &index) in patterns
            .iter()
            .enumerate()
            .take(strumming::MOST_PER_SIGNATURE)
        {
            let r = rect(
                8.0 + (n % 2) as f32 * 198.0,
                320.0 + (n / 2) as f32 * 28.0,
                194.0,
                25.0,
            );
            if pick(
                ui,
                r,
                n + 1,
                strumming::PATTERNS[index].name,
                chosen == Some(index),
            ) {
                self.pattern = Some(index);
            }
        }
        // How long each chord lasts. Two to a bar needs a pattern that splits in half.
        let bar = cursor.time.0 as u32 * (crate::model::QUARTER * 4 / cursor.time.1.max(1) as u32);
        let halves = chosen.is_some_and(|i| {
            strumming::between(strumming::PATTERNS[i].slots, 0, bar / 2).is_some()
                && strumming::between(strumming::PATTERNS[i].slots, bar / 2, bar).is_some()
        });
        let per = if self.per == Per::Half && !halves {
            Per::Bar
        } else {
            self.per
        };
        heading(
            ui.painter(),
            rect(0.0, 466.0, PANEL_W, 20.0),
            "How long each chord lasts",
        );
        for (i, (label, value, room)) in [
            ("2 to a bar", Per::Half, halves),
            ("1 to a bar", Per::Bar, true),
            ("1 over 2 bars", Per::TwoBars, true),
        ]
        .into_iter()
        .enumerate()
        {
            let r = rect(8.0 + i as f32 * 130.0, 490.0, 126.0, 24.0);
            let resp = button(ui, r, ("per", i), per == value, room);
            let ink = if room {
                Color32::WHITE
            } else {
                Color32::from_gray(110)
            };
            text(
                ui.painter(),
                r.center(),
                Align2::CENTER_CENTER,
                label,
                plain(13.0),
                ink,
            );
            if resp.clicked() {
                self.per = value;
            }
        }
        let chords: Vec<(String, Option<[i8; 6]>)> = self.mine[which]
            .iter()
            .map(|&s| {
                let chord = self.step_chord(s);
                let frets = Self::fingering(&chord, &env.tuning);
                (chord.written, frets)
            })
            .collect();
        for (i, (label, go)) in [("Add", true), ("Cancel", false)].into_iter().enumerate() {
            let r = rect(8.0 + i as f32 * 130.0, 518.0, 126.0, 20.0);
            let resp = button(ui, r, ("go", i), go, true);
            text(
                ui.painter(),
                r.center(),
                Align2::CENTER_CENTER,
                label,
                plain(13.0),
                Color32::WHITE,
            );
            if resp.clicked() {
                if go {
                    *act = Some(Act::AddToScore {
                        chords: chords.clone(),
                        pattern: chosen,
                        per,
                    });
                }
                self.add_open = false;
            }
        }
    }

    /// The right-hand column's other view, below the title.
    fn progressions_panel(&mut self, ui: &mut Ui, origin: Pos2, env: &Env, act: &mut Option<Act>) {
        let rect = |x: f32, y: f32, w: f32, h: f32| {
            Rect::from_min_size(origin + Vec2::new(PANEL_X + x, y), Vec2::new(w, h))
        };
        let which = self.minor as usize;
        let sounding = self.sounding().map(|(source, i, _)| (source, i));
        let lit = Color32::from_white_alpha(60);
        // ---- the ready-made ones
        heading(
            ui.painter(),
            rect(0.0, 78.0, PANEL_W, 24.0),
            "Common \u{2013} click one to hear it",
        );
        self.sevenths_switch(ui, rect(274.0, 80.0, 128.0, 20.0));
        for (i, preset) in progressions::presets(self.minor).iter().enumerate() {
            let y = 106.0 + i as f32 * 41.0;
            let r = rect(0.0, y, 370.0, 39.0);
            let playing = self
                .run
                .as_ref()
                .is_some_and(|r| r.source == Source::Preset(i));
            let resp = ui.interact(r, ui.id().with(("preset", i)), Sense::click());
            let fill = if playing {
                OUTER_IN
            } else if resp.hovered() {
                Color32::from_rgb(66, 70, 80)
            } else {
                ROW_BG
            };
            let p = ui.painter();
            p.rect_filled(r, 5.0, fill);
            text(
                p,
                Pos2::new(r.left() + 10.0, r.center().y),
                Align2::LEFT_CENTER,
                preset.name,
                plain(13.5),
                Color32::from_gray(210),
            );
            for (j, &step) in preset.steps.iter().enumerate() {
                let cell = rect(112.0 + j as f32 * 59.0, y + 2.0, 55.0, 35.0);
                if sounding == Some((Source::Preset(i), j)) {
                    p.rect_filled(cell, 4.0, lit);
                }
                chord_face(p, cell, &self.step_chord(step), GOLD);
            }
            text(
                p,
                Pos2::new(r.right() - 12.0, r.center().y),
                Align2::CENTER_CENTER,
                if playing { "\u{25A0}" } else { "\u{25B6}" },
                plain(13.0),
                Color32::WHITE,
            );
            if resp.clicked() {
                self.toggle_run(Source::Preset(i), preset.steps);
            }
            let add = rect(374.0, y, 30.0, 39.0);
            let room = self.mine[which].len() < MINE_MAX;
            let resp = button(ui, add, ("preset-add", i), false, room)
                .on_hover_text("Add these chords to your progression");
            let ink = if room {
                Color32::WHITE
            } else {
                Color32::from_gray(110)
            };
            text(
                ui.painter(),
                add.center(),
                Align2::CENTER_CENTER,
                "+",
                bold(18.0),
                ink,
            );
            if resp.clicked() {
                let free = MINE_MAX - self.mine[which].len();
                self.mine[which].extend(preset.steps.iter().take(free));
                self.run = None;
            }
        }
        // ---- your own
        heading(
            ui.painter(),
            rect(0.0, 356.0, PANEL_W, 22.0),
            "Your progression \u{2013} click a chord to take it out",
        );
        let mut remove = None;
        for i in 0..MINE_MAX {
            let r = rect(i as f32 * 51.0, 381.0, 47.0, 46.0);
            let Some(&step) = self.mine[which].get(i) else {
                ui.painter().rect_stroke(
                    r,
                    5.0,
                    Stroke::new(1.0, Color32::from_gray(90)),
                    egui::StrokeKind::Inside,
                );
                continue;
            };
            if button(
                ui,
                r,
                ("mine", i),
                sounding == Some((Source::Mine, i)),
                true,
            )
            .clicked()
            {
                remove = Some(i);
            }
            chord_face(ui.painter(), r, &self.step_chord(step), GOLD);
        }
        if let Some(i) = remove {
            self.mine[which].remove(i);
            self.run = None;
        }
        // ---- chords to add to it
        let full = self.mine[which].len() >= MINE_MAX;
        let hint = if full {
            "Your progression is full \u{2013} click a chord above to take it out"
        } else {
            "Add a chord"
        };
        heading(ui.painter(), rect(0.0, 432.0, PANEL_W, 22.0), hint);
        let spelled = theory::key_scale(self.key, self.minor);
        let own = (0..7u8).map(|d| (Step::Own(d), d, 458.0));
        let borrowed = progressions::borrowed(self.minor)
            .enumerate()
            .map(|(i, s)| (s, num::fit::<u8>(i), 500.0));
        let mut add = None;
        for (step, column, y) in own.chain(borrowed) {
            let r = rect(column as f32 * 58.3, y, 54.0, 38.0);
            let chord = self.step_chord(step);
            let resp = button(ui, r, ("add", num::whole::<u32>(y), column), false, !full);
            let resp = resp.on_hover_ui(|ui| diagram_card(ui, &chord, &env.tuning, &spelled));
            if resp.clicked() {
                add = Some(step);
            }
            chord_face(ui.painter(), r, &chord, GOLD);
            if full {
                ui.painter()
                    .rect_filled(r, 5.0, Color32::from_black_alpha(130));
            }
        }
        let after = progressions::borrowed(self.minor).count() as f32 * 58.3;
        let p = ui.painter();
        text(
            p,
            rect(after + 6.0, 510.0, 0.0, 0.0).min,
            Align2::LEFT_CENTER,
            "Borrowed from",
            plain(12.5),
            DIM,
        );
        text(
            p,
            rect(after + 6.0, 527.0, 0.0, 0.0).min,
            Align2::LEFT_CENTER,
            "outside the key",
            plain(12.5),
            DIM,
        );
        if let Some(step) = add {
            self.mine[which].push(step);
            self.run = None;
            if self.auto_strum {
                *act = Self::strum(&self.step_chord(step), &env.tuning);
            }
        }
        // ---- what to do with it
        let any = !self.mine[which].is_empty();
        let playing = self.run.as_ref().is_some_and(|r| r.source == Source::Mine);
        let line = progressions::bar_line(&self.mine[which], self.key, self.minor, self.sevenths);
        let action = |ui: &mut Ui, i: usize, label: &str, enabled: bool, tip: &str| {
            let r = rect(i as f32 * 102.0, 546.0, 98.0, 34.0);
            let resp = button(ui, r, ("action", i), false, enabled).on_hover_text(tip);
            let ink = if enabled {
                Color32::from_gray(238)
            } else {
                Color32::from_gray(110)
            };
            text(
                ui.painter(),
                r.center(),
                Align2::CENTER_CENTER,
                label,
                plain(14.0),
                ink,
            );
            resp.clicked()
        };
        if action(
            ui,
            0,
            if playing {
                "\u{25A0} Stop"
            } else {
                "\u{25B6} Play"
            },
            any,
            "Hear your progression",
        ) {
            let steps = self.mine[which].clone();
            self.toggle_run(Source::Mine, &steps);
        }
        if action(ui, 1, "Clear", any, "Take out all your chords") {
            self.mine[which].clear();
            self.run = None;
        }
        // One button for wherever the progression can go: a chart's section or the score.
        match (&env.section, env.cursor) {
            (Some(name), _) => {
                if action(
                    ui,
                    2,
                    "Add to chart",
                    any,
                    &format!("Add it to {name} as a line of bars"),
                ) {
                    *act = Some(Act::AddToChart(line.clone()));
                }
            }
            (None, Some(c)) => {
                let tip = format!(
                    "Write it into the score from bar {}, with chord names or a strum pattern",
                    c.bar + 1
                );
                if action(ui, 2, "Add to score", any, &tip) {
                    self.add_open = !self.add_open;
                }
            }
            (None, None) => {
                action(
                    ui,
                    2,
                    "Add to score",
                    false,
                    "Open a score or a chord chart to add it to",
                );
            }
        }
        if self.add_open && any {
            if let Some(c) = env.cursor {
                self.add_panel(ui, origin, c, env, act);
            }
        } else {
            self.add_open = false;
        }
        if action(
            ui,
            3,
            "Copy",
            any,
            "Copy it as a line of bars, to paste into a chord chart",
        ) {
            *act = Some(Act::Copy(line));
        }
    }
}

impl App {
    /// A score is on show, with a cursor to read a key from and edit at.
    fn circle_has_score(&self) -> bool {
        !self.browse.show && self.doc.chart.is_none()
    }

    /// Opens the Circle of Fifths, on the key at the cursor when a score is showing,
    /// or on a chord chart's key.
    pub(super) fn open_circle(&mut self) {
        if !self.tools.circle.open && self.circle_has_score() {
            let m = &self.doc.song.master[self.doc.cursor.bar];
            let (key, minor) = (m.key, m.key_minor);
            self.tools.circle.choose(key, minor);
        } else if !self.tools.circle.open
            && !self.browse.show
            && let Some((key, minor)) = self
                .doc
                .chart
                .as_ref()
                .and_then(|st| super::chartui::chart_key(&st.doc.key))
        {
            self.tools.circle.choose(key, minor);
        }
        self.tools.circle.open = true;
    }

    pub(super) fn circle_window(&mut self, ctx: &egui::Context) {
        if !self.tools.circle.open {
            return;
        }
        let tr = self.tr();
        let cursor = self.circle_has_score().then(|| {
            let m = &self.doc.song.master[self.doc.cursor.bar];
            Cursor {
                bar: self.doc.cursor.bar,
                key: m.key,
                minor: m.key_minor,
                time: (m.num, m.den),
            }
        });
        // The current track's tuning when it is a six-string, else standard.
        let tuning: [i32; 6] = if !self.browse.show && tr.has_strings() && tr.strings() == 6 {
            std::array::from_fn(|s| tr.tuning[5 - s] as i32)
        } else {
            [40, 45, 50, 55, 59, 64]
        };
        let section = self
            .doc
            .chart
            .as_ref()
            .filter(|_| !self.browse.show)
            .and_then(|st| st.doc.sections.get(st.sel))
            .map(|s| s.name.clone());
        let env = Env {
            cursor,
            tuning,
            music_font: self.music_font,
            section,
        };
        let mut circle = std::mem::take(&mut self.tools.circle);
        let mut act: Option<Act> = None;
        let mut open = true;
        let screen = ctx.content_rect();
        egui::Window::new(TITLE)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(screen.center())
            .constrain(true)
            .show(ctx, |ui| {
                // A small screen scrolls rather than cutting the window off.
                let room = screen.size() - Vec2::new(40.0, 80.0);
                if room.x >= SIZE.x && room.y >= SIZE.y {
                    circle.ui(ui, &env, &mut act);
                } else {
                    egui::ScrollArea::both()
                        .min_scrolled_width(room.x)
                        .min_scrolled_height(room.y)
                        .max_width(room.x)
                        .max_height(room.y)
                        .show(ui, |ui| circle.ui(ui, &env, &mut act));
                }
            });
        circle.open = open && !super::widgets::escape_pressed(ctx);
        if !circle.open {
            circle.run = None;
        }
        self.tools.circle = circle;
        match act {
            Some(Act::Play(notes)) => self.play_cs(&notes, &env.tuning),
            Some(Act::Put { name, frets }) => self.put_chord(name, &frets, Some(&env.tuning)),
            Some(Act::SetKey { key, minor }) => self.set_key_here(key, minor),
            Some(Act::ScaleOnNeck { root, name, scale }) => {
                self.open_chord_scales(Mode::Scales);
                self.tools.chord_scales.goto_scale(root, scale);
                self.tools.chord_scales.spell_root(name);
                raise_chord_scales(ctx);
            }
            Some(Act::ChordOnNeck { root, name, kind }) => {
                self.open_chord_scales(Mode::Chords);
                self.tools.chord_scales.goto_chord(root, kind);
                self.tools.chord_scales.spell_root(name);
                raise_chord_scales(ctx);
            }
            Some(Act::AddToChart(line)) => self.add_bar_line(line),
            Some(Act::AddToScore {
                chords,
                pattern,
                per,
            }) => self.add_chords_to_score(chords, pattern, per),
            Some(Act::Copy(line)) => {
                self.status = format!("Copied {line}");
                ctx.copy_text(line);
            }
            None => {}
        }
    }

    /// Adds a line of bars to the end of the chart's chosen section, as one undo step.
    fn add_bar_line(&mut self, line: String) {
        let Some(st) = &mut self.doc.chart else {
            return;
        };
        let before = st.doc.clone();
        let Some(s) = st.doc.sections.get_mut(st.sel) else {
            return;
        };
        if !s.text.is_empty() && !s.text.ends_with('\n') {
            s.text.push('\n');
        }
        s.text.push_str(&line);
        let name = s.name.clone();
        // This window is drawn after the chart's screen has looked for changes.
        st.undo.push(before);
        st.redo.clear();
        self.doc.dirty = true;
        self.status = format!("Added the progression to {name}. Edit > Undo takes it back.");
    }

    /// Writes chords into the current track from the cursor's bar, adding bars at the end
    /// when the song runs out. With a strum pattern each chord's bars are replaced by the
    /// pattern's beats; without one only the names go on, and the notes stay as they are.
    fn add_chords_to_score(
        &mut self,
        chords: Vec<(String, Option<[i8; 6]>)>,
        pattern: Option<usize>,
        per: Per,
    ) {
        if chords.is_empty() {
            return;
        }
        let tr = self.tr();
        if pattern.is_some() && (!tr.has_strings() || tr.strings() != 6) {
            self.refuse("Strum patterns are written on a six-string track.");
            return;
        }
        let pattern = pattern.and_then(|i| strumming::PATTERNS.get(i));
        // Two to a bar means a pattern that splits in half; names alone can't.
        let per = if per == Per::Half && pattern.is_none() {
            Per::Bar
        } else {
            per
        };
        let (first, count) = (self.doc.cursor.bar, chords.len());
        let places = strumming::places(count, per);
        self.edit(move |s, t, _, _, _| {
            for place in &places {
                while first + place.bar >= s.bar_count() {
                    let at = s.bar_count();
                    super::new_bar_at(s, at);
                }
            }
            for bar in 0..=places.last().map_or(0, |p| p.bar) {
                let mine: Vec<_> = places.iter().filter(|p| p.bar == bar).collect();
                let m = &s.master[first + bar];
                let ticks = m.ticks();
                let fits = pattern.filter(|p| (p.num, p.den) == (m.num, m.den));
                // The bar written from the pattern, when every chord in it can be.
                let written: Option<Vec<_>> = fits.and_then(|p| {
                    let mut beats = Vec::new();
                    for place in &mine {
                        let (from, to) = match place.part {
                            strumming::Part::Whole => (0, ticks),
                            strumming::Part::FirstHalf => (0, ticks / 2),
                            strumming::Part::SecondHalf => (ticks / 2, ticks),
                        };
                        let slots = strumming::between(p.slots, from, to)?;
                        let (name, frets) = &chords[place.chord];
                        beats.extend(strumming::beats(
                            &slots,
                            *frets,
                            place.named.then_some(name.as_str()),
                        ));
                    }
                    Some(beats)
                });
                let target = &mut s.tracks[t].bars[first + bar];
                match written {
                    Some(beats) => target.beats = beats,
                    None => {
                        // Just the name, on the bar's first beat.
                        if let (Some(place), Some(beat)) =
                            (mine.iter().find(|p| p.named), target.beats.first_mut())
                        {
                            beat.chord = Some(chords[place.chord].0.clone());
                        }
                    }
                }
            }
        });
        let bars = per_bars(count, per);
        let what = if pattern.is_some() { "Wrote" } else { "Named" };
        self.status = format!(
            "{what} {count} chord{} over {bars} bar{} from bar {}. Edit > Undo takes it back.",
            if count == 1 { "" } else { "s" },
            if bars == 1 { "" } else { "s" },
            first + 1
        );
    }

    /// Sets the key signature from the cursor's bar to the next change.
    fn set_key_here(&mut self, key: i8, minor: bool) {
        let bar = self.doc.cursor.bar;
        self.edit(move |s, _, _, _, _| super::popups::set_key(s, bar, key, minor, true));
        self.status = format!(
            "Set the key to {} from bar {}.",
            key_title(key, minor),
            bar + 1
        );
    }
}

/// How many bars `count` chords take.
fn per_bars(count: usize, per: Per) -> usize {
    strumming::places(count, per)
        .last()
        .map_or(0, |p| p.bar + 1)
}

/// Brings Chords & Scales in front of this window.
fn raise_chord_scales(ctx: &egui::Context) {
    ctx.move_to_top(egui::LayerId::new(
        egui::Order::Middle,
        egui::Id::new(Some("Chords & Scales")),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rings_are_hit_where_they_are_drawn() {
        let at = |r: f32, degrees: f32| hit(on_wheel(Pos2::ZERO, r, degrees) - Pos2::ZERO);
        for place in 0..12 {
            let mid = place as f32 * 30.0;
            for off in [-14.0, 0.0, 14.0] {
                assert_eq!(at(225.0, mid + off), Some((place, false)));
                assert_eq!(at(155.0, mid + off), Some((place, true)));
            }
        }
        assert_eq!(at(100.0, 0.0), None, "the middle");
        assert_eq!(at(270.0, 0.0), None, "outside");
    }

    #[test]
    fn clicking_the_chosen_key_again_takes_its_other_spelling() {
        let mut c = Circle {
            chord: 4,
            ..Default::default()
        };
        c.click(6, false);
        assert_eq!((c.key, c.minor, c.chord), (6, false, 0));
        c.click(6, false);
        assert_eq!(c.key, -6);
        // Its relative minor keeps the signature.
        c.click(6, true);
        assert_eq!((c.key, c.minor), (-6, true));
        c.click(6, true);
        assert_eq!(c.key, 6);
        // A place with one key stays put.
        c.click(1, false);
        c.click(1, false);
        assert_eq!((c.key, c.minor), (1, false));
    }

    #[test]
    fn the_numerals_mark_the_block_around_the_key() {
        // D major: G, D and A outside; Em, Bm and F♯m inside.
        let block = |minor: bool, inner: bool| {
            (0..12)
                .filter_map(|p| numeral(2, minor, p, inner).map(|n| (p, n)))
                .collect::<Vec<_>>()
        };
        assert_eq!(block(false, false), [(1, "IV"), (2, "I"), (3, "V")]);
        assert_eq!(block(false, true), [(1, "ii"), (2, "vi"), (3, "iii")]);
        assert_eq!(block(true, true), [(1, "iv"), (2, "i"), (3, "v")]);
        // Around C the block wraps past F.
        assert_eq!(numeral(0, false, 11, false), Some("IV"));
        // Each numeral sits on the cell of that chord.
        for key in -7i8..=7 {
            for minor in [false, true] {
                for chord in theory::key_chords(key, minor, false)
                    .iter()
                    .filter(|c| !c.written.ends_with("dim"))
                {
                    let inner = chord.written.ends_with('m');
                    let place = (0..12)
                        .find(|&p| {
                            theory::key_scale(theory::keys_at(p)[0], inner)[0].0 == chord.root
                        })
                        .unwrap();
                    assert_eq!(
                        numeral(key, minor, place, inner),
                        Some(chord.numeral),
                        "{key} {minor} {}",
                        chord.written
                    );
                }
            }
        }
    }

    #[test]
    fn nearby_keys_stay_within_seven_signs() {
        let mut c = Circle::default();
        c.choose(-5, false);
        let near: Vec<String> = c.nearby().iter().map(|n| key_title(n.1, n.2)).collect();
        assert_eq!(
            near,
            [
                "A\u{266D} major",
                "G\u{266D} major",
                "C\u{266F} minor",
                "C\u{266F} major"
            ]
        );
        c.choose(7, false);
        assert_eq!(key_title(c.nearby()[0].1, false), "A\u{266D} major");
        c.choose(2, false);
        assert_eq!(c.nearby().len(), 3);
        assert_eq!(signature_text(2), "2 sharps: F\u{266F} C\u{266F}");
        assert_eq!(signature_text(-1), "1 flat: B\u{266D}");
        assert_eq!(signature_text(0), "No sharps or flats");
    }

    #[test]
    fn a_progression_plays_one_chord_after_another() {
        let mut c = Circle::default();
        let steps = [Step::Own(0), Step::Own(3), Step::Own(4)];
        c.toggle_run(Source::Mine, &steps);
        assert_eq!(c.sounding(), None);
        assert_eq!(c.tick(10.0), Some(Step::Own(0)));
        assert_eq!(c.tick(10.5), None);
        assert_eq!(c.tick(10.0 + CHORD_SECS + 0.01), Some(Step::Own(3)));
        assert_eq!(c.sounding(), Some((Source::Mine, 1, Step::Own(3))));
        assert_eq!(c.tick(10.0 + 2.0 * CHORD_SECS + 0.01), Some(Step::Own(4)));
        // The last chord has its full time, then it is over.
        assert_eq!(c.tick(10.0 + 2.9 * CHORD_SECS), None);
        assert!(c.run.is_some());
        assert_eq!(c.tick(10.0 + 3.0 * CHORD_SECS + 0.01), None);
        assert!(c.run.is_none());
        // Starting it again stops it, as does choosing a key.
        c.toggle_run(Source::Preset(1), &steps);
        c.toggle_run(Source::Preset(1), &steps);
        assert!(c.run.is_none());
        c.toggle_run(Source::Mine, &steps);
        c.choose(1, false);
        assert!(c.run.is_none());
    }

    #[test]
    fn a_sounding_chord_lights_its_own_cell() {
        for key in -7i8..=7 {
            for minor in [false, true] {
                for sevenths in [false, true] {
                    for (d, chord) in theory::key_chords(key, minor, sevenths).iter().enumerate() {
                        let dim = chord.numeral.ends_with(['\u{00B0}', '\u{00F8}']);
                        let cell = cell_of(chord);
                        assert_eq!(cell.is_none(), dim, "{key} {minor} {d}");
                        if let Some((place, inner)) = cell {
                            assert_eq!(
                                numeral(key, minor, place, inner),
                                Some(chord.numeral),
                                "{key} {minor} {}",
                                chord.written
                            );
                        }
                    }
                }
            }
        }
        // C major's flattened seventh, B flat, is two places anticlockwise.
        assert_eq!(
            cell_of(&progressions::chord(Step::Borrowed(3), 0, false, false)),
            Some((10, false))
        );
    }

    #[test]
    fn every_chord_of_every_key_has_a_fingering() {
        let tuning = [40, 45, 50, 55, 59, 64];
        for key in -7i8..=7 {
            for sevenths in [false, true] {
                for chord in theory::key_chords(key, false, sevenths) {
                    assert!(
                        Circle::fingering(&chord, &tuning).is_some(),
                        "{key} {}",
                        chord.written
                    );
                }
            }
        }
    }
}
