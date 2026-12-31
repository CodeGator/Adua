//! Tools > Chords & Scales: a pop-up toolkit for building and identifying
//! chords, scales and arpeggios on a fretboard.
//!
//! - Scales and Arpeggios: choose a root and a type, see every note on the neck
//!   (as note names or intervals), or just one part of the neck (the positions).
//! - Chords: choose a root and a chord type, then one of its fingerings; the
//!   fretboard shows the notes with finger numbers.
//! - Identify (the magnifier): click notes on the fretboard, one per string, and
//!   the chord is named, with its other names and the scales that hold those notes.
//! - CAGED: the chosen chord in the five places up the neck that the shapes of the open C, A, G, E
//!   and D chords give it (see `caged.rs`), all at once or one at a time.
//! - Matching Chords for a scale, Matching Scales for a chord or arpeggio, play the
//!   notes, or put a chord on the beat under the cursor.

use super::App;
use crate::caged;
use crate::chordshape;
use crate::model::{Instrument, Note, Track};
use crate::num;
use crate::theory::{self, CHORDS, SCALES};
use egui::{
    Align, Align2, Color32, FontFamily, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui,
    Vec2,
};

const BLUE: Color32 = Color32::from_rgb(61, 123, 224);
const ROW_BG: Color32 = Color32::from_rgb(44, 47, 54);
const ROW_HOVER: Color32 = Color32::from_rgb(66, 70, 80);
const HEAD_BG: Color32 = Color32::from_rgb(30, 32, 38);
/// The frets shown.
const FRETS: u8 = 22;
/// The colours of the five CAGED shapes: C, A, G, E and D.
const SHAPE_COLORS: [Color32; 5] = [
    Color32::from_rgb(214, 76, 76),
    Color32::from_rgb(226, 148, 40),
    Color32::from_rgb(76, 172, 88),
    Color32::from_rgb(64, 146, 214),
    Color32::from_rgb(160, 104, 214),
];

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Mode {
    #[default]
    Scales,
    Arpeggios,
    Chords,
}

/// Tunings to choose from, low string to high, as MIDI notes: the guitar's, the mandolin's, the
/// five-string banjo's, the ukulele's, the bass's and the seven-string guitar's. The banjo's short fifth string is listed first, as the bottom line of
/// its tab, and is the "drone" (its index, here 0).
/// One tuning of one instrument in the window's two lists. The tunings of an instrument follow
/// each other; the first is its usual one.
struct Tuning {
    /// The instrument's name, as the first list shows it.
    instrument: &'static str,
    /// The tuning's name, as the second list shows it.
    name: &'static str,
    /// The open notes (MIDI), lowest string first.
    notes: &'static [i32],
    /// A banjo's short string: its index in `notes`.
    drone: Option<usize>,
    /// The sound a preview is played in.
    sound: Instrument,
}

const fn tuning(
    instrument: &'static str,
    name: &'static str,
    notes: &'static [i32],
    drone: Option<usize>,
    sound: Instrument,
) -> Tuning {
    Tuning {
        instrument,
        name,
        notes,
        drone,
        sound,
    }
}

const TUNINGS: [Tuning; 19] = [
    tuning(
        "Guitar",
        "Standard",
        &[40, 45, 50, 55, 59, 64],
        None,
        Instrument::SteelGuitar,
    ),
    tuning(
        "Guitar",
        "Drop D",
        &[38, 45, 50, 55, 59, 64],
        None,
        Instrument::SteelGuitar,
    ),
    tuning(
        "Guitar",
        "Half step down",
        &[39, 44, 49, 54, 58, 63],
        None,
        Instrument::SteelGuitar,
    ),
    tuning(
        "Guitar",
        "Whole step down",
        &[38, 43, 48, 53, 57, 62],
        None,
        Instrument::SteelGuitar,
    ),
    tuning(
        "Guitar",
        "DADGAD",
        &[38, 45, 50, 55, 57, 62],
        None,
        Instrument::SteelGuitar,
    ),
    tuning(
        "Guitar",
        "Open G",
        &[38, 43, 50, 55, 59, 62],
        None,
        Instrument::SteelGuitar,
    ),
    tuning(
        "Guitar",
        "Open D",
        &[38, 45, 50, 54, 57, 62],
        None,
        Instrument::SteelGuitar,
    ),
    tuning(
        "Guitar",
        "Open E",
        &[40, 47, 52, 56, 59, 64],
        None,
        Instrument::SteelGuitar,
    ),
    tuning(
        "Mandolin",
        "Standard",
        &[55, 62, 69, 76],
        None,
        Instrument::Mandolin,
    ),
    tuning(
        "Mandolin",
        "Cross-tuning",
        &[57, 64, 69, 76],
        None,
        Instrument::Mandolin,
    ),
    tuning(
        "Mandolin",
        "Sawmill",
        &[55, 62, 67, 74],
        None,
        Instrument::Mandolin,
    ),
    tuning(
        "Banjo",
        "Open G",
        &[67, 50, 55, 59, 62],
        Some(0),
        Instrument::Banjo,
    ),
    tuning(
        "Banjo",
        "Double C",
        &[67, 48, 55, 60, 62],
        Some(0),
        Instrument::Banjo,
    ),
    tuning(
        "Banjo",
        "Sawmill",
        &[67, 50, 55, 60, 62],
        Some(0),
        Instrument::Banjo,
    ),
    tuning(
        "Banjo",
        "G minor",
        &[67, 50, 55, 58, 62],
        Some(0),
        Instrument::Banjo,
    ),
    // The ukulele's G is the one above its C: listed in the order the strings lie.
    tuning(
        "Ukulele",
        "Standard",
        &[67, 60, 64, 69],
        None,
        Instrument::Ukulele,
    ),
    tuning(
        "Bass",
        "Standard",
        &[28, 33, 38, 43],
        None,
        Instrument::Bass,
    ),
    tuning(
        "5-string bass",
        "Standard",
        &[23, 28, 33, 38, 43],
        None,
        Instrument::Bass,
    ),
    tuning(
        "7-string guitar",
        "Standard",
        &[35, 40, 45, 50, 55, 59, 64],
        None,
        Instrument::SteelGuitar,
    ),
];

/// The strings of the instrument on show, as the window works with them: any number of strings,
/// lowest first, so a banjo's short string (the drone) comes first and is only played open or
/// from the fifth fret up. Indexes like the slice of open notes it stands for.
#[derive(Clone, Debug, PartialEq, Default)]
pub(super) struct Neck {
    /// The open notes (MIDI), lowest string first.
    pub tuning: Vec<i32>,
    /// A banjo's short string: its index in `tuning`.
    pub drone: Option<usize>,
    /// The sound a preview is played in: an instrument's own, or the selected track's when none.
    pub sound: Option<Instrument>,
}

impl std::ops::Deref for Neck {
    type Target = [i32];
    fn deref(&self) -> &[i32] {
        &self.tuning
    }
}

/// The fret where a banjo's short string begins (its open note is played there).
const DRONE_START: u8 = 5;

impl Neck {
    fn new(tuning: &[i32], drone: Option<usize>) -> Self {
        Neck {
            tuning: tuning.to_vec(),
            drone,
            sound: None,
        }
    }

    /// A track's strings, lowest first, when it is a stringed instrument of four to seven strings
    /// (a guitar, bass, ukulele, mandolin or five-string banjo). The score keeps the highest
    /// string first and a banjo's short string last, so this turns it round.
    fn of_track(tr: &Track) -> Option<Neck> {
        let n = tr.strings();
        let banjo = tr.instrument == Instrument::Banjo && n == 5;
        (tr.has_strings() && (4..=7).contains(&n)).then(|| Neck {
            tuning: (0..n).map(|s| tr.tuning[n - 1 - s] as i32).collect(),
            drone: banjo.then_some(0),
            sound: None,
        })
    }

    /// The neck fret where string `s` begins: 0, or the fifth fret for the banjo's short string.
    fn start(&self, s: usize) -> u8 {
        if Some(s) == self.drone {
            DRONE_START
        } else {
            0
        }
    }

    /// The highest fret (as written) string `s` has.
    fn last_fret(&self, s: usize) -> u8 {
        FRETS - self.start(s)
    }
}

/// The tool's state (kept while the window is closed).
#[derive(Default)]
pub struct ChordScales {
    pub open: bool,
    pub mode: Mode,
    /// The magnifier: name chords from notes clicked on the fretboard.
    pub identify: bool,
    pub root: u8,
    /// How the root is spelled, when chosen: the note and its name. Otherwise
    /// the usual name for the scale or chord.
    written: Option<(u8, String)>,
    pub scale: usize,
    /// The arpeggio's chord type.
    pub arp: usize,
    pub chord: usize,
    /// Scales and arpeggios: show only the part of the neck starting at this fret.
    pub pos: Option<u8>,
    pub voicing: usize,
    /// Chords: the CAGED view, the chord in the five places up the neck, in place of the
    /// list of fingerings.
    pub caged: bool,
    /// CAGED: the one shape being looked at (by its letter), or all five.
    pub shape: Option<char>,
    /// 0 note names, 1 intervals, 2 finger numbers (chords).
    pub label: u8,
    /// An entry of TUNINGS, or the current track's tuning after them.
    pub tuning: usize,
    /// The track the window last followed: choosing another track takes the window to its
    /// instrument and tuning, and what is chosen by hand stays until the track changes.
    pub followed: Option<usize>,
    /// Identify: the fret clicked on each string, low string first.
    pub picks: Vec<Option<u8>>,
    /// Showing the matching chords or scales instead of the types.
    pub related: bool,
    pub auto_play: bool,
    /// Show the scale or arpeggio on the main window's fretboard too.
    pub overlay: bool,
    /// The matching list shows scales for the notes in the song, not for the chosen scale.
    from_song: bool,
    /// Bring the chosen rows into view (after jumping to a chord or scale).
    scroll: bool,
}

/// What the window asks the app to do.
enum Act {
    Play(Vec<(f32, u8, u8)>, Neck),
    /// A chord, the frets of its fingering and the tuning it was made for.
    Put {
        name: String,
        frets: Vec<i8>,
        tuning: Option<Vec<i32>>,
    },
}

/// One row of the window's two lists: an instrument and one of its tunings.
struct Choice {
    instrument: String,
    name: String,
    neck: Neck,
}

/// What the window needs to know about the song.
struct Env {
    /// The current track's strings, when it is a stringed instrument of four to seven.
    track_tuning: Option<Neck>,
    /// The current track's instrument, for a guitar's sound.
    track_sound: Option<Instrument>,
    /// The selected track, when a score is showing.
    track: Option<usize>,
    /// A score is open with a beat under the cursor (not a chord chart).
    can_put: bool,
    /// The notes (0 to 11) in the selected bars, or the bar under the cursor, and what to call them.
    song_pcs: Vec<u8>,
    song_label: String,
}

#[derive(Clone, Copy, PartialEq)]
enum MarkKind {
    Root,
    Tone,
    Finger,
    Pick,
    Muted,
    Ring,
    /// A note of one of the CAGED shapes: which of the five (0 to 4, C A G E D), whether it is
    /// the chord's root, and whether another shape is the one being looked at.
    Shape {
        hue: u8,
        root: bool,
        dim: bool,
    },
}

struct Mark {
    /// String, 0 = lowest.
    s: usize,
    fret: u8,
    text: String,
    kind: MarkKind,
}

/// The instrument and tuning a row of the window's lists stands for (for the tests of the app).
#[cfg(test)]
pub(super) fn choice_names(row: usize, app: &super::App) -> (String, String) {
    TUNINGS
        .get(row)
        .map(|t| (t.instrument.to_string(), t.name.to_string()))
        .unwrap_or_else(|| ("Current track".to_string(), app.tr().name.clone()))
}

