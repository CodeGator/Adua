//! Drawing the contents of one bar of one track: notes, rests, stems, beams, effects.

use super::*;
use crate::num;
use egui::{Shape, epaint::QuadraticBezierShape};

pub struct BarCtx<'a> {
    pub song: &'a Song,
    pub ti: usize,
    pub bi: usize,
    pub g: Geom,
    pub y0: f32,
    pub o: Pos2,
    pub z: f32,
    pub xs: &'a [f32],
    pub ws: &'a [f32],
    pub music_font: bool,
    pub lay: &'a Layout,
    pub block: usize,
    pub lyrics: &'a std::collections::HashMap<(usize, usize), String>,
    /// The voice drawn (0 = voice 1), as a bar of its own.
    pub voice: usize,
    pub vbar: &'a Bar,
    /// More than one voice has notes in this bar.
    pub multi: bool,
    /// Draw the rhythm under the tab for this voice.
    pub rhythm: bool,
    /// Voice 1 has notes in this bar (other voices then leave dynamics to it).
    pub vbar_main_used: bool,
    /// Drawing the lower staff of a grand staff.
    pub lower: bool,
    /// Colour of notes and symbols: black, or grey for a voice not being edited.
    pub ink: Color32,
}

/// Splits a bar of a keyboard track into the notes for the upper staff (middle C
/// and up) and the lower staff. A beat with no notes on a staff is a rest there.
pub fn split_grand(track: &Track, bar: &Bar, key: i8, capo_std: bool) -> (Bar, Bar) {
    let mut up = bar.clone();
    let mut low = bar.clone();
    for (j, beat) in bar.beats.iter().enumerate() {
        let lows: Vec<bool> = beat
            .notes
            .iter()
            .map(|n| note_staff_pos(track, track.clef(), beat, key, n, capo_std) <= -3)
            .collect();
        let mut k = 0;
        up.beats[j].notes.retain(|_| {
            k += 1;
            !lows[k - 1]
        });
        let mut k = 0;
        low.beats[j].notes.retain(|_| {
            k += 1;
            lows[k - 1]
        });
    }
    (up, low)
}

/// The lower (bass clef) staff of a grand staff: its notes and rests only.
pub fn draw_lower_staff(p: &Painter, c: &BarCtx) {
    let bar = c.vbar;
    let mb = &c.song.master[c.bi];
    let g = &c.g;
    let z = c.z;
    let groups = beam_groups(bar, mb);
    for (bj, beat) in bar.beats.iter().enumerate() {
        let Some(&bx) = c.xs.get(bj) else { continue };
        let x = c.o.x + bx;
        if beat.is_rest() {
            if c.multi && c.voice > 0 {
                continue;
            }
            let shift = if c.multi {
                (if c.voice.is_multiple_of(2) { -2.0 } else { 2.0 }) * g.ls
            } else {
                0.0
            };
            draw_rest(
                p,
                Pos2::new(x, c.y0 + g.std_top + 2.0 * g.ls + shift),
                beat.dur,
                g.ls,
                c.music_font,
                c.ink,
            );
            if beat.dotted || beat.double_dot {
                p.circle_filled(
                    Pos2::new(x + 8.0 * z, c.y0 + g.std_top + 1.5 * g.ls),
                    1.5 * z,
                    c.ink,
                );
            }
            continue;
        }
        draw_std_beat(p, c, beat, bj, x, &groups);
    }
}

/// Font of a playing-technique label, in the handwritten look for the Jazz symbol style.
fn sym_font(st: &crate::style::Stylesheet, k: usize, fz: f32) -> FontId {
    let Some(sy) = st.symbols.get(k) else {
        return italic(9.0 * fz);
    };
    if st.symbol_style == 1 {
        FontSpec {
            family: "Ink Free".into(),
            ..sy.font.clone()
        }
        .id(fz)
    } else {
        sy.font.id(fz)
    }
}

fn sym_text(st: &crate::style::Stylesheet, k: usize) -> String {
    st.symbols
        .get(k)
        .map(|x| x.text.clone())
        .unwrap_or_default()
}

/// Beats that carry a running effect (let ring, palm mute). With "symbol lines
/// extend over rests", rests between two such beats carry it too.
fn run_flags(bar: &Bar, n: usize, extend: bool, has: impl Fn(&Beat) -> bool) -> Vec<bool> {
    let mut f: Vec<bool> = bar.beats.iter().take(n).map(&has).collect();
    if extend {
        for j in 0..f.len() {
            if f[j] || !bar.beats[j].is_rest() {
                continue;
            }
            let before = (0..j)
                .rev()
                .find(|&k| !bar.beats[k].is_rest())
                .map(|k| has(&bar.beats[k]))
                .unwrap_or(false);
            let after = (j + 1..f.len())
                .find(|&k| !bar.beats[k].is_rest())
                .map(|k| has(&bar.beats[k]))
                .unwrap_or(false);
            f[j] = before && after;
        }
    }
    f
}

/// The dynamic of the last note voice `voice` played before bar `bi`, however many bars of rests
/// lie between. None before the first note.
fn dynamic_before(track: &Track, bi: usize, voice: usize) -> Option<Dynamic> {
    // A repeat sign plays the bar it repeats.
    (0..bi).rev().find_map(|b| {
        track
            .played_bar(b)
            .voice(voice)
            .iter()
            .rev()
            .find(|b| !b.is_rest())
            .map(|b| b.dynamic)
    })
}

pub fn draw_bar_content(p: &Painter, c: &BarCtx) {
    let track = &c.song.tracks[c.ti];
    let bar = c.vbar;
    let mb = &c.song.master[c.bi];
    let g = &c.g;
    let z = c.z;
    let y0 = c.y0;
    let groups = beam_groups(bar, mb);
    let st = &c.song.style;
    let fz = c.lay.fz;
    let chord_font = if st.chord_style == 1 {
        FontSpec::new("Ink Free", st.font_chord.size, true, false).id(fz)
    } else {
        st.font_chord.id(fz)
    };
    let dk = st.chords_in_score_size / 9.0;
    // The first note of a track is always marked, as in Guitar Pro 8, and later ones on a change.
    let mut prev_dyn = dynamic_before(track, c.bi, c.voice);
    for (bj, beat) in bar.beats.iter().enumerate() {
        let Some(&bx) = c.xs.get(bj) else { continue };
        let x = c.o.x + bx;
        // Numbered notation shown alone has no chord names, diagrams or text, as in Guitar Pro 8.
        if !g.num_only() {
            let mut above = y0 + g.chord_y;
            if beat.has_diagram() && st.chords_in_score && !c.song.tracks[c.ti].hide_diagrams {
                let top = above - (46.0 + fingers_row(&c.song.tracks[c.ti])) * z * dk;
                draw_diagram(
                    p,
                    &c.song.tracks[c.ti],
                    beat,
                    Pos2::new(x, top),
                    z * dk,
                    st.chord_style,
                    c.ink,
                );
                if let Some(ch) = beat.chord.as_ref().filter(|_| !beat.chord_name_hidden) {
                    p.text(
                        Pos2::new(x, top - 2.0 * z),
                        Align2::CENTER_BOTTOM,
                        ch,
                        chord_font.clone(),
                        c.ink,
                    );
                }
                above = top - 16.0 * z;
            } else if let Some(ch) = beat.chord.as_ref().filter(|_| !beat.chord_name_hidden) {
                p.text(
                    Pos2::new(x, above),
                    Align2::CENTER_BOTTOM,
                    ch,
                    chord_font.clone(),
                    c.ink,
                );
                above -= 14.0 * z;
            }
            if let Some(t) = &beat.text {
                p.text(
                    Pos2::new(x - 4.0 * z, above),
                    Align2::LEFT_BOTTOM,
                    t,
                    st.font_text.id(fz),
                    c.ink,
                );
            }
        }
        // Small markings just above the top staff.
        let mut my = y0
            + if g.std {
                g.std_top - 9.0 * z
            } else {
                g.lane_top + 2.0 * z
            };
        if beat.fermata {
            let c0 = Pos2::new(x, my);
            // As Guitar Pro 7 draws them: a short one angular, a long one square, else round.
            let pts: Vec<Pos2> = match beat.fermata_kind() {
                1 => vec![
                    Pos2::new(c0.x - 6.0 * z, c0.y),
                    Pos2::new(c0.x, c0.y - 6.0 * z),
                    Pos2::new(c0.x + 6.0 * z, c0.y),
                ],
                2 => vec![
                    Pos2::new(c0.x - 6.0 * z, c0.y),
                    Pos2::new(c0.x - 6.0 * z, c0.y - 5.0 * z),
                    Pos2::new(c0.x + 6.0 * z, c0.y - 5.0 * z),
                    Pos2::new(c0.x + 6.0 * z, c0.y),
                ],
                _ => (0..=12)
                    .map(|i| {
                        let a = std::f32::consts::PI * i as f32 / 12.0;
                        Pos2::new(c0.x - a.cos() * 6.0 * z, c0.y - a.sin() * 5.0 * z)
                    })
                    .collect(),
            };
            p.add(Shape::line(pts, PStroke::new(1.3 * z, c.ink)));
            p.circle_filled(Pos2::new(c0.x, c0.y - 1.0 * z), 1.3 * z, c.ink);
            my -= 9.0 * z;
        }
        if beat.pick != PickStroke::None {
            if beat.pick == PickStroke::Down {
                let r = Rect::from_center_size(Pos2::new(x, my), Vec2::new(8.0 * z, 6.0 * z));
                p.line_segment(
                    [r.left_bottom(), r.left_top()],
                    PStroke::new(1.2 * z, c.ink),
                );
                p.line_segment([r.left_top(), r.right_top()], PStroke::new(2.2 * z, c.ink));
                p.line_segment(
                    [r.right_top(), r.right_bottom()],
                    PStroke::new(1.2 * z, c.ink),
                );
            } else {
                p.line_segment(
                    [
                        Pos2::new(x - 4.0 * z, my - 4.0 * z),
                        Pos2::new(x, my + 3.0 * z),
                    ],
                    PStroke::new(1.2 * z, c.ink),
                );
                p.line_segment(
                    [
                        Pos2::new(x, my + 3.0 * z),
                        Pos2::new(x + 4.0 * z, my - 4.0 * z),
                    ],
                    PStroke::new(1.2 * z, c.ink),
                );
            }
            my -= 10.0 * z;
        }
        if beat.technique != Technique::None {
            let (lab, f) = match beat.technique {
                Technique::Tap => ("T".to_string(), bold(10.5 * fz)),
                Technique::Slap => (
                    sym_text(st, crate::style::SYM_SLAP),
                    sym_font(st, crate::style::SYM_SLAP, fz),
                ),
                _ => (
                    sym_text(st, crate::style::SYM_POP),
                    sym_font(st, crate::style::SYM_POP, fz),
                ),
            };
            p.text(Pos2::new(x, my), Align2::CENTER_CENTER, lab, f, c.ink);
            my -= 11.0 * z;
        }
        if beat.fade_in {
            p.line_segment(
                [
                    Pos2::new(x - 2.0 * z, my),
                    Pos2::new(x + 10.0 * z, my - 3.5 * z),
                ],
                PStroke::new(1.0 * z, c.ink),
            );
            p.line_segment(
                [
                    Pos2::new(x - 2.0 * z, my),
                    Pos2::new(x + 10.0 * z, my + 3.5 * z),
                ],
                PStroke::new(1.0 * z, c.ink),
            );
            my -= 10.0 * z;
        }
        if beat.ottava != 0 && (bj == 0 || bar.beats[bj - 1].ottava != beat.ottava) {
            let lab = match beat.ottava {
                2 => "15ma",
                1 => "8va",
                -1 => "8vb",
                _ => "15mb",
            };
            p.text(
                Pos2::new(x - 4.0 * z, my),
                Align2::LEFT_CENTER,
                lab,
                serif_bi(11.0 * z),
                c.ink,
            );
        }
        draw_beat_marks(p, c, beat, bj, x, &mut my);
        let _ = my;
        if let Some(l) = if c.voice == 0 {
            c.lyrics.get(&(c.bi, bj))
        } else {
            None
        }
        .or(beat.lyric.as_ref())
        {
            if st.lyrics_pos == 1 {
                p.text(
                    Pos2::new(x, y0 + g.chord_y + 9.0 * z),
                    Align2::CENTER_CENTER,
                    l,
                    st.font_lyrics.id(fz),
                    c.ink,
                );
            } else if st.lyrics_pos == 0 {
                p.text(
                    Pos2::new(x, y0 + g.bottom - 9.0 * z),
                    Align2::CENTER_CENTER,
                    l,
                    st.font_lyrics.id(fz),
                    c.ink,
                );
            }
        }
        if beat.is_rest() {
            // A 0 in the numbered lane, which shows voice 1.
            draw_rest_beat(p, c, beat, bj, x, &groups);
            continue;
        }
        draw_hairpin(p, c, beat, bj, x);
        if prev_dyn != Some(beat.dynamic)
            && (c.voice == 0 || !c.vbar_main_used)
            && !st.hide_dynamics
        {
            draw_dynamic(p, c, beat, x);
        }
        prev_dyn = Some(beat.dynamic);
        if beat.fx.slash {
            draw_slash(p, c, beat, x);
            continue;
        }
        if beat.fx.arpeggio != 0 {
            draw_arpeggio(p, c, beat, x);
        }
        if g.std {
            draw_std_beat(p, c, beat, bj, x, &groups);
        }
        if g.tab {
            draw_tab_beat(p, c, beat, bj, x);
        }
        if g.num && c.voice == 0 {
            draw_num_beat(p, c, beat, bj, x, &groups);
        }
    }
    if g.tab {
        if c.rhythm {
            draw_tab_rhythm(p, c, bar, &groups);
        }
        draw_runs(p, c, bar);
    }
    // Guitar Pro 8 writes no "let ring" over numbered notation shown alone.
    if !g.num_only() {
        draw_let_ring(p, c, bar);
    }
}

