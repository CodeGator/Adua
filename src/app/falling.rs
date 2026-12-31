//! Falling notes: the notes of the selected track falling onto the instrument, in place of the
//! score. A keyboard gets a piano, a fretted instrument a column for each string with the fret
//! numbers on the notes, a drum track a column for each sound. The notes come from the same
//! schedule the player is given, so they reach the bottom exactly when they sound. With the song
//! stopped, the view shows what comes next from the cursor.

use super::App;
use crate::audio::{self, NoteEvent, ScheduleOptions, TimelineBar};
use crate::model::*;
use crate::num;
use egui::{Align2, Color32, FontFamily, FontId, Pos2, Rect, Stroke, Ui, Vec2};

/// How many seconds of music show above the instrument.
const WINDOW_SECS: f64 = 3.0;
/// The lowest and highest keys of a full piano (A0 and C8), as MIDI pitches.
const LOWEST: i32 = 21;
const HIGHEST: i32 = 108;
/// The orange of a sounding note, as in the instrument views.
const LIT: Color32 = Color32::from_rgb(240, 130, 20);
/// The width of the strip of chord names at the left.
const CHORD_GUTTER: f32 = 96.0;
/// The height of the row of names under the lanes of strings and drum sounds.
const NAMES_H: f32 = 22.0;

/// One note to draw: where it starts and how long it lasts, in samples of the schedule.
struct FallingNote {
    track: usize,
    start: u64,
    len: u64,
    pitch: u8,
    string: u8,
    fret: u8,
}

/// The falling notes' state: whether they are on, and the notes they know about.
#[derive(Default)]
pub(super) struct FallingState {
    /// The tracks that show falling notes in place of the score. Every track starts on the score,
    /// and the button changes one track at a time.
    tracks: Vec<TrackId>,
    notes: Vec<FallingNote>,
    /// Where each bar starts, for the lines across the view.
    bars: Vec<(u64, usize)>,
    /// The chord names written on beats, with where they fall, in order.
    chords: Vec<(u64, String)>,
    /// With the song stopped: where the cursor is, in samples.
    pos: u64,
    /// What the stopped preview was last built for, and when.
    key: Option<(usize, usize, usize, u32)>,
    built: f64,
}

impl FallingState {
    /// Forgets the stopped preview, so that it is built again when needed.
    pub(super) fn forget_preview(&mut self) {
        self.key = None;
    }

    /// Takes the notes of a schedule that is about to play.
    pub(super) fn set(&mut self, song: &Song, events: &[NoteEvent], timeline: &[TimelineBar]) {
        self.notes = collect(song, events);
        self.bars = timeline.iter().map(|t| (t.start, t.bar)).collect();
        self.chords = chord_names(song, timeline);
    }
}

/// The chord names written on the beats of the bars in `timeline`, with the sample each falls on.
/// Where tracks name different chords on the same beat, the first track's name is kept.
fn chord_names(song: &Song, timeline: &[TimelineBar]) -> Vec<(u64, String)> {
    let mut found: Vec<(u64, String)> = vec![];
    for tb in timeline {
        for tr in &song.tracks {
            if tb.bar >= tr.bars.len() {
                continue;
            }
            let bar = tr.played_bar(tb.bar);
            for v in 0..STORED_VOICES {
                let mut at = 0;
                for beat in bar.voice(v) {
                    if let Some(name) = beat
                        .chord
                        .as_ref()
                        .filter(|n| !n.trim().is_empty() && !beat.chord_name_hidden)
                    {
                        let sample = tb.sample_of(at);
                        if !found.iter().any(|(s, _)| *s == sample) {
                            found.push((sample, name.trim().to_string()));
                        }
                    }
                    at += beat.ticks();
                }
            }
        }
    }
    found.sort_by_key(|(s, _)| *s);
    found
}

/// What the lanes stand for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// A lane for each key of a piano.
    Keys,
    /// A lane for each string.
    Strings,
    /// A lane for each drum sound.
    Drums,
}

fn shape_of(tr: &Track) -> Option<Shape> {
    match tr.kind() {
        InstrumentType::Keyboard => Some(Shape::Keys),
        InstrumentType::Stringed => Some(Shape::Strings),
        InstrumentType::Drums => Some(Shape::Drums),
        InstrumentType::Vocal | InstrumentType::Orchestra => None,
    }
}