fn tuning_text(t: &[i32]) -> String {
    t.iter()
        .map(|m| theory::note_name(num::fit::<u8>(m.rem_euclid(12)), false))
        .collect::<Vec<_>>()
        .join("")
}

impl ChordScales {
    /// The scale or arpeggio to show on the main fretboard, when that is switched on.
    pub fn overlay_pattern(&self) -> Option<(u8, Vec<u8>)> {
        if !self.overlay {
            return None;
        }
        match self.mode {
            Mode::Scales => Some((self.root, SCALES[self.scale].iv.to_vec())),
            Mode::Arpeggios => Some((self.root, theory::chord_pattern(self.arp))),
            Mode::Chords => None,
        }
    }

    fn tuning_choices(&self, env: &Env) -> Vec<Choice> {
        // A guitar tuning keeps the sound of a guitar track that is selected (electric, nylon),
        // and is otherwise a steel guitar.
        let guitar = env.track_sound.filter(|i| {
            matches!(
                i,
                Instrument::SteelGuitar
                    | Instrument::NylonGuitar
                    | Instrument::CleanGuitar
                    | Instrument::OverdriveGuitar
                    | Instrument::DistortionGuitar
            )
        });
        let mut v: Vec<Choice> = TUNINGS
            .iter()
            .map(|t| {
                let sound = if t.sound == Instrument::SteelGuitar {
                    guitar.unwrap_or(t.sound)
                } else {
                    t.sound
                };
                Choice {
                    instrument: t.instrument.to_string(),
                    name: t.name.to_string(),
                    neck: Neck {
                        sound: Some(sound),
                        ..Neck::new(t.notes, t.drone)
                    },
                }
            })
            .collect();
        if let Some(t) = &env.track_tuning {
            v.push(Choice {
                instrument: "Current track".into(),
                name: "The track's tuning".into(),
                neck: t.clone(),
            });
        }
        v
    }

    fn tuning_arr(&self, env: &Env) -> Neck {
        let all = self.tuning_choices(env);
        all.get(self.tuning)
            .map(|t| t.neck.clone())
            .unwrap_or_else(|| Neck::new(TUNINGS[0].notes, TUNINGS[0].drone))
    }

    fn pattern(&self) -> Vec<u8> {
        match self.mode {
            Mode::Scales => SCALES[self.scale].iv.to_vec(),
            _ => theory::chord_pattern(if self.mode == Mode::Arpeggios {
                self.arp
            } else {
                self.chord
            }),
        }
    }

    pub(super) fn goto_chord(&mut self, root: u8, kind: usize) {
        self.mode = Mode::Chords;
        self.caged = false;
        self.identify = false;
        self.related = false;
        self.set_root(root);
        self.chord = kind;
        self.voicing = 0;
        self.scroll = true;
    }

    pub(super) fn goto_scale(&mut self, root: u8, scale: usize) {
        self.mode = Mode::Scales;
        self.caged = false;
        self.identify = false;
        self.related = false;
        self.set_root(root);
        self.scale = scale;
        self.pos = None;
        self.scroll = true;
    }

    /// Changes the root, forgetting a spelling chosen for another note.
    fn set_root(&mut self, root: u8) {
        self.root = root;
        self.written = self.written.take().filter(|w| w.0 == root);
    }

    /// Spells the chosen root this way.
    pub(super) fn spell_root(&mut self, name: String) {
        self.written = Some((self.root, name));
    }

    /// The root's name: as chosen, or the usual one for the scale or chord.
    fn root_name(&self) -> String {
        if let Some((pc, name)) = &self.written
            && *pc == self.root
        {
            return name.clone();
        }
        let flats = match self.mode {
            Mode::Scales => theory::flats_for(self.root),
            Mode::Arpeggios => theory::chord_flats(self.root, self.arp),
            Mode::Chords => theory::chord_flats(self.root, self.chord),
        };
        theory::note_name(self.root, flats)
    }

    /// A click in the list of roots. Clicking the chosen one again takes its
    /// other spelling.
    fn click_root(&mut self, pc: u8) {
        if self.root == pc {
            let other = theory::other_name(pc, &self.root_name());
            self.spell_root(other);
        } else {
            self.root = pc;
            self.written = None;
        }
        self.voicing = 0;
    }

    /// A scale on a root, as the lists name it: the chosen root keeps its spelling.
    fn scale_name(&self, root: u8) -> String {
        if root == self.root {
            self.root_name()
        } else {
            theory::note_name(root, theory::flats_for(root))
        }
    }

    fn voicings(&self, neck: &Neck) -> Vec<Vec<i8>> {
        chordshape::voicings_n(
            neck,
            neck.drone,
            self.root as i32,
            CHORDS[self.chord].suffix,
            None,
            17,
        )
    }

    /// The CAGED shapes of the chosen chord.
    fn caged_shapes(&self, neck: &Neck) -> Vec<caged::Shape> {
        caged::shapes(
            neck,
            neck.drone,
            self.root as i32,
            CHORDS[self.chord].suffix,
        )
    }

    /// The fingering that Play and Put on beat use: the chosen fingering, or the chosen CAGED shape.
    fn current_fingering(&self, neck: &Neck) -> Option<Vec<i8>> {
        if self.caged {
            let letter = self.shape?;
            return self
                .caged_shapes(neck)
                .into_iter()
                .find(|s| s.letter == letter && !s.octave)
                .map(|s| s.frets);
        }
        let list = self.voicings(neck);
        list.get(self.voicing.min(list.len().saturating_sub(1)))
            .cloned()
    }

    /// The five shapes on the neck: each note a disc in the shape's colour, the roots ringed. When
    /// one shape is chosen the others dim, and the chosen one also shows its open and muted strings.
    fn caged_marks(&self, tuning: &Neck, shapes: &[caged::Shape]) -> Vec<Mark> {
        let notes = theory::chord_notes(self.chord);
        let pattern: Vec<u8> = notes.iter().map(|n| n.0).collect();
        let names = theory::spell_from(&self.root_name(), self.root, &pattern);
        let mut out = vec![];
        // The dimmed shapes first, so the chosen one is drawn over them.
        for pass_dim in [true, false] {
            for sh in shapes {
                let dim = self.shape.is_some_and(|l| l != sh.letter);
                if dim != pass_dim {
                    continue;
                }
                let hue = num::fit::<u8>(
                    caged::LETTERS
                        .iter()
                        .position(|l| l.0 == sh.letter)
                        .unwrap_or(0),
                );
                let fingers = chordshape::fingers(&sh.frets);
                for s in 0..sh.frets.len() {
                    let f = sh.frets[s];
                    if f < 0 {
                        if !dim && self.shape.is_some() && !sh.octave {
                            out.push(Mark {
                                s,
                                fret: 0,
                                text: "\u{00D7}".into(),
                                kind: MarkKind::Muted,
                            });
                        }
                        continue;
                    }
                    let rel =
                        num::fit::<u8>((tuning[s] + f as i32 - self.root as i32).rem_euclid(12));
                    let k = pattern.iter().position(|&x| x == rel);
                    let text = match (self.label, k) {
                        (2, _) if f > 0 && fingers[s] > 0 => format!("{}", fingers[s]),
                        (1, Some(k)) => notes[k].1.clone(),
                        (_, Some(k)) => names[k].clone(),
                        _ => String::new(),
                    };
                    out.push(Mark {
                        s,
                        fret: f as u8,
                        text,
                        kind: MarkKind::Shape {
                            hue,
                            root: rel == 0,
                            dim,
                        },
                    });
                }
            }
        }
        out
    }

    /// Where the identified notes lie: the lowest note's pitch class and all pitch classes.
    fn picked(&self, tuning: &Neck) -> (u8, Vec<u8>) {
        let notes: Vec<i32> = (0..tuning.len())
            .filter_map(|s| {
                self.picks
                    .get(s)
                    .copied()
                    .flatten()
                    .map(|f| tuning[s] + f as i32)
            })
            .collect();
        let bass = notes
            .iter()
            .copied()
            .min()
            .map(|m| num::fit::<u8>(m.rem_euclid(12)))
            .unwrap_or(0);
        let mut pcs: Vec<u8> = notes
            .iter()
            .map(|m| num::fit::<u8>(m.rem_euclid(12)))
            .collect();
        pcs.sort();
        pcs.dedup();
        (bass, pcs)
    }

    fn found(&self, tuning: &Neck) -> Vec<theory::Found> {
        let (bass, pcs) = self.picked(tuning);
        theory::identify(&pcs, bass)
    }

    /// The notes of the pattern on the neck, all of it or one position.
    fn pattern_marks(&self, tuning: &Neck, window: Option<u8>) -> Vec<Mark> {
        let iv = self.pattern();
        let names = theory::spell_from(&self.root_name(), self.root, &iv);
        let labels: Vec<String> = match self.mode {
            Mode::Scales => theory::scale_intervals(&iv),
            _ => {
                let kind = if self.mode == Mode::Arpeggios {
                    self.arp
                } else {
                    self.chord
                };
                theory::chord_notes(kind).into_iter().map(|n| n.1).collect()
            }
        };
        let mut out = vec![];
        for (s, open) in tuning.iter().enumerate() {
            for f in 0..=tuning.last_fret(s) {
                let rel = num::fit::<u8>((open + f as i32 - self.root as i32).rem_euclid(12));
                let Some(k) = iv.iter().position(|&x| x == rel) else {
                    continue;
                };
                // Where the note lies on the neck (a banjo's short string begins at the fifth fret).
                let at = f + tuning.start(s);
                if let Some(w) = window
                    && !(at >= w && at < w + theory::POSITION_SPAN)
                {
                    continue;
                }
                let text = if self.label == 1 {
                    labels[k].clone()
                } else {
                    names[k].clone()
                };
                out.push(Mark {
                    s,
                    fret: f,
                    text,
                    kind: if rel == 0 {
                        MarkKind::Root
                    } else {
                        MarkKind::Tone
                    },
                });
            }
        }
        out
    }

    /// The starts of the parts of the neck that hold notes of the pattern.
    fn positions(&self, tuning: &Neck) -> Vec<u8> {
        theory::POSITIONS
            .iter()
            .copied()
            .filter(|&p| !self.pattern_marks(tuning, Some(p)).is_empty())
            .collect()
    }

    /// A fingering as marks: finger numbers, muted strings and open strings.
    fn chord_marks(&self, frets: &[i8]) -> Vec<Mark> {
        let fingers = chordshape::fingers(frets);
        let mut out = vec![];
        for s in 0..frets.len() {
            let f = frets[s];
            if f < 0 {
                out.push(Mark {
                    s,
                    fret: 0,
                    text: "\u{00D7}".into(),
                    kind: MarkKind::Muted,
                });
                continue;
            }
            if f == 0 {
                out.push(Mark {
                    s,
                    fret: 0,
                    text: String::new(),
                    kind: MarkKind::Ring,
                });
                continue;
            }
            out.push(Mark {
                s,
                fret: f as u8,
                text: format!("{}", fingers[s]),
                kind: MarkKind::Finger,
            });
        }
        out
    }
}