fn draw_rest_beat(p: &Painter, c: &BarCtx, beat: &Beat, bj: usize, x: f32, groups: &[Vec<usize>]) {
    let g = &c.g;
    let z = c.z;
    let y0 = c.y0;
    let st = &c.song.style;
    if g.num && c.voice == 0 {
        draw_num_beat(p, c, beat, bj, x, groups);
    }
    if c.multi && c.voice > 0 && !g.std {
        return;
    }
    let shift = if c.multi {
        (if c.voice.is_multiple_of(2) { -2.0 } else { 2.0 }) * g.ls
    } else {
        0.0
    };
    if g.std {
        draw_rest(
            p,
            Pos2::new(x, y0 + g.std_top + 2.0 * g.ls + shift),
            beat.dur,
            g.ls,
            c.music_font,
            c.ink,
        );
        if beat.dotted || beat.double_dot {
            p.circle_filled(
                Pos2::new(x + 8.0 * z, y0 + g.std_top + 1.5 * g.ls),
                1.5 * z,
                c.ink,
            );
        }
        if beat.double_dot {
            p.circle_filled(
                Pos2::new(x + 12.0 * z, y0 + g.std_top + 1.5 * g.ls),
                1.5 * z,
                c.ink,
            );
        }
    } else if g.tab {
        let mid = Pos2::new(x, y0 + g.tab_top + (g.strings as f32 - 1.0) * g.ts * 0.5);
        if st.dash_quarter_rest && beat.dur == Dur::Quarter {
            p.line_segment(
                [Pos2::new(x - 4.0 * z, mid.y), Pos2::new(x + 4.0 * z, mid.y)],
                PStroke::new(1.6 * z, c.ink),
            );
        } else {
            draw_rest(p, mid, beat.dur, g.ls, c.music_font, c.ink);
        }
    }
}

fn draw_hairpin(p: &Painter, c: &BarCtx, beat: &Beat, bj: usize, x: f32) {
    let g = &c.g;
    let z = c.z;
    let y0 = c.y0;
    let bar = c.vbar;
    let bx = c.xs.get(bj).copied().unwrap_or_default();
    if beat.hairpin != Hairpin::None && (bj == 0 || bar.beats[bj - 1].hairpin != beat.hairpin) {
        let mut e = bj;
        while e + 1 < bar.beats.len() && bar.beats[e + 1].hairpin == beat.hairpin {
            e += 1;
        }
        let x0 = x + 12.0 * z;
        let x1 = (c.o.x
            + c.xs.get(e).copied().unwrap_or(bx)
            + c.ws.get(e).copied().unwrap_or(20.0) * 0.55)
            .max(x0 + 16.0 * z);
        let hy = if g.std {
            y0 + g.std_top + 4.0 * g.ls + 22.0 * z
        } else {
            y0 + g.rhythm_top + 30.0 * z
        };
        let (open_x, tip_x) = if beat.hairpin == Hairpin::Crescendo {
            (x1, x0)
        } else {
            (x0, x1)
        };
        p.line_segment(
            [Pos2::new(tip_x, hy), Pos2::new(open_x, hy - 4.0 * z)],
            PStroke::new(1.0 * z, c.ink),
        );
        p.line_segment(
            [Pos2::new(tip_x, hy), Pos2::new(open_x, hy + 4.0 * z)],
            PStroke::new(1.0 * z, c.ink),
        );
    }
}

fn draw_dynamic(p: &Painter, c: &BarCtx, beat: &Beat, x: f32) {
    let g = &c.g;
    let z = c.z;
    let y0 = c.y0;
    let track = &c.song.tracks[c.ti];
    let mb = &c.song.master[c.bi];
    let lowest = std_positions(
        track,
        track.clef_at(c.bi),
        beat,
        mb.key,
        c.song.style.capo_affects_std,
    )
    .iter()
    .map(|x| x.0)
    .min()
    .unwrap_or(0);
    let mut dy = y0 + g.std_top + 4.0 * g.ls + 22.0 * z;
    if lowest < 0 {
        dy = dy.max(y0 + g.std_top + 4.0 * g.ls - lowest as f32 * g.ls * 0.5 + 10.0 * z);
    }
    if !g.std {
        dy = y0 + g.rhythm_top + 30.0 * z;
    }
    p.text(
        Pos2::new(x - 2.0 * z, dy),
        Align2::LEFT_CENTER,
        beat.dynamic.label(),
        serif_bi(14.0 * z),
        c.ink,
    );
}

/// The note numbered 1 in a key (a minor key uses its relative major), such as "G" for one sharp.
pub fn jianpu_tonic(key: i8) -> &'static str {
    const NAMES: [&str; 15] = [
        "Cb", "Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#",
    ];
    NAMES[(key.clamp(-7, 7) + 7) as usize]
}

/// Numbered (jianpu) notation of a pitch: the scale degree (1 to 7) counted from the key's
/// tonic (a minor key uses its relative major, so its tonic is 6), sharps (1, 2) or flats (-1,
/// -2) against the key, and the octave: 0 is the one starting at the tonic at or above middle C,
/// dots go above or below. The number follows the letter the note is written with, as in Guitar
/// Pro 8: an F natural in G major is a flat 7. `spell` is the note's own choice of letter.
pub fn jianpu_degree(pitch: i32, spell: u8, key: i8) -> (u8, i8, i32) {
    // A note of the key, left to spell itself, is a plain number.
    if spell == 0
        && let Some(degree) =
            (1..=7).find(|&d| (pitch - jianpu_pitch(d, key, 0)).rem_euclid(12) == 0)
    {
        return (
            degree,
            0,
            (pitch - jianpu_pitch(degree, key, 0)).div_euclid(12),
        );
    }
    let tonic = (key as i32 * 7).rem_euclid(12);
    // The tonic's letter: a fifth up for each sharp, from C.
    let tonic_letter = (key as i32 * 4).rem_euclid(7);
    let (written, alter) = note_spelling(pitch, spell, key);
    let letter = written.rem_euclid(7);
    let degree = num::fit::<u8>((letter - tonic_letter).rem_euclid(7)) + 1;
    let accidental = alter - key_alter(key, letter);
    // The octave is that of the number without its sharp or flat.
    let octave = (pitch - accidental as i32 - (60 + tonic)).div_euclid(12);
    (degree, accidental, octave)
}

/// The pitch of a number (1 to 7) in a key and octave: `jianpu_degree` the other way round.
pub fn jianpu_pitch(degree: u8, key: i8, octave: i32) -> i32 {
    const STEPS: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
    60 + (key as i32 * 7).rem_euclid(12) + 12 * octave + STEPS[(degree.clamp(1, 7) - 1) as usize]
}

/// One beat in the numbered lane, as Guitar Pro 8 draws it: the degree of the note on the beat's
/// lowest string (a chord shows one digit only), a 0 for a rest, underlines for eighths and shorter, dashes for
/// half and whole notes, a dot for a dotted one, a small digit for a grace note, an arc over a
/// slur (hammer-on or legato) or a tie, and a curved bracket over a tuplet.
fn draw_num_beat(p: &Painter, c: &BarCtx, beat: &Beat, bj: usize, x: f32, groups: &[Vec<usize>]) {
    let g = &c.g;
    let z = c.z;
    let track = &c.song.tracks[c.ti];
    let key = written_key(c.song.master[c.bi].key, track.written_shift());
    let font = egui::FontId::proportional(13.0 * z);
    let small = egui::FontId::proportional(8.5 * z);
    let base = c.y0 + g.num_y();
    let under = beat.dur.index().saturating_sub(2);
    let ytop = base + 8.5 * z;
    // With no staff or tab to carry them, accents and trills go over the digit.
    if g.num_only() {
        if beat.notes.iter().any(|n| n.accent) {
            p.text(
                Pos2::new(x, base - 19.0 * z),
                Align2::CENTER_CENTER,
                ">",
                bold(11.0 * z),
                c.ink,
            );
        }
        if beat.notes.iter().any(|n| n.trill > 0) {
            p.text(
                Pos2::new(x, base - 19.0 * z),
                Align2::CENTER_CENTER,
                "tr",
                serif_bi(11.0 * z),
                c.ink,
            );
        }
    }
    let next_x = c.xs.get(bj + 1).map(|nx| c.o.x + nx);
    // A chord shows the note on its lowest string, which is the first one Guitar Pro 8 lists.
    match beat.notes.iter().max_by_key(|n| n.string) {
        None => {
            p.text(
                Pos2::new(x, base),
                Align2::CENTER_CENTER,
                "0",
                font.clone(),
                c.ink,
            );
        }
        Some(n) => {
            // The number and its dots are of the note as written (a guitar's an octave above the
            // sound), as in Guitar Pro 8.
            let written = |n: &Note| track.pitch(n) as i32 + track.written_shift();
            let (d, acc, oct) = jianpu_degree(written(n), n.spell, key);
            let sign = |a: i8| {
                if a > 0 {
                    "#".repeat(a as usize)
                } else {
                    "b".repeat(a.unsigned_abs() as usize)
                }
            };
            if let Some(f) = n.grace {
                // A grace note: a small digit just before. Its underline runs into the beat's own.
                let gp = written(&Note {
                    fret: f,
                    grace: None,
                    ..n.clone()
                });
                let (gd, gacc, _) = jianpu_degree(gp, 0, key);
                let gx = x - 11.0 * z;
                p.text(
                    Pos2::new(gx, base),
                    Align2::CENTER_CENTER,
                    gd.to_string(),
                    egui::FontId::proportional(9.0 * z),
                    c.ink,
                );
                if gacc != 0 {
                    p.text(
                        Pos2::new(gx - 5.0 * z, base - 2.0 * z),
                        Align2::CENTER_CENTER,
                        sign(gacc),
                        egui::FontId::proportional(6.5 * z),
                        c.ink,
                    );
                }
                let end = if under > 0 { x - 5.5 * z } else { gx + 3.5 * z };
                p.line_segment(
                    [Pos2::new(gx - 3.5 * z, ytop), Pos2::new(end, ytop)],
                    PStroke::new(1.0 * z, c.ink),
                );
            }
            p.text(
                Pos2::new(x, base),
                Align2::CENTER_CENTER,
                d.to_string(),
                font.clone(),
                c.ink,
            );
            if acc != 0 {
                p.text(
                    Pos2::new(x - 6.5 * z, base - 2.0 * z),
                    Align2::CENTER_CENTER,
                    sign(acc),
                    small,
                    c.ink,
                );
            }
            // A tie: an arc from this number to the tied one, which is written again.
            if let Some((nx, to)) = next_note_x(c, bj, n.string)
                && to.tie
            {
                let (a, b) = (Pos2::new(x, base - 9.0 * z), Pos2::new(nx, base - 9.0 * z));
                p.add(QuadraticBezierShape::from_points_stroke(
                    [a, Pos2::new((a.x + b.x) * 0.5, a.y - 9.0 * z), b],
                    false,
                    Color32::TRANSPARENT,
                    PStroke::new(0.9 * z, c.ink),
                ));
            }
            let dots = oct.unsigned_abs() as usize;
            for i in 0..dots {
                let dy = if oct > 0 {
                    -8.5 * z - i as f32 * 3.5 * z
                } else {
                    9.0 * z + 3.5 * z * under as f32 + 1.5 * z + i as f32 * 3.5 * z
                };
                p.circle_filled(Pos2::new(x, base + dy), 1.1 * z, c.ink);
            }
            // A slur (hammer-on or legato): an arc over this digit and the next note's span.
            if (n.hammer || n.fx.legato)
                && let Some(nx) = next_x
            {
                let width = c.ws.get(bj + 1).copied().unwrap_or(20.0 * z);
                let (a, b) = (
                    Pos2::new(x - 2.0 * z, base - 14.0 * z),
                    Pos2::new(nx + width - 5.0 * z, base - 14.0 * z),
                );
                p.add(QuadraticBezierShape::from_points_stroke(
                    [a, Pos2::new((a.x + b.x) * 0.5, a.y - 8.0 * z), b],
                    false,
                    Color32::TRANSPARENT,
                    PStroke::new(0.9 * z, c.ink),
                ));
            }
        }
    }
    let joined = groups
        .iter()
        .find(|gr| gr.contains(&bj))
        .is_some_and(|gr| gr.contains(&(bj + 1)));
    for u in 0..under {
        let y = ytop + u as f32 * 3.0 * z;
        let next_has = c
            .vbar
            .beats
            .get(bj + 1)
            .is_some_and(|b| b.dur.index().saturating_sub(2) > u);
        let end = match next_x {
            Some(nx) if joined && next_has => nx - 5.5 * z,
            _ => x + 5.5 * z,
        };
        p.line_segment(
            [Pos2::new(x - 5.5 * z, y), Pos2::new(end, y)],
            PStroke::new(1.0 * z, c.ink),
        );
    }
    let dashes = match beat.dur {
        Dur::Whole => 3,
        Dur::Half => 1,
        _ => 0,
    };
    // The dashes share out the note's whole span, so one for a half note sits halfway to the next beat.
    let span = match next_x {
        Some(nx) => nx - x,
        None => {
            c.ws.get(bj)
                .copied()
                .unwrap_or(24.0 * z * (dashes + 1) as f32)
        }
    };
    for i in 1..=dashes {
        let dx = span * i as f32 / (dashes + 1) as f32;
        p.text(
            Pos2::new(x + dx, base),
            Align2::CENTER_CENTER,
            "\u{2013}",
            font.clone(),
            c.ink,
        );
    }
    let dots = beat.dotted as usize + beat.double_dot as usize;
    for i in 0..dots {
        p.circle_filled(
            Pos2::new(x + 8.0 * z + i as f32 * 3.5 * z, base + 2.0 * z),
            1.2 * z,
            c.ink,
        );
    }
    // A tuplet: a curved bracket with its number over the whole run, drawn once at the run's start.
    let beats = &c.vbar.beats;
    if beat.tuplet > 0 && (bj == 0 || beats[bj - 1].tuplet != beat.tuplet) {
        let mut e = bj;
        while e + 1 < beats.len()
            && beats[e + 1].tuplet == beat.tuplet
            && e + 1 - bj < beat.tuplet as usize
        {
            e += 1;
        }
        let x0 = x - 6.0 * z;
        let x1 = c.o.x + c.xs.get(e).copied().unwrap_or(c.xs[bj]) + 6.0 * z;
        let ty = base - 13.0 * z;
        let mid = (x0 + x1) * 0.5;
        let s = PStroke::new(0.9 * z, c.ink);
        for (from, to) in [(x0, mid - 5.0 * z), (x1, mid + 5.0 * z)] {
            let pts = [
                Pos2::new(from, ty + 3.0 * z),
                Pos2::new(from + (to - from) * 0.15, ty - 1.5 * z),
                Pos2::new(to, ty - 1.5 * z),
            ];
            p.add(QuadraticBezierShape::from_points_stroke(
                pts,
                false,
                Color32::TRANSPARENT,
                s,
            ));
        }
        p.text(
            Pos2::new(mid, ty - 1.0 * z),
            Align2::CENTER_CENTER,
            beat.tuplet.to_string(),
            italic(9.0 * z),
            c.ink,
        );
    }
}

