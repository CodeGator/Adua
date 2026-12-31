//! The violin view: a neck with no frets showing, tuned as a mandolin is, and a suggested
//! fingering worked out from the pitches alone. Nothing of it is kept in the song.
//!
//! The places on a string are a semitone apart, as frets are. The hand's position is chosen for
//! the whole line by dynamic programming, so that it moves little and stays low.

use crate::model::note_name_oct;
use crate::num;
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use serde::{Deserialize, Serialize};

/// The open strings, highest first: E5, A4, D4 and G3.
pub const OPEN: [u8; 4] = [76, 69, 62, 55];
/// For each position, 1st upwards, how many semitones above the open string the first finger is.
const POSITIONS: [i32; 11] = [2, 4, 5, 7, 9, 10, 12, 14, 16, 17, 19];
/// The least of the neck that is drawn, in semitones.
const NECK: u8 = 19;

/// The places that can be marked with a line, as learners tape them: the semitones above the
/// open string and what a violinist calls the place.
pub const PLACES: [(u8, &str); 8] = [
    (1, "Low 1st finger"),
    (2, "1st finger"),
    (3, "Low 2nd finger"),
    (4, "High 2nd finger"),
    (5, "3rd finger"),
    (6, "High 3rd finger"),
    (7, "4th finger"),
    (12, "Octave (half the string)"),
];

/// The colors the lines can have.
pub const LINE_COLORS: [(&str, [u8; 3]); 5] = [
    ("White", [255, 255, 255]),
    ("Yellow", [240, 205, 60]),
    ("Red", [225, 75, 65]),
    ("Green", [80, 190, 100]),
    ("Blue", [70, 145, 230]),
];

/// The lines across the neck (the view's gear button), saved with the preferences.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Lines {
    pub show: bool,
    /// In points.
    pub width: u8,
    /// In percent: 0 is solid.
    pub transparency: u8,
    pub color: [u8; 3],
    /// The places marked, one bit for each semitone above the open string.
    pub places: u16,
}

impl Default for Lines {
    fn default() -> Self {
        Lines {
            show: true,
            width: 3,
            transparency: 80,
            color: LINE_COLORS[0].1,
            // The usual four tapes.
            places: 1 << 2 | 1 << 4 | 1 << 5 | 1 << 7,
        }
    }
}

impl Lines {
    pub fn marks(&self, place: u8) -> bool {
        place < 16 && self.places & (1 << place) != 0
    }

    pub fn set(&mut self, place: u8, on: bool) {
        if on {
            self.places |= 1 << place;
        } else {
            self.places &= !(1 << place);
        }
    }

    fn stroke(&self) -> Stroke {
        let left = u32::from(100 - self.transparency.min(100));
        let alpha = num::fit::<u8>(left * 255 / 100);
        let [r, g, b] = self.color;
        Stroke::new(
            f32::from(self.width.max(1)),
            Color32::from_rgba_unmultiplied(r, g, b, alpha),
        )
    }
}

/// A note to be placed: its pitch, and the finger (1 to 4) the score asks for, if it does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Wanted {
    pub pitch: u8,
    pub finger: Option<u8>,
}

/// Where a note is played: the string (0 is E), the semitones above the open string and the
/// finger (0 for an open string).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Stop {
    pub string: u8,
    pub place: u8,
    pub finger: u8,
}

/// One beat placed: the hand's position (from 1) and each note's stop, none for a note the
/// violin hasn't got or a chord has no string left for.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Placed {
    pub position: u8,
    pub stops: Vec<Option<Stop>>,
}

/// The finger that falls `d` semitones above where the first finger is.
fn finger_at(d: i32) -> u8 {
    match d {
        ..=0 => 1,
        1 | 2 => 2,
        3 | 4 => 3,
        _ => 4,
    }
}

/// The ways to play one note with the first finger at `base`, each with what it costs.
fn stops_for(note: Wanted, base: i32) -> Vec<(Stop, f32)> {
    (0u8..)
        .zip(OPEN)
        .filter_map(|(string, open)| {
            let place = i32::from(note.pitch) - i32::from(open);
            let d = place - base;
            let (finger, cost) = if place == 0 {
                (0, 0.1)
            } else if place > 0 && (-1..=6).contains(&d) {
                let finger = finger_at(d);
                // The first finger drawn back or the fourth stretched.
                let stretch = if d == -1 || d == 6 { 0.5 } else { 0.0 };
                let little = if finger == 4 { 0.2 } else { 0.0 };
                // What the score asks for counts for more than anything else here.
                let other = match note.finger {
                    Some(f) if f != finger => 20.0,
                    _ => 0.0,
                };
                (finger, stretch + little + other)
            } else {
                return None;
            };
            let place = num::fit::<u8>(place);
            Some((
                Stop {
                    string,
                    place,
                    finger,
                },
                cost,
            ))
        })
        .collect()
}