/// Marks for a chord fingering, labelled as chosen: finger numbers, note names or intervals.
fn voicing_marks(cs: &ChordScales, tuning: &Neck, frets: &[i8]) -> Vec<Mark> {
    let mut marks = cs.chord_marks(frets);
    if cs.label == 2 {
        return marks;
    }
    let notes = theory::chord_notes(cs.chord);
    let pattern: Vec<u8> = notes.iter().map(|n| n.0).collect();
    let names = theory::spell_from(&cs.root_name(), cs.root, &pattern);
    for m in &mut marks {
        if m.kind != MarkKind::Finger {
            continue;
        }
        let rel = num::fit::<u8>((tuning[m.s] + m.fret as i32 - cs.root as i32).rem_euclid(12));
        if let Some(k) = pattern.iter().position(|&x| x == rel) {
            m.text = if cs.label == 1 {
                notes[k].1.clone()
            } else {
                names[k].clone()
            };
            m.kind = if rel == 0 {
                MarkKind::Root
            } else {
                MarkKind::Tone
            };
        }
    }
    marks
}

// ----- drawing

/// The x of fret `f`'s wire: frets get closer together up the neck, as on a guitar.
fn fret_x(nut: f32, right: f32, f: u8) -> f32 {
    let total = 1.0 - 2f32.powf(-(FRETS as f32) / 12.0);
    nut + (right - nut) * (1.0 - 2f32.powf(-(f as f32) / 12.0)) / total
}

/// The fret (as written) at horizontal position `x` on a string that begins at neck fret `start`:
/// 0 left of the nut or, on a banjo's short string, anywhere before its fifth fret (those frets
/// aren't there, so that is its open note). None past the end of the neck.
fn fret_at(x: f32, nut: f32, right: f32, start: u8) -> Option<u8> {
    let neck_fret = if x < nut {
        0
    } else {
        (1..=FRETS).find(|&f| x < fret_x(nut, right, f))?
    };
    Some(neck_fret.saturating_sub(start))
}

/// Draws the fretboard (strings low to high from the bottom up) and returns the
/// string and fret under a click, when `clickable`.
fn fretboard(
    ui: &mut Ui,
    marks: &[Mark],
    clickable: bool,
    name: &str,
    tuning: &Neck,
) -> Option<(usize, u8)> {
    let n = tuning.len().max(2);
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(
        Vec2::new(w, 216.0),
        if clickable {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let p = ui.painter_at(r);
    p.rect_filled(r, 4.0, Color32::from_rgb(22, 23, 27));
    let nut = r.left() + 64.0;
    let right = r.right() - 10.0;
    let (top, bottom) = (r.top() + 22.0, r.top() + 146.0);
    let sy = |s: usize| top + (n - 1 - s) as f32 * (bottom - top) / (n - 1) as f32;
    // The wood, the nut and the frets.
    let board = Rect::from_min_max(Pos2::new(nut, top - 14.0), Pos2::new(right, bottom + 14.0));
    p.rect_filled(board, 2.0, Color32::from_rgb(66, 38, 24));
    p.rect_filled(
        Rect::from_min_max(Pos2::new(nut, top - 14.0), Pos2::new(right, top - 4.0)),
        0.0,
        Color32::from_rgb(76, 45, 29),
    );
    for f in 1..=FRETS {
        let x = fret_x(nut, right, f);
        p.line_segment(
            [Pos2::new(x, top - 14.0), Pos2::new(x, bottom + 14.0)],
            Stroke::new(2.2, Color32::from_rgb(168, 168, 174)),
        );
    }
    p.rect_filled(
        Rect::from_min_max(
            Pos2::new(nut - 5.0, top - 14.0),
            Pos2::new(nut, bottom + 14.0),
        ),
        0.0,
        Color32::from_rgb(232, 226, 200),
    );
    // Position markers and fret numbers.
    let mid = |f: u8| (fret_x(nut, right, f - 1) + fret_x(nut, right, f)) * 0.5;
    for f in [3u8, 5, 7, 9, 12, 15, 17, 19, 21] {
        let ys: Vec<f32> = if f == 12 {
            vec![top + (bottom - top) * 0.3, top + (bottom - top) * 0.7]
        } else {
            vec![(top + bottom) * 0.5]
        };
        for y in ys {
            p.circle_filled(
                Pos2::new(mid(f), y),
                5.0,
                Color32::from_rgba_unmultiplied(214, 204, 170, 70),
            );
        }
        p.text(
            Pos2::new(mid(f), bottom + 26.0),
            Align2::CENTER_CENTER,
            format!("{f}"),
            FontId::proportional(11.0),
            Color32::from_gray(150),
        );
    }
    // The strings, the wound ones thicker.
    for s in 0..tuning.len() {
        // A guitar's three low strings are wound; a mandolin's and a banjo's are plain steel.
        let guitar = tuning.len() == 6;
        let col = if guitar && s < 3 {
            Color32::from_rgb(196, 160, 100)
        } else {
            Color32::from_rgb(220, 220, 226)
        };
        let width = if guitar {
            [2.8, 2.3, 1.9, 1.5, 1.2, 1.0][s]
        } else {
            1.4
        };
        // A banjo's short string begins at the fifth fret.
        let begin = match tuning.start(s) {
            0 => r.left() + 28.0,
            st => fret_x(nut, right, st) - 6.0,
        };
        p.line_segment(
            [Pos2::new(begin, sy(s)), Pos2::new(right, sy(s))],
            Stroke::new(width, col),
        );
        let label_at = if tuning.start(s) == 0 {
            r.left() + 13.0
        } else {
            begin - 36.0
        };
        p.text(
            Pos2::new(label_at, sy(s)),
            Align2::CENTER_CENTER,
            theory::note_name(num::fit::<u8>(tuning[s].rem_euclid(12)), false),
            FontId::proportional(11.5),
            Color32::from_gray(140),
        );
    }
    // Where a note sits: its string and the fret as written (a banjo's short string is that many
    // frets above its fifth).
    let cx = |s: usize, f: u8| match tuning.start(s) {
        0 if f == 0 => nut - 22.0,
        0 => mid(f),
        st if f == 0 => fret_x(nut, right, st) - 20.0,
        st => mid(st + f),
    };
    // What the pointer points at (to click in identify mode).
    let cell = resp.hover_pos().and_then(|pos| {
        let s = (0..tuning.len()).min_by(|&a, &b| {
            (sy(a) - pos.y)
                .abs()
                .partial_cmp(&(sy(b) - pos.y).abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })?;
        if (sy(s) - pos.y).abs() > 16.0 || pos.x < r.left() + 30.0 || pos.x > right {
            return None;
        }
        Some((s, fret_at(pos.x, nut, right, tuning.start(s))?))
    });
    if clickable && let Some((s, f)) = cell {
        p.circle_filled(
            Pos2::new(cx(s, f), sy(s)),
            11.0,
            Color32::from_white_alpha(40),
        );
    }
    // The marks: roots blue, the other notes dark, fingers red.
    for m in marks {
        let c = Pos2::new(cx(m.s, m.fret), sy(m.s));
        match m.kind {
            MarkKind::Muted => {
                p.text(
                    c,
                    Align2::CENTER_CENTER,
                    &m.text,
                    FontId::new(18.0, FontFamily::Name("bold".into())),
                    Color32::from_gray(225),
                );
            }
            MarkKind::Ring => {
                p.circle_stroke(c, 7.0, Stroke::new(1.8, Color32::from_gray(235)));
            }
            MarkKind::Shape { hue, root, dim } => {
                let [r, g, b, _] = SHAPE_COLORS[hue as usize % 5].to_array();
                let fade = if dim { 0.28 } else { 1.0 };
                let a = |v: u8| num::whole::<u8>(v as f32 * fade);
                p.circle_filled(c, 12.0, Color32::from_rgba_unmultiplied(r, g, b, a(255)));
                if root {
                    p.circle_stroke(
                        c,
                        12.0,
                        Stroke::new(2.6, Color32::from_rgba_unmultiplied(255, 255, 255, a(255))),
                    );
                } else {
                    p.circle_stroke(
                        c,
                        12.0,
                        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, a(90))),
                    );
                }
                let size = if m.text.chars().count() > 2 {
                    9.5
                } else {
                    12.5
                };
                p.text(
                    c,
                    Align2::CENTER_CENTER,
                    &m.text,
                    FontId::new(size, FontFamily::Name("bold".into())),
                    Color32::from_rgba_unmultiplied(255, 255, 255, a(255)),
                );
            }
            _ => {
                let fill = match m.kind {
                    MarkKind::Root => Color32::from_rgb(70, 130, 205),
                    MarkKind::Finger => Color32::from_rgb(200, 40, 40),
                    MarkKind::Pick => Color32::from_rgb(232, 142, 30),
                    _ => Color32::from_rgb(24, 24, 28),
                };
                p.circle_filled(c, 12.0, fill);
                p.circle_stroke(c, 12.0, Stroke::new(1.0, Color32::from_white_alpha(90)));
                let size = if m.text.chars().count() > 2 {
                    9.5
                } else {
                    12.5
                };
                p.text(
                    c,
                    Align2::CENTER_CENTER,
                    &m.text,
                    FontId::new(size, FontFamily::Name("bold".into())),
                    Color32::WHITE,
                );
            }
        }
    }
    if !name.is_empty() {
        p.text(
            Pos2::new(r.right() - 12.0, r.bottom() - 6.0),
            Align2::RIGHT_BOTTOM,
            name,
            FontId::new(17.0, FontFamily::Name("bold".into())),
            Color32::from_gray(225),
        );
    }
    if clickable && resp.clicked() {
        cell
    } else {
        None
    }
}

/// A small chord diagram of a fingering, for the list of fingerings.
fn mini_diagram(p: &egui::Painter, area: Rect, frets: &[i8], col: Color32) {
    let n = frets.len().max(2);
    let lo = chordshape::lowest_fret(frets);
    let hi = frets.iter().copied().max().unwrap_or(0);
    let base = if hi <= 4 { 1 } else { lo.max(1) };
    let (gx, gy) = (area.left() + 6.0, area.top() + 11.0);
    // The grid is 35 wide whatever the number of strings.
    let (dx, dy) = (35.0 / (n - 1) as f32, 6.5);
    let st = Stroke::new(0.8, col);
    for s in 0..n {
        p.line_segment(
            [
                Pos2::new(gx + s as f32 * dx, gy),
                Pos2::new(gx + s as f32 * dx, gy + 4.0 * dy),
            ],
            st,
        );
    }
    for f in 0..=4 {
        let w = if f == 0 && base == 1 {
            Stroke::new(2.0, col)
        } else {
            st
        };
        p.line_segment(
            [
                Pos2::new(gx, gy + f as f32 * dy),
                Pos2::new(gx + 35.0, gy + f as f32 * dy),
            ],
            w,
        );
    }
    for (s, &f) in frets.iter().enumerate() {
        let x = gx + s as f32 * dx;
        match f {
            -1 => {
                p.text(
                    Pos2::new(x, gy - 5.0),
                    Align2::CENTER_CENTER,
                    "\u{00D7}",
                    FontId::proportional(9.0),
                    col,
                );
            }
            0 => {
                p.circle_stroke(Pos2::new(x, gy - 5.0), 2.2, st);
            }
            f => {
                let row = f - base;
                if (0..4).contains(&row) {
                    p.circle_filled(Pos2::new(x, gy + (row as f32 + 0.5) * dy), 2.7, col);
                }
            }
        }
    }
    if base > 1 {
        p.text(
            Pos2::new(gx + 35.0 + 5.0, gy + dy * 0.5),
            Align2::LEFT_CENTER,
            format!("{base}"),
            FontId::proportional(9.0),
            col,
        );
    }
}

fn header_row(ui: &mut Ui, w: f32, text: &str) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 20.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, HEAD_BG);
    ui.painter().text(
        Pos2::new(r.left() + 8.0, r.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::new(12.0, FontFamily::Name("bold".into())),
        Color32::from_gray(170),
    );
}