pub fn draw_small_note(p: &Painter, c: Pos2, z: f32, ink: Color32) {
    notehead(p, Pos2::new(c.x, c.y + 4.0 * z), z * 0.8, true, ink);
    p.line_segment(
        [
            Pos2::new(c.x + 3.4 * z, c.y + 3.0 * z),
            Pos2::new(c.x + 3.4 * z, c.y - 9.0 * z),
        ],
        PStroke::new(1.1 * z, ink),
    );
}

pub fn notehead(p: &Painter, c: Pos2, z: f32, filled: bool, ink: Color32) {
    let rx = 4.4 * z;
    let ry = 3.1 * z;
    let rot: f32 = -0.35;
    let (sn, cs) = rot.sin_cos();
    let pts: Vec<Pos2> = (0..20)
        .map(|i| {
            let a = i as f32 / 20.0 * std::f32::consts::TAU;
            let (x, y) = (a.cos() * rx, a.sin() * ry);
            Pos2::new(c.x + x * cs - y * sn, c.y + x * sn + y * cs)
        })
        .collect();
    if filled {
        p.add(Shape::convex_polygon(pts, ink, PStroke::NONE));
    } else {
        p.add(Shape::closed_line(pts, PStroke::new(1.4 * z, ink)));
    }
}

/// The sign for a tap on the body: a small star.
fn golpe_sign(p: &Painter, c: Pos2, z: f32, ink: Color32) {
    for k in 0..3 {
        let (sn, cs) = (k as f32 * std::f32::consts::PI / 3.0).sin_cos();
        let d = Vec2::new(sn, cs) * 3.5 * z;
        p.line_segment([c - d, c + d], PStroke::new(1.0 * z, ink));
    }
}

/// The head of a drum note. Heads with a filled shape are hollow on half and whole notes.
pub fn drum_head(p: &Painter, c: Pos2, z: f32, head: DrumHead, filled: bool, ink: Color32) {
    let at = |x: f32, y: f32| c + Vec2::new(x, y) * z;
    let line = |a: (f32, f32), b: (f32, f32), w: f32| {
        p.line_segment([at(a.0, a.1), at(b.0, b.1)], PStroke::new(w * z, ink));
    };
    let cross = |r: f32, w: f32| {
        line((-r, -r), (r, r), w);
        line((-r, r), (r, -r), w);
    };
    match head {
        DrumHead::Normal => notehead(p, c, z, filled, ink),
        DrumHead::Null => {}
        DrumHead::Cross => cross(3.5, 1.3),
        DrumHead::Diamond => {
            p.add(Shape::closed_line(
                vec![at(-4.0, 0.0), at(0.0, -3.8), at(4.0, 0.0), at(0.0, 3.8)],
                PStroke::new(1.2 * z, ink),
            ));
        }
        DrumHead::CircleSlash => {
            p.circle_stroke(c, 4.0 * z, PStroke::new(1.1 * z, ink));
            line((-2.8, 2.8), (2.8, -2.8), 1.1);
        }
        DrumHead::CircleCross => {
            p.circle_stroke(c, 4.0 * z, PStroke::new(1.1 * z, ink));
            cross(2.8, 1.0);
        }
        DrumHead::HeavyCross => cross(3.6, 2.4),
        DrumHead::Slashed => {
            notehead(p, c, z, filled, ink);
            line((-5.5, 5.0), (5.5, -5.0), 1.1);
        }
        DrumHead::China => {
            cross(3.4, 2.4);
            line((-4.6, -3.6), (0.0, -7.0), 1.4);
            line((0.0, -7.0), (4.6, -3.6), 1.4);
        }
        DrumHead::Triangle => {
            let pts = vec![at(0.0, -4.6), at(4.8, 3.4), at(-4.8, 3.4)];
            if filled {
                p.add(Shape::convex_polygon(pts, ink, PStroke::NONE));
            } else {
                p.add(Shape::closed_line(pts, PStroke::new(1.3 * z, ink)));
            }
        }
    }
}

/// A drum sound's head with the sign that goes with it.
pub fn drum_note(
    p: &Painter,
    c: Pos2,
    z: f32,
    sound: u8,
    head: DrumHead,
    filled: bool,
    ink: Color32,
) {
    drum_head(p, c, z, head, filled, ink);
    let at = |x: f32, y: f32| c + Vec2::new(x, y) * z;
    let s = PStroke::new(0.9 * z, ink);
    match drum_sign(sound) {
        None => {}
        Some(DrumSign::Edge) => {
            p.line_segment([at(-5.0, -6.5), at(0.5, -6.5)], s);
            p.line_segment([at(0.5, -6.5), at(5.0, -11.0)], s);
            p.circle_filled(at(-2.2, -6.5), 1.1 * z, ink);
        }
        Some(DrumSign::Choke) => {
            p.circle_filled(at(0.0, -7.5), 1.4 * z, ink);
        }
        Some(DrumSign::UpBow) => {
            // A V over the head, or under it.
            let y = if drum_sign_below(sound) { 8.0 } else { -15.0 };
            p.line_segment([at(-3.0, y), at(0.0, y + 7.0)], s);
            p.line_segment([at(0.0, y + 7.0), at(3.0, y)], s);
        }
        Some(DrumSign::DownBow) => {
            // A bracket open downwards, its top heavy.
            p.line_segment([at(-3.5, -14.0), at(-3.5, -8.0)], s);
            p.line_segment([at(3.5, -14.0), at(3.5, -8.0)], s);
            p.line_segment(
                [at(-3.5, -13.0), at(3.5, -13.0)],
                PStroke::new(2.4 * z, ink),
            );
        }
        // The thumb's is drawn under the staff, with the beat.
        Some(DrumSign::Golpe) if !drum_sign_below(sound) => golpe_sign(p, at(0.0, -8.0), z, ink),
        Some(DrumSign::Golpe) => {}
        Some(DrumSign::Muted) => {
            for side in [-1.0, 1.0] {
                p.add(QuadraticBezierShape::from_points_stroke(
                    [
                        at(side * 5.5, -5.0),
                        at(side * 8.5, 0.0),
                        at(side * 5.5, 5.0),
                    ],
                    false,
                    Color32::TRANSPARENT,
                    s,
                ));
            }
        }
    }
}

pub fn repeat_dots(p: &Painter, g: &Geom, y0: f32, x: f32, z: f32, ink: Color32) {
    for (st, _) in g.std_staves() {
        p.circle_filled(Pos2::new(x, y0 + st + 1.5 * g.ls), 1.7 * z, ink);
        p.circle_filled(Pos2::new(x, y0 + st + 2.5 * g.ls), 1.7 * z, ink);
    }
    if g.tab {
        let mid = g.tab_top + (g.strings as f32 - 1.0) * g.ts * 0.5;
        p.circle_filled(Pos2::new(x, y0 + mid - g.ts * 0.5), 1.7 * z, ink);
        p.circle_filled(Pos2::new(x, y0 + mid + g.ts * 0.5), 1.7 * z, ink);
    }
    if g.num_only() {
        let mid = y0 + g.num_y();
        p.circle_filled(Pos2::new(x, mid - 5.0 * z), 1.7 * z, ink);
        p.circle_filled(Pos2::new(x, mid + 5.0 * z), 1.7 * z, ink);
    }
}

pub fn clef(p: &Painter, pos: Pos2, g: &Geom, cl: Clef, music_font: bool, ink: Color32) {
    let ls = g.ls;
    let bass = cl.is_bass();
    if cl == Clef::Percussion {
        // Two thick bars in the middle of the staff.
        for dx in [-3.0, 3.0] {
            p.rect_filled(
                Rect::from_min_max(
                    Pos2::new(pos.x + dx * g.z - 1.6 * g.z, pos.y + 1.0 * ls),
                    Pos2::new(pos.x + dx * g.z + 1.6 * g.z, pos.y + 3.0 * ls),
                ),
                0.0,
                ink,
            );
        }
        return;
    }
    // The octave sign set on the clef, over or under it.
    if let Clef::Set { ottava, .. } = cl
        && ottava != 0
    {
        let y = if ottava > 0 {
            pos.y - 14.0 * g.z
        } else {
            pos.y + 4.0 * ls + 18.0 * g.z
        };
        let label = if ottava.abs() == 1 { "8" } else { "15" };
        p.text(
            Pos2::new(pos.x, y),
            Align2::CENTER_CENTER,
            label,
            fid(8.0 * g.z),
            ink,
        );
    }
    // The instrument's own octave (guitars and basses sound an octave under what is written).
    let under = match cl {
        // An 8 only where the transposition is an octave or more.
        Clef::Set { shift, .. } => shift >= 12,
        _ => cl.shift() != 0,
    };
    // A C clef is centred on the line of middle C.
    if let Some(line) = match cl.sign() {
        ClefSign::C3 => Some(2.0),
        ClefSign::C4 => Some(1.0),
        _ => None,
    } {
        let y = pos.y + line * ls;
        if music_font {
            p.text(
                Pos2::new(pos.x, y),
                Align2::CENTER_CENTER,
                "\u{1D121}",
                music(ls * 4.2),
                ink,
            );
        } else {
            p.text(
                Pos2::new(pos.x, y),
                Align2::CENTER_CENTER,
                "C",
                bold(ls * 3.0),
                ink,
            );
        }
        if under {
            p.text(
                Pos2::new(pos.x, pos.y + 4.0 * ls + 10.0 * g.z),
                Align2::CENTER_CENTER,
                "8",
                fid(8.0 * g.z),
                ink,
            );
        }
        return;
    }
    if music_font {
        if bass {
            p.text(
                Pos2::new(pos.x, pos.y + 1.0 * ls),
                Align2::CENTER_CENTER,
                "\u{1D122}",
                music(ls * 4.2),
                ink,
            );
        } else {
            p.text(
                Pos2::new(pos.x, pos.y + 2.2 * ls),
                Align2::CENTER_CENTER,
                "\u{1D11E}",
                music(ls * 5.6),
                ink,
            );
        }
        if under {
            p.text(
                Pos2::new(pos.x, pos.y + 4.0 * ls + 10.0 * g.z),
                Align2::CENTER_CENTER,
                "8",
                fid(8.0 * g.z),
                ink,
            );
        }
    } else {
        p.text(
            Pos2::new(pos.x, pos.y + 2.0 * ls),
            Align2::CENTER_CENTER,
            if bass { "F" } else { "G" },
            bold(ls * 3.5),
            ink,
        );
    }
}

pub fn draw_rest(p: &Painter, c: Pos2, d: Dur, ls: f32, music_font: bool, ink: Color32) {
    match d {
        Dur::Whole => {
            p.rect_filled(
                Rect::from_min_size(
                    Pos2::new(c.x - 4.0 * ls / 7.5, c.y - ls),
                    Vec2::new(8.0 * ls / 7.5, ls * 0.5),
                ),
                0.0,
                ink,
            );
        }
        Dur::Half => {
            p.rect_filled(
                Rect::from_min_size(
                    Pos2::new(c.x - 4.0 * ls / 7.5, c.y - ls * 0.5),
                    Vec2::new(8.0 * ls / 7.5, ls * 0.5),
                ),
                0.0,
                ink,
            );
        }
        _ => {
            if music_font {
                let ch = match d {
                    Dur::Quarter => "\u{1D13D}",
                    Dur::Eighth => "\u{1D13E}",
                    Dur::Sixteenth => "\u{1D13F}",
                    Dur::ThirtySecond => "\u{1D140}",
                    _ => "\u{1D141}",
                };
                p.text(
                    Pos2::new(c.x, c.y),
                    Align2::CENTER_CENTER,
                    ch,
                    music(ls * 4.0),
                    ink,
                );
            } else {
                let s = PStroke::new(1.6, ink);
                p.line_segment(
                    [
                        Pos2::new(c.x - 2.0, c.y - 1.5 * ls),
                        Pos2::new(c.x + 2.0, c.y - 0.5 * ls),
                    ],
                    s,
                );
                p.line_segment(
                    [
                        Pos2::new(c.x + 2.0, c.y - 0.5 * ls),
                        Pos2::new(c.x - 2.0, c.y + 0.5 * ls),
                    ],
                    s,
                );
                p.line_segment(
                    [
                        Pos2::new(c.x - 2.0, c.y + 0.5 * ls),
                        Pos2::new(c.x + 2.0, c.y + 1.4 * ls),
                    ],
                    s,
                );
            }
        }
    }
}

/// Groups of beat indices joined by beams (one group per beat unit of the bar).
pub fn beam_groups(bar: &Bar, mb: &MasterBar) -> Vec<Vec<usize>> {
    let unit = if mb.den == 8 && mb.num.is_multiple_of(3) {
        QUARTER * 3 / 2
    } else {
        QUARTER
    };
    let mut groups = vec![];
    let mut cur: Vec<usize> = vec![];
    let mut tick = 0u32;
    let mut cur_unit = u32::MAX;
    for (i, b) in bar.beats.iter().enumerate() {
        let u = tick / unit;
        let beamable = b.dur.flags() > 0 && !b.is_rest();
        if !beamable || (u != cur_unit && b.fx.beam != 1) || b.fx.beam == 2 {
            if cur.len() > 1 {
                groups.push(std::mem::take(&mut cur));
            }
            cur.clear();
        }
        if beamable {
            if cur.is_empty() {
                cur_unit = u;
            }
            cur.push(i);
        }
        tick += b.ticks();
    }
    if cur.len() > 1 {
        groups.push(cur);
    }
    groups
}

/// Diatonic step number and alteration (-1, 0, 1) for a midi pitch.
fn spell(p: i32, flats: bool) -> (i32, i8) {
    const SH: [(i32, i8); 12] = [
        (0, 0),
        (0, 1),
        (1, 0),
        (1, 1),
        (2, 0),
        (3, 0),
        (3, 1),
        (4, 0),
        (4, 1),
        (5, 0),
        (5, 1),
        (6, 0),
    ];
    const FL: [(i32, i8); 12] = [
        (0, 0),
        (1, -1),
        (1, 0),
        (2, -1),
        (2, 0),
        (3, 0),
        (4, -1),
        (4, 0),
        (5, -1),
        (5, 0),
        (6, -1),
        (6, 0),
    ];
    let oct = p.div_euclid(12) - 1;
    let (l, a) = if flats {
        FL[p.rem_euclid(12) as usize]
    } else {
        SH[p.rem_euclid(12) as usize]
    };
    (oct * 7 + l, a)
}