/// The cheapest way to play `notes` together with the first finger at `base`, each on a string
/// of its own: the stops and their cost. A note left out costs more than any way of playing it.
fn chord(notes: &[Wanted], base: i32, used: u8) -> (Vec<Option<Stop>>, f32) {
    let Some((&note, rest)) = notes.split_first() else {
        // Strings played together have to lie next to each other for the bow.
        let strings = used.count_ones();
        let span = (8 - used.leading_zeros()).saturating_sub(used.trailing_zeros());
        let apart = if strings > 1 && span > strings {
            5.0
        } else {
            0.0
        };
        return (vec![], apart);
    };
    let (mut best, mut cost) = chord(rest, base, used);
    best.insert(0, None);
    cost += 100.0;
    for (stop, own) in stops_for(note, base) {
        let bit = 1u8 << stop.string;
        if used & bit != 0 {
            continue;
        }
        let (mut stops, more) = chord(rest, base, used | bit);
        if own + more < cost {
            stops.insert(0, Some(stop));
            (best, cost) = (stops, own + more);
        }
    }
    (best, cost)
}

/// What moving the hand from one position to another costs.
fn shift(from: usize, to: usize) -> f32 {
    if from == to {
        0.0
    } else {
        1.5 + 0.3 * from.abs_diff(to) as f32
    }
}

/// A place for every note of a line of beats. A rest keeps the hand where it is.
pub fn place(line: &[Vec<Wanted>]) -> Vec<Placed> {
    // For each beat with notes: for each position, the cost so far, where it came from and
    // the stops.
    type Step = Vec<(f32, usize, Vec<Option<Stop>>)>;
    let mut steps: Vec<(usize, Step)> = vec![];
    for (i, notes) in line.iter().enumerate() {
        if notes.is_empty() {
            continue;
        }
        let here: Step = POSITIONS
            .iter()
            .enumerate()
            .map(|(p, &base)| {
                // Four strings: the notes past the fourth are left out.
                let (mut stops, own) = chord(&notes[..notes.len().min(4)], base, 0);
                stops.resize(notes.len(), None);
                // The song starts from first position; low positions are easier.
                let (cost, from) = match steps.last() {
                    None => (shift(0, p), 0),
                    Some((_, before)) => before
                        .iter()
                        .enumerate()
                        .map(|(q, s)| (s.0 + shift(q, p), q))
                        .fold((f32::MAX, 0), |a, b| if b.0 < a.0 { b } else { a }),
                };
                (cost + own + 0.4 * p as f32, from, stops)
            })
            .collect();
        steps.push((i, here));
    }
    let mut out = vec![Placed::default(); line.len()];
    let Some((_, last)) = steps.last() else {
        return out;
    };
    let mut at = (0..last.len())
        .min_by(|&a, &b| last[a].0.total_cmp(&last[b].0))
        .unwrap_or(0);
    for (i, step) in steps.into_iter().rev() {
        let (_, from, ref stops) = step[at];
        out[i] = Placed {
            position: num::fit::<u8>(at + 1),
            stops: stops.clone(),
        };
        at = from;
    }
    out
}

/// A position in words, such as "3rd position".
pub fn position_name(p: u8) -> String {
    let end = match p {
        1 => "st",
        2 => "nd",
        3 => "rd",
        _ => "th",
    };
    format!("{p}{end} position")
}

/// A dot on the neck. Without a finger it only marks the place (a scale laid over the neck).
pub struct Mark {
    pub string: u8,
    pub place: u8,
    pub finger: Option<u8>,
    pub color: Color32,
}