/// A row of a list: highlighted when chosen.
fn list_row(
    ui: &mut Ui,
    w: f32,
    h: f32,
    on: bool,
    scroll: bool,
    text: &str,
) -> (egui::Response, Rect) {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let bg = if on {
        BLUE
    } else if resp.hovered() {
        ROW_HOVER
    } else {
        ROW_BG
    };
    ui.painter()
        .rect_filled(r.shrink2(Vec2::new(0.0, 0.5)), 0.0, bg);
    ui.painter().text(
        Pos2::new(r.left() + 10.0, r.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(15.0),
        Color32::WHITE,
    );
    if on && scroll {
        resp.scroll_to_me(Some(Align::Center));
    }
    (resp, r)
}

/// A button in the column at the right.
fn side_button(
    ui: &mut Ui,
    w: f32,
    text: &str,
    glyph: &str,
    on: Option<bool>,
    enabled: bool,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(
        Vec2::new(w, 34.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    // Shades that stand out from the window behind (`window_fill` in `setup_style`).
    let bg = if !enabled {
        Color32::from_rgb(52, 56, 64)
    } else if on == Some(true) {
        BLUE
    } else if resp.is_pointer_button_down_on() {
        Color32::from_rgb(104, 111, 128)
    } else if resp.hovered() {
        Color32::from_rgb(92, 98, 114)
    } else {
        Color32::from_rgb(74, 79, 93)
    };
    ui.painter().rect_filled(r, 6.0, bg);
    let ink = if enabled {
        Color32::from_gray(238)
    } else {
        Color32::from_gray(110)
    };
    ui.painter().text(
        Pos2::new(r.left() + 12.0, r.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(14.0),
        ink,
    );
    if let Some(v) = on {
        // A little switch.
        let sw = Rect::from_center_size(
            Pos2::new(r.right() - 24.0, r.center().y),
            Vec2::new(32.0, 16.0),
        );
        ui.painter().rect_filled(
            sw,
            8.0,
            if v {
                Color32::WHITE
            } else {
                Color32::from_gray(30)
            },
        );
        let x = if v { sw.right() - 8.0 } else { sw.left() + 8.0 };
        ui.painter().circle_filled(
            Pos2::new(x, sw.center().y),
            6.0,
            if v { BLUE } else { Color32::from_gray(120) },
        );
    } else if !glyph.is_empty() {
        ui.painter().text(
            Pos2::new(r.right() - 14.0, r.center().y),
            Align2::CENTER_CENTER,
            glyph,
            FontId::proportional(15.0),
            ink,
        );
    }
    resp
}

// ----- the window

impl ChordScales {
    fn ui(&mut self, ui: &mut Ui, env: &Env, act: &mut Option<Act>) {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
        let tunings = self.tuning_choices(env);
        // A new track on the score takes the window to its instrument and tuning.
        if env.track.is_some() && self.followed != env.track {
            self.followed = env.track;
            if let Some(t) = &env.track_tuning {
                let own = tunings.iter().position(|c| {
                    c.neck.tuning == t.tuning
                        && c.neck.drone == t.drone
                        && c.instrument != "Current track"
                });
                self.tuning = own.unwrap_or(tunings.len() - 1);
                self.voicing = 0;
                self.picks.clear();
            }
        }
        if self.tuning >= tunings.len() {
            self.tuning = 0;
        }
        let tuning = self.tuning_arr(env);
        self.picks.resize(tuning.len(), None);
        // ---- tabs, tuning
        ui.horizontal(|ui| {
            for (m, caged, name) in [
                (Mode::Scales, false, "Scales"),
                (Mode::Arpeggios, false, "Arpeggios"),
                (Mode::Chords, false, "Chords"),
                (Mode::Chords, true, "CAGED"),
            ] {
                let on = self.mode == m && self.caged == caged;
                let (r, resp) = ui.allocate_exact_size(Vec2::new(102.0, 30.0), Sense::click());
                ui.painter().rect_filled(
                    r,
                    5.0,
                    if on {
                        BLUE
                    } else if resp.hovered() {
                        ROW_HOVER
                    } else {
                        Color32::from_rgb(52, 56, 66)
                    },
                );
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    name,
                    FontId::new(14.0, FontFamily::Name("bold".into())),
                    if on {
                        Color32::WHITE
                    } else {
                        Color32::from_gray(200)
                    },
                );
                if resp.clicked() {
                    self.mode = m;
                    self.caged = caged;
                    self.shape = None;
                    self.related = false;
                    self.pos = None;
                    self.voicing = 0;
                    self.scroll = true;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let now = tunings.get(self.tuning);
                let mine = now.map(|c| c.instrument.clone()).unwrap_or_default();
                // The tuning: those of the instrument on show; one that has only one is shown, not offered.
                let of_mine: Vec<usize> = (0..tunings.len())
                    .filter(|&k| tunings[k].instrument == mine)
                    .collect();
                let cur = now
                    .map(|c| format!("{}  {}", c.name, tuning_text(&c.neck)))
                    .unwrap_or_default();
                ui.add_enabled_ui(of_mine.len() > 1, |ui| {
                    egui::ComboBox::from_id_salt("cs-tuning")
                        .selected_text(cur)
                        .width(190.0)
                        .show_ui(ui, |ui| {
                            for &k in &of_mine {
                                if ui
                                    .selectable_label(
                                        self.tuning == k,
                                        format!(
                                            "{}  {}",
                                            tunings[k].name,
                                            tuning_text(&tunings[k].neck)
                                        ),
                                    )
                                    .clicked()
                                {
                                    self.tuning = k;
                                    self.voicing = 0;
                                    self.picks.clear();
                                }
                            }
                        });
                });
                ui.label(RichText::new("Tuning").color(Color32::from_gray(160)));
                // The instrument: each one once, in the order the list has them; choosing one takes its usual tuning.
                let mut names: Vec<&str> = vec![];
                for c in &tunings {
                    if !names.contains(&c.instrument.as_str()) {
                        names.push(&c.instrument);
                    }
                }
                let cur = format!("{} ({} strings)", mine, tuning.len());
                egui::ComboBox::from_id_salt("cs-instrument")
                    .selected_text(cur)
                    .width(150.0)
                    .show_ui(ui, |ui| {
                        for name in names {
                            if ui.selectable_label(mine == name, name).clicked() && mine != name {
                                self.tuning = tunings
                                    .iter()
                                    .position(|c| c.instrument == name)
                                    .unwrap_or(0);
                                self.voicing = 0;
                                self.picks.clear();
                            }
                        }
                    });
                ui.label(RichText::new("Instrument").color(Color32::from_gray(160)));
            });
        });
        // ---- browse or identify
        ui.horizontal(|ui| {
            for (id, name, tip) in [(false, "\u{2630} Browse", "Choose a root and a type from the lists"), (true, "\u{1F50D} Identify", "Click notes on the fretboard to name the chord and find scales that hold them")] {
                let on = self.identify == id;
                let (r, resp) = ui.allocate_exact_size(Vec2::new(100.0, 24.0), Sense::click());
                ui.painter().rect_filled(r, 5.0, if on { Color32::from_rgb(86, 92, 108) } else if resp.hovered() { ROW_HOVER } else { Color32::from_rgb(46, 49, 57) });
                ui.painter().text(r.center(), Align2::CENTER_CENTER, name, FontId::proportional(13.0), if on { Color32::WHITE } else { Color32::from_gray(180) });
                if resp.on_hover_text(tip).clicked() {
                    self.identify = id;
                    self.related = false;
                }
            }
            if self.identify {
                ui.label(RichText::new("Click the fretboard: one note on each string you play (click it again to take it off).").size(12.0).color(Color32::from_gray(160)));
            }
        });
        // ---- the fretboard and what it shows
        let (marks, name, clickable) = if self.identify {
            let marks: Vec<Mark> = (0..tuning.len())
                .map(|s| match self.picks[s] {
                    Some(f) => {
                        let pc = num::fit::<u8>((tuning[s] + f as i32).rem_euclid(12));
                        Mark {
                            s,
                            fret: f,
                            text: theory::note_name(pc, false),
                            kind: MarkKind::Pick,
                        }
                    }
                    None => Mark {
                        s,
                        fret: 0,
                        text: "\u{00D7}".into(),
                        kind: MarkKind::Muted,
                    },
                })
                .filter(|m| !(m.kind == MarkKind::Muted && self.picks.iter().all(|p| p.is_none())))
                .collect();
            let name = self
                .found(&tuning)
                .first()
                .map(|f| theory::chord_display(f.root, f.kind, Some(f.bass)))
                .unwrap_or_default();
            (marks, name, true)
        } else if self.mode == Mode::Chords && self.caged {
            let shapes = self.caged_shapes(&tuning);
            let name = format!(
                "{} \u{00B7} CAGED",
                theory::chord_display_as(&self.root_name(), self.chord)
            );
            (self.caged_marks(&tuning, &shapes), name, false)
        } else if self.mode == Mode::Chords {
            let list = self.voicings(&tuning);
            let v = self.voicing.min(list.len().saturating_sub(1));
            let marks = list
                .get(v)
                .map(|f| voicing_marks(self, &tuning, f))
                .unwrap_or_default();
            (
                marks,
                theory::chord_display_as(&self.root_name(), self.chord),
                false,
            )
        } else {
            let name = if self.mode == Mode::Scales {
                format!("{} {}", self.root_name(), SCALES[self.scale].name)
            } else {
                format!("{} {} arpeggio", self.root_name(), CHORDS[self.arp].label)
            };
            (self.pattern_marks(&tuning, self.pos), name, false)
        };
        if let Some((s, f)) = fretboard(ui, &marks, clickable && self.identify, &name, &tuning) {
            // One note on a string; clicking it again takes it off.
            self.picks[s] = if self.picks[s] == Some(f) {
                None
            } else {
                Some(f)
            };
            if self.auto_play {
                *act = Some(Act::Play(self.pick_notes(), tuning.clone()));
            }
        }
        ui.add_space(2.0);
        if self.identify {
            self.identify_panel(ui, &tuning, act);
        } else {
            self.browse_panel(ui, env, &tuning, act);
        }
        self.scroll = false;
    }

    fn pick_notes(&self) -> Vec<(f32, u8, u8)> {
        let n = self.picks.len();
        (0..n)
            .filter_map(|s| self.picks[s].map(|f| (s, f)))
            .enumerate()
            .map(|(i, (s, f))| (i as f32 * 0.045, num::fit::<u8>(n - 1 - s), f))
            .collect()
    }

    fn browse_panel(&mut self, ui: &mut Ui, env: &Env, tuning: &Neck, act: &mut Option<Act>) {
        let h = 252.0;
        let avail = ui.available_width();
        let (w_root, w_side, w_third) = (150.0, 196.0, 176.0);
        let w_type = (avail - w_root - w_side - w_third - 3.0 * ui.spacing().item_spacing.x - 6.0)
            .max(200.0);
        let scroll = self.scroll;
        ui.horizontal_top(|ui| {
            // ---- roots
            ui.allocate_ui_with_layout(Vec2::new(w_root, h), Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                egui::ScrollArea::vertical()
                    .id_salt("cs-roots")
                    .max_height(h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for pc in 0..12u8 {
                            let (resp, _) = list_row(
                                ui,
                                w_root - 8.0,
                                30.0,
                                self.root == pc,
                                scroll,
                                &theory::root_label(pc),
                            );
                            let resp =
                                if theory::ROOTS[pc as usize].0 == theory::ROOTS[pc as usize].1 {
                                    resp
                                } else {
                                    resp.on_hover_text(
                                        "Click the chosen note again for its other spelling",
                                    )
                                };
                            if resp.clicked() {
                                self.click_root(pc);
                            }
                        }
                    });
            });
            // ---- types, or the matching chords or scales
            ui.allocate_ui_with_layout(Vec2::new(w_type, h), Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if self.related {
                    self.related_list(ui, env, w_type, h);
                } else {
                    self.type_list(ui, w_type, h, scroll);
                }
            });
            // ---- positions or fingerings
            ui.allocate_ui_with_layout(Vec2::new(w_third, h), Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if self.mode == Mode::Chords && self.caged {
                    self.caged_list(ui, w_third, h, tuning, act);
                } else if self.mode == Mode::Chords {
                    self.voicing_list(ui, w_third, h, tuning, scroll, act);
                } else {
                    self.position_list(ui, w_third, h, tuning, scroll);
                }
            });
            // ---- buttons
            ui.allocate_ui_with_layout(Vec2::new(w_side, h), Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                self.buttons(ui, w_side, env, tuning, act);
            });
        });
    }

    fn type_list(&mut self, ui: &mut Ui, w: f32, h: f32, scroll: bool) {
        egui::ScrollArea::vertical()
            .id_salt(("cs-types", self.mode as u8))
            .max_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let w = w - 8.0;
                if self.mode == Mode::Scales {
                    let mut group = "";
                    for (k, s) in SCALES.iter().enumerate() {
                        if s.group != group {
                            group = s.group;
                            header_row(ui, w, group);
                        }
                        let (resp, _) = list_row(ui, w, 30.0, self.scale == k, scroll, s.name);
                        if resp.clicked() {
                            self.scale = k;
                            self.pos = None;
                        }
                    }
                } else {
                    let mut group = "";
                    for (k, c) in CHORDS.iter().enumerate() {
                        if c.group != group {
                            group = c.group;
                            header_row(ui, w, group);
                        }
                        let cur = if self.mode == Mode::Chords {
                            self.chord
                        } else {
                            self.arp
                        };
                        let (resp, _) = list_row(ui, w, 30.0, cur == k, scroll, c.label);
                        if resp.clicked() {
                            if self.mode == Mode::Chords {
                                self.chord = k;
                                self.voicing = 0;
                            } else {
                                self.arp = k;
                                self.pos = None;
                            }
                        }
                    }
                }
            });
    }

    /// The chords on a scale, or the scales that fit a chord or arpeggio.
    fn related_list(&mut self, ui: &mut Ui, env: &Env, w: f32, h: f32) {
        let w = w - 8.0;
        // A chord or scale clicked: whether a chord, its root, its type, and the root's name here.
        let mut jump: Option<(bool, u8, usize, String)> = None;
        if self.from_song {
            header_row(
                ui,
                w,
                &format!("Scales that fit the notes in the {}", env.song_label),
            );
            if list_row(ui, w, 26.0, false, false, "\u{25C0} Back")
                .0
                .clicked()
            {
                self.related = false;
                self.from_song = false;
            }
            egui::ScrollArea::vertical()
                .id_salt("cs-related")
                .max_height(h - 46.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if env.song_pcs.is_empty() {
                        ui.label(
                            RichText::new("There are no notes there yet.")
                                .color(Color32::from_gray(160)),
                        );
                    }
                    for (root, scale) in theory::scales_containing(
                        &env.song_pcs,
                        env.song_pcs.first().copied().unwrap_or(0),
                    )
                    .into_iter()
                    .take(80)
                    {
                        let name = self.scale_name(root);
                        let text = format!("{name} {}", SCALES[scale].name);
                        if list_row(ui, w, 28.0, false, false, &text).0.clicked() {
                            jump = Some((false, root, scale, name));
                        }
                    }
                });
        } else if self.mode == Mode::Scales {
            header_row(ui, w, "Matching Chords \u{2013} click one to see it");
            if list_row(ui, w, 26.0, false, false, "\u{25C0} Back to the scales")
                .0
                .clicked()
            {
                self.related = false;
            }
            egui::ScrollArea::vertical()
                .id_salt("cs-related")
                .max_height(h - 46.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // The chords' roots are the scale's notes, so spelled as it spells them.
                    let names =
                        theory::spell_from(&self.root_name(), self.root, SCALES[self.scale].iv);
                    for (root, kind, degree) in theory::chords_for_scale(self.root, self.scale) {
                        let name = &names[degree - 1];
                        let text = format!(
                            "{:<5}{}",
                            crate::score::roman(num::fit::<u8>(degree)),
                            theory::chord_display_as(name, kind)
                        );
                        if list_row(ui, w, 28.0, false, false, &text).0.clicked() {
                            jump = Some((true, root, kind, name.clone()));
                        }
                    }
                });
        } else {
            let kind = if self.mode == Mode::Arpeggios {
                self.arp
            } else {
                self.chord
            };
            header_row(ui, w, "Matching Scales \u{2013} click one to see it");
            if list_row(ui, w, 26.0, false, false, "\u{25C0} Back")
                .0
                .clicked()
            {
                self.related = false;
            }
            egui::ScrollArea::vertical()
                .id_salt("cs-related")
                .max_height(h - 46.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (root, scale) in theory::scales_for_chord(self.root, kind) {
                        let name = self.scale_name(root);
                        let text = format!("{name} {}", SCALES[scale].name);
                        if list_row(ui, w, 28.0, false, false, &text).0.clicked() {
                            jump = Some((false, root, scale, name));
                        }
                    }
                });
        }
        if let Some((chord, root, k, name)) = jump {
            if chord {
                self.goto_chord(root, k);
            } else {
                self.goto_scale(root, k);
            }
            self.spell_root(name);
        }
    }

    fn position_list(&mut self, ui: &mut Ui, w: f32, h: f32, tuning: &Neck, scroll: bool) {
        header_row(ui, w - 8.0, "Position");
        let positions = self.positions(tuning);
        egui::ScrollArea::vertical()
            .id_salt("cs-pos")
            .max_height(h - 20.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if list_row(ui, w - 8.0, 30.0, self.pos.is_none(), scroll, "All")
                    .0
                    .clicked()
                {
                    self.pos = None;
                }
                for p in positions {
                    if list_row(
                        ui,
                        w - 8.0,
                        30.0,
                        self.pos == Some(p),
                        scroll,
                        &theory::position_name(p),
                    )
                    .0
                    .clicked()
                    {
                        self.pos = Some(p);
                    }
                }
            });
    }

    /// The five shapes, each with a small diagram, for choosing one.
    fn caged_list(&mut self, ui: &mut Ui, w: f32, h: f32, tuning: &Neck, act: &mut Option<Act>) {
        header_row(ui, w - 8.0, "CAGED shapes");
        let shapes = self.caged_shapes(tuning);
        let base: Vec<&caged::Shape> = shapes.iter().filter(|s| !s.octave).collect();
        if base.is_empty() {
            ui.label(
                RichText::new("No playable shapes found for this chord.")
                    .color(Color32::from_gray(160)),
            );
            return;
        }
        if caged::offset(tuning, tuning.drone).is_none() {
            ui.label(
                RichText::new("This tuning's own open chords, moved up the neck.")
                    .size(12.0)
                    .color(Color32::from_gray(170)),
            );
        }
        egui::ScrollArea::vertical()
            .id_salt("cs-caged")
            .max_height(h - 20.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if list_row(ui, w - 8.0, 30.0, self.shape.is_none(), false, "All")
                    .0
                    .clicked()
                {
                    self.shape = None;
                }
                for sh in base {
                    let hue = caged::LETTERS
                        .iter()
                        .position(|l| l.0 == sh.letter)
                        .unwrap_or(0);
                    let place = if sh.frets.contains(&0) {
                        "Open".to_string()
                    } else {
                        format!("Fret {}", sh.lowest())
                    };
                    let on = self.shape == Some(sh.letter);
                    let (resp, r) = list_row(ui, w - 8.0, 46.0, on, false, "");
                    let p = ui.painter();
                    p.circle_filled(
                        Pos2::new(r.left() + 16.0, r.center().y),
                        7.0,
                        SHAPE_COLORS[hue],
                    );
                    p.text(
                        Pos2::new(r.left() + 32.0, r.center().y - 8.0),
                        Align2::LEFT_CENTER,
                        format!("{} shape", sh.letter),
                        FontId::proportional(15.0),
                        Color32::WHITE,
                    );
                    p.text(
                        Pos2::new(r.left() + 32.0, r.center().y + 10.0),
                        Align2::LEFT_CENTER,
                        place,
                        FontId::proportional(12.5),
                        Color32::from_gray(200),
                    );
                    mini_diagram(
                        &ui.painter().clone(),
                        Rect::from_min_size(
                            Pos2::new(r.right() - 66.0, r.top() + 5.0),
                            Vec2::new(60.0, 40.0),
                        ),
                        &sh.frets,
                        Color32::from_gray(235),
                    );
                    if resp.clicked() {
                        self.shape = Some(sh.letter);
                        if self.auto_play {
                            *act = Some(Act::Play(chord_notes_to_play(&sh.frets), tuning.clone()));
                        }
                    }
                }
            });
    }

    fn voicing_list(
        &mut self,
        ui: &mut Ui,
        w: f32,
        h: f32,
        tuning: &Neck,
        scroll: bool,
        act: &mut Option<Act>,
    ) {
        header_row(ui, w - 8.0, "Fingerings");
        let list = self.voicings(tuning);
        if list.is_empty() {
            ui.label(RichText::new("No playable fingering found.").color(Color32::from_gray(160)));
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt("cs-voicings")
            .max_height(h - 20.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (k, f) in list.iter().enumerate() {
                    let lo = chordshape::lowest_fret(f);
                    let name = if lo <= 3 && f.contains(&0) || lo == 0 {
                        "Open".to_string()
                    } else {
                        crate::score::roman(lo as u8).to_string()
                    };
                    let on = self.voicing == k;
                    let (resp, r) = list_row(ui, w - 8.0, 46.0, on, scroll, &name);
                    mini_diagram(
                        &ui.painter().clone(),
                        Rect::from_min_size(
                            Pos2::new(r.right() - 66.0, r.top() + 5.0),
                            Vec2::new(60.0, 40.0),
                        ),
                        f,
                        Color32::from_gray(235),
                    );
                    if resp.clicked() {
                        self.voicing = k;
                        if self.auto_play {
                            *act = Some(Act::Play(chord_notes_to_play(f), tuning.clone()));
                        }
                    }
                }
            });
    }

    fn buttons(&mut self, ui: &mut Ui, w: f32, env: &Env, tuning: &Neck, act: &mut Option<Act>) {
        match self.mode {
            Mode::Chords => {
                let label = ["Notes", "Intervals", "Fingers"][self.label.min(2) as usize];
                // Chords can show fingers; scales and arpeggios only notes or intervals.
                if side_button(ui, w, label, "\u{21BB}", None, true).clicked() {
                    self.label = (self.label + 1) % 3;
                }
                if side_button(ui, w, "Matching Scales", "\u{27A6}", None, true).clicked() {
                    self.related = !self.related;
                }
                let cur = self.current_fingering(tuning);
                if side_button(ui, w, "\u{25B6} Play", "", None, cur.is_some()).clicked()
                    && let Some(f) = &cur
                {
                    *act = Some(Act::Play(chord_notes_to_play(f), tuning.clone()));
                }
                let mut auto = self.auto_play;
                if side_button(ui, w, "Auto-strum", "", Some(auto), true).clicked() {
                    auto = !auto;
                    self.auto_play = auto;
                }
                let name = theory::chord_name_as(&self.root_name(), self.chord);
                if let Some(f) = cur
                    && env.can_put
                    && side_button(ui, w, "Put on beat", "", None, true).on_hover_text("Name the beat under the cursor and show its diagram (an empty beat gets the notes too)").clicked()
                {
                    *act = Some(Act::Put { name, frets: f, tuning: Some(tuning.tuning.clone()) });
                }
            }
            m => {
                let label = ["Notes", "Intervals"][(self.label % 2) as usize];
                if side_button(ui, w, label, "\u{21BB}", None, true).clicked() {
                    self.label = (self.label + 1) % 2;
                }
                let matching = if m == Mode::Scales {
                    "Matching Chords"
                } else {
                    "Matching Scales"
                };
                if side_button(ui, w, matching, "\u{27A6}", None, true).clicked() {
                    self.related = !self.related || self.from_song;
                    self.from_song = false;
                }
                if m == Mode::Scales
                    && env.can_put
                    && side_button(
                        ui,
                        w,
                        &format!("Scales in the {}", env.song_label),
                        "\u{27A6}",
                        None,
                        true,
                    )
                    .on_hover_text(
                        "Find the scales that hold every note of the selected bars (or this bar)",
                    )
                    .clicked()
                {
                    self.related = true;
                    self.from_song = true;
                }
                if m == Mode::Arpeggios
                    && side_button(ui, w, "Show as Chord", "\u{27A6}", None, true).clicked()
                {
                    let (r, k) = (self.root, self.arp);
                    self.goto_chord(r, k);
                }
                if side_button(ui, w, "\u{25B6} Play", "", None, true).clicked() {
                    *act = Some(Act::Play(self.notes_to_play(tuning), tuning.clone()));
                }
                let mut on = self.overlay;
                if side_button(ui, w, "On main fretboard", "", Some(on), true)
                    .on_hover_text("Also show these notes on the fretboard under the score")
                    .clicked()
                {
                    on = !on;
                    self.overlay = on;
                }
            }
        }
    }

    /// What Play sounds: the pattern up from the root, or, with a position chosen, the notes of
    /// that part of the neck going up (each pitch once).
    fn notes_to_play(&self, neck: &Neck) -> Vec<(f32, u8, u8)> {
        let Some(w) = self.pos else {
            return self.pattern_notes(neck);
        };
        let n = neck.len();
        let mut found: Vec<(i32, usize, u8)> = self
            .pattern_marks(neck, Some(w))
            .iter()
            .map(|m| (neck[m.s] + i32::from(m.fret), m.s, m.fret))
            .collect();
        found.sort_by_key(|&(pitch, s, _)| (pitch, s));
        found.dedup_by_key(|f| f.0);
        let step = if self.mode == Mode::Arpeggios {
            0.22
        } else {
            0.26
        };
        found
            .iter()
            .enumerate()
            .map(|(k, &(_, s, f))| (k as f32 * step, num::fit::<u8>(n - 1 - s), f))
            .collect()
    }

    /// The notes of the scale or arpeggio, going up from the root to its octave.
    pub(super) fn pattern_notes(&self, tuning: &[i32]) -> Vec<(f32, u8, u8)> {
        let n = tuning.len();
        // The lowest sounding string (a banjo's short string is the highest-sounding one).
        let low = tuning.iter().copied().min().unwrap_or(40);
        let base = low + (self.root as i32 - low).rem_euclid(12);
        let mut iv = self.pattern();
        iv.sort();
        let step = if self.mode == Mode::Arpeggios {
            0.22
        } else {
            0.26
        };
        iv.iter()
            .chain(std::iter::once(&12u8))
            .enumerate()
            .filter_map(|(k, i)| {
                let pitch = base + *i as i32;
                // The string where this pitch is nearest the nut.
                (0..n)
                    .filter_map(|s| {
                        let f = pitch - tuning[s];
                        (0..=FRETS as i32)
                            .contains(&f)
                            .then_some((s, num::fit::<u8>(f)))
                    })
                    .min_by_key(|&(_, f)| f)
                    .map(|(s, f)| (k as f32 * step, num::fit::<u8>(n - 1 - s), f))
            })
            .collect()
    }

    fn identify_panel(&mut self, ui: &mut Ui, tuning: &Neck, act: &mut Option<Act>) {
        let h = 252.0;
        let avail = ui.available_width();
        let (w_side, w_scales) = (196.0, 260.0);
        let w_names =
            (avail - w_side - w_scales - 3.0 * ui.spacing().item_spacing.x - 6.0).max(220.0);
        let found = self.found(tuning);
        let (bass, pcs) = self.picked(tuning);
        let mut jump: Option<(bool, u8, usize)> = None;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(Vec2::new(w_names, h), Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let w = w_names - 8.0;
                if pcs.len() < 2 {
                    header_row(ui, w, "Chord Name");
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("Pick at least two notes on the fretboard.")
                            .color(Color32::from_gray(170)),
                    );
                    return;
                }
                egui::ScrollArea::vertical()
                    .id_salt("cs-names")
                    .max_height(h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        header_row(ui, w, "Chord Name");
                        match found.first() {
                            Some(f) => {
                                let text = theory::chord_display(f.root, f.kind, Some(f.bass));
                                let (r, resp) =
                                    ui.allocate_exact_size(Vec2::new(w, 42.0), Sense::click());
                                ui.painter().rect_filled(
                                    r,
                                    0.0,
                                    if resp.hovered() {
                                        ROW_HOVER
                                    } else {
                                        Color32::from_rgb(52, 56, 66)
                                    },
                                );
                                ui.painter().text(
                                    Pos2::new(r.left() + 10.0, r.center().y),
                                    Align2::LEFT_CENTER,
                                    &text,
                                    FontId::new(20.0, FontFamily::Name("bold".into())),
                                    Color32::WHITE,
                                );
                                if resp.clicked() {
                                    jump = Some((true, f.root, f.kind));
                                }
                            }
                            None => {
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new("These notes don't make a chord Adua knows.")
                                        .color(Color32::from_gray(170)),
                                );
                            }
                        }
                        if found.len() > 1 {
                            header_row(ui, w, "Also Named");
                            for f in found.iter().skip(1) {
                                if list_row(
                                    ui,
                                    w,
                                    30.0,
                                    false,
                                    false,
                                    &theory::chord_display(f.root, f.kind, Some(f.bass)),
                                )
                                .0
                                .clicked()
                                {
                                    jump = Some((true, f.root, f.kind));
                                }
                            }
                        }
                    });
            });
            ui.allocate_ui_with_layout(
                Vec2::new(w_scales, h),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    header_row(ui, w_scales - 8.0, "Scales with these notes");
                    if pcs.is_empty() {
                        return;
                    }
                    egui::ScrollArea::vertical()
                        .id_salt("cs-scales-with")
                        .max_height(h - 20.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for (root, scale) in
                                theory::scales_containing(&pcs, bass).into_iter().take(60)
                            {
                                let text = format!(
                                    "{} {}",
                                    theory::note_name(root, theory::flats_for(root)),
                                    SCALES[scale].name
                                );
                                if list_row(ui, w_scales - 8.0, 28.0, false, false, &text)
                                    .0
                                    .clicked()
                                {
                                    jump = Some((false, root, scale));
                                }
                            }
                        });
                },
            );
            ui.allocate_ui_with_layout(Vec2::new(w_side, h), Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                if side_button(
                    ui,
                    w_side,
                    "\u{2715} Clear",
                    "",
                    None,
                    self.picks.iter().any(|p| p.is_some()),
                )
                .clicked()
                {
                    self.picks = vec![None; tuning.len()];
                }
                if side_button(ui, w_side, "\u{25B6} Play", "", None, pcs.len() >= 2).clicked() {
                    *act = Some(Act::Play(self.pick_notes(), tuning.clone()));
                }
                let mut auto = self.auto_play;
                if side_button(ui, w_side, "Auto-strum", "", Some(auto), true).clicked() {
                    auto = !auto;
                    self.auto_play = auto;
                }
            });
        });
        match jump {
            Some((true, root, kind)) => {
                // Go to the chord, on the fingering just played when it is one of its fingerings.
                let picks = self.picks.clone();
                self.goto_chord(root, kind);
                let played: Vec<i8> = picks
                    .iter()
                    .map(|p| p.map(|f| f as i8).unwrap_or(-1))
                    .collect();
                if let Some(k) = self.voicings(tuning).iter().position(|v| *v == played) {
                    self.voicing = k;
                }
            }
            Some((false, root, scale)) => self.goto_scale(root, scale),
            None => {}
        }
    }
}