/// Diatonic step and alteration (-2 to 2) of a note's pitch under its spelling choice
/// (0 automatic, 1 sharp, 2 flat, 3 double flat, 4 double sharp). A double sign needs a
/// natural note two semitones away; otherwise the note is written with a plain sign.
fn note_spelling(pitch: i32, spell_choice: u8, key: i8) -> (i32, i8) {
    let double = |from: i32, alter: i8, plain_flats: bool| {
        let (d, a) = spell(from, false);
        if a == 0 {
            (d, alter)
        } else {
            spell(pitch, plain_flats)
        }
    };
    match spell_choice {
        1 => spell(pitch, false),
        2 => spell(pitch, true),
        3 => double(pitch + 2, -2, true),
        4 => double(pitch - 2, 2, false),
        _ => spell(pitch, key < 0),
    }
}

const SHARP_ORDER: [i32; 7] = [3, 0, 4, 1, 5, 2, 6];
const FLAT_ORDER: [i32; 7] = [6, 2, 5, 1, 4, 0, 3];

/// The alteration a key signature gives to a letter (0 = C ... 6 = B).
pub fn key_alter(key: i8, letter: i32) -> i8 {
    if key > 0 && SHARP_ORDER[..(key as usize).min(7)].contains(&letter) {
        1
    } else if key < 0 && FLAT_ORDER[..((-key) as usize).min(7)].contains(&letter) {
        -1
    } else {
        0
    }
}

/// Staff positions of the key signature's accidentals on a treble staff.
pub fn key_positions(key: i8) -> Vec<i32> {
    const SH: [i32; 7] = [8, 5, 9, 6, 3, 7, 4];
    const FL: [i32; 7] = [4, 7, 3, 6, 2, 5, 1];
    if key > 0 {
        SH[..(key as usize).min(7)].to_vec()
    } else {
        FL[..((-key) as usize).min(7)].to_vec()
    }
}

/// Staff positions of a key signature's accidentals in a clef.
pub fn key_positions_on(key: i8, sign: ClefSign) -> Vec<i32> {
    match sign {
        ClefSign::G2 => key_positions(key),
        ClefSign::F4 => key_positions(key).iter().map(|p| p - 2).collect(),
        ClefSign::C3 => key_positions(key).iter().map(|p| p - 1).collect(),
        // The tenor clef starts its sharps low, to stay on the staff.
        ClefSign::C4 if key > 0 => [2, 6, 3, 7, 4, 8, 5][..(key as usize).min(7)].to_vec(),
        ClefSign::C4 => key_positions(key).iter().map(|p| p + 1).collect(),
    }
}

/// Staff position, accidental to show (0 none, 1 sharp, -1 flat, 2 double sharp,
/// -2 double flat, 3 natural) and note.
/// `capo_std`: a capo changes the written notes (a stylesheet choice).
fn std_positions<'a>(
    track: &Track,
    cl: Clef,
    beat: &'a Beat,
    key: i8,
    capo_std: bool,
) -> Vec<(i32, i8, &'a Note)> {
    let bottom = cl.bottom();
    let key = written_key(key, cl.shift());
    beat.notes
        .iter()
        .map(|n| {
            if cl == Clef::Percussion {
                return (drum_staff_pos(track.pitch(n)).0, 0, n);
            }
            let capo = if capo_std {
                0
            } else {
                track.capo_at(n.string as usize) as i32
            };
            let pitch = track.pitch(n) as i32 - capo + cl.shift() - 12 * beat.ottava as i32;
            let (d, alter) = note_spelling(pitch, n.spell, key);
            let ka = key_alter(key, d.rem_euclid(7));
            let shown = if alter == ka {
                0
            } else if alter == 0 {
                3
            } else {
                alter
            };
            (d - bottom, shown, n)
        })
        .collect()
}

/// The accidentals to print on the notes of beat `bj`, in note order, following the
/// usual rule: an accidental holds for the rest of the bar on its line or space, so a
/// repeat is not marked again and a return to the key's pitch gets a natural sign.
fn bar_accidentals(
    track: &Track,
    cl: Clef,
    bar: &Bar,
    key: i8,
    capo_std: bool,
    bj: usize,
) -> Vec<i8> {
    let key = written_key(key, cl.shift());
    let mut held: std::collections::HashMap<i32, i8> = std::collections::HashMap::new();
    let mut out = Vec::new();
    for beat in bar.beats.iter().take(bj + 1) {
        out.clear();
        for n in &beat.notes {
            let capo = if capo_std {
                0
            } else {
                track.capo_at(n.string as usize) as i32
            };
            let pitch = track.pitch(n) as i32 - capo + cl.shift() - 12 * beat.ottava as i32;
            let (d, alter) = note_spelling(pitch, n.spell, key);
            let cur = held
                .get(&d)
                .copied()
                .unwrap_or_else(|| key_alter(key, d.rem_euclid(7)));
            out.push(if alter == cur {
                0
            } else if alter == 0 {
                3
            } else {
                alter
            });
            held.insert(d, alter);
        }
    }
    out
}

pub fn accidental_glyph(a: i8) -> &'static str {
    match a {
        1 => "\u{266F}",
        -1 => "\u{266D}",
        2 => "\u{1D12A}",
        -2 => "\u{1D12B}",
        _ => "\u{266E}",
    }
}

fn stem_up_of(positions: &[(i32, i8, &Note)]) -> bool {
    if positions.is_empty() {
        return true;
    }
    let avg: f32 = positions.iter().map(|x| x.0 as f32).sum::<f32>() / positions.len() as f32;
    avg < 4.0
}

fn draw_std_beat(p: &Painter, c: &BarCtx, beat: &Beat, bj: usize, x: f32, groups: &[Vec<usize>]) {
    let g = &c.g;
    let z = c.z;
    let track = &c.song.tracks[c.ti];
    let bar = c.vbar;
    let bot = c.y0 + g.std_top + 4.0 * g.ls;
    let ypos = |pos: i32| bot - pos as f32 * g.ls * 0.5;
    let key = c.song.master[c.bi].key;
    let lift = if c.lower { 12 } else { 0 };
    let std_positions = |track: &Track, beat: &'_ Beat, key: i8| -> Vec<(i32, i8, Note)> {
        std_positions(
            track,
            track.clef_at(c.bi),
            beat,
            key,
            c.song.style.capo_affects_std,
        )
        .into_iter()
        .map(|(a, b, n)| (a + lift, b, n.clone()))
        .collect()
    };
    let mut pos = std_positions(track, beat, key);
    let perc = track.clef() == Clef::Percussion;
    if !perc {
        let acc = bar_accidentals(
            track,
            track.clef_at(c.bi),
            bar,
            key,
            c.song.style.capo_affects_std,
            bj,
        );
        for (p, a) in pos.iter_mut().zip(acc) {
            p.1 = a;
        }
    }
    let group = groups.iter().find(|gg| gg.contains(&bj));
    // A beamed group shares one stem direction.
    let up = if c.multi {
        c.voice.is_multiple_of(2)
    } else {
        match group {
            Some(gr) => {
                let all: Vec<_> = gr
                    .iter()
                    .flat_map(|&j| std_positions(track, &bar.beats[j], key))
                    .collect();
                let all: Vec<(i32, i8, &Note)> = all.iter().map(|(a, b, n)| (*a, *b, n)).collect();
                stem_up_of(&all)
            }
            None => stem_up_of(&pos.iter().map(|(a, b, n)| (*a, *b, n)).collect::<Vec<_>>()),
        }
    };
    // A stem forced on any beat of a beamed group is the group's, as in Guitar Pro.
    let forced = group
        .and_then(|gr| gr.iter().map(|&j| bar.beats[j].fx.stem).find(|&s| s != 0))
        .unwrap_or(beat.fx.stem);
    let up = match forced {
        1 => true,
        2 => false,
        _ => up,
    };
    let filled = beat.dur.index() >= 2;
    let mut minp = i32::MAX;
    let mut maxp = i32::MIN;
    let mut sorted = pos.clone();
    sorted.sort_by_key(|x| x.0);
    let mut last_pos = i32::MIN;
    let mut shifted = false;
    for (ps, sharp, n) in &sorted {
        let sharp: &i8 = sharp;
        let drum = perc.then(|| drum_staff_pos(track.pitch(n)).1);
        let cross = n.dead;
        minp = minp.min(*ps);
        maxp = maxp.max(*ps);
        let lx = [x - 7.0 * z, x + 7.0 * z];
        if *ps <= -2 {
            let mut l = -2;
            while l >= *ps {
                p.line_segment(
                    [Pos2::new(lx[0], ypos(l)), Pos2::new(lx[1], ypos(l))],
                    PStroke::new(1.0, c.ink),
                );
                l -= 2;
            }
        }
        if *ps >= 10 {
            let mut l = 10;
            while l <= *ps {
                p.line_segment(
                    [Pos2::new(lx[0], ypos(l)), Pos2::new(lx[1], ypos(l))],
                    PStroke::new(1.0, c.ink),
                );
                l += 2;
            }
        }
        let mut hx = x;
        if last_pos != i32::MIN && *ps - last_pos == 1 && !shifted {
            hx += if up { 8.4 * z } else { -8.4 * z };
            shifted = true;
        } else {
            shifted = false;
        }
        last_pos = *ps;
        let cpos = Pos2::new(hx, ypos(*ps));
        if cross {
            let s = PStroke::new(1.5 * z, c.ink);
            p.line_segment(
                [
                    cpos + Vec2::new(-3.5, -3.5) * z,
                    cpos + Vec2::new(3.5, 3.5) * z,
                ],
                s,
            );
            p.line_segment(
                [
                    cpos + Vec2::new(-3.5, 3.5) * z,
                    cpos + Vec2::new(3.5, -3.5) * z,
                ],
                s,
            );
        } else if let Some(head) = drum {
            drum_note(p, cpos, z, track.pitch(n), head, filled, c.ink);
        } else if n.harmonic {
            let d = 4.0 * z;
            p.add(Shape::closed_line(
                vec![
                    cpos + Vec2::new(-d, 0.0),
                    cpos + Vec2::new(0.0, -d),
                    cpos + Vec2::new(d, 0.0),
                    cpos + Vec2::new(0.0, d),
                ],
                PStroke::new(1.3 * z, c.ink),
            ));
        } else {
            notehead(p, cpos, z, filled, c.ink);
        }
        if n.ghost {
            p.text(
                cpos + Vec2::new(-7.0 * z, 0.0),
                Align2::CENTER_CENTER,
                "(",
                fid(11.0 * z),
                c.ink,
            );
            p.text(
                cpos + Vec2::new(7.0 * z, 0.0),
                Align2::CENTER_CENTER,
                ")",
                fid(11.0 * z),
                c.ink,
            );
        }
        if *sharp != 0 {
            p.text(
                Pos2::new(x - 12.0 * z, cpos.y),
                Align2::CENTER_CENTER,
                accidental_glyph(*sharp),
                music(18.0 * z),
                c.ink,
            );
        }
        if beat.dotted || beat.double_dot {
            let dy = if ps % 2 == 0 { -g.ls * 0.5 } else { 0.0 };
            p.circle_filled(Pos2::new(x + 8.0 * z, cpos.y + dy), 1.5 * z, c.ink);
            if beat.double_dot {
                p.circle_filled(Pos2::new(x + 12.0 * z, cpos.y + dy), 1.5 * z, c.ink);
            }
        }
        if let Some(gf) = n.grace {
            let _ = gf;
            let gc = Pos2::new(x - 18.0 * z, cpos.y);
            notehead(p, gc, z * 0.6, true, c.ink);
            p.line_segment(
                [
                    gc + Vec2::new(2.6 * z, 0.0),
                    gc + Vec2::new(2.6 * z, -12.0 * z),
                ],
                PStroke::new(0.9 * z, c.ink),
            );
            if !beat.fx.grace_on_beat {
                p.line_segment(
                    [
                        gc + Vec2::new(-z, -4.0 * z),
                        gc + Vec2::new(6.0 * z, -10.0 * z),
                    ],
                    PStroke::new(0.9 * z, c.ink),
                );
            }
        }
        if n.tie {
            let a = Pos2::new(x - 20.0 * z, cpos.y + 5.0 * z);
            let b = Pos2::new(x - 6.0 * z, cpos.y + 5.0 * z);
            p.add(QuadraticBezierShape::from_points_stroke(
                [a, Pos2::new((a.x + b.x) * 0.5, a.y + 5.0 * z), b],
                false,
                Color32::TRANSPARENT,
                PStroke::new(1.0 * z, c.ink),
            ));
        }
        // Legato: a slur to the next note, on the side away from the stem.
        if n.fx.legato
            && let Some((nx, _)) = next_note_x(c, bj, n.string)
        {
            let side = if up { 1.0 } else { -1.0 };
            let a = Pos2::new(x + 2.0 * z, cpos.y + side * 5.0 * z);
            let b = Pos2::new(nx - 2.0 * z, cpos.y + side * 5.0 * z);
            p.add(QuadraticBezierShape::from_points_stroke(
                [a, Pos2::new((a.x + b.x) * 0.5, a.y + side * 8.0 * z), b],
                false,
                Color32::TRANSPARENT,
                PStroke::new(1.0 * z, c.ink),
            ));
        }
    }
    if beat.dur == Dur::Whole {
        return;
    }
    let stem_len = 3.4 * g.ls;
    let sx = if up { x + 4.0 * z } else { x - 4.0 * z };
    let (from, mut to) = if up {
        (ypos(minp), ypos(maxp) - stem_len)
    } else {
        (ypos(maxp), ypos(minp) + stem_len)
    };
    // A drum stem reaches back to the middle line from far off the staff.
    if perc {
        to = if up { to.min(ypos(4)) } else { to.max(ypos(4)) };
        // The thumb's golpe is marked under the staff.
        if beat.notes.iter().any(|n| track.pitch(n) == 124) {
            golpe_sign(p, Pos2::new(x, ypos(0) + 16.0 * z), z, c.ink);
        }
    }
    if let Some(gr) = group {
        let mut extreme = to;
        for &j in gr {
            let pp = std_positions(track, &bar.beats[j], key);
            if pp.is_empty() {
                continue;
            }
            let mn = pp.iter().map(|x| x.0).min().unwrap();
            let mx = pp.iter().map(|x| x.0).max().unwrap();
            let t = if up {
                ypos(mx) - stem_len
            } else {
                ypos(mn) + stem_len
            };
            extreme = if up { extreme.min(t) } else { extreme.max(t) };
        }
        to = extreme;
        if gr[0] == bj {
            let xs: Vec<f32> = gr
                .iter()
                .map(|&j| c.o.x + c.xs[j] + if up { 4.0 * z } else { -4.0 * z })
                .collect();
            draw_beams(p, c, bar, gr, &xs, to, if up { 1.0 } else { -1.0 });
        }
    }
    p.line_segment(
        [Pos2::new(sx, from), Pos2::new(sx, to)],
        PStroke::new(1.1 * z, c.ink),
    );
    if group.is_none() && beat.dur.flags() > 0 {
        for f in 0..beat.dur.flags() {
            let fy = to
                + if up {
                    f as f32 * 5.0 * z
                } else {
                    -(f as f32) * 5.0 * z
                };
            let dir = if up { 1.0 } else { -1.0 };
            p.add(QuadraticBezierShape::from_points_stroke(
                [
                    Pos2::new(sx, fy),
                    Pos2::new(sx + 7.0 * z, fy + dir * 6.0 * z),
                    Pos2::new(sx + 5.0 * z, fy + dir * 13.0 * z),
                ],
                false,
                Color32::TRANSPARENT,
                PStroke::new(1.5 * z, c.ink),
            ));
        }
    }
    draw_std_beat_marks(p, c, beat, bj, x, group, up, (from, to), (minp, maxp));
}