/// The notes of the tracks the view can draw among `events`.
fn collect(song: &Song, events: &[NoteEvent]) -> Vec<FallingNote> {
    events
        .iter()
        .filter(|e| !e.dead)
        .filter_map(|e| {
            let tr = song.tracks.get(e.track).filter(|t| shape_of(t).is_some())?;
            let pitch = tr.pitch(&Note::new(e.string, e.fret));
            Some(FallingNote {
                track: e.track,
                start: e.start,
                len: e.len.max(1),
                pitch,
                string: e.string,
                fret: e.fret,
            })
        })
        .collect()
}

fn is_black(pitch: i32) -> bool {
    matches!(pitch.rem_euclid(12), 1 | 3 | 6 | 8 | 10)
}

/// Keys by pitch, with where each is drawn.
type Keys = Vec<(i32, Rect)>;

/// The white and the black keys of a full piano across `area`.
fn piano_keys(area: Rect) -> (Keys, Keys) {
    let whites: Vec<i32> = (LOWEST..=HIGHEST).filter(|p| !is_black(*p)).collect();
    let ww = area.width() / whites.len() as f32;
    let white_keys: Keys = whites
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            (
                p,
                Rect::from_min_size(
                    Pos2::new(area.left() + i as f32 * ww, area.top()),
                    Vec2::new(ww, area.height()),
                ),
            )
        })
        .collect();
    let mut black_keys = vec![];
    for (i, &p) in whites.iter().enumerate() {
        if p < HIGHEST && is_black(p + 1) {
            black_keys.push((
                p + 1,
                Rect::from_min_size(
                    Pos2::new(area.left() + (i as f32 + 1.0) * ww - ww * 0.32, area.top()),
                    Vec2::new(ww * 0.64, area.height() * 0.62),
                ),
            ));
        }
    }
    (white_keys, black_keys)
}

/// Where `count` lanes go across `area`: side by side, at most `widest` wide, in the middle.
fn lane_columns(area: Rect, count: usize, widest: f32) -> Vec<Rect> {
    let count = count.max(1);
    let each = (area.width() / count as f32).min(widest);
    let left = area.center().x - each * count as f32 * 0.5;
    (0..count)
        .map(|i| {
            Rect::from_min_size(
                Pos2::new(left + i as f32 * each, area.top()),
                Vec2::new(each, area.height()),
            )
        })
        .collect()
}

/// The order drum sounds are laid out in: the kit from the floor up, then the rest by number.
fn drum_rank(pitch: u8) -> usize {
    const ORDER: [u8; 26] = [
        36, 35, 38, 40, 37, 39, 42, 44, 46, 41, 43, 45, 47, 48, 50, 49, 57, 52, 55, 51, 59, 53, 56,
        54, 58, 60,
    ];
    ORDER
        .iter()
        .position(|p| *p == pitch)
        .unwrap_or(100 + usize::from(pitch))
}