/// How long the preview note starting at `start` sounds, in seconds. In a run
/// (a scale, an arpeggio) it stops short of the next note, so each is heard by
/// itself; the notes of a strum, and the last note, ring on.
fn preview_secs(notes: &[(f32, u8, u8)], start: f32) -> f32 {
    const RING: f32 = 1.3;
    /// Notes closer together than this are one strum.
    const STRUM: f32 = 0.1;
    let next = notes
        .iter()
        .map(|n| n.0)
        .filter(|&t| t > start)
        .fold(f32::INFINITY, f32::min);
    let gap = next - start;
    if gap > STRUM && gap.is_finite() {
        gap * 0.85
    } else {
        RING
    }
}

/// A fingering's notes as a strum, low string first.
pub(super) fn chord_notes_to_play(f: &[i8]) -> Vec<(f32, u8, u8)> {
    let n = f.len();
    (0..n)
        .filter(|&s| f[s] >= 0)
        .enumerate()
        .map(|(i, s)| (i as f32 * 0.045, num::fit::<u8>(n - 1 - s), f[s] as u8))
        .collect()
}

impl App {
    /// Opens the Chords & Scales tool on one of its tabs.
    pub(super) fn open_chord_scales(&mut self, mode: Mode) {
        self.tools.chord_scales.open = true;
        self.tools.chord_scales.mode = mode;
        self.tools.chord_scales.caged = false;
        self.tools.chord_scales.identify = false;
        self.tools.chord_scales.related = false;
        self.tools.chord_scales.scroll = true;
    }