#[allow(clippy::too_many_arguments)]
fn draw_std_beat_marks(
    p: &Painter,
    c: &BarCtx,
    beat: &Beat,
    bj: usize,
    x: f32,
    group: Option<&Vec<usize>>,
    up: bool,
    (from, to): (f32, f32),
    (minp, maxp): (i32, i32),
) {
    let g = &c.g;
    let z = c.z;
    let bar = c.vbar;
    let bot = c.y0 + g.std_top + 4.0 * g.ls;
    let ypos = |pos: i32| bot - pos as f32 * g.ls * 0.5;
    let sx = if up { x + 4.0 * z } else { x - 4.0 * z };
    if beat.notes.iter().any(|n| n.accent) {
        let ay = if up {
            ypos(minp) + 10.0 * z
        } else {
            ypos(maxp) - 10.0 * z
        };
        p.text(
            Pos2::new(x, ay),
            Align2::CENTER_CENTER,
            ">",
            bold(12.0 * z),
            c.ink,
        );
    }
    if beat.notes.iter().any(|n| n.heavy_accent) {
        let ay = if up {
            ypos(minp) + 11.0 * z
        } else {
            ypos(maxp) - 11.0 * z
        };
        p.text(
            Pos2::new(x, ay),
            Align2::CENTER_CENTER,
            "^",
            bold(13.0 * z),
            c.ink,
        );
    }
    if beat.tremolo {
        let my = (from + to) * 0.5;
        for k in 0..3 {
            let yy = my + (k as f32 - 1.0) * 3.5 * z;
            p.line_segment(
                [
                    Pos2::new(sx - 4.0 * z, yy + 2.0 * z),
                    Pos2::new(sx + 4.0 * z, yy - 2.0 * z),
                ],
                PStroke::new(1.6 * z, c.ink),
            );
        }
    }
    if beat.notes.iter().any(|n| n.staccato) {
        let ay = if up {
            ypos(minp) + 8.0 * z
        } else {
            ypos(maxp) - 8.0 * z
        };
        p.circle_filled(Pos2::new(x, ay), 1.5 * z, c.ink);
    }
    let st = &c.song.style;
    if beat.tuplet > 0 && st.tuplet_brackets {
        // A bracket over the whole run of tuplet notes, with the number in the middle.
        if bj == 0 || bar.beats[bj - 1].tuplet != beat.tuplet {
            let mut e = bj;
            while e + 1 < bar.beats.len()
                && bar.beats[e + 1].tuplet == beat.tuplet
                && e + 1 - bj < beat.tuplet as usize
            {
                e += 1;
            }
            let x1 = c.o.x + c.xs.get(e).copied().unwrap_or(c.xs[bj]) + 6.0 * z;
            let x0 = x - 6.0 * z;
            let ty = if up { to - 9.0 * z } else { to + 9.0 * z };
            let hook = if up { 4.0 * z } else { -4.0 * z };
            let mid = (x0 + x1) * 0.5;
            let s1 = PStroke::new(0.9 * z, c.ink);
            p.line_segment([Pos2::new(x0, ty + hook), Pos2::new(x0, ty)], s1);
            p.line_segment([Pos2::new(x0, ty), Pos2::new(mid - 5.0 * z, ty)], s1);
            p.line_segment([Pos2::new(mid + 5.0 * z, ty), Pos2::new(x1, ty)], s1);
            p.line_segment([Pos2::new(x1, ty), Pos2::new(x1, ty + hook)], s1);
            p.text(
                Pos2::new(mid, ty),
                Align2::CENTER_CENTER,
                format!("{}", beat.tuplet),
                italic(10.0 * z),
                c.ink,
            );
        }
    } else if beat.tuplet > 0 && group.map(|gr| gr[0] == bj).unwrap_or(true) {
        let ty = if up { to - 7.0 * z } else { to + 7.0 * z };
        p.text(
            Pos2::new(x + 8.0 * z, ty),
            Align2::CENTER_CENTER,
            format!("{}", beat.tuplet),
            italic(10.0 * z),
            c.ink,
        );
    }
}

fn draw_beams(p: &Painter, c: &BarCtx, bar: &Bar, gr: &[usize], xs: &[f32], y: f32, dir: f32) {
    let z = c.z;
    let bw = 3.2 * z;
    let rect = |a: f32, b: f32, level: usize| {
        let yy = y + dir * level as f32 * 5.0 * z;
        let (t, bt) = if dir > 0.0 {
            (yy, yy + bw)
        } else {
            (yy - bw, yy)
        };
        Rect::from_min_max(Pos2::new(a.min(b), t), Pos2::new(a.max(b) + 1.0 * z, bt))
    };
    p.rect_filled(rect(xs[0], *xs.last().unwrap(), 0), 0.0, c.ink);
    for level in 1..4 {
        for (k, &j) in gr.iter().enumerate() {
            let f = bar.beats[j].dur.flags();
            if f <= level {
                continue;
            }
            let next_has = gr
                .get(k + 1)
                .map(|&jj| bar.beats[jj].dur.flags() > level)
                .unwrap_or(false);
            let prev_has = k > 0 && bar.beats[gr[k - 1]].dur.flags() > level;
            if next_has {
                p.rect_filled(rect(xs[k], xs[k + 1], level), 0.0, c.ink);
            } else if !prev_has {
                let stub = if k + 1 < gr.len() { 6.0 * z } else { -6.0 * z };
                p.rect_filled(rect(xs[k], xs[k] + stub, level), 0.0, c.ink);
            }
        }
    }
}

fn draw_tab_rhythm(p: &Painter, c: &BarCtx, bar: &Bar, groups: &[Vec<usize>]) {
    let g = &c.g;
    let z = c.z;
    let st = &c.song.style;
    // Below the tablature (the usual place) or above it; `s` points from the
    // tablature towards the beams.
    let above = super::tab_rhythm_pos(st, c.voice, g.std) == 0;
    let (near0, far, s) = if above {
        let near = c.y0 + g.tab_top - 4.0 * z;
        (near, near - 18.0 * z, -1.0)
    } else {
        let near = c.y0 + g.rhythm_top + 4.0 * z;
        (near, near + 18.0 * z, 1.0)
    };
    let stroke = PStroke::new(1.0 * z, c.ink);
    let span = |a: f32, b: f32| (a.min(b), a.max(b));
    for (bj, beat) in bar.beats.iter().enumerate() {
        if beat.is_rest() || bj >= c.xs.len() {
            continue;
        }
        let x = c.o.x + c.xs[bj];
        // "Extend rhythmic inside tablature": the stem starts at the note itself.
        let near = if st.rhythm_extend && !beat.notes.is_empty() {
            let edge = if above {
                beat.notes.iter().map(|n| n.string).min().unwrap_or(0)
            } else {
                beat.notes.iter().map(|n| n.string).max().unwrap_or(0)
            };
            c.y0 + g.string_y((edge as usize).min(g.strings - 1)) + s * g.ts * 0.45
        } else {
            near0
        };
        match beat.dur {
            Dur::Whole => {}
            Dur::Half => {
                p.line_segment(
                    [Pos2::new(x, near0 + s * 9.0 * z), Pos2::new(x, far)],
                    stroke,
                );
            }
            _ => {
                p.line_segment([Pos2::new(x, near), Pos2::new(x, far)], stroke);
            }
        }
        if beat.dotted || beat.double_dot {
            p.circle_filled(Pos2::new(x + 4.0 * z, far - s * 2.0 * z), 1.3 * z, c.ink);
        }
        if beat.double_dot {
            p.circle_filled(Pos2::new(x + 7.5 * z, far - s * 2.0 * z), 1.3 * z, c.ink);
        }
        if beat.tremolo {
            for k in 0..3 {
                let yy = near0 + s * (5.0 + k as f32 * 3.0) * z;
                p.line_segment(
                    [
                        Pos2::new(x - 3.5 * z, yy + 1.5 * z),
                        Pos2::new(x + 3.5 * z, yy - 1.5 * z),
                    ],
                    PStroke::new(1.3 * z, c.ink),
                );
            }
        }
        let in_group = groups.iter().any(|gr| gr.contains(&bj));
        if !in_group && beat.dur.flags() > 0 {
            for f in 0..beat.dur.flags() {
                let fy = far - s * f as f32 * 4.0 * z;
                p.line_segment(
                    [Pos2::new(x, fy), Pos2::new(x + 6.0 * z, fy - s * 5.0 * z)],
                    PStroke::new(1.4 * z, c.ink),
                );
            }
        }
        if beat.tuplet > 0
            && groups
                .iter()
                .find(|gr| gr.contains(&bj))
                .map(|gr| gr[0] == bj)
                .unwrap_or(true)
        {
            p.text(
                Pos2::new(x + 6.0 * z, far + s * 7.0 * z),
                Align2::CENTER_CENTER,
                format!("{}", beat.tuplet),
                italic(9.0 * z),
                c.ink,
            );
        }
    }
    let bw = 2.6 * z;
    for gr in groups {
        let xs: Vec<f32> = gr.iter().map(|&j| c.o.x + c.xs[j]).collect();
        let (t, b) = span(far - s * bw, far);
        p.rect_filled(
            Rect::from_min_max(Pos2::new(xs[0], t), Pos2::new(*xs.last().unwrap() + 1.0, b)),
            0.0,
            c.ink,
        );
        for level in 1..4 {
            for (k, &j) in gr.iter().enumerate() {
                if bar.beats[j].dur.flags() <= level {
                    continue;
                }
                let yy = far - s * level as f32 * 4.5 * z;
                let (t, b) = span(yy - s * bw, yy);
                let next = gr
                    .get(k + 1)
                    .filter(|&&jj| bar.beats[jj].dur.flags() > level);
                let prev_has = k > 0 && bar.beats[gr[k - 1]].dur.flags() > level;
                if next.is_some() {
                    p.rect_filled(
                        Rect::from_min_max(Pos2::new(xs[k], t), Pos2::new(xs[k + 1] + 1.0, b)),
                        0.0,
                        c.ink,
                    );
                } else if !prev_has {
                    let (a, bb) = if k + 1 < gr.len() {
                        (xs[k], xs[k] + 5.0 * z)
                    } else {
                        (xs[k] - 5.0 * z, xs[k])
                    };
                    p.rect_filled(
                        Rect::from_min_max(Pos2::new(a, t), Pos2::new(bb + 1.0, b)),
                        0.0,
                        c.ink,
                    );
                }
            }
        }
    }
}