/// Draws the neck with its lines, its dots and `caption` above it; returns the string and
/// pitch clicked. The top left corner is left for the caller's button.
pub fn neck(ui: &mut Ui, marks: &[Mark], caption: &str, lines: &Lines) -> Option<(u8, u8)> {
    let height = ui.available_size().y.clamp(80.0, 190.0);
    let (resp, p) = ui.allocate_painter(Vec2::new(ui.available_size().x, height), Sense::click());
    let r = resp.rect;
    p.rect_filled(r, 4.0, Color32::from_rgb(34, 36, 40));
    let left = r.left() + 46.0;
    let right = r.right() - 14.0;
    let top = r.top() + 30.0;
    let bottom = r.bottom() - 14.0;
    // The fingerboard.
    p.rect_filled(
        Rect::from_min_max(Pos2::new(left, top - 8.0), Pos2::new(right, bottom + 8.0)),
        3.0,
        Color32::from_rgb(28, 24, 22),
    );
    let length = marks.iter().map(|m| m.place).max().unwrap_or(0).max(NECK);
    let nut = left + 24.0;
    // Where the string is stopped for each semitone, as far apart as on a real string.
    let along = |place: u8| -> f32 {
        let part = |f: f32| 1.0 - 2f32.powf(-f / 12.0);
        nut + part(f32::from(place)) / part(f32::from(length) + 0.5) * (right - nut)
    };
    let sy = |s: u8| top + f32::from(s) * (bottom - top) / 3.0;
    p.rect_filled(
        Rect::from_min_max(
            Pos2::new(nut - 2.0, top - 8.0),
            Pos2::new(nut + 3.0, bottom + 8.0),
        ),
        0.0,
        Color32::from_rgb(235, 225, 200),
    );
    // Under the strings, as tape is.
    if lines.show {
        for (place, _) in PLACES.iter().filter(|p| lines.marks(p.0)) {
            let x = along(*place);
            p.line_segment(
                [Pos2::new(x, top - 8.0), Pos2::new(x, bottom + 8.0)],
                lines.stroke(),
            );
        }
    }
    for (s, open) in (0u8..).zip(OPEN) {
        p.line_segment(
            [Pos2::new(nut, sy(s)), Pos2::new(right, sy(s))],
            Stroke::new(1.0 + f32::from(s) * 0.5, Color32::from_rgb(210, 205, 195)),
        );
        p.text(
            Pos2::new(r.left() + 22.0, sy(s)),
            Align2::CENTER_CENTER,
            &note_name_oct(open)[..1],
            FontId::proportional(13.0),
            Color32::from_gray(200),
        );
    }
    p.text(
        Pos2::new(r.right() - 16.0, r.top() + 3.0),
        Align2::RIGHT_TOP,
        caption,
        FontId::proportional(13.0),
        Color32::from_gray(210),
    );
    // An open string's dot sits behind the nut.
    let at = |s: u8, place: u8| {
        let x = if place == 0 {
            left + 12.0
        } else {
            along(place)
        };
        Pos2::new(x, sy(s))
    };
    let under = |pos: Pos2| -> Option<(u8, u8)> {
        let s =
            (0..4u8).min_by(|&a, &b| (sy(a) - pos.y).abs().total_cmp(&(sy(b) - pos.y).abs()))?;
        let place = (0..=length).min_by(|&a, &b| {
            (at(s, a).x - pos.x)
                .abs()
                .total_cmp(&(at(s, b).x - pos.x).abs())
        })?;
        ((sy(s) - pos.y).abs() <= 14.0 && pos.x >= left).then_some((s, place))
    };
    let pitch = |s: u8, place: u8| OPEN[usize::from(s)].saturating_add(place);
    if let Some((s, place)) = resp.hover_pos().and_then(under) {
        p.circle_stroke(
            at(s, place),
            9.0,
            Stroke::new(1.5, Color32::from_white_alpha(140)),
        );
        p.text(
            Pos2::new(left, r.top() + 3.0),
            Align2::LEFT_TOP,
            note_name_oct(pitch(s, place)),
            FontId::proportional(13.0),
            Color32::from_gray(210),
        );
    }
    for m in marks {
        let c = at(m.string, m.place);
        match m.finger {
            Some(f) => {
                p.circle_filled(c, 10.0, m.color);
                p.text(
                    c,
                    Align2::CENTER_CENTER,
                    format!("{f}"),
                    FontId::proportional(13.0),
                    Color32::WHITE,
                );
            }
            None => {
                p.circle_filled(c, 6.0, m.color);
            }
        }
    }
    let (s, place) = resp
        .clicked()
        .then(|| resp.interact_pointer_pos())
        .flatten()
        .and_then(under)?;
    Some((s, pitch(s, place)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(pitches: &[u8]) -> Vec<Vec<Wanted>> {
        pitches
            .iter()
            .map(|&pitch| {
                vec![Wanted {
                    pitch,
                    finger: None,
                }]
            })
            .collect()
    }

    fn fingers(placed: &[Placed]) -> Vec<(u8, u8, u8)> {
        placed
            .iter()
            .flat_map(|p| p.stops.iter().flatten())
            .map(|s| (s.string, s.place, s.finger))
            .collect()
    }

    #[test]
    fn a_scale_stays_in_first_position_with_the_open_strings() {
        // G major from the open G, two octaves.
        let scale = [55, 57, 59, 60, 62, 64, 66, 67, 69, 71, 72, 74, 76, 78, 79];
        let placed = place(&line(&scale));
        assert!(placed.iter().all(|p| p.position == 1));
        let got: Vec<u8> = fingers(&placed).iter().map(|f| f.2).collect();
        assert_eq!(got, [0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2]);
    }

    #[test]
    fn high_notes_move_the_hand_up_and_a_rest_leaves_it_there() {
        let mut high = line(&[83, 86, 88]);
        high.insert(2, vec![]);
        let placed = place(&high);
        assert!(placed[1].position >= 3);
        assert_eq!(placed[2], Placed::default());
        assert!(placed[3].position >= 3);
    }

    #[test]
    fn a_double_stop_takes_two_neighbouring_strings() {
        let two = vec![vec![
            Wanted {
                pitch: 62,
                finger: None,
            },
            Wanted {
                pitch: 71,
                finger: None,
            },
        ]];
        assert_eq!(fingers(&place(&two)), [(2, 0, 0), (1, 2, 1)]);
    }

    #[test]
    fn the_scores_finger_comes_first_and_a_note_too_low_has_no_place() {
        // B4 is the first finger on A in first position; asked for the second or third.
        for wanted in [2, 3] {
            let one = vec![vec![Wanted {
                pitch: 71,
                finger: Some(wanted),
            }]];
            assert_eq!(fingers(&place(&one))[0].2, wanted);
        }
        assert_eq!(place(&line(&[40]))[0].stops, [None]);
    }
}