    /// Opens the Chords & Scales tool on its CAGED tab.
    pub(super) fn open_caged(&mut self) {
        self.open_chord_scales(Mode::Chords);
        self.tools.chord_scales.caged = true;
        self.tools.chord_scales.shape = None;
    }

    pub(super) fn chord_scales_window(&mut self, ctx: &egui::Context) {
        if !self.tools.chord_scales.open {
            return;
        }
        let tr = self.tr();
        // On the start screen no song is showing: no track tuning, nothing to put notes into.
        let song = !self.browse.show;
        // The current track's strings, when it is an instrument the window knows.
        let track_tuning: Option<Neck> = if song { Neck::of_track(tr) } else { None };
        let can_put = song && self.doc.chart.is_none();
        let (song_pcs, song_label) = if can_put {
            self.song_notes()
        } else {
            (vec![], String::new())
        };
        let track_sound = song.then_some(tr.instrument);
        let track = song.then_some(self.doc.cursor.track);
        let env = Env {
            track_tuning,
            track_sound,
            track,
            can_put,
            song_pcs,
            song_label,
        };
        let mut cs = std::mem::take(&mut self.tools.chord_scales);
        let mut act: Option<Act> = None;
        let mut open = true;
        let screen = ctx.content_rect();
        egui::Window::new("Chords & Scales")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(960.0_f32.min(screen.width() - 40.0))
            .min_width(940.0)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(screen.center())
            .constrain(true)
            .show(ctx, |ui| cs.ui(ui, &env, &mut act));
        cs.open = open && !super::widgets::escape_pressed(ctx);
        self.tools.chord_scales = cs;
        match act {
            Some(Act::Play(notes, neck)) => self.play_cs_as(&notes, &neck.tuning, neck.sound),
            Some(Act::Put {
                name,
                frets,
                tuning,
            }) => self.put_chord(name, &frets, tuning.as_deref()),
            None => {}
        }
    }