fn draw_tab_beat(p: &Painter, c: &BarCtx, beat: &Beat, bj: usize, x: f32) {
    let g = &c.g;
    let z = c.z;
    let y0 = c.y0;
    let st = &c.song.style;
    let fz = c.lay.fz;
    let font = st.font_fret.id(fz);
    // Tied notes in the tablature: always, or only where a system starts.
    let system_start = bj == 0 && c.lay.bar_pos.get(c.bi).map(|x| x.1 == 0).unwrap_or(false);
    const VOICE_INK: [(u8, u8, u8); 3] = [(40, 130, 60), (180, 50, 120), (100, 60, 190)];
    let track = &c.song.tracks[c.ti];
    for n in &beat.notes {
        let s = g.tab_row(track, n);
        if s >= g.strings {
            continue;
        }
        if n.tie && !st.tied_in_tab && !system_start {
            continue;
        }
        let y = y0 + g.string_y(s);
        let label = if g.drum {
            // A drum strip shows the drum's number, as Guitar Pro 8 does.
            format!("{}", crate::drums::file_number(track.pitch(n)))
        } else if n.dead {
            "x".to_string()
        } else if n.harmonic {
            format!("<{}>", n.fret)
        } else if n.ghost || n.tie {
            format!("({})", n.fret)
        } else {
            format!("{}", n.fret)
        };
        let label = if n.pinch_harmonic || n.fx.art_harmonic == 1 {
            format!("<{}>", n.fret)
        } else {
            label
        };
        let col = if n.tie {
            Color32::from_gray(120)
        } else if st.color_voices && c.voice > 0 {
            let (r, g2, b) = VOICE_INK[(c.voice - 1).min(2)];
            Color32::from_rgb(r, g2, b)
        } else {
            c.ink
        };
        let gal = p.layout_no_wrap(label, font.clone(), col);
        let sz = gal.size();
        let r = Rect::from_center_size(Pos2::new(x, y), Vec2::new(sz.x + 2.0 * z, g.ts * 0.8));
        p.rect_filled(r, 0.0, Color32::WHITE);
        p.galley(Pos2::new(x - sz.x * 0.5, y - sz.y * 0.5), gal, col);
        // Circles stand in for stems only where the tablature shows the rhythm
        // (as in Guitar Pro: not when the notation above already shows it).
        let tab_shows_rhythm = super::tab_rhythm_pos(st, c.voice, g.std) != 2;
        if st.circle_half_whole && tab_shows_rhythm && matches!(beat.dur, Dur::Half | Dur::Whole) {
            p.circle_stroke(
                Pos2::new(x, y),
                (sz.x.max(g.ts * 0.6) * 0.5 + 2.0 * z).min(g.ts * 0.62),
                PStroke::new(0.9 * z, col),
            );
        }
        let right = x + sz.x * 0.5 + 1.0 * z;
        let left = x - sz.x * 0.5 - 1.0 * z;
        if let Some(gf) = n.grace {
            let gg = p.layout_no_wrap(format!("{gf}"), st.font_grace.id(fz), c.ink);
            let gs = gg.size();
            let gx = left - gs.x - 3.0 * z;
            p.rect_filled(
                Rect::from_min_size(
                    Pos2::new(gx - 1.0, y - gs.y * 0.5),
                    gs + Vec2::new(2.0, 0.0),
                ),
                0.0,
                Color32::WHITE,
            );
            p.galley(Pos2::new(gx, y - gs.y * 0.5), gg, c.ink);
        }
        if n.slide_in {
            p.line_segment(
                [
                    Pos2::new(left - 10.0 * z, y + 4.0 * z),
                    Pos2::new(left - 1.0 * z, y - 1.0 * z),
                ],
                PStroke::new(1.1 * z, c.ink),
            );
        }
        if n.fx.slide_in_above {
            p.line_segment(
                [
                    Pos2::new(left - 10.0 * z, y - 5.0 * z),
                    Pos2::new(left - 1.0 * z, y),
                ],
                PStroke::new(1.1 * z, c.ink),
            );
        }
        if n.fx.slide_out_up && !n.slide {
            p.line_segment(
                [
                    Pos2::new(right + 1.0 * z, y),
                    Pos2::new(right + 11.0 * z, y - 5.0 * z),
                ],
                PStroke::new(1.1 * z, c.ink),
            );
        }
        if n.fx.art_harmonic != 0 || n.fx.lh_tap {
            let lab = match n.fx.art_harmonic {
                1 => "A.H.",
                2 => "T.H.",
                3 => "S.H.",
                _ => "L.H.T.",
            };
            p.text(
                Pos2::new(x, y0 + g.lane_top + 2.0 * z),
                Align2::CENTER_CENTER,
                lab,
                italic(8.5 * z),
                c.ink,
            );
        }
        if (n.fx.legato || n.fx.shift_slide)
            && let Some((nx_x, nx_note)) = next_note_x(c, bj, n.string)
        {
            if n.fx.legato {
                let a = Pos2::new(x + 2.0 * z, y - 6.0 * z);
                let b = Pos2::new(nx_x - 2.0 * z, y - 6.0 * z);
                let mid = Pos2::new((a.x + b.x) * 0.5, y - 13.0 * z);
                p.add(QuadraticBezierShape::from_points_stroke(
                    [a, mid, b],
                    false,
                    Color32::TRANSPARENT,
                    PStroke::new(1.0 * z, c.ink),
                ));
            }
            if n.fx.shift_slide {
                let up = nx_note.fret > n.fret;
                let d = 3.5 * z;
                p.line_segment(
                    [
                        Pos2::new(right + 1.0 * z, if up { y + d } else { y - d }),
                        Pos2::new(nx_x - 6.0 * z, if up { y - d } else { y + d }),
                    ],
                    PStroke::new(1.1 * z, c.ink),
                );
            }
        }
        if n.slide_out && !n.slide {
            p.line_segment(
                [
                    Pos2::new(right + 1.0 * z, y - 1.0 * z),
                    Pos2::new(right + 11.0 * z, y + 4.0 * z),
                ],
                PStroke::new(1.1 * z, c.ink),
            );
        }
        if n.trill > 0 {
            p.text(
                Pos2::new(x, y0 + g.lane_top + 2.0 * z),
                Align2::CENTER_CENTER,
                "tr",
                serif_bi(11.0 * z),
                c.ink,
            );
            if st.trill_second {
                p.text(
                    Pos2::new(right + 2.0 * z, y),
                    Align2::LEFT_CENTER,
                    format!("({})", n.trill),
                    fid(8.5 * z),
                    Color32::from_gray(90),
                );
            }
        }
        if n.pinch_harmonic {
            p.text(
                Pos2::new(x, y0 + g.lane_top + 2.0 * z),
                Align2::CENTER_CENTER,
                "P.H.",
                italic(8.5 * z),
                c.ink,
            );
        }
        if n.hammer || n.slide {
            if let Some((nx_x, nx_note)) = next_note_x(c, bj, n.string) {
                if n.hammer {
                    let a = Pos2::new(x + 2.0 * z, y - 6.0 * z);
                    let b = Pos2::new(nx_x - 2.0 * z, y - 6.0 * z);
                    let mid = Pos2::new((a.x + b.x) * 0.5, y - 13.0 * z);
                    p.add(QuadraticBezierShape::from_points_stroke(
                        [a, mid, b],
                        false,
                        Color32::TRANSPARENT,
                        PStroke::new(1.0 * z, c.ink),
                    ));
                    if st.hopo_letters {
                        let k = if nx_note.fret >= n.fret {
                            crate::style::SYM_HAMMER
                        } else {
                            crate::style::SYM_PULL
                        };
                        p.text(
                            Pos2::new(mid.x, y - 14.0 * z),
                            Align2::CENTER_BOTTOM,
                            sym_text(st, k),
                            sym_font(st, k, fz),
                            c.ink,
                        );
                    }
                }
                if n.slide {
                    let up = nx_note.fret > n.fret;
                    let d = 3.5 * z;
                    p.line_segment(
                        [
                            Pos2::new(right + 1.0 * z, if up { y + d } else { y - d }),
                            Pos2::new(nx_x - 6.0 * z, if up { y - d } else { y + d }),
                        ],
                        PStroke::new(1.1 * z, c.ink),
                    );
                    if st.slide_sl {
                        let k = crate::style::SYM_SLIDE;
                        p.text(
                            Pos2::new((right + nx_x) * 0.5, y - 7.0 * z),
                            Align2::CENTER_BOTTOM,
                            sym_text(st, k),
                            sym_font(st, k, fz),
                            c.ink,
                        );
                    }
                }
            } else if n.slide {
                p.line_segment(
                    [
                        Pos2::new(right + 1.0, y + 3.0 * z),
                        Pos2::new(right + 12.0 * z, y - 3.0 * z),
                    ],
                    PStroke::new(1.1 * z, c.ink),
                );
            }
        }
        draw_bend(p, c, n, right, x, y);
    }
    if beat.notes.iter().any(|n| n.vibrato || n.wide_vibrato) {
        let wide = beat.notes.iter().any(|n| n.wide_vibrato);
        let y = y0 + g.lane_top + 4.0 * z;
        let w = (c.ws.get(bj).copied().unwrap_or(20.0) * 0.8).max(14.0 * z);
        let pts: Vec<Pos2> = (0..=24)
            .map(|i| {
                let t = i as f32 / 24.0;
                Pos2::new(
                    x - 3.0 * z + t * w,
                    y + (t * w / (5.0 * z) * std::f32::consts::PI).sin()
                        * if wide { 3.2 } else { 2.0 }
                        * z,
                )
            })
            .collect();
        p.add(Shape::line(
            pts,
            PStroke::new(if wide { 2.0 } else { 1.3 } * z, c.ink),
        ));
    }
    if beat.stroke != Stroke::None && beat.notes.len() > 1 {
        let ys: Vec<f32> = beat
            .notes
            .iter()
            .map(|n| y0 + g.string_y(g.tab_row(&c.song.tracks[c.ti], n)))
            .collect();
        let (mn, mx) = (
            ys.iter().cloned().fold(f32::MAX, f32::min),
            ys.iter().cloned().fold(f32::MIN, f32::max),
        );
        let sx = x - 10.0 * z;
        p.line_segment(
            [Pos2::new(sx, mn - 3.0 * z), Pos2::new(sx, mx + 3.0 * z)],
            PStroke::new(1.1 * z, c.ink),
        );
        let (tip, dir) = if beat.stroke == Stroke::Down {
            (mn - 4.0 * z, -1.0)
        } else {
            (mx + 4.0 * z, 1.0)
        };
        if st.arpeggio_arrow {
            p.add(Shape::convex_polygon(
                vec![
                    Pos2::new(sx - 3.0 * z, tip - dir * 5.0 * z),
                    Pos2::new(sx + 3.0 * z, tip - dir * 5.0 * z),
                    Pos2::new(sx, tip),
                ],
                c.ink,
                PStroke::NONE,
            ));
        }
    }
    if !g.std && beat.notes.iter().any(|n| n.accent) {
        p.text(
            Pos2::new(x, y0 + g.lane_top - 4.0 * z),
            Align2::CENTER_CENTER,
            ">",
            bold(11.0 * z),
            c.ink,
        );
    }
}

/// A bend of its own shape: a line through its points, as high above the note as it bends, with
/// an arrow where it ends and the height at its peak.
fn draw_bend_curve(p: &Painter, c: &BarCtx, n: &Note, right: f32, y: f32) {
    let z = c.z;
    let top = c.y0 + c.g.lane_top + 4.0 * z;
    let rise = (y - top).max(8.0 * z);
    let peak = n.bend_points.iter().map(|q| q.1).max().unwrap_or(1).max(1);
    let width = 34.0 * z;
    let st = PStroke::new(1.1 * z, c.ink);
    let at = |q: &(u8, i16)| {
        let along = f32::from(q.0) / f32::from(adua_model::model::BEND_LENGTH);
        Pos2::new(
            right + 2.0 * z + along * width,
            y - 4.0 * z - f32::from(q.1.max(0)) / f32::from(peak) * rise,
        )
    };
    let pts: Vec<Pos2> = n.bend_points.iter().map(at).collect();
    for w in pts.windows(2) {
        p.line_segment([w[0], w[1]], st);
    }
    if let [.., a, b] = pts.as_slice() {
        // The arrow points the way the bend ends.
        let dir = if b.y <= a.y { -1.0 } else { 1.0 };
        p.add(Shape::convex_polygon(
            vec![
                Pos2::new(b.x - 3.0 * z, b.y - dir * 1.0 * z),
                Pos2::new(b.x + 3.0 * z, b.y - dir * 1.0 * z),
                Pos2::new(b.x, b.y + dir * 4.0 * z),
            ],
            c.ink,
            PStroke::NONE,
        ));
    }
    if let Some(high) = pts.iter().min_by(|a, b| a.y.total_cmp(&b.y)) {
        let lab = match n.bend {
            1 => "¼".to_string(),
            2 => "½".to_string(),
            4 => "full".to_string(),
            6 => "1½".to_string(),
            8 => "2".to_string(),
            q => format!("{}", q as f32 / 4.0),
        };
        p.text(
            Pos2::new(high.x, high.y - 2.0 * z),
            Align2::CENTER_BOTTOM,
            lab,
            fid(9.0 * z),
            c.ink,
        );
    }
}

fn draw_bend(p: &Painter, c: &BarCtx, n: &Note, right: f32, x: f32, y: f32) {
    let g = &c.g;
    let z = c.z;
    let y0 = c.y0;
    if n.has_own_shape() {
        draw_bend_curve(p, c, n, right, y);
    } else if n.bend > 0 {
        let top = y0 + g.lane_top - 2.0 * z;
        let a = Pos2::new(right, y);
        let b = Pos2::new(right + 10.0 * z, top + 6.0 * z);
        let st = PStroke::new(1.1 * z, c.ink);
        if n.bend_kind >= 2 {
            // Pre-bend: straight up from the note.
            p.line_segment([Pos2::new(x, y - 5.0 * z), Pos2::new(x, b.y)], st);
            let b = Pos2::new(x, b.y);
            p.add(Shape::convex_polygon(
                vec![
                    Pos2::new(b.x - 3.0 * z, b.y + 1.0 * z),
                    Pos2::new(b.x + 3.0 * z, b.y + 1.0 * z),
                    Pos2::new(b.x, b.y - 4.0 * z),
                ],
                c.ink,
                PStroke::NONE,
            ));
        } else {
            p.add(QuadraticBezierShape::from_points_stroke(
                [a, Pos2::new(right + 10.0 * z, y), b],
                false,
                Color32::TRANSPARENT,
                st,
            ));
            p.add(Shape::convex_polygon(
                vec![
                    Pos2::new(b.x - 3.0 * z, b.y + 1.0 * z),
                    Pos2::new(b.x + 3.0 * z, b.y + 1.0 * z),
                    Pos2::new(b.x, b.y - 4.0 * z),
                ],
                c.ink,
                PStroke::NONE,
            ));
        }
        if n.bend_kind == 1 || n.bend_kind == 3 {
            // Release: curve back down.
            let sx = if n.bend_kind == 3 { x } else { b.x };
            let e = Pos2::new(sx + 12.0 * z, y - 6.0 * z);
            p.add(QuadraticBezierShape::from_points_stroke(
                [
                    Pos2::new(sx, b.y + 2.0 * z),
                    Pos2::new(e.x, b.y + 2.0 * z),
                    e,
                ],
                false,
                Color32::TRANSPARENT,
                st,
            ));
            p.add(Shape::convex_polygon(
                vec![
                    Pos2::new(e.x - 3.0 * z, e.y - 1.0 * z),
                    Pos2::new(e.x + 3.0 * z, e.y - 1.0 * z),
                    Pos2::new(e.x, e.y + 4.0 * z),
                ],
                c.ink,
                PStroke::NONE,
            ));
        }
        let lab = match n.bend {
            1 => "¼".to_string(),
            2 => "½".to_string(),
            4 => "full".to_string(),
            6 => "1½".to_string(),
            8 => "2".to_string(),
            q => format!("{}", q as f32 / 4.0),
        };
        p.text(
            Pos2::new(b.x, b.y - 5.0 * z),
            Align2::CENTER_BOTTOM,
            lab,
            fid(9.0 * z),
            c.ink,
        );
    }
}