impl App {
    /// Why falling notes can't show the selected track, if they can't.
    pub(super) fn falling_unusable(&self) -> Option<&'static str> {
        shape_of(self.tr())
            .is_none()
            .then_some("Falling notes show keyboard, fretted and drum tracks")
    }

    /// Whether the selected track is set to show falling notes.
    pub(super) fn falling_on(&self) -> bool {
        let id = self.tr().id;
        self.falling.tracks.iter().any(|t| t.same(id))
    }

    /// Sets the selected track to show falling notes, or the score.
    pub(super) fn set_falling(&mut self, on: bool) {
        let id = self.tr().id;
        self.falling.tracks.retain(|t| !t.same(id));
        if on {
            self.falling.tracks.push(id);
        }
    }

    /// Whether falling notes take the score's place now.
    pub(super) fn falling_shown(&self) -> bool {
        self.falling_on() && !self.browse.show && self.falling_unusable().is_none()
    }

    /// With the song stopped, builds the notes that come after the cursor.
    fn falling_preview(&mut self, now: f64) {
        let key = (
            self.doc.cursor.track,
            self.doc.cursor.bar,
            self.doc.cursor.beat,
            self.play.speed.to_bits(),
        );
        if self.falling.key == Some(key) && now - self.falling.built < 0.5 {
            return;
        }
        let sr = self
            .play
            .audio
            .as_ref()
            .map_or(44100.0, |a| a.sample_rate());
        let opt = ScheduleOptions {
            from_bar: self.doc.cursor.bar,
            metronome: false,
            count_in: false,
            speed: self.play.speed / 100.0,
            only_bars: None,
        };
        let (live, _) = audio::for_live_play(&self.doc.song);
        let sch = audio::build_schedule(&live, sr, &opt);
        let tick = self.tr().bars[self.doc.cursor.bar]
            .beat_start(self.doc.cursor.voice, self.doc.cursor.beat);
        self.falling.pos = sch.timeline.first().map_or(0, |t| t.sample_of(tick));
        self.falling.set(&self.doc.song, &sch.events, &sch.timeline);
        self.falling.key = Some(key);
        self.falling.built = now;
    }

    /// Draws the falling notes over the whole pane: the notes, and the instrument they land on.
    pub(super) fn falling_ui(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        self.view.score_rect = full;
        let now = ui.input(|i| i.time);
        if !self.play.playing {
            self.falling_preview(now);
        } else {
            ui.ctx().request_repaint();
        }
        let sr = self
            .play
            .audio
            .as_ref()
            .map_or(44100.0, |a| a.sample_rate());
        let pos = if self.play.playing {
            self.play.last_pos
        } else {
            self.falling.pos
        };
        let track = self.doc.cursor.track;
        let tr = self.tr().clone();
        let Some(shape) = shape_of(&tr) else { return };
        let color = Color32::from_rgb(tr.color[0], tr.color[1], tr.color[2]);
        let p = ui.painter_at(full);
        p.rect_filled(full, 0.0, Color32::from_rgb(22, 24, 29));

        // The instrument along the bottom, the lanes above it.
        let bottom_h = match shape {
            Shape::Keys => (full.height() * 0.2).clamp(80.0, 170.0),
            Shape::Strings => 190.0,
            Shape::Drums => (full.height() * 0.4).clamp(200.0, 320.0),
        };
        let bottom = Rect::from_min_max(
            Pos2::new(full.left() + 4.0, full.bottom() - bottom_h - 4.0),
            full.max - Vec2::new(4.0, 4.0),
        );
        let names_h = if shape == Shape::Keys { 0.0 } else { NAMES_H };
        // Chord names run down a strip at the left, when the song has any.
        let gutter = if self.falling.chords.is_empty() {
            0.0
        } else {
            CHORD_GUTTER
        };
        let lanes = Rect::from_min_max(
            Pos2::new(full.left() + 4.0 + gutter, full.top() + 4.0),
            Pos2::new(full.right() - 4.0, bottom.top() - names_h),
        );
        let window = (WINDOW_SECS * f64::from(sr)).max(1.0);
        let y_at = |t: u64| {
            lanes.bottom() - num::single((t as f64 - pos as f64) / window) * lanes.height()
        };

        // The lanes: an id for each (a pitch, or a string), where it is, whether it is a black key,
        // and what to call it under the lanes.
        struct Lane {
            id: i32,
            x: Rect,
            black: bool,
            name: String,
        }
        let (whites, blacks) = piano_keys(Rect::from_min_max(
            Pos2::new(bottom.left() + gutter, bottom.top()),
            bottom.max,
        ));
        let mut lane_list: Vec<Lane> = vec![];
        match shape {
            Shape::Keys => {
                lane_list.extend(whites.iter().map(|(k, r)| Lane {
                    id: *k,
                    x: *r,
                    black: false,
                    name: String::new(),
                }));
                lane_list.extend(blacks.iter().map(|(k, r)| Lane {
                    id: *k,
                    x: *r,
                    black: true,
                    name: String::new(),
                }));
            }
            Shape::Strings => {
                let n = tr.strings();
                // The lowest string on the left; string 0 is the highest.
                for (i, x) in lane_columns(lanes, n, 110.0).into_iter().enumerate() {
                    let s = n - 1 - i;
                    let open = tr.tuning[s] as i32 + tr.capo_at(s) as i32;
                    lane_list.push(Lane {
                        id: num::fit::<i32>(s),
                        x,
                        black: false,
                        name: note_name_oct(num::fit::<u8>(open.clamp(0, 127))),
                    });
                }
            }
            Shape::Drums => {
                let mut sounds: Vec<u8> = tr
                    .bars
                    .iter()
                    .flat_map(|b| (0..STORED_VOICES).flat_map(move |v| b.voice(v).iter()))
                    .flat_map(|b| b.notes.iter())
                    .map(|n| tr.pitch(n))
                    .collect();
                sounds.sort_by_key(|p| (drum_rank(*p), *p));
                sounds.dedup();
                for (x, pitch) in lane_columns(lanes, sounds.len(), 90.0)
                    .into_iter()
                    .zip(sounds)
                {
                    let name = crate::model::drum_name(pitch)
                        .trim_end_matches(" (hit)")
                        .to_string();
                    lane_list.push(Lane {
                        id: i32::from(pitch),
                        x,
                        black: false,
                        name,
                    });
                }
            }
        }
        let id_of = |n: &FallingNote| match shape {
            Shape::Strings => i32::from(n.string),
            _ => i32::from(n.pitch),
        };

        // Lane backgrounds, and a line at the start of every bar that is in view.
        let lane_bg = ui.painter_at(lanes.expand2(Vec2::new(0.0, names_h)));
        match shape {
            Shape::Keys => {
                for l in lane_list.iter().filter(|l| l.black) {
                    lane_bg.rect_filled(
                        Rect::from_x_y_ranges(l.x.x_range(), lanes.y_range()),
                        0.0,
                        Color32::from_rgb(18, 19, 23),
                    );
                }
                for l in lane_list.iter().filter(|l| !l.black && l.id % 12 == 0) {
                    lane_bg.line_segment(
                        [
                            Pos2::new(l.x.left(), lanes.top()),
                            Pos2::new(l.x.left(), lanes.bottom()),
                        ],
                        Stroke::new(1.0, Color32::from_gray(52)),
                    );
                }
            }
            _ => {
                for (i, l) in lane_list.iter().enumerate() {
                    let fill = if i % 2 == 0 {
                        Color32::from_rgb(26, 28, 34)
                    } else {
                        Color32::from_rgb(20, 22, 27)
                    };
                    lane_bg.rect_filled(
                        Rect::from_x_y_ranges(l.x.x_range(), lanes.y_range()),
                        0.0,
                        fill,
                    );
                    if shape == Shape::Strings {
                        lane_bg.line_segment(
                            [
                                Pos2::new(l.x.center().x, lanes.top()),
                                Pos2::new(l.x.center().x, lanes.bottom()),
                            ],
                            Stroke::new(1.0, Color32::from_gray(60)),
                        );
                    }
                }
            }
        }
        for &(start, bar) in &self.falling.bars {
            let y = y_at(start);
            if y < lanes.top() || y > lanes.bottom() {
                continue;
            }
            lane_bg.line_segment(
                [Pos2::new(lanes.left(), y), Pos2::new(lanes.right(), y)],
                Stroke::new(1.0, Color32::from_gray(58)),
            );
            lane_bg.text(
                Pos2::new(lanes.left() + 4.0, y - 2.0),
                Align2::LEFT_BOTTOM,
                format!("{}", bar + 1),
                FontId::proportional(11.0),
                Color32::from_gray(120),
            );
        }

        // The chord names beside the notes, each on its beat; the one playing now is orange.
        if gutter > 0.0 {
            let strip = Rect::from_min_max(
                Pos2::new(full.left() + 4.0, lanes.top()),
                Pos2::new(lanes.left() - 2.0, lanes.bottom()),
            );
            let sp = p.with_clip_rect(strip);
            let current = self.falling.chords.iter().rposition(|(s, _)| *s <= pos);
            let big = FontId::new(18.0, FontFamily::Name("bold".into()));
            for (i, (start, name)) in self.falling.chords.iter().enumerate() {
                let y = y_at(*start);
                if y < strip.top() - 20.0 || y > strip.bottom() + 20.0 {
                    continue;
                }
                let now = current == Some(i) && self.play.playing;
                sp.line_segment(
                    [Pos2::new(strip.left(), y), Pos2::new(strip.right(), y)],
                    Stroke::new(1.0, Color32::from_gray(70)),
                );
                sp.text(
                    Pos2::new(strip.left() + 6.0, y - 3.0),
                    Align2::LEFT_BOTTOM,
                    name,
                    big.clone(),
                    if now { LIT } else { Color32::from_gray(225) },
                );
            }
        }

        // The notes: white-key notes first, so black-key notes stay in front.
        let end = pos + num::whole::<u64>(window);
        let mut sounding: Vec<i32> = vec![];
        let bold = FontId::new(15.0, FontFamily::Name("bold".into()));
        for black_pass in [false, true] {
            for n in self
                .falling
                .notes
                .iter()
                .filter(|n| n.track == track && n.start + n.len >= pos && n.start <= end)
            {
                let id = id_of(n);
                let Some(lane) = lane_list
                    .iter()
                    .find(|l| l.id == id && l.black == black_pass)
                else {
                    continue;
                };
                let on = n.start <= pos && pos < n.start + n.len;
                if on {
                    sounding.push(id);
                }
                let on = on && self.play.playing;
                let (x0, x1) = if shape == Shape::Keys {
                    (lane.x.left() + 0.5, lane.x.right() - 0.5)
                } else {
                    (lane.x.left() + 6.0, lane.x.right() - 6.0)
                };
                let top = y_at(n.start + n.len);
                let bottom_y = y_at(n.start).min(lanes.bottom());
                let min_h = if shape == Shape::Keys { 3.0 } else { 20.0 };
                let r = Rect::from_min_max(
                    Pos2::new(x0, top),
                    Pos2::new(x1, bottom_y.max(top + min_h)),
                );
                lane_bg.rect_filled(r, 3.0, if on { LIT } else { color });
                lane_bg.rect_stroke(
                    r,
                    3.0,
                    Stroke::new(1.0, Color32::from_black_alpha(110)),
                    egui::StrokeKind::Inside,
                );
                if shape == Shape::Strings {
                    let at = Pos2::new(r.center().x, r.bottom() - 11.0);
                    lane_bg.text(
                        at,
                        Align2::CENTER_CENTER,
                        format!("{}", n.fret),
                        bold.clone(),
                        Color32::from_gray(15),
                    );
                }
            }
        }

        // Playing: sounding lanes are orange. Stopped: the cursor's notes are blue.
        let held = if self.play.playing {
            LIT
        } else {
            super::panels::BLUE
        };
        match shape {
            Shape::Keys => {
                let lit =
                    |pitch: i32, off: Color32| if sounding.contains(&pitch) { held } else { off };
                for (pitch, r) in &whites {
                    p.rect_filled(
                        Rect::from_min_max(r.min, r.max - Vec2::new(1.0, 0.0)),
                        2.0,
                        lit(*pitch, Color32::from_gray(245)),
                    );
                    if pitch % 12 == 0 {
                        p.text(
                            Pos2::new(r.center().x, r.bottom() - 9.0),
                            Align2::CENTER_CENTER,
                            format!("C{}", pitch / 12 - 1),
                            FontId::proportional(9.0),
                            Color32::from_gray(120),
                        );
                    }
                }
                for (pitch, r) in &blacks {
                    p.rect_filled(*r, 2.0, lit(*pitch, Color32::from_rgb(28, 30, 34)));
                }
            }
            _ => {
                // The names under the lanes, lit while their notes sound, then the instrument itself.
                for l in &lane_list {
                    let r = Rect::from_min_max(
                        Pos2::new(l.x.left() + 1.0, lanes.bottom() + 1.0),
                        Pos2::new(l.x.right() - 1.0, lanes.bottom() + names_h - 1.0),
                    );
                    let on = sounding.contains(&l.id);
                    p.rect_filled(
                        r,
                        3.0,
                        if on {
                            held
                        } else {
                            Color32::from_rgb(44, 47, 56)
                        },
                    );
                    p.with_clip_rect(r).text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        &l.name,
                        FontId::proportional(11.0),
                        if on {
                            Color32::from_gray(15)
                        } else {
                            Color32::from_gray(200)
                        },
                    );
                }
                let held_sounding = std::mem::take(&mut self.play.sounding);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(bottom));
                egui::Frame::new()
                    .fill(Color32::from_rgb(28, 30, 34))
                    .inner_margin(egui::Margin::same(6))
                    .show(&mut child, |ui| {
                        ui.set_min_size(ui.available_size());
                        if shape == Shape::Strings {
                            self.fretboard_panel(ui, &held_sounding);
                        } else {
                            self.kit_panel(ui);
                        }
                    });
                self.play.sounding = held_sounding;
            }
        }
        // Whose notes these are, in the track's colour.
        let label = p.layout_no_wrap(
            tr.name,
            FontId::new(14.0, FontFamily::Name("bold".into())),
            Color32::from_gray(240),
        );
        let tag = Rect::from_min_size(
            lanes.left_top() + Vec2::new(8.0, 8.0),
            label.size() + Vec2::new(30.0, 8.0),
        );
        p.rect_filled(tag, 4.0, Color32::from_black_alpha(150));
        p.circle_filled(Pos2::new(tag.left() + 12.0, tag.center().y), 5.0, color);
        p.galley(
            Pos2::new(tag.left() + 23.0, tag.top() + 4.0),
            label,
            Color32::WHITE,
        );
        // Where the notes land.
        p.line_segment(
            [
                Pos2::new(lanes.left(), lanes.bottom()),
                Pos2::new(lanes.right(), lanes.bottom()),
            ],
            Stroke::new(2.0, LIT),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_piano_has_88_keys_in_52_white_lanes() {
        let (whites, blacks) =
            piano_keys(Rect::from_min_size(Pos2::ZERO, Vec2::new(1040.0, 100.0)));
        assert_eq!((whites.len(), blacks.len()), (52, 36));
        assert_eq!((whites[0].0, whites[51].0), (LOWEST, HIGHEST));
        assert!((whites[0].1.width() - 20.0).abs() < 0.01);
        // A black key sits between its two white neighbours.
        let (c, d) = (
            whites.iter().find(|k| k.0 == 60).unwrap().1,
            whites.iter().find(|k| k.0 == 62).unwrap().1,
        );
        let c_sharp = blacks.iter().find(|k| k.0 == 61).unwrap().1;
        assert!(c_sharp.center().x > c.center().x && c_sharp.center().x < d.center().x);
    }

    #[test]
    fn lanes_sit_side_by_side_in_the_middle_and_are_never_too_wide() {
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 400.0));
        let lanes = lane_columns(area, 6, 110.0);
        assert_eq!(lanes.len(), 6);
        assert!((lanes[0].width() - 110.0).abs() < 0.01);
        assert!(
            (lanes[0].left() - (500.0 - 330.0)).abs() < 0.01
                && (lanes[5].right() - (500.0 + 330.0)).abs() < 0.01
        );
        // Many lanes share the width instead.
        assert!((lane_columns(area, 20, 90.0)[0].width() - 50.0).abs() < 0.01);
    }

    #[test]
    fn chord_names_fall_on_their_beats_in_order() {
        let mut song = crate::app::home::band_song();
        let (live, _) = audio::for_live_play(&song);
        let opt = ScheduleOptions {
            from_bar: 0,
            metronome: false,
            count_in: false,
            speed: 1.0,
            only_bars: None,
        };
        let sch = audio::build_schedule(&live, 44100.0, &opt);
        let names: Vec<String> = chord_names(&song, &sch.timeline)
            .into_iter()
            .map(|c| c.1)
            .collect();
        assert_eq!(names, ["C", "G", "Am", "F"]);
        let starts: Vec<u64> = chord_names(&song, &sch.timeline)
            .into_iter()
            .map(|c| c.0)
            .collect();
        assert!(starts.windows(2).all(|w| w[0] < w[1]));
        // A name left off the score is left off here too.
        song.tracks[2].bars[1].beats[0].chord_name_hidden = true;
        let names: Vec<String> = chord_names(&song, &sch.timeline)
            .into_iter()
            .map(|c| c.1)
            .collect();
        assert_eq!(names, ["C", "Am", "F"]);
    }

    #[test]
    fn drum_sounds_go_from_the_kick_up_through_the_kit() {
        let mut sounds = vec![51u8, 42, 38, 36, 49, 47, 99];
        sounds.sort_by_key(|p| (drum_rank(*p), *p));
        assert_eq!(sounds, vec![36, 38, 42, 47, 49, 51, 99]);
    }

    #[test]
    fn only_keyboard_fretted_and_drum_tracks_have_a_shape() {
        let song = Song::default();
        let mut tr = song.tracks[0].clone();
        tr.set_instrument(Instrument::Piano);
        assert!(shape_of(&tr) == Some(Shape::Keys));
        tr.set_instrument(Instrument::SteelGuitar);
        assert!(shape_of(&tr) == Some(Shape::Strings));
        tr.set_instrument(Instrument::Drums);
        assert!(shape_of(&tr) == Some(Shape::Drums));
        tr.set_instrument(Instrument::LeadVocals);
        assert!(shape_of(&tr).is_none());
    }
}