    /// The notes (0 to 11) in the selected bars, or the bar under the cursor, with a name for where they are.
    fn song_notes(&self) -> (Vec<u8>, String) {
        let (a, b, label) = match self.selection() {
            Some((a, b)) => (a.0, b.0, "selection"),
            None => (self.doc.cursor.bar, self.doc.cursor.bar, "bar"),
        };
        let tr = self.tr();
        let mut pcs: Vec<u8> = (a..=b.min(tr.bars.len().saturating_sub(1)))
            .flat_map(|bi| {
                tr.bars[bi]
                    .beats
                    .iter()
                    .flat_map(|bt| bt.notes.iter().map(|n| tr.pitch(n) % 12))
            })
            .collect();
        pcs.sort();
        pcs.dedup();
        (pcs, label.to_string())
    }

    /// Plays notes (when, string counted from the highest, fret) as a preview.
    pub(super) fn play_cs(&mut self, notes: &[(f32, u8, u8)], tuning: &[i32]) {
        self.play_cs_as(notes, tuning, None);
    }

    /// The same, in the sound of an instrument (the selected track's own when none is given).
    pub(super) fn play_cs_as(
        &mut self,
        notes: &[(f32, u8, u8)],
        tuning: &[i32],
        sound: Option<Instrument>,
    ) {
        if !self.play.sound_allowed {
            return;
        }
        self.ensure_audio();
        let Some(a) = &self.play.audio else { return };
        if a.error.is_some() {
            return;
        }
        let sr = a.sample_rate();
        let mut tr: Track = match sound {
            Some(i) => Track::of_instrument(i, ""),
            None if self.tr().has_strings() => self.tr().clone(),
            None => Track::default(),
        };
        tr.tuning = tuning.iter().rev().map(|&m| num::fit::<u8>(m)).collect();
        tr.capo = 0;
        let ti = self.doc.cursor.track;
        let events = notes.iter().map(|&(t, s, f)| {
            let mut ev = crate::audio::note_preview(&tr, ti, &Note::new(s, f), sr);
            ev.start = num::whole::<u64>(t * sr);
            ev.len = num::whole::<u64>(sr * preview_secs(notes, t));
            ev
        });
        a.preview(events.collect());
    }