fn next_note_x(c: &BarCtx, bj: usize, s: u8) -> Option<(f32, Note)> {
    let tr = &c.song.tracks[c.ti];
    if bj + 1 < c.vbar.beats.len() {
        let n = c.vbar.beats[bj + 1].note_on(s)?.clone();
        return Some((c.o.x + *c.xs.get(bj + 1)?, n));
    }
    if c.bi + 1 >= tr.bars.len() {
        return None;
    }
    let nb = &tr.bars[c.bi + 1];
    let n = nb.voice(c.voice).first()?.note_on(s)?.clone();
    let (si, k) = c.lay.bar_pos[c.bi + 1];
    let (si0, _) = c.lay.bar_pos[c.bi];
    if si != si0 {
        return None;
    }
    let bl = &c.lay.systems[si].bars[k];
    let x = if c.voice == 0 {
        *bl.beats_x[c.block].first()?
    } else {
        *bl.voice_xs(nb.voice(c.voice)).0.first()?
    };
    Some((c.o.x + x, n))
}

fn draw_runs(p: &Painter, c: &BarCtx, bar: &Bar) {
    let g = &c.g;
    let z = c.z;
    let y = c.y0 + g.lane_top + 13.0 * z;
    let st = &c.song.style;
    let n = bar.beats.len().min(c.xs.len());
    let flags = run_flags(bar, n, st.lines_over_rests, |b: &Beat| {
        b.notes.iter().any(|n| n.palm_mute)
    });
    let mut j = 0;
    while j < n {
        if flags[j] {
            let start = j;
            while j + 1 < n && flags[j + 1] {
                j += 1;
            }
            let x0 = c.o.x + c.xs[start] - 6.0 * z;
            let x1 = c.o.x + c.xs[j] + 6.0 * z;
            let k = crate::style::SYM_PALM_MUTE;
            let gal = p.layout_no_wrap(sym_text(st, k), sym_font(st, k, c.lay.fz), c.ink);
            let w = gal.size().x;
            p.galley(Pos2::new(x0, y - gal.size().y * 0.5), gal, c.ink);
            if x1 > x0 + w + 4.0 * z {
                p.add(Shape::dashed_line(
                    &[Pos2::new(x0 + w + 2.0 * z, y), Pos2::new(x1, y)],
                    PStroke::new(1.0 * z, c.ink),
                    3.0 * z,
                    2.0 * z,
                ));
                p.line_segment(
                    [Pos2::new(x1, y - 3.0 * z), Pos2::new(x1, y + 3.0 * z)],
                    PStroke::new(1.0 * z, c.ink),
                );
            }
        }
        j += 1;
    }
}

/// "let ring" with a dashed line, in the gap between the notation and the tab
/// (above the tab when only the tab is shown). The line carries on across bar
/// lines while the notes keep ringing, and ends with a small tick.
fn draw_let_ring(p: &Painter, c: &BarCtx, bar: &Bar) {
    let g = &c.g;
    let z = c.z;
    let rings = |b: &Beat| b.notes.iter().any(|n| n.let_ring);
    let nbeats = bar.beats.len().min(c.xs.len());
    if nbeats == 0 {
        return;
    }
    let st = &c.song.style;
    let flags = run_flags(bar, nbeats, st.lines_over_rests, rings);
    let track = &c.song.tracks[c.ti];
    let prev_rings = c.bi > 0
        && track.bars[c.bi - 1]
            .voice(c.voice)
            .last()
            .map(rings)
            .unwrap_or(false);
    let next_rings = track
        .bars
        .get(c.bi + 1)
        .and_then(|b| b.voice(c.voice).first())
        .map(rings)
        .unwrap_or(false);
    // The bar's extent on the page, and whether it starts a line of music.
    let (si, k) = c.lay.bar_pos[c.bi];
    let bl = &c.lay.systems[si].bars[k];
    let bar_left = c.o.x + bl.x;
    let bar_right = c.o.x + bl.x + bl.w;
    let first_in_system = k == 0;
    let y = c.y0 + g.lane_top + 6.0 * z;
    let stroke = PStroke::new(1.0 * z, c.ink);
    let mut j = 0;
    while j < nbeats {
        if !flags[j] {
            j += 1;
            continue;
        }
        let start = j;
        while j + 1 < nbeats && flags[j + 1] {
            j += 1;
        }
        let continues_in = start == 0 && prev_rings;
        let continues_out = j + 1 == nbeats && next_rings;
        let x0 = if continues_in {
            bar_left
        } else {
            c.o.x + c.xs[start] - 6.0 * z
        };
        let x1 = if continues_out {
            bar_right
        } else {
            c.o.x + c.xs[j] + c.ws.get(j).copied().unwrap_or(16.0 * z) * 0.55
        };
        let mut line_from = x0;
        if !continues_in || first_in_system {
            let k = crate::style::SYM_LET_RING;
            let gal = p.layout_no_wrap(sym_text(st, k), sym_font(st, k, c.lay.fz), c.ink);
            let w = gal.size().x;
            let tx = if continues_in { x0 + 4.0 * z } else { x0 };
            p.galley(Pos2::new(tx, y - gal.size().y * 0.5), gal, c.ink);
            line_from = tx + w + 3.0 * z;
        }
        // A ring on a single short note still shows a bit of line after the words.
        let x1 = if continues_out {
            x1
        } else {
            x1.max(line_from + 10.0 * z)
        };
        if x1 > line_from {
            p.add(Shape::dashed_line(
                &[Pos2::new(line_from, y), Pos2::new(x1, y)],
                stroke,
                2.0 * z,
                2.0 * z,
            ));
        }
        if !continues_out {
            p.line_segment(
                [Pos2::new(x1, y - 3.5 * z), Pos2::new(x1, y + 3.5 * z)],
                stroke,
            );
        }
        j += 1;
    }
}

/// Whether a diagram shows its fingers under the strings: a six-string track's, when the chord's
/// look says to and gives some.
fn shows_fingers(track: &Track, beat: &Beat) -> bool {
    track.strings() == 6
        && beat.chord_look.show_fingers
        && beat.chord_look.fingers.iter().any(|&f| f >= 0)
}

/// The room, in the diagram's own units, that finger numbers under the grid need on a track's
/// score (0 when none of its diagrams shows any).
pub fn fingers_row(track: &Track) -> f32 {
    let any = track.bars.iter().any(|b| {
        b.beats
            .iter()
            .any(|x| x.has_diagram() && shows_fingers(track, x))
    });
    if any { 8.0 } else { 0.0 }
}

/// A small chord diagram made from the beat's notes; `top` is its top centre.
/// Style 0 Classic, 1 Jazz (light lines, small dots), 2 Rock (bold lines, big dots).
pub fn draw_diagram(
    p: &Painter,
    track: &Track,
    beat: &Beat,
    top: Pos2,
    z: f32,
    style: u8,
    ink: Color32,
) {
    let (lw, dot) = match style {
        1 => (0.6, 2.0),
        2 => (1.1, 3.0),
        _ => (0.8, 2.5),
    };
    let n = track.strings();
    let gap = 6.0 * z;
    let fh = 7.5 * z;
    let w = gap * (n as f32 - 1.0);
    let left = top.x - w * 0.5;
    let y0 = top.y + 8.0 * z;
    let shown = beat.diagram_frets(n);
    let fretted: Vec<u8> = shown.iter().flatten().copied().filter(|&f| f > 0).collect();
    let max = fretted.iter().copied().max().unwrap_or(0);
    let look = &beat.chord_look;
    let lowest = fretted.iter().copied().min().unwrap_or(1);
    // Where the diagram starts: as the file says when the frets fit under it, else worked out.
    let base = if look.first_fret > 0 && lowest >= look.first_fret && max < look.first_fret + 5 {
        look.first_fret
    } else if max <= 5 {
        1
    } else {
        lowest
    };
    let line = PStroke::new(lw * z, ink);
    for s in 0..n {
        let x = left + s as f32 * gap;
        p.line_segment([Pos2::new(x, y0), Pos2::new(x, y0 + 5.0 * fh)], line);
    }
    for f in 0..=5 {
        let y = y0 + f as f32 * fh;
        let st = if f == 0 && base == 1 {
            PStroke::new(if style == 2 { 2.8 } else { 2.0 } * z, ink)
        } else {
            line
        };
        p.line_segment([Pos2::new(left, y), Pos2::new(left + w, y)], st);
    }
    if base > 1 {
        p.text(
            Pos2::new(left + w + 3.0 * z, y0 + fh * 0.5),
            Align2::LEFT_CENTER,
            format!("{base}fr"),
            fid(7.5 * z),
            ink,
        );
    }
    // Barres: a bar across the strings it covers (the low string is on the left).
    if n == 6 {
        for b in &look.barres {
            let row = i32::from(b.fret) - i32::from(base);
            if (0..5).contains(&row) && b.from <= b.to && b.to < 6 {
                let y = y0 + (row as f32 + 0.5) * fh;
                let (xa, xb) = (left + f32::from(b.from) * gap, left + f32::from(b.to) * gap);
                p.line_segment(
                    [Pos2::new(xa, y), Pos2::new(xb, y)],
                    PStroke::new(dot * 1.6 * z, ink),
                );
            }
        }
    }
    // The fingers under the strings: 1 to 4, T for the thumb (the low string is on the left).
    if shows_fingers(track, beat) {
        for (s, &finger) in look.fingers.iter().enumerate().take(6) {
            let pressed = shown.get(5 - s).copied().flatten().is_some_and(|f| f > 0);
            if pressed && (0..=4).contains(&finger) {
                let label = if finger == 0 {
                    "T".to_string()
                } else {
                    finger.to_string()
                };
                p.text(
                    Pos2::new(left + s as f32 * gap, y0 + 5.0 * fh + 1.5 * z),
                    Align2::CENTER_TOP,
                    label,
                    fid(7.0 * z),
                    ink,
                );
            }
        }
    }
    // Low string on the left.
    for s in 0..n {
        let string = num::fit::<u8>(n - 1 - s);
        let x = left + s as f32 * gap;
        match shown[string as usize] {
            Some(0) => {
                p.circle_stroke(
                    Pos2::new(x, y0 - 4.0 * z),
                    2.0 * z,
                    PStroke::new(0.9 * z, ink),
                );
            }
            Some(fret) => {
                let row = fret as i32 - base as i32;
                if (0..5).contains(&row) {
                    p.circle_filled(Pos2::new(x, y0 + (row as f32 + 0.5) * fh), dot * z, ink);
                }
            }
            None => {
                let d = 2.0 * z;
                let c = Pos2::new(x, y0 - 4.0 * z);
                p.line_segment(
                    [c + Vec2::new(-d, -d), c + Vec2::new(d, d)],
                    PStroke::new(0.9 * z, ink),
                );
                p.line_segment(
                    [c + Vec2::new(-d, d), c + Vec2::new(d, -d)],
                    PStroke::new(0.9 * z, ink),
                );
            }
        }
    }
}

/// Staff position (half-spaces above the bottom line) of a note in standard notation.
pub fn note_staff_pos(
    track: &Track,
    cl: Clef,
    beat: &Beat,
    key: i8,
    n: &Note,
    capo_std: bool,
) -> i32 {
    std_positions(track, cl, beat, key, capo_std)
        .iter()
        .find(|(_, _, x)| std::ptr::eq(*x, n) || (x.string == n.string && x.fret == n.fret))
        .map(|x| x.0)
        .unwrap_or(4)
}

/// Sounding pitch for a staff position, using the key signature (and the octave sign).
pub fn staff_pos_pitch(cl: Clef, key: i8, ottava: i8, pos: i32) -> i32 {
    const STEPS: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
    if cl == Clef::Percussion {
        return drum_at_pos(pos) as i32;
    }
    let key = written_key(key, cl.shift());
    let d = pos + cl.bottom();
    let letter = d.rem_euclid(7);
    let oct = d.div_euclid(7);
    let written = (oct + 1) * 12 + STEPS[letter as usize] + key_alter(key, letter) as i32;
    written - cl.shift() + 12 * ottava as i32
}

const LETTERS: [&str; 7] = ["C", "D", "E", "F", "G", "A", "B"];

fn acc_text(a: i8) -> &'static str {
    match a {
        1 => "\u{266F}",
        -1 => "\u{266D}",
        2 => "\u{1D12A}",
        -2 => "\u{1D12B}",
        _ => "",
    }
}

/// Written name of a note as shown in the notation, e.g. "D 5" or "F\u{266F} 4".
pub fn written_name(track: &Track, cl: Clef, beat: &Beat, key: i8, n: &Note) -> String {
    if cl == Clef::Percussion {
        return drum_name(track.pitch(n)).to_string();
    }
    let pitch = track.pitch(n) as i32 + cl.shift() - 12 * beat.ottava as i32;
    let (d, alter) = note_spelling(pitch, n.spell, written_key(key, cl.shift()));
    format!(
        "{}{} {}",
        LETTERS[d.rem_euclid(7) as usize],
        acc_text(alter),
        d.div_euclid(7)
    )
}

/// The sign a note is written with, whatever the key signature says: -1 flat, 0 natural,
/// 1 sharp, 2 double sharp, -2 double flat. None for drums.
pub fn written_alter(track: &Track, cl: Clef, beat: &Beat, key: i8, n: &Note) -> Option<i8> {
    if cl == Clef::Percussion {
        return None;
    }
    let pitch = track.pitch(n) as i32 + cl.shift() - 12 * beat.ottava as i32;
    Some(note_spelling(pitch, n.spell, written_key(key, cl.shift())).1)
}

/// Written name of a line or space of the notation staff, with the key signature applied.
pub fn staff_pos_name(cl: Clef, key: i8, pos: i32) -> String {
    if cl == Clef::Percussion {
        return drum_name(drum_at_pos(pos)).to_string();
    }
    let key = written_key(key, cl.shift());
    let d = pos + cl.bottom();
    let letter = d.rem_euclid(7);
    format!(
        "{}{} {}",
        LETTERS[letter as usize],
        acc_text(key_alter(key, letter)),
        d.div_euclid(7)
    )
}