    /// Puts a chord on the beat under the cursor: its name and diagram, and its notes on an empty beat.
    pub(super) fn put_chord(&mut self, name: String, frets: &[i8], tuning: Option<&[i32]>) {
        let tr = self.tr();
        if !tr.has_strings() {
            self.refuse("Chords are put on beats of a track with strings.");
            return;
        }
        let n = frets.len();
        if tr.strings() != n {
            let have = tr.strings();
            self.refuse(format!("That chord is for {n} strings and this track has {have}: choose this track's tuning in Chords & Scales."));
            return;
        }
        // The fingering is for one tuning: on a track tuned otherwise it would sound other notes.
        if let Some(t) = tuning {
            let mine: Vec<i32> = (0..n).map(|s| i32::from(tr.tuning[n - 1 - s])).collect();
            if mine != t {
                let (want, have) = (tuning_text(t), tuning_text(&mine));
                self.refuse(format!("That chord is for a neck tuned {want} and this track is tuned {have}: choose Current track in the Instrument list of Chords & Scales."));
                return;
            }
        }
        // The window counts strings from the lowest, the score from the highest.
        let mut notes: Vec<Note> = (0..n)
            .filter(|&s| frets[s] >= 0)
            .map(|s| Note::new(num::fit::<u8>(n - 1 - s), frets[s] as u8))
            .collect();
        notes.sort_by_key(|n| n.string);
        let empty = self.cur_beat().is_rest();
        let shown = name.clone();
        self.edit(move |s, t, b, j, _| {
            let beat = &mut s.tracks[t].bars[b].beats[j];
            beat.chord = Some(name);
            beat.chord_diagram = true;
            if empty {
                beat.notes = notes;
            }
        });
        self.status = format!("Put {shown} on this beat.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chord_marks_show_fingers_and_muted_strings() {
        let cs = ChordScales {
            mode: Mode::Chords,
            ..Default::default()
        };
        // C major: x32010
        let marks = cs.chord_marks(&[-1, 3, 2, 0, 1, 0]);
        assert_eq!(
            marks.iter().filter(|m| m.kind == MarkKind::Muted).count(),
            1
        );
        assert_eq!(marks.iter().filter(|m| m.kind == MarkKind::Ring).count(), 2);
        let fingered: Vec<(usize, u8, String)> = marks
            .iter()
            .filter(|m| m.kind == MarkKind::Finger)
            .map(|m| (m.s, m.fret, m.text.clone()))
            .collect();
        assert_eq!(
            fingered,
            vec![
                (1, 3, "3".to_string()),
                (2, 2, "2".to_string()),
                (4, 1, "1".to_string())
            ]
        );
    }

    #[test]
    fn caged_marks_show_all_five_shapes_or_one_with_the_rest_dimmed() {
        let tuning = Neck::new(&caged::STANDARD, None);
        let mut cs = ChordScales {
            mode: Mode::Chords,
            caged: true,
            root: 0,
            chord: 0,
            ..Default::default()
        };
        let shapes = cs.caged_shapes(&tuning);
        let shape_marks = |m: &[Mark]| {
            m.iter()
                .filter(|m| matches!(m.kind, MarkKind::Shape { .. }))
                .count()
        };
        let all = cs.caged_marks(&tuning, &shapes);
        assert!(
            all.iter()
                .all(|m| !matches!(m.kind, MarkKind::Shape { dim: true, .. })),
            "nothing dims with all five showing"
        );
        assert!(
            all.iter().all(|m| m.kind != MarkKind::Muted),
            "no crosses until one shape is chosen"
        );
        // Every disc is the root's note or one of the chord's: C, E or G.
        assert!(
            all.iter()
                .all(|m| matches!(m.text.as_str(), "C" | "E" | "G"))
        );
        let roots = all
            .iter()
            .filter(|m| matches!(m.kind, MarkKind::Shape { root: true, .. }))
            .count();
        assert!(roots >= 5 && shape_marks(&all) > roots);
        // One shape chosen: the others dim and the chosen one shows its muted strings.
        cs.shape = Some('A');
        let one = cs.caged_marks(&tuning, &shapes);
        assert_eq!(shape_marks(&one), shape_marks(&all));
        assert!(
            one.iter()
                .any(|m| matches!(m.kind, MarkKind::Shape { dim: true, .. }))
        );
        assert!(one.iter().any(|m| matches!(
            m.kind,
            MarkKind::Shape {
                dim: false,
                hue: 1,
                ..
            }
        )));
        assert!(
            one.iter().any(|m| m.kind == MarkKind::Muted),
            "the A shape does not play the low E string"
        );
        assert_eq!(cs.current_fingering(&tuning), Some(vec![-1, 3, 5, 5, 5, 3]));
        cs.shape = None;
        assert_eq!(
            cs.current_fingering(&tuning),
            None,
            "Play needs one shape chosen"
        );
    }

    #[test]
    fn the_mandolin_and_the_banjo_have_their_own_necks_chords_and_caged_shapes() {
        let neck = |name: &str| {
            TUNINGS
                .iter()
                .find(|t| t.instrument == name)
                .map(|t| Neck::new(t.notes, t.drone))
                .unwrap()
        };
        let (mandolin, banjo) = (neck("Mandolin"), neck("Banjo"));
        assert_eq!((mandolin.len(), banjo.len(), banjo.drone), (4, 5, Some(0)));
        // The banjo's short string begins at the fifth fret: it has 17 frets of the 22.
        assert_eq!(
            (
                banjo.start(0),
                banjo.last_fret(0),
                banjo.start(1),
                banjo.last_fret(1)
            ),
            (5, 17, 0, 22)
        );
        let mut cs = ChordScales {
            mode: Mode::Chords,
            root: 7,
            chord: 0,
            ..Default::default()
        };
        // G major: 0023 on the mandolin, every string open on the banjo.
        assert_eq!(cs.voicings(&mandolin)[0], vec![0, 0, 2, 3]);
        assert_eq!(cs.voicings(&banjo)[0], vec![0, 0, 0, 0, 0]);
        // The scale on a banjo's short string stops at its last fret and lies from the fifth.
        let marks = ChordScales {
            mode: Mode::Scales,
            root: 7,
            scale: 0,
            ..Default::default()
        }
        .pattern_marks(&banjo, None);
        assert!(marks.iter().filter(|m| m.s == 0).all(|m| m.fret <= 17));
        // The CAGED tab has shapes for both, each one a chord of the right number of strings.
        cs.caged = true;
        for neck in [&mandolin, &banjo] {
            let shapes = cs.caged_shapes(neck);
            assert!(shapes.len() >= 3, "{}", neck.len());
            assert!(shapes.iter().all(|s| s.frets.len() == neck.len()));
            let marks = cs.caged_marks(neck, &shapes);
            assert!(marks.iter().all(|m| m.s < neck.len()));
        }
        // The banjo's short string is only ever open (or left out) in a moved shape.
        for sh in cs.caged_shapes(&banjo) {
            assert!(sh.frets[0] <= 0, "{:?}", sh.frets);
        }
    }

    #[test]
    fn a_tracks_strings_are_turned_round_for_the_window() {
        let std = Neck::of_track(&Track::of_instrument(Instrument::SteelGuitar, "Guitar")).unwrap();
        assert_eq!(
            (std.tuning.clone(), std.drone),
            (vec![40, 45, 50, 55, 59, 64], None)
        );
        let mandolin =
            Neck::of_track(&Track::of_instrument(Instrument::Mandolin, "Mandolin")).unwrap();
        assert_eq!(mandolin.tuning, vec![55, 62, 69, 76]);
        // The score has the banjo's short string last; the window puts it first, as the tab's bottom line.
        let banjo = Neck::of_track(&Track::of_instrument(Instrument::Banjo, "Banjo")).unwrap();
        assert_eq!(
            (banjo.tuning.clone(), banjo.drone),
            (vec![67, 50, 55, 59, 62], Some(0))
        );
        // A bass and a ukulele (whose G lies above its C) are turned round the same way.
        assert_eq!(
            Neck::of_track(&Track::of_instrument(Instrument::Bass, "Bass"))
                .unwrap()
                .tuning,
            vec![28, 33, 38, 43]
        );
        assert_eq!(
            Neck::of_track(&Track::of_instrument(Instrument::Ukulele, "Ukulele"))
                .unwrap()
                .tuning,
            vec![67, 60, 64, 69]
        );
        // A keyboard has no strings.
        assert!(Neck::of_track(&Track::of_instrument(Instrument::Piano, "Piano")).is_none());
        // Playing a banjo chord strikes the score's strings: the short one is the fifth, number 4.
        let notes = chord_notes_to_play(&[0, 0, 0, 0, 0]);
        assert_eq!(
            notes.iter().map(|n| n.1).collect::<Vec<_>>(),
            vec![4, 3, 2, 1, 0]
        );
    }

    #[test]
    fn a_click_on_the_neck_finds_the_fret_as_written() {
        let (nut, right) = (64.0, 940.0);
        let mid = |f: u8| (fret_x(nut, right, f - 1) + fret_x(nut, right, f)) * 0.5;
        // An ordinary string: left of the nut is open, then fret 1, 2 ...
        assert_eq!(fret_at(nut - 10.0, nut, right, 0), Some(0));
        assert_eq!(fret_at(mid(1), nut, right, 0), Some(1));
        assert_eq!(fret_at(mid(7), nut, right, 0), Some(7));
        assert_eq!(fret_at(mid(22), nut, right, 0), Some(22));
        assert_eq!(fret_at(right + 5.0, nut, right, 0), None);
        // A banjo's short string begins at the fifth fret: before that is its open note, and the
        // sixth fret of the neck is its fret 1.
        assert_eq!(fret_at(nut - 10.0, nut, right, 5), Some(0));
        assert_eq!(fret_at(mid(3), nut, right, 5), Some(0));
        assert_eq!(fret_at(mid(5), nut, right, 5), Some(0));
        assert_eq!(fret_at(mid(6), nut, right, 5), Some(1));
        assert_eq!(fret_at(mid(12), nut, right, 5), Some(7));
        assert_eq!(fret_at(mid(22), nut, right, 5), Some(17));
        // What is clicked is drawn where it was clicked: a mark at fret f of the short string
        // sits at the neck's fret 5 + f.
        for f in 1..=17u8 {
            assert_eq!(fret_at(mid(5 + f), nut, right, 5), Some(f));
        }
    }

    #[test]
    fn the_instrument_list_holds_each_instrument_once_and_its_tunings_follow_each_other() {
        let cs = ChordScales::default();
        let env = |track: Option<&Track>| Env {
            track_tuning: track.and_then(Neck::of_track),
            track_sound: track.map(|t| t.instrument),
            track: None,
            can_put: false,
            song_pcs: vec![],
            song_label: String::new(),
        };
        let choices = cs.tuning_choices(&env(None));
        let mut instruments: Vec<&str> = vec![];
        for c in &choices {
            if !instruments.contains(&c.instrument.as_str()) {
                instruments.push(&c.instrument);
            }
        }
        assert_eq!(
            instruments,
            [
                "Guitar",
                "Mandolin",
                "Banjo",
                "Ukulele",
                "Bass",
                "5-string bass",
                "7-string guitar"
            ]
        );
        // Each instrument's rows are together, so the first of them is its usual tuning.
        for name in &instruments {
            let at: Vec<usize> = (0..choices.len())
                .filter(|&k| choices[k].instrument == *name)
                .collect();
            assert!(at.windows(2).all(|w| w[1] == w[0] + 1), "{name}");
        }
        assert_eq!(
            choices.iter().filter(|c| c.instrument == "Guitar").count(),
            8
        );
        for (name, n) in [("Mandolin", 3), ("Banjo", 4), ("Ukulele", 1), ("Bass", 1)] {
            assert_eq!(
                choices.iter().filter(|c| c.instrument == name).count(),
                n,
                "{name}"
            );
        }
        // A preview sounds like its instrument; a guitar tuning keeps an electric track's sound.
        let sound = |c: &[Choice], name: &str| {
            c.iter()
                .find(|c| c.instrument == name)
                .and_then(|c| c.neck.sound)
        };
        assert_eq!(
            (
                sound(&choices, "Banjo"),
                sound(&choices, "Mandolin"),
                sound(&choices, "Bass")
            ),
            (
                Some(Instrument::Banjo),
                Some(Instrument::Mandolin),
                Some(Instrument::Bass)
            )
        );
        assert_eq!(sound(&choices, "Guitar"), Some(Instrument::SteelGuitar));
        let electric = Track::of_instrument(Instrument::CleanGuitar, "Lead");
        let with_track = cs.tuning_choices(&env(Some(&electric)));
        assert_eq!(sound(&with_track, "Guitar"), Some(Instrument::CleanGuitar));
        assert_eq!(
            sound(&with_track, "7-string guitar"),
            Some(Instrument::CleanGuitar)
        );
        // A banjo track doesn't lend its sound to a guitar tuning, and "Current track" is its own row.
        let banjo = Track::of_instrument(Instrument::Banjo, "Banjo");
        let with_banjo = cs.tuning_choices(&env(Some(&banjo)));
        assert_eq!(sound(&with_banjo, "Guitar"), Some(Instrument::SteelGuitar));
        let last = with_banjo.last().unwrap();
        assert_eq!(
            (last.instrument.as_str(), last.neck.sound, last.neck.drone),
            ("Current track", None, Some(0))
        );
    }

    #[test]
    fn every_tuning_of_the_window_finds_the_common_chords() {
        for t in TUNINGS {
            let neck = Neck::new(t.notes, t.drone);
            for (root, quality) in [(0, ""), (7, ""), (2, ""), (9, "m"), (4, "m")] {
                let found =
                    crate::chordshape::voicings_n(&neck, neck.drone, root, quality, None, 12);
                assert!(
                    !found.is_empty(),
                    "{} {}: {root}{quality}",
                    t.instrument,
                    t.name
                );
            }
        }
    }

    #[test]
    fn caged_has_shapes_in_every_tuning_of_the_window() {
        let cs = ChordScales {
            mode: Mode::Chords,
            caged: true,
            ..Default::default()
        };
        for t in TUNINGS {
            assert!(
                !cs.caged_shapes(&Neck::new(t.notes, t.drone)).is_empty(),
                "{} {}",
                t.instrument,
                t.name
            );
        }
    }

    #[test]
    fn play_sounds_the_chosen_position_of_a_scale_or_an_arpeggio() {
        let tuning = Neck::new(TUNINGS[0].notes, TUNINGS[0].drone);
        for mode in [Mode::Scales, Mode::Arpeggios] {
            let cs = ChordScales {
                mode,
                root: 2,
                ..Default::default()
            };
            let all = cs.notes_to_play(&tuning);
            for p in cs.positions(&tuning) {
                let at = ChordScales {
                    mode,
                    root: 2,
                    pos: Some(p),
                    ..Default::default()
                };
                let notes = at.notes_to_play(&tuning);
                assert!(!notes.is_empty(), "{mode:?} {p}");
                // Every note played lies in the position, going up.
                let n = tuning.len();
                let pitches: Vec<i32> = notes
                    .iter()
                    .map(|&(_, s, f)| tuning[n - 1 - usize::from(s)] + i32::from(f))
                    .collect();
                assert!(pitches.windows(2).all(|w| w[0] < w[1]), "{mode:?} {p}");
                assert!(
                    notes.iter().all(|&(_, s, f)| {
                        let at = i32::from(f) + i32::from(tuning.start(n - 1 - usize::from(s)));
                        (i32::from(p)..i32::from(p) + i32::from(theory::POSITION_SPAN))
                            .contains(&at)
                    }),
                    "{mode:?} {p}"
                );
            }
            assert!(
                cs.positions(&tuning).iter().any(|&p| ChordScales {
                    mode,
                    root: 2,
                    pos: Some(p),
                    ..Default::default()
                }
                .notes_to_play(&tuning)
                    != all),
                "{mode:?}"
            );
        }
    }

    #[test]
    fn scale_marks_cover_the_neck_and_a_position() {
        let tuning = Neck::new(TUNINGS[0].notes, TUNINGS[0].drone);
        let cs = ChordScales {
            mode: Mode::Scales,
            root: 2,
            scale: 0,
            ..Default::default()
        };
        let all = cs.pattern_marks(&tuning, None);
        // D major on the open D string: D at fret 0, E at 2, F# at 4.
        assert!(
            all.iter()
                .any(|m| m.s == 2 && m.fret == 0 && m.text == "D" && m.kind == MarkKind::Root)
        );
        assert!(
            all.iter()
                .any(|m| m.s == 2 && m.fret == 4 && m.text == "F\u{266F}")
        );
        assert!(!all.iter().any(|m| m.s == 2 && m.fret == 1));
        let pos = cs.pattern_marks(&tuning, Some(5));
        assert!(!pos.is_empty() && pos.iter().all(|m| (5..10).contains(&m.fret)));
        assert!(cs.positions(&tuning).contains(&0));
        // Intervals instead of names.
        let cs = ChordScales { label: 1, ..cs };
        assert!(
            cs.pattern_marks(&tuning, None)
                .iter()
                .any(|m| m.text == "R")
        );
    }

    #[test]
    fn a_roots_spelling_is_chosen_and_kept() {
        let tuning = Neck::new(TUNINGS[0].notes, TUNINGS[0].drone);
        let mut cs = ChordScales {
            mode: Mode::Scales,
            root: 6,
            scale: 0,
            ..Default::default()
        };
        let has = |cs: &ChordScales, name: &str| {
            cs.pattern_marks(&tuning, None)
                .iter()
                .any(|m| m.text == name)
        };
        assert_eq!(cs.root_name(), "F\u{266F}");
        // Clicking the chosen root again takes the other spelling.
        cs.click_root(6);
        assert_eq!(cs.root_name(), "G\u{266D}");
        assert!(has(&cs, "G\u{266D}") && has(&cs, "C\u{266D}") && !has(&cs, "F\u{266F}"));
        // Kept going to something else on the same note, dropped on another.
        cs.goto_chord(6, 0);
        assert_eq!(cs.root_name(), "G\u{266D}");
        cs.goto_scale(1, 0);
        assert_eq!(cs.root_name(), "D\u{266D}");
        cs.goto_scale(6, 0);
        assert_eq!(cs.root_name(), "F\u{266F}");
        // A chord's notes go with its name.
        let minor = ChordScales {
            mode: Mode::Chords,
            root: 1,
            chord: 1,
            ..Default::default()
        };
        assert_eq!(minor.root_name(), "C\u{266F}");
    }

    #[test]
    fn identify_picks_name_the_chord() {
        let tuning = Neck::new(TUNINGS[0].notes, TUNINGS[0].drone);
        // Open E major: 022100.
        let mut cs = ChordScales {
            picks: vec![None; 6],
            ..Default::default()
        };
        for (s, f) in [0, 2, 2, 1, 0, 0].iter().enumerate() {
            cs.picks[s] = Some(*f);
        }
        let found = cs.found(&tuning);
        assert_eq!(
            theory::chord_name(found[0].root, found[0].kind, Some(found[0].bass)),
            "E"
        );
        assert_eq!(cs.pick_notes().len(), 6);
        // The same notes with the G# lowest is E/G#.
        let mut cs = ChordScales {
            picks: vec![None; 6],
            ..Default::default()
        };
        cs.picks[0] = Some(4);
        cs.picks[2] = Some(2);
        cs.picks[4] = Some(0);
        let found = cs.found(&tuning);
        assert_eq!(
            theory::chord_name(found[0].root, found[0].kind, Some(found[0].bass)),
            "E/G#"
        );
    }

    #[test]
    fn a_runs_notes_stop_before_the_next_and_a_strum_rings() {
        let tuning = Neck::new(TUNINGS[0].notes, TUNINGS[0].drone);
        let cs = ChordScales {
            mode: Mode::Scales,
            root: 2,
            scale: 0,
            ..Default::default()
        };
        let run = cs.pattern_notes(&tuning);
        for pair in run.windows(2) {
            let secs = preview_secs(&run, pair[0].0);
            assert!(secs > 0.1 && pair[0].0 + secs < pair[1].0, "{secs}");
        }
        assert_eq!(
            preview_secs(&run, run[run.len() - 1].0),
            1.3,
            "the last note rings"
        );
        let strum = chord_notes_to_play(&[-1, 3, 2, 0, 1, 0]);
        assert!(strum.iter().all(|n| preview_secs(&strum, n.0) == 1.3));
    }

    #[test]
    fn scales_play_from_the_root_to_its_octave() {
        let tuning = Neck::new(TUNINGS[0].notes, TUNINGS[0].drone);
        let cs = ChordScales {
            mode: Mode::Scales,
            root: 4,
            scale: 0,
            ..Default::default()
        };
        let notes = cs.pattern_notes(&tuning);
        assert_eq!(notes.len(), 8);
        // E major from the open low E: string 6 counted from the top is 5.
        assert_eq!((notes[0].1, notes[0].2), (5, 0));
        assert!(notes.windows(2).all(|w| w[0].0 < w[1].0));
    }
}