/// Beat and note marks of the palette's newer tools, stacked above the staff
/// (`my` is the next free height and moves up), and the sustain pedal below.
fn draw_beat_marks(p: &Painter, c: &BarCtx, beat: &Beat, bj: usize, x: f32, my: &mut f32) {
    let z = c.z;
    let fz = c.lay.fz;
    let st = &c.song.style;
    let g = &c.g;
    let ink = c.ink;
    let fx = &beat.fx;
    // On a bar's first beat, keep clear of the section name.
    if bj == 0 && c.block == 0 && c.song.master[c.bi].marker.is_some() {
        *my = my.min(c.y0 + g.staff_span().0 - 30.0 * z);
    }
    let label = |p: &Painter, my: &mut f32, t: String, f: FontId| {
        p.text(Pos2::new(x, *my), Align2::CENTER_CENTER, t, f, ink);
        *my -= 11.0 * z;
    };
    // Ornaments on the beat's notes.
    if let Some(o) = beat.notes.iter().map(|n| n.fx.ornament).find(|&o| o != 0) {
        let y = *my;
        let (l, r) = (x - 6.0 * z, x + 6.0 * z);
        match o {
            1 | 2 => {
                let pts: Vec<Pos2> = (0..=4)
                    .map(|i| {
                        Pos2::new(
                            l + i as f32 * 3.0 * z,
                            y + if i % 2 == 0 { 2.5 } else { -2.5 } * z,
                        )
                    })
                    .collect();
                p.add(Shape::line(pts, PStroke::new(1.5 * z, ink)));
                if o == 2 {
                    p.line_segment(
                        [Pos2::new(x, y - 5.0 * z), Pos2::new(x, y + 5.0 * z)],
                        PStroke::new(1.0 * z, ink),
                    );
                }
            }
            _ => {
                let s = if o == 3 { 1.0 } else { -1.0 };
                let pts: Vec<Pos2> = (0..=16)
                    .map(|i| {
                        let t = i as f32 / 16.0;
                        Pos2::new(
                            l + t * (r - l),
                            y - s * (t * std::f32::consts::TAU).sin() * 3.0 * z,
                        )
                    })
                    .collect();
                p.add(Shape::line(pts, PStroke::new(1.4 * z, ink)));
            }
        }
        *my -= 11.0 * z;
    }
    if fx.fade_out || fx.swell {
        let y = *my;
        let wedge = |a: f32, b: f32| {
            p.line_segment(
                [Pos2::new(a, y), Pos2::new(b, y - 3.5 * z)],
                PStroke::new(1.0 * z, ink),
            );
            p.line_segment(
                [Pos2::new(a, y), Pos2::new(b, y + 3.5 * z)],
                PStroke::new(1.0 * z, ink),
            );
        };
        if fx.fade_out {
            wedge(x + 10.0 * z, x - 2.0 * z);
        } else {
            wedge(x - 4.0 * z, x + 3.0 * z);
            wedge(x + 10.0 * z, x + 3.0 * z);
        }
        *my -= 10.0 * z;
    }
    if fx.wah != 0 {
        label(
            p,
            my,
            if fx.wah == 1 { "o".into() } else { "+".into() },
            bold(11.0 * fz),
        );
    }
    if fx.whammy {
        // The bar's graph: along the beat, deeper going down, with a line for the bar at rest.
        let pts = fx.whammy_shape();
        let (lo, hi) = pts
            .iter()
            .fold((0i16, 0i16), |(lo, hi), q| (lo.min(q.1), hi.max(q.1)));
        let (w, h) = (30.0 * z, 14.0 * z);
        let (left, bottom) = (x - 2.0 * z, *my + 4.0 * z);
        let at = |q: &(u8, i16)| {
            let along = f32::from(q.0) / f32::from(adua_model::model::BEND_LENGTH);
            Pos2::new(
                left + along * w,
                bottom - h + f32::from(hi - q.1) / f32::from((hi - lo).max(1)) * h,
            )
        };
        let rest = bottom - h + f32::from(hi) / f32::from((hi - lo).max(1)) * h;
        p.line_segment(
            [Pos2::new(left, rest), Pos2::new(left + w, rest)],
            PStroke::new(0.6 * z, ink.gamma_multiply(0.5)),
        );
        p.add(Shape::line(
            pts.iter().map(at).collect(),
            PStroke::new(1.2 * z, ink),
        ));
        *my -= h + 2.0 * z;
        label(
            p,
            my,
            sym_text(st, crate::style::SYM_WHAMMY),
            sym_font(st, crate::style::SYM_WHAMMY, fz),
        );
    }
    if fx.bridge_vibrato != 0 {
        let y = *my;
        let amp = if fx.bridge_vibrato == 2 { 3.0 } else { 2.0 } * z;
        let pts: Vec<Pos2> = (0..=6)
            .map(|i| {
                Pos2::new(
                    x - 6.0 * z + i as f32 * 3.0 * z,
                    y + if i % 2 == 0 { amp } else { -amp },
                )
            })
            .collect();
        p.add(Shape::line(pts, PStroke::new(1.3 * z, ink)));
        *my -= 10.0 * z;
    }
    if fx.rasgueado {
        label(
            p,
            my,
            sym_text(st, crate::style::SYM_RASG),
            sym_font(st, crate::style::SYM_RASG, fz),
        );
    }
    if fx.golpe != 0 {
        label(
            p,
            my,
            if fx.golpe == 1 {
                "golpe".into()
            } else {
                "golpe (T)".into()
            },
            italic(8.5 * fz),
        );
    }
    if fx.scrape != 0 {
        let t = format!(
            "{} {}",
            sym_text(st, crate::style::SYM_SCRAPE),
            if fx.scrape == 1 {
                "\u{2191}"
            } else {
                "\u{2193}"
            }
        );
        label(p, my, t, sym_font(st, crate::style::SYM_SCRAPE, fz));
    }
    if fx.dead_slap {
        label(p, my, "d.s.".into(), italic(9.0 * fz));
    }
    if fx.barre > 0 {
        let t = format!(
            "{}B{}",
            if fx.barre_half { "\u{00BD}" } else { "" },
            roman(fx.barre)
        );
        p.text(
            Pos2::new(x - 4.0 * z, *my),
            Align2::LEFT_CENTER,
            t,
            serif(10.5 * fz),
            ink,
        );
        *my -= 11.0 * z;
    }
    if fx.timer {
        let secs = time_at(c.song, c.bi, c.vbar.beat_start(0, bj));
        let r = p.text(
            Pos2::new(x - 4.0 * z, *my),
            Align2::LEFT_CENTER,
            fmt_time(secs),
            st.font_timer.id(fz),
            ink,
        );
        p.rect_stroke(
            r.expand(2.0 * z),
            0.0,
            PStroke::new(0.8 * z, ink),
            egui::StrokeKind::Outside,
        );
        *my -= 13.0 * z;
    }
    // Sustain pedal below the staves.
    if fx.pedal != 0 {
        let t = if fx.pedal == 1 { "Ped." } else { "\u{2731}" };
        p.text(
            Pos2::new(x - 3.0 * z, c.y0 + g.bottom - 3.0 * z),
            Align2::LEFT_BOTTOM,
            t,
            serif_bi(11.0 * fz),
            ink,
        );
    }
    // Fingering and string numbers on the notation.
    if g.std {
        let key = c.song.master[c.bi].key;
        let track = &c.song.tracks[c.ti];
        let bot = c.y0 + g.std_top + 4.0 * g.ls;
        for n in &beat.notes {
            let fx = &n.fx;
            if fx.lh_finger == 0 && fx.rh_finger == 0 && !fx.string_number {
                continue;
            }
            let pos = note_staff_pos(
                track,
                track.clef_at(c.bi),
                beat,
                key,
                n,
                st.capo_affects_std,
            );
            let y = bot - pos as f32 * g.ls * 0.5;
            if fx.lh_finger > 0 {
                let names = if st.lh_type == 1 {
                    ["P", "1", "2", "3", "4"]
                } else {
                    ["T", "1", "2", "3", "4"]
                };
                p.text(
                    Pos2::new(x - 13.0 * z, y),
                    Align2::RIGHT_CENTER,
                    names[(fx.lh_finger - 1).min(4) as usize],
                    bold(8.0 * fz * st.lh_scale),
                    ink,
                );
            }
            if fx.rh_finger > 0 {
                let names = match st.rh_type {
                    1 => ["p", "i", "m", "a", "x"],
                    2 => ["p", "i", "m", "a", "e"],
                    3 => ["t", "i", "m", "a", "o"],
                    _ => ["p", "i", "m", "a", "c"],
                };
                p.text(
                    Pos2::new(x + 9.0 * z, y - 6.0 * z),
                    Align2::LEFT_CENTER,
                    names[(fx.rh_finger - 1).min(4) as usize],
                    italic(8.5 * fz * st.rh_scale),
                    ink,
                );
            }
            if fx.string_number {
                let t = char::from_u32(0x2460 + n.string as u32)
                    .map(|c| c.to_string())
                    .unwrap_or_default();
                p.text(
                    Pos2::new(x, y - 11.0 * z),
                    Align2::CENTER_CENTER,
                    t,
                    music(10.0 * fz),
                    ink,
                );
            }
        }
    }
}

/// Seconds from the start of the song (first time through) to a point in bar `bi`.
fn time_at(song: &Song, bi: usize, tick: u32) -> f32 {
    let tempos = song.tempos();
    let secs =
        |b: usize, ticks: u32| ticks as f32 / QUARTER as f32 * 60.0 / tempos.at(b).max(1) as f32;
    (0..bi)
        .map(|b| secs(b, song.master[b].ticks()))
        .sum::<f32>()
        + secs(bi, tick)
}

/// Roman numerals for barre frets (1 to 24).
pub fn roman(n: u8) -> &'static str {
    const R: [&str; 25] = [
        "", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII", "XIII",
        "XIV", "XV", "XVI", "XVII", "XVIII", "XIX", "XX", "XXI", "XXII", "XXIII", "XXIV",
    ];
    R.get(n as usize).copied().unwrap_or("")
}

/// A beat shown in slash notation: a slash on the middle of each staff.
fn draw_slash(p: &Painter, c: &BarCtx, beat: &Beat, x: f32) {
    let g = &c.g;
    let z = c.z;
    let w = PStroke::new(2.4 * z, c.ink);
    let slash_at = |y: f32| {
        p.line_segment(
            [
                Pos2::new(x - 4.0 * z, y + 4.0 * z),
                Pos2::new(x + 4.0 * z, y - 4.0 * z),
            ],
            w,
        );
        if beat.dur.index() >= 1 {
            p.line_segment(
                [
                    Pos2::new(x + 4.0 * z, y - 3.0 * z),
                    Pos2::new(x + 4.0 * z, y - 3.0 * g.ls),
                ],
                PStroke::new(1.0 * z, c.ink),
            );
        }
    };
    if g.std {
        slash_at(c.y0 + g.std_top + 2.0 * g.ls);
    }
    if g.tab {
        slash_at(c.y0 + g.tab_top + (g.strings as f32 - 1.0) * g.ts * 0.5);
    }
}

/// An arpeggio: a wavy line beside the chord, with an arrow showing which way.
fn draw_arpeggio(p: &Painter, c: &BarCtx, beat: &Beat, x: f32) {
    let g = &c.g;
    let z = c.z;
    if beat.notes.is_empty() {
        return;
    }
    // A wavy line beside the notes of each staff, with the arrow showing the
    // direction: downwards (low string to high) points up the page.
    let down = beat.fx.arpeggio == 1;
    let line = |top: f32, bot: f32| {
        let ax = x - 11.0 * z;
        let pts: Vec<Pos2> = (0..=num::whole::<usize>((bot - top) / (1.5 * z)))
            .map(|i| {
                let y = top + i as f32 * 1.5 * z;
                Pos2::new(
                    ax + ((y - top) / (3.0 * z) * std::f32::consts::PI).sin() * 1.6 * z,
                    y,
                )
            })
            .collect();
        p.add(Shape::line(pts, PStroke::new(1.0 * z, c.ink)));
        let (tip, dir) = if down {
            (top - 3.0 * z, -1.0)
        } else {
            (bot + 3.0 * z, 1.0)
        };
        p.add(Shape::convex_polygon(
            vec![
                Pos2::new(ax - 3.0 * z, tip - dir * 5.0 * z),
                Pos2::new(ax + 3.0 * z, tip - dir * 5.0 * z),
                Pos2::new(ax, tip),
            ],
            c.ink,
            PStroke::NONE,
        ));
    };
    let span = |ys: &[f32], min: f32| {
        let lo = ys.iter().cloned().fold(f32::MAX, f32::min);
        let hi = ys.iter().cloned().fold(f32::MIN, f32::max);
        let extra = ((min - (hi - lo)) * 0.5).max(0.0);
        (lo - 4.0 * z - extra, hi + 4.0 * z + extra)
    };
    if g.tab {
        let ys: Vec<f32> = beat
            .notes
            .iter()
            .map(|n| c.y0 + g.string_y(g.tab_row(&c.song.tracks[c.ti], n).min(g.strings - 1)))
            .collect();
        let (t, b) = span(&ys, g.ts * 2.0);
        line(t, b);
    }
    if g.std && !c.lower {
        let track = &c.song.tracks[c.ti];
        let key = c.song.master[c.bi].key;
        let bot = c.y0 + g.std_top + 4.0 * g.ls;
        let ys: Vec<f32> = beat
            .notes
            .iter()
            .map(|n| {
                bot - note_staff_pos(
                    track,
                    track.clef_at(c.bi),
                    beat,
                    key,
                    n,
                    c.song.style.capo_affects_std,
                ) as f32
                    * g.ls
                    * 0.5
            })
            .collect();
        let (t, b) = span(&ys, g.ls * 2.0);
        line(t, b);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamics_carry_over_bars_of_rests() {
        let mut loud = Beat::rest(crate::model::Dur::Quarter);
        loud.notes = vec![Note::new(0, 0)];
        loud.dynamic = Dynamic::F;
        let bars = vec![Bar::new(vec![loud]), Bar::empty(), Bar::empty()];
        let track = Track {
            bars,
            ..Track::default()
        };
        assert_eq!(dynamic_before(&track, 0, 0), None); // so the first note is marked
        assert_eq!(dynamic_before(&track, 2, 0), Some(Dynamic::F));
        assert_eq!(dynamic_before(&track, 2, 1), None);
    }

    #[test]
    fn finger_numbers_make_room_only_when_a_diagram_shows_them() {
        let mut beat = Beat::rest(crate::model::Dur::Quarter);
        beat.notes = vec![Note::new(0, 3)];
        beat.chord_diagram = true;
        let mut track = Track {
            bars: vec![Bar::new(vec![beat])],
            ..Track::default()
        };
        assert_eq!(fingers_row(&track), 0.0);
        let look = &mut track.bars[0].beats[0].chord_look;
        (look.fingers, look.show_fingers) = (vec![-1, 1, 2, -1, -1, -1], true);
        assert_eq!(track.strings(), 6);
        assert!(fingers_row(&track) > 0.0);
        track.bars[0].beats[0].chord_look.show_fingers = false;
        assert_eq!(fingers_row(&track), 0.0);
    }
}
