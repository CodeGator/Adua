//! Lays out and draws the song as pages of standard notation and tablature,
//! with every shown track stacked in each system (a full score).

pub mod design;
mod draw;
mod playing;
use crate::num;
pub use draw::{
    beam_groups, draw_diagram, drum_note, jianpu_degree, jianpu_pitch, key_alter, key_positions,
    note_staff_pos, roman, staff_pos_name, staff_pos_pitch, written_alter, written_name,
};

use crate::fontspec::FontSpecExt;
use crate::model::*;
use draw::*;
use egui::{
    Align2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Stroke as PStroke, Vec2,
    epaint::TextShape,
};

/// Rhythm drawn with the tablature for a voice: 0 above it, 1 below it, 2 not at all.
pub fn tab_rhythm_pos(st: &Stylesheet, v: usize, has_std: bool) -> u8 {
    if st.rhythm_hide_with_std && has_std {
        2
    } else {
        st.rhythm_voice.get(v).copied().unwrap_or(2).min(2)
    }
}
use std::collections::BTreeMap;

pub const PAGE_GAP: f32 = 24.0;
/// The range of a bar's width factor in Design mode.
pub const STRETCH_MIN: f32 = 0.25;
pub const STRETCH_MAX: f32 = 4.0;
/// How far into its column, as a share of its width, a beat's notes are drawn.
pub const NOTE_IN_COLUMN: f32 = 0.35;
use crate::style::{FontSpec, HeaderItem, MM, Stylesheet, Tokens};

pub const INK: Color32 = Color32::from_rgb(20, 20, 24);
pub const PLAY: Color32 = Color32::from_rgb(240, 130, 20);

// Which staves a track shows is in the model crate, where the file formats need it too.
pub use crate::notation::{Notation, has_numbered, staves};

/// Vertical layout of one track inside a system (offsets from the system top).
#[derive(Clone, Copy)]
pub struct Geom {
    pub z: f32,
    pub ls: f32,
    pub ts: f32,
    pub std: bool,
    pub tab: bool,
    /// The tab is a drum track's strip: its lines are the drum tab's, and a note's is its drum line.
    pub drum: bool,
    pub strings: usize,
    pub top: f32,
    pub chord_y: f32,
    pub std_top: f32,
    pub lane_top: f32,
    pub tab_top: f32,
    pub rhythm_top: f32,
    /// Numbered (jianpu) notation: a lane between the notation staff and the tablature.
    pub num: bool,
    pub num_top: f32,
    /// Height of the numbered lane (there is one, for voice 1, as in Guitar Pro 8; taller if it
    /// has tuplets) and where its digits sit in it.
    pub num_lane: f32,
    pub num_base: f32,
    pub bottom: f32,
    /// Extra room above the staff for notes written far over it, on this line of music.
    pub headroom: f32,
    /// Keyboards: a second (bass clef) staff joined by a brace.
    pub grand: bool,
    pub std2_top: f32,
    pub clef: Clef,
}

/// Whether the numbered lane has a tuplet to show, whose number needs room above the digits.
fn num_has_tuplets(track: &Track) -> bool {
    track
        .bars
        .iter()
        .any(|b| b.beats.iter().any(|x| x.tuplet > 0))
}

/// The room a track needs above and below its notation staff in these bars, in half-spaces, for
/// notes written far off it.
fn staff_room(track: &Track, bars: &[usize], st: &Stylesheet) -> (i32, i32) {
    if track.clef() == Clef::Percussion {
        return drum_room(track, bars);
    }
    // What fits without extra room: two ledger lines above, three below.
    let (mut high, mut low) = (12, -6);
    for &bi in bars {
        let Some(bar) = track.bars.get(bi) else {
            continue;
        };
        for beat in (0..STORED_VOICES).flat_map(|v| bar.voice(v)) {
            for n in &beat.notes {
                let pos = note_staff_pos(track, track.clef_at(bi), beat, 0, n, st.capo_affects_std);
                // On a grand staff the notes below middle C are on the lower staff.
                match (track.grand(), pos <= -3) {
                    (true, true) => low = low.min(pos + 12),
                    (true, false) => high = high.max(pos),
                    (false, _) => (high, low) = (high.max(pos), low.min(pos)),
                }
            }
        }
    }
    // The numbered lane under a staff makes its own room below.
    (high - 12, if has_numbered(track) { 0 } else { -6 - low })
}

/// The room a drum track needs above and below its staff in these bars, in half-spaces: some
/// sounds are written far off it, and some carry a sign beyond their head.
fn drum_room(track: &Track, bars: &[usize]) -> (i32, i32) {
    if track.clef() != Clef::Percussion {
        return (0, 0);
    }
    // What fits without extra room.
    let (mut high, mut low) = (12, -8);
    for beat in bars
        .iter()
        .filter_map(|&b| track.bars.get(b))
        .flat_map(|b| (0..STORED_VOICES).flat_map(move |v| b.voice(v)))
    {
        for n in &beat.notes {
            let sound = track.pitch(n);
            let pos = drum_staff_pos(sound).0;
            // The room a sign takes over or under its note (the thumb's golpe is under the
            // staff, not beside its note).
            let (over, under) = match drum_sign(sound) {
                None | Some(DrumSign::Muted) => (0, 0),
                Some(DrumSign::Golpe) => (if drum_sign_below(sound) { 0 } else { 3 }, 0),
                Some(_) if drum_sign_below(sound) => (0, 4),
                Some(_) => (4, 0),
            };
            high = high.max(pos + over);
            low = low.min(pos - under);
        }
    }
    (high - 12, -8 - low)
}

/// How far the track's lowest note is written under its (lowest) staff, in half-spaces.
fn lowest_below_staff(track: &Track, st: &Stylesheet) -> i32 {
    let mut lowest = 0;
    for (bi, bar) in track.bars.iter().enumerate() {
        for v in 0..STORED_VOICES {
            for beat in bar.voice(v) {
                for n in &beat.notes {
                    let mut pos =
                        note_staff_pos(track, track.clef_at(bi), beat, 0, n, st.capo_affects_std);
                    // On a grand staff the notes below middle C are on the lower staff.
                    if track.grand() {
                        pos = if pos <= -3 { pos + 12 } else { 0 };
                    }
                    lowest = lowest.min(pos);
                }
            }
        }
    }
    -lowest
}

/// The most signs any of these tracks' staves needs for a key: the room a key signature takes.
fn key_signs(song: &Song, tis: &[usize], key: i8) -> usize {
    tis.iter()
        .map(|&t| &song.tracks[t])
        .filter(|t| t.clef() != Clef::Percussion)
        .map(|t| written_key(key, t.written_shift()).unsigned_abs() as usize)
        .max()
        .unwrap_or(0)
}

impl Geom {
    #[allow(clippy::too_many_arguments)]
    fn new(
        z: f32,
        notation: Notation,
        track: &Track,
        top: f32,
        first: bool,
        lyrics: bool,
        diagrams: f32,
        st: &Stylesheet,
        // Room wanted above and below the staff for notes written far off it.
        room: (f32, f32),
    ) -> Geom {
        // A drum track's strip has the six lines of Guitar Pro's drum tab, not one per virtual string.
        let drum = track.drum_tab() && notation != Notation::StandardOnly;
        let strings = if drum {
            crate::model::DRUM_TAB_LINES
        } else {
            track.strings()
        };
        let ls = 7.5 * z;
        let ts = 12.5 * z;
        let (std, tab) = staves(track, notation);
        let tab = tab || drum;
        // Tablature only: a drum track shows just its strip, as the drum tab of Guitar Pro 8 does.
        let std = std && !(drum && notation == Notation::TabOnly);
        let grand = std && track.grand();
        let chord_y = top
            + if first { 26.0 } else { 16.0 } * z
            + (52.0 + draw::fingers_row(track)) * z * diagrams;
        let lyrics_above = lyrics && st.lyrics_pos == 1;
        let lyrics_below = lyrics && st.lyrics_pos == 0;
        let mut y = chord_y + 2.0 * z + if lyrics_above { 14.0 * z } else { 0.0 };
        let std_top = y + 16.0 * z + room.0;
        let mut std2_top = std_top;
        if std {
            y = std_top + 4.0 * ls + 34.0 * z + room.1;
            if grand {
                std2_top = std_top + 4.0 * ls + 48.0 * z;
                y = std2_top + 4.0 * ls + 34.0 * z;
            }
        }
        // Numbered (jianpu) lanes go between the notation staff and the tablature, as in Guitar Pro 8.
        let num = has_numbered(track) && notation != Notation::TabOnly;
        let num_only = num && !std && !tab;
        // Under a staff it starts inside the gap (where dynamics go), which is roomier than GP8's,
        // and lower where the track's low notes and their marks need the room. Alone, it has room
        // above for the marks over the digits.
        let num_top = if num_only {
            y + 16.0 * z
        } else {
            let low = if num && std {
                lowest_below_staff(track, st)
            } else {
                0
            };
            // A lane with tuplets starts its digits low enough to clear a dynamic; another is
            // moved down for it.
            let dynamic = if std && !st.hide_dynamics && !num_has_tuplets(track) {
                8.0 * z
            } else {
                0.0
            };
            y - 18.0 * z + (low as f32 * ls * 0.5 - 8.0 * z).clamp(0.0, 40.0 * z) + dynamic
        };
        let (mut num_lane, mut num_base) = (34.0 * z, 13.0 * z);
        if num {
            let pad = if num_has_tuplets(track) {
                12.0 * z
            } else {
                0.0
            };
            num_lane = 34.0 * z + pad;
            num_base = 13.0 * z + pad;
            // Room under it for low numbers' dots, clear of "let ring" and the like.
            y = num_top + num_lane + if num_only { 0.0 } else { 7.0 * z };
        }
        let mut lane_top = y;
        let mut tab_top = lane_top + 18.0 * z;
        let mut rhythm_top = tab_top;
        if num_only {
            // Marks go just above the digits; hairpins and dynamics under the lanes.
            lane_top = num_top - 8.0 * z;
            tab_top = num_top;
            rhythm_top = y - 22.0 * z;
            y += 12.0 * z;
        }
        if tab {
            rhythm_top = tab_top + (strings as f32 - 1.0) * ts + 4.0 * z;
            let below = (0..STORED_VOICES).any(|v| tab_rhythm_pos(st, v, std) == 1);
            y = rhythm_top + if below { 26.0 } else { 10.0 } * z;
        }
        Geom {
            z,
            ls,
            ts,
            std,
            tab,
            drum,
            strings,
            top,
            chord_y,
            std_top,
            lane_top,
            tab_top,
            rhythm_top,
            num,
            num_top,
            num_lane,
            num_base,
            bottom: y + if lyrics_below { 20.0 } else { 4.0 } * z,
            headroom: room.0,
            grand,
            std2_top,
            clef: track.clef(),
        }
    }
    /// Offset from the system top of a notation position (half-spaces above the
    /// first staff's bottom line). On a grand staff, notes below middle C go on
    /// the lower staff.
    pub fn pos_y(&self, pos: i32) -> f32 {
        if self.grand && pos <= -3 {
            self.std2_top + 4.0 * self.ls - (pos + 12) as f32 * self.ls * 0.5
        } else {
            self.std_top + 4.0 * self.ls - pos as f32 * self.ls * 0.5
        }
    }
    /// The notation staves with the clefs of one bar (`clef_at`); a grand staff keeps its own.
    pub fn std_staves_in(&self, clef: Clef) -> Vec<(f32, Clef)> {
        let mut v = self.std_staves();
        if !self.grand {
            for s in &mut v {
                s.1 = clef;
            }
        }
        v
    }
    /// Top of each notation staff with its clef.
    pub fn std_staves(&self) -> Vec<(f32, Clef)> {
        match (self.std, self.grand) {
            (false, _) => vec![],
            (true, false) => vec![(self.std_top, self.clef)],
            (true, true) => vec![(self.std_top, self.clef), (self.std2_top, Clef::Bass)],
        }
    }
    pub fn string_y(&self, s: usize) -> f32 {
        self.tab_top + s as f32 * self.ts
    }
    /// The line of the tab (0 the top one) a note is drawn on: its string, or on a drum strip its
    /// drum line, the lowest at the bottom.
    pub fn tab_row(&self, track: &Track, n: &crate::model::Note) -> usize {
        if self.drum {
            crate::model::DRUM_TAB_LINES - 1 - usize::from(track.drum_line(n))
        } else {
            n.string as usize
        }
    }
    /// Numbered notation with no staff and no tablature.
    pub fn num_only(&self) -> bool {
        self.num && !self.std && !self.tab
    }
    /// Where the digits of the numbered lane sit.
    pub fn num_y(&self) -> f32 {
        self.num_top + self.num_base
    }
    /// Top and bottom staff lines of this track.
    pub fn staff_span(&self) -> (f32, f32) {
        if self.num_only() {
            return (self.num_top, self.num_top + self.num_lane);
        }
        let top = if self.std { self.std_top } else { self.tab_top };
        let bottom = if self.tab {
            self.string_y(self.strings - 1)
        } else if self.grand {
            self.std2_top + 4.0 * self.ls
        } else {
            self.std_top + 4.0 * self.ls
        };
        (top, bottom)
    }
}

#[derive(Clone)]
pub struct Block {
    pub ti: usize,
    pub g: Geom,
}

#[derive(Clone)]
pub struct BarLay {
    pub bar: usize,
    pub x: f32,
    pub w: f32,
    /// Per block: note x of each beat, and the column width it owns.
    pub beats_x: Vec<Vec<f32>>,
    pub beats_w: Vec<Vec<f32>>,
    pub clef: bool,
    pub time: bool,
    pub key_shown: bool,
    /// The shared time grid: onset ticks, column x and width, and where the columns end.
    pub cols_t: Vec<u32>,
    pub cols_x: Vec<f32>,
    pub cols_w: Vec<f32>,
    pub cols_end: f32,
    /// Where places given to beats by hand are measured from and to (see `MasterBar::beat_pos`).
    pub beats_start: f32,
    pub beats_end: f32,
    /// The room before the first column (clef, key, time).
    pub head: f32,
    /// Millimetres of printed line to a pixel of this one (see `MasterBar::width_mm`).
    pub mm_per_px: f32,
    /// How many bars this one stands for (more than 1 for a multirest).
    pub run: usize,
}

impl BarLay {
    /// Note x and column width of each beat of a list of beats (any voice).
    pub fn voice_xs(&self, beats: &[Beat]) -> (Vec<f32>, Vec<f32>) {
        let n = self.cols_t.len();
        let mut idxs = vec![];
        let mut t = 0u32;
        for b in beats {
            idxs.push(
                self.cols_t
                    .binary_search(&t)
                    .unwrap_or_else(|e| e.min(n.saturating_sub(1))),
            );
            t += b.ticks();
        }
        let mut xs = vec![];
        let mut ws = vec![];
        for (j, &idx) in idxs.iter().enumerate() {
            let end = idxs
                .get(j + 1)
                .copied()
                .unwrap_or(n)
                .max(idx + 1)
                .min(self.cols_w.len());
            let w: f32 = self
                .cols_w
                .get(idx..end)
                .map(|x| x.iter().sum())
                .unwrap_or(20.0);
            let cw = self.cols_w.get(idx).copied().unwrap_or(20.0);
            xs.push(self.cols_x.get(idx).copied().unwrap_or(self.cols_end) + cw * NOTE_IN_COLUMN);
            ws.push(w.max(cw));
        }
        (xs, ws)
    }
}

#[derive(Clone)]
pub struct SysLay {
    pub page: usize,
    pub y: f32,
    /// The tracks' places on this line of music, and its height.
    pub blocks: Vec<Block>,
    pub h: f32,
    pub bars: Vec<BarLay>,
}

pub struct Layout {
    /// Zoom of the music (the screen zoom times the stylesheet's proportion).
    pub z: f32,
    /// Zoom of the page itself (margins, header and footer).
    pub pz: f32,
    /// Zoom of the texts inside the systems.
    pub fz: f32,
    /// Page margins in page units.
    pub ml: f32,
    pub mr: f32,
    pub mt: f32,
    /// Where the first page's header parts end (page units from the page top):
    /// the title lines, the tunings and chord diagrams, the tempo.
    pub head: HeaderGeom,
    pub blocks: Vec<Block>,
    pub cur_block: usize,
    pub pages: usize,
    pub systems: Vec<SysLay>,
    pub bar_pos: Vec<(usize, usize)>,
    /// Page size in unzoomed units.
    pub pw: f32,
    pub ph: f32,
    /// Pages per row (1 = pages one under another).
    pub cols: usize,
}

impl Layout {
    pub fn page_w(&self) -> f32 {
        self.pw * self.pz
    }
    pub fn page_h(&self) -> f32 {
        self.ph * self.pz
    }
    pub fn total_h(&self) -> f32 {
        let rows = self.pages.div_ceil(self.cols.max(1));
        rows as f32 * (self.page_h() + PAGE_GAP) + PAGE_GAP
    }
    pub fn total_w(&self) -> f32 {
        let cols = self.cols.max(1).min(self.pages.max(1));
        cols as f32 * (self.page_w() + PAGE_GAP) + PAGE_GAP
    }
    pub fn page_origin(&self, page: usize, left: f32, top: f32) -> Pos2 {
        let cols = self.cols.max(1);
        let (row, col) = (page / cols, page % cols);
        Pos2::new(
            left + col as f32 * (self.page_w() + PAGE_GAP),
            top + PAGE_GAP + row as f32 * (self.page_h() + PAGE_GAP),
        )
    }
    /// Rect of a beat of the current track (relative to the page origin), and its page.
    pub fn beat_rect(
        &self,
        song: &Song,
        bar: usize,
        beat: usize,
        voice: usize,
    ) -> Option<(usize, Rect)> {
        let (si, bi) = *self.bar_pos.get(bar)?;
        let sys = &self.systems[si];
        let b = &sys.bars[bi];
        let (xs, wsv) =
            b.voice_xs(song.tracks[sys.blocks[self.cur_block].ti].bars[bar].voice(voice));
        let x = *xs.get(beat)?;
        let w = wsv[beat];
        let g = sys.blocks[self.cur_block].g;
        Some((
            sys.page,
            Rect::from_min_max(
                Pos2::new(x - w * 0.35, sys.y + g.top),
                Pos2::new(x + w * 0.65, sys.y + g.bottom),
            ),
        ))
    }
}

fn col_width(eff_ticks: u32, extra: f32, z: f32, spacing: f32) -> f32 {
    let r = eff_ticks as f32 / QUARTER as f32;
    // The stylesheet's rhythm proportion: 0.5 is the usual spacing.
    let k = (0.5 + spacing).clamp(0.3, 2.0);
    // Narrow enough that Morning Walk's first three bars share a line, as in Guitar Pro 8.
    (11.0 + 20.0 * k * r.powf(0.55) + extra) * z
}

/// Shared time grid of one bar over all shown tracks: onset ticks and widths.
fn bar_columns(song: &Song, tis: &[usize], bi: usize, z: f32) -> (Vec<u32>, Vec<f32>) {
    let spacing = song.style.rhythm_spacing;
    let mut onsets: BTreeMap<u32, (u32, f32)> = BTreeMap::new();
    for (&ti, v) in tis
        .iter()
        .flat_map(|ti| (0..STORED_VOICES).map(move |v| (ti, v)))
    {
        let bar = &song.tracks[ti].bars[bi];
        if v > 0 && !bar.voice_used(v) {
            continue;
        }
        let mut t = 0u32;
        for b in bar.voice(v) {
            let mut extra: f32 = 0.0;
            if (song.tracks[ti].has_tab() || song.tracks[ti].drum_tab())
                && b.notes.iter().any(|n| n.fret >= 10)
            {
                extra += 4.0;
            }
            if b.notes.iter().any(|n| n.ghost || n.harmonic || n.tie) {
                extra += 6.0;
            }
            let e = onsets.entry(t).or_insert((u32::MAX, 0.0));
            e.0 = e.0.min(b.ticks().max(1));
            e.1 = e.1.max(extra);
            t += b.ticks();
        }
    }
    let keys: Vec<u32> = onsets.keys().copied().collect();
    let mut widths = vec![];
    for (k, &t) in keys.iter().enumerate() {
        let (d, extra) = onsets[&t];
        let eff = match keys.get(k + 1) {
            Some(&n) => d.min(n - t),
            None => d,
        };
        widths.push(col_width(eff, extra, z, spacing));
    }
    (keys, widths)
}

pub fn layout(song: &Song, shown: &[usize], cur: usize, z: f32, notation: Notation) -> Layout {
    layout_ex(song, shown, cur, z, notation, None, false)
}

/// What part of the page header a click is on: 0 title, 1 tracks and tunings, 2 tempo.
pub fn header_zone(lay: &Layout, page: usize, rel: Pos2) -> Option<u8> {
    if page != 0
        || lay.systems.first().map(|s| rel.y >= s.y).unwrap_or(true)
        || rel.y < lay.mt * lay.pz
    {
        return None;
    }
    let y = rel.y / lay.pz;
    Some(if y < lay.head.rows_end {
        0
    } else if y < lay.head.tempo_y - 8.0 {
        1
    } else {
        2
    })
}

/// One row of header or footer text: each item with its alignment (0 left, 1 centre, 2 right).
#[derive(Clone, Default)]
pub struct HeaderRow {
    pub y: f32,
    pub h: f32,
    pub items: Vec<(String, u8, FontSpec)>,
}

/// Where the parts of the page header and footer go, in page units.
#[derive(Clone, Default)]
pub struct HeaderGeom {
    /// The title lines of the first page (y from the page top).
    pub rows: Vec<HeaderRow>,
    pub rows_end: f32,
    /// Track names and tunings on top of the score (height 0 when not shown).
    pub tuning_y: f32,
    pub tuning_h: f32,
    /// The row each track's name and tuning is on (a long list is wrapped), and a row's height.
    pub tuning_rows: Vec<usize>,
    pub tuning_row_h: f32,
    /// Chord diagrams on top of the score: track, bar and beat of each, and their rows.
    pub chords: Vec<(usize, usize, usize)>,
    pub chords_y: f32,
    pub chords_h: f32,
    /// The tempo marking's centre.
    pub tempo_y: f32,
    /// Where the first system may start on the first page and on the others.
    pub end: f32,
    pub other_end: f32,
    /// How far up from the page bottom the footer reaches (first page, others).
    pub foot_first: f32,
    pub foot_other: f32,
}

pub fn song_tokens(song: &Song, page: usize, pages: usize) -> Tokens<'_> {
    Tokens {
        title: &song.title,
        subtitle: &song.subtitle,
        artist: &song.artist,
        album: &song.album,
        words: &song.words,
        music: &song.music_by,
        tabber: &song.tabbed_by,
        copyright: &song.copyright,
        page: page + 1,
        pages,
    }
}

fn row_h(f: &FontSpec) -> f32 {
    f.size * crate::style::PT * 1.25
}

/// Lays out header or footer items in rows (y from 0). Lines whose tokens are
/// empty are left out; "Words & Music" replaces the two lines when they are the
/// same person. In a header, a left and a right item can share a row; in a
/// footer any items with different alignments share one.
pub fn text_rows(items: &[HeaderItem], tok: &Tokens, footer: bool) -> Vec<HeaderRow> {
    let same = !tok.words.trim().is_empty() && tok.words.trim() == tok.music.trim();
    let mut rows: Vec<HeaderRow> = vec![];
    let mut y = 0.0;
    let mut prev_align: Option<u8> = None;
    for it in items {
        if !it.on {
            continue;
        }
        match it.name.as_str() {
            "Words" | "Music" if same => continue,
            "Words & Music" if !same => continue,
            // The second copyright line goes with a copyright notice only.
            "Copyright (second line)" if tok.copyright.trim().is_empty() => continue,
            _ => {}
        }
        let Some(text) = tok.fill(&it.text) else {
            continue;
        };
        let h = row_h(&it.font);
        let join = match (rows.last(), prev_align) {
            (Some(r), Some(pa)) => {
                let used = r.items.iter().any(|x| x.1 == it.align);
                if footer {
                    !used
                } else {
                    !used && pa != 1 && it.align != 1
                }
            }
            _ => false,
        };
        if join {
            let r = rows.last_mut().unwrap();
            if h > r.h {
                y += h - r.h;
                r.h = h;
            }
            r.items.push((text, it.align, it.font.clone()));
        } else {
            rows.push(HeaderRow {
                y,
                h,
                items: vec![(text, it.align, it.font.clone())],
            });
            y += h;
        }
        prev_align = Some(it.align);
    }
    rows
}

/// The tuning lines shown for a track on top of the score (empty for tracks without strings).
pub fn tuning_lines(st: &Stylesheet, t: &Track) -> Vec<String> {
    if !t.has_strings() {
        return vec![];
    }
    let name_line = || {
        let mut n = tuning_name(&t.tuning);
        if n.contains('(') {
            n = "Standard tuning".into();
        }
        if !t.tuning_label.trim().is_empty() {
            n = t.tuning_label.clone();
        }
        n
    };
    if !t.tuning_label_visible {
        return vec![String::new()];
    }
    let standard = {
        let d = t.instrument.default_tuning();
        if d.len() == t.tuning.len() {
            d
        } else {
            tuning_presets(t.tuning.len())
                .first()
                .map(|x| x.1.clone())
                .unwrap_or_default()
        }
    };
    let strings: Vec<usize> = match st.tuning_mode {
        0 => return vec![name_line()],
        1 => (0..t.tuning.len()).collect(),
        _ => (0..t.tuning.len())
            .filter(|&s| standard.get(s) != Some(&t.tuning[s]))
            .collect(),
    };
    if strings.is_empty() {
        return vec![name_line()];
    }
    let circled = |s: usize| char::from_u32(0x2460 + num::fit::<u32>(s)).unwrap_or('?');
    let cell = |s: usize| format!("{}={}", circled(s), pitch_name(t.tuning[s], t.tuning_flat));
    let mut out = vec![];
    if st.tuning_mode == 1 {
        out.push(name_line());
    }
    if st.tuning_cols == 1 {
        out.push(
            strings
                .iter()
                .map(|&s| cell(s))
                .collect::<Vec<_>>()
                .join("  "),
        );
    } else {
        let half = strings.len().div_ceil(2);
        for r in 0..half {
            let mut line = cell(strings[r]);
            if let Some(&s2) = strings.get(r + half) {
                line = format!("{line}    {}", cell(s2));
            }
            out.push(line);
        }
    }
    out
}

type ChordKey = (Option<String>, Vec<(u8, u8)>);

/// Chord diagrams for the top of the score: one of each different chord, in order.
fn top_chords(song: &Song, tis: &[usize]) -> Vec<(usize, usize, usize)> {
    // Each chord is told apart by its name and its (string, fret) pairs.
    let mut seen: Vec<ChordKey> = vec![];
    let mut out = vec![];
    for &ti in tis {
        let t = &song.tracks[ti];
        if !t.has_strings() {
            continue;
        }
        for (bi, bar) in t.bars.iter().enumerate() {
            for (j, b) in bar.beats.iter().enumerate() {
                if !b.has_diagram() {
                    continue;
                }
                let mut shape: Vec<(u8, u8)> = b
                    .diagram_frets(t.strings())
                    .iter()
                    .enumerate()
                    .filter_map(|(s, f)| f.map(|f| (num::fit::<u8>(s), f)))
                    .collect();
                shape.sort();
                let key = (b.chord.clone(), shape);
                if !seen.contains(&key) {
                    seen.push(key);
                    out.push((ti, bi, j));
                }
            }
        }
    }
    out
}

/// Height of a chord diagram on top of the score, and the width each one takes.
pub fn top_chord_cell(st: &Stylesheet, strings: usize) -> (f32, f32) {
    let k = st.chords_top_size / 10.0;
    let w = 6.0 * k * (strings.max(2) as f32 - 1.0) + st.chords_top_spacing * MM + 22.0 * k;
    (72.0 * k, w)
}

/// About how much room a bar's direction signs take along its top, in the zoom `z`: the target
/// at its start and the jump at its end.
fn direction_room(mb: &MasterBar, z: f32) -> f32 {
    let target = match mb.direction_target {
        DirTarget::None => 0.0,
        DirTarget::Fine => 4.0 * 13.0 * 0.55 + 12.0,
        _ => 34.0,
    };
    let jump = if mb.direction_jump == DirJump::None {
        0.0
    } else {
        // The word of the jump, with a coda sign after "Da Coda".
        let extra = if matches!(mb.direction_jump, DirJump::DaCoda | DirJump::DaDoubleCoda) {
            3
        } else {
            0
        };
        (jump_label(mb.direction_jump).chars().count() + extra) as f32 * 12.5 * 0.55 + 12.0
    };
    (target + jump) * z
}

/// Which row of the header each track's name and tuning go on, in the order of `tis`: a row is
/// broken where the next would run past the page. (The layout has no way to measure text, so a
/// width is a little more than the characters need.)
fn tuning_rows(song: &Song, tis: &[usize], content_w: f32) -> Vec<usize> {
    let st = &song.style;
    let em = st.font_tuning.size * crate::style::PT;
    let pad = if st.tuning_framed { 3.0 } else { 0.0 };
    let (mut x, mut row) = (0.0, 0);
    tis.iter()
        .map(|&ti| {
            let t = &song.tracks[ti];
            let capo = if t.capo > 0 {
                format!("Capo fret {}", t.capo).chars().count()
            } else {
                0
            };
            let longest = tuning_lines(st, t)
                .iter()
                .map(|l| l.chars().count())
                .chain([t.name.chars().count(), capo])
                .max()
                .unwrap_or(0);
            let w = longest as f32 * em * 0.55 + 2.0 * pad;
            if x > 0.0 && x + w > content_w {
                row += 1;
                x = 0.0;
            }
            x += w + 22.0;
            row
        })
        .collect()
}

fn header_geom(song: &Song, tis: &[usize], content_w: f32, mt: f32) -> HeaderGeom {
    let st = &song.style;
    let mut h = HeaderGeom::default();
    let tok = song_tokens(song, 0, 1);
    let mut rows = text_rows(&st.first_header, &tok, false);
    for r in &mut rows {
        r.y += mt;
    }
    h.rows_end = rows.last().map(|r| r.y + r.h).unwrap_or(mt);
    h.rows = rows;
    let mut y = h.rows_end;
    h.tuning_y = y;
    if st.tuning_show && st.tuning_pos == 0 {
        let lh = st.font_tuning.size * crate::style::PT * 1.3;
        let lines = tis
            .iter()
            .map(|&ti| {
                let t = &song.tracks[ti];
                1 + tuning_lines(st, t).len().max(1) + usize::from(t.capo > 0)
            })
            .max()
            .unwrap_or(2);
        h.tuning_row_h = lines as f32 * lh + 4.0 + if st.tuning_framed { 6.0 } else { 0.0 };
        h.tuning_rows = tuning_rows(song, tis, content_w);
        h.tuning_h =
            h.tuning_row_h * (h.tuning_rows.iter().max().map_or(0, |r| r + 1)).max(1) as f32;
        y += h.tuning_h;
    }
    h.chords_y = y;
    if st.chords_top {
        h.chords = top_chords(song, tis);
        if !h.chords.is_empty() {
            let mut x = 0.0;
            let mut rows = 1;
            for &(ti, _, _) in &h.chords {
                let (_, w) = top_chord_cell(st, song.tracks[ti].strings());
                if x + w > content_w && x > 0.0 {
                    rows += 1;
                    x = 0.0;
                }
                x += w;
            }
            let (ch, _) = top_chord_cell(st, 6);
            h.chords_h = rows as f32 * ch + 4.0;
            y += h.chords_h;
        }
    }
    h.tempo_y = y + 10.0;
    // The first bar's section name and direction sign sit above its staff, under the tempo.
    let first = song.master.first();
    let above = first.map_or(0.0, |m| if m.marker.is_some() { 22.0 } else { 0.0 } + if m.direction_target != DirTarget::None { 14.0 } else { 0.0 });
    h.end = h.tempo_y + 6.0 + above;
    let mut other = text_rows(&st.other_header, &song_tokens(song, 1, 2), false);
    for r in &mut other {
        r.y += mt;
    }
    h.other_end = other.last().map(|r| r.y + r.h + 6.0).unwrap_or(mt);
    let foot = |items: &[HeaderItem], page: usize| -> f32 {
        text_rows(items, &song_tokens(song, page, page + 2), true)
            .iter()
            .map(|r| r.h)
            .sum()
    };
    let mb = st.margin_bottom * MM;
    h.foot_first = foot(&st.first_footer, 0) + (mb * 0.6).max(10.0);
    h.foot_other = foot(&st.other_footer, 1) + (mb * 0.6).max(10.0);
    h
}

/// Width of the longest track name in page units (estimated), for horizontal names.
fn names_width(song: &Song, tis: &[usize]) -> f32 {
    let st = &song.style;
    let longest = tis
        .iter()
        .map(|&ti| {
            let t = &song.tracks[ti];
            if st.name_first_mode == 0 {
                t.name.chars().count()
            } else {
                track_short_name(t).chars().count()
            }
        })
        .max()
        .unwrap_or(0);
    longest as f32 * st.font_track_h.size * crate::style::PT * 0.5 + 12.0
}

/// With `screen_w` (in screen pixels) the music runs on one continuous sheet
/// as wide as the window instead of separate pages.
pub fn layout_ex(
    song: &Song,
    shown: &[usize],
    cur: usize,
    zoom: f32,
    notation: Notation,
    screen_w: Option<f32>,
    horizontal: bool,
) -> Layout {
    let st = &song.style;
    let pz = zoom;
    let z = zoom * st.music_scale();
    let fz = if st.scale_fonts { z } else { pz };
    let (pw_mm, ph_mm) = st.page_mm();
    let (ml, mr, mt, mb) = (
        st.margin_left * MM,
        st.margin_right * MM,
        st.margin_top * MM,
        st.margin_bottom * MM,
    );
    let mut pw = screen_w.map(|w| (w / pz).max(560.0)).unwrap_or(pw_mm * MM);
    let page_h = ph_mm * MM;
    let continuous = screen_w.is_some();
    let mut tis: Vec<usize> = shown
        .iter()
        .copied()
        .filter(|&t| t < song.tracks.len())
        .collect();
    if !tis.contains(&cur) {
        tis.push(cur);
        tis.sort();
    }
    // The tracks' places on a line of music holding these bars, and the line's height.
    let line_of = |bars: &[usize]| -> (Vec<Block>, f32) {
        let mut blocks = vec![];
        let mut top = 0.0;
        for (k, &ti) in tis.iter().enumerate() {
            let t = &song.tracks[ti];
            let lyrics = st.lyrics_pos != 2
                && (!t.lyrics.trim().is_empty()
                    || t.bars
                        .iter()
                        .any(|b| b.beats.iter().any(|x| x.lyric.is_some())));
            let (std, tab) = staves(t, notation);
            // Numbered notation shown alone has no diagrams over its beats.
            let diagrams = st.chords_in_score
                && !t.hide_diagrams
                && (std || tab)
                && t.bars
                    .iter()
                    .any(|b| b.beats.iter().any(|x| x.has_diagram()));
            let dk = if diagrams {
                st.chords_in_score_size / 9.0
            } else {
                0.0
            };
            let strip_only = t.drum_tab() && notation == Notation::TabOnly;
            let (above, below) = if staves(t, notation).0 && !strip_only {
                staff_room(t, bars, st)
            } else {
                (0, 0)
            };
            // Half a staff space.
            let half = 7.5 * z * 0.5;
            let room = (above as f32 * half, below as f32 * half);
            let g = Geom::new(z, notation, t, top, k == 0, lyrics, dk, st, room);
            top = g.bottom;
            blocks.push(Block { ti, g });
        }
        let h = (top + 16.0 * z + (st.system_gap - 4.0) * MM * pz).max(top + 2.0 * z);
        (blocks, h)
    };
    let blocks = line_of(&[]).0;
    let cur_block = tis.iter().position(|&t| t == cur).unwrap_or(0);
    let content_w = (pw - ml - mr) * pz;
    let head = header_geom(song, &tis, pw - ml - mr, mt);
    // The first system can be indented (and is, to make room for horizontal track names).
    let single = tis.len() == 1;
    let names_on = if single {
        st.name_single
    } else {
        st.name_multi
    };
    let mut indent = if st.indent_on { st.indent * MM } else { 0.0 };
    if names_on && st.name_first_orient == 1 {
        indent = indent.max(names_width(song, &tis));
    }
    let indent_px = indent * pz;

    struct Pre {
        bi: usize,
        head: f32,
        onsets: Vec<u32>,
        widths: Vec<f32>,
        clef: bool,
        time: bool,
        key_shown: bool,
        run: usize,
    }
    let head_w = |clef: bool, time: bool, rep: bool, keys: usize| -> f32 {
        let mut h = 10.0 * z;
        if clef {
            h += 30.0 * z;
        }
        if time {
            h += 20.0 * z;
        }
        h += keys as f32 * 9.0 * z;
        if keys > 0 {
            h += 6.0 * z;
        }
        if rep {
            h += 8.0 * z;
        }
        h
    };
    let mut groups: Vec<Vec<Pre>> = vec![];
    let mut cur_g: Vec<Pre> = vec![];
    let mut used = 0.0;
    let mut prev_sig = (0u8, 0u8);
    let mut prev_key = 0i8;
    let mut skip_to = 0usize;
    let mut prev_join = false;
    for bi in 0..song.bar_count() {
        // The bars a multirest stands for are drawn by its first bar (one track at a time).
        if bi < skip_to {
            continue;
        }
        let run = if tis.len() == 1 {
            song.multirest_len(tis[0], bi)
        } else {
            1
        };
        skip_to = bi + run;
        let mb = &song.master[bi];
        let sig_changed = (mb.num, mb.den) != prev_sig;
        let section = st.time_each_section && mb.marker.is_some();
        let time = sig_changed || section;
        prev_sig = (mb.num, mb.den);
        let key_changed = mb.key != prev_key;
        prev_key = mb.key;
        let kn = key_signs(song, &tis, mb.key);
        let (onsets, mut widths) = if run > 1 {
            (vec![0], vec![70.0 * z])
        } else {
            bar_columns(song, &tis, bi, z)
        };
        // A bar wide enough for its direction signs (Fine, Segno, D.S. al Coda...), so that two
        // neighbours don't write over each other.
        let natural: f32 = widths.iter().sum();
        let need = direction_room(mb, z);
        if need > natural && natural > 0.0 {
            for w in &mut widths {
                *w *= need / natural;
            }
        }
        // What fits on a line is judged at natural widths, so stretching a bar never moves a bar to
        // another line; it only shares out the room of its own line differently.
        let sum: f32 = widths.iter().sum();
        // Design mode's bar width: only the proportions on a line matter, as it is always filled.
        if mb.stretch != 1.0 {
            let f = mb.stretch.clamp(STRETCH_MIN, STRETCH_MAX);
            for w in &mut widths {
                *w *= f;
            }
        }
        let sys_start = cur_g.is_empty();
        let first_system = groups.is_empty();
        let clef_changed = bi > 0
            && tis
                .iter()
                .any(|&t| song.tracks[t].clef_at(bi) != song.tracks[t].clef_at(bi - 1));
        let clef = clef_changed || sys_start && (st.clef_each_system || first_system);
        let time_here = time || (sys_start && st.time_each_system);
        // The key signature is written again after a change of clef.
        let keys_here = if sys_start || key_changed || clef_changed {
            kn
        } else {
            0
        };
        let w = head_w(clef, time_here, mb.repeat_open, keys_here) + sum + 8.0 * z;
        let room = if first_system {
            content_w - indent_px
        } else {
            content_w
        };
        if !cur_g.is_empty() && used + w > room && !prev_join {
            groups.push(std::mem::take(&mut cur_g));
            let clef = clef_changed || st.clef_each_system;
            let time = time || st.time_each_system;
            let head = head_w(clef, time, mb.repeat_open, kn);
            used = head + sum + 8.0 * z;
            cur_g.push(Pre {
                bi,
                head,
                onsets,
                widths,
                clef,
                time,
                key_shown: kn > 0,
                run,
            });
        } else {
            used += w;
            cur_g.push(Pre {
                bi,
                head: head_w(clef, time_here, mb.repeat_open, keys_here),
                onsets,
                widths,
                clef,
                time: time_here,
                key_shown: keys_here > 0,
                run,
            });
        }
        // A multirest's line flags are those of the last bar it stands for.
        let ending = song.layout_at(bi + run - 1);
        if ending.line_break && !cur_g.is_empty() {
            groups.push(std::mem::take(&mut cur_g));
            used = 0.0;
        }
        prev_join = ending.line_join;
    }
    if !cur_g.is_empty() {
        groups.push(cur_g);
    }

    let mut systems = vec![];
    let mut bar_pos = vec![(0usize, 0usize); song.bar_count()];
    let mut page = 0usize;
    let mut y = head.end * pz;
    let ng = groups.len();
    // The printed line, in millimetres: what Guitar Pro's bar widths are measured in.
    let line_mm = (pw_mm - st.margin_left - st.margin_right).max(10.0);
    for (gi, g) in groups.into_iter().enumerate() {
        let first_system = gi == 0;
        let room = if first_system {
            content_w - indent_px
        } else {
            content_w
        };
        let fixed: f32 = g.iter().map(|p| p.widths.iter().sum::<f32>()).sum();
        let heads: f32 = g.iter().map(|p| p.head + 8.0 * z).sum();
        let last = gi + 1 == ng;
        let natural = fixed + heads;
        let k = if last && natural < room * 0.75 {
            1.0
        } else {
            ((room - heads) / fixed.max(1.0)).max(0.3)
        };
        // Widths in millimetres (Design mode, or the file's), when every bar of the line has one.
        let given: f32 = g.iter().map(|p| song.layout_at(p.bi).width_mm).sum();
        let by_width = g
            .iter()
            .all(|p| p.run == 1 && song.layout_at(p.bi).width_mm > 0.0);
        // A last line that doesn't fill the page keeps its size.
        let px_per_mm = by_width.then(|| {
            if last && given < line_mm * 0.99 {
                content_w / line_mm
            } else {
                room / given
            }
        });
        // Pixels to a millimetre as the line is drawn, for widths dragged from here.
        let mm_per_px = match px_per_mm {
            Some(s) => 1.0 / s,
            None => {
                let drawn = fixed * k + heads;
                if last && drawn < room * 0.99 {
                    line_mm / content_w
                } else {
                    line_mm / drawn.max(1.0)
                }
            }
        };
        let limit = page_h
            - mb.max(
                if page == 0 {
                    head.foot_first
                } else {
                    head.foot_other
                } + 4.0,
            );
        let on_line: Vec<usize> = g.iter().flat_map(|p| p.bi..p.bi + p.run).collect();
        let (line_blocks, line_h) = line_of(&on_line);
        if !continuous && y + line_h > limit * pz && !systems.is_empty() {
            page += 1;
            y = head.other_end * pz;
        }
        let mut x = ml * pz + if first_system { indent_px } else { 0.0 };
        let mut bars = vec![];
        for p in g {
            let k = match px_per_mm {
                Some(s) => {
                    let cols: f32 = p.widths.iter().sum();
                    ((song.layout_at(p.bi).width_mm * s - p.head - 8.0 * z) / cols.max(1.0))
                        .max(0.1)
                }
                None => k,
            };
            // Column x positions.
            let mut cx = vec![];
            let mut cw = vec![];
            let mut bx = x + p.head;
            // Beats moved in Design mode (not in a multirest, which has one column).
            let mb = &song.master[p.bi];
            let own = song.layout_at(p.bi);
            let shifts: Vec<f32> = p
                .onsets
                .iter()
                .map(|&t| if p.run > 1 { 0.0 } else { mb.shift_at(t) * z })
                .collect();
            // Only the column's x moves: notes sit a share of the column's width after its x, so
            // they move by exactly the shift.
            for (j, w) in p.widths.iter().enumerate() {
                cx.push(bx + shifts[j]);
                cw.push(w * k);
                bx += w * k;
            }
            // Beats placed by hand: from the first beat's own place (0) to the end of the beats (1).
            let start = x + p.head + cw.first().map_or(0.0, |w| w * NOTE_IN_COLUMN);
            let beats_end = bx + 4.0 * z;
            if p.run == 1 {
                for (j, t) in p.onsets.iter().enumerate() {
                    if let Some(at) = own.beat_pos.iter().find(|s| s.0 == *t).map(|s| s.1) {
                        cx[j] = start + at * (beats_end - start) - cw[j] * NOTE_IN_COLUMN;
                    }
                }
            }
            let (beats_x, beats_w) = beat_places(song, &line_blocks, p.bi, &p.onsets, &cx, &cw, bx);
            let end = bx + 8.0 * z;
            bar_pos[p.bi] = (systems.len(), bars.len());
            for hidden in p.bi + 1..p.bi + p.run {
                bar_pos[hidden] = bar_pos[p.bi];
            }
            bars.push(BarLay {
                bar: p.bi,
                x,
                w: end - x,
                beats_x,
                beats_w,
                clef: p.clef,
                time: p.time,
                key_shown: p.key_shown,
                cols_t: p.onsets.clone(),
                cols_x: cx.clone(),
                cols_w: cw.clone(),
                cols_end: bx,
                beats_start: start,
                beats_end,
                head: p.head,
                mm_per_px,
                run: p.run,
            });
            x = end;
        }
        systems.push(SysLay {
            page,
            y,
            blocks: line_blocks,
            h: line_h,
            bars,
        });
        y += line_h;
    }
    if horizontal {
        // One long line: the sheet is as wide as the music.
        pw = systems
            .iter()
            .flat_map(|s| s.bars.last().map(|b| (b.x + b.w) / pz))
            .fold(560.0, f32::max)
            + mr;
    }
    Layout {
        z,
        pz,
        fz,
        ml,
        mr,
        mt,
        head,
        blocks,
        cur_block,
        pages: page + 1,
        cols: 1,
        bar_pos,
        pw,
        systems,
        ph: if continuous {
            (y / pz + mb + 20.0).max(400.0)
        } else {
            page_h
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn beat_places(
    song: &Song,
    blocks: &[Block],
    bi: usize,
    onsets: &[u32],
    cx: &[f32],
    cw: &[f32],
    bx: f32,
) -> (Vec<Vec<f32>>, Vec<Vec<f32>>) {
    let mut beats_x = vec![];
    let mut beats_w = vec![];
    for blk in blocks {
        let beats = &song.tracks[blk.ti].bars[bi].beats;
        let mut t = 0u32;
        let mut xs = vec![];
        let mut ws = vec![];
        let mut idxs = vec![];
        for b in beats {
            let idx = onsets
                .binary_search(&t)
                .unwrap_or_else(|e| e.min(onsets.len().saturating_sub(1)));
            idxs.push(idx);
            t += b.ticks();
        }
        for (j, &idx) in idxs.iter().enumerate() {
            let end = idxs
                .get(j + 1)
                .copied()
                .unwrap_or(onsets.len())
                .max(idx + 1)
                .min(cw.len());
            let w: f32 = cw[idx..end].iter().sum();
            xs.push(
                cx.get(idx).copied().unwrap_or(bx)
                    + cw.get(idx).copied().unwrap_or(20.0) * NOTE_IN_COLUMN,
            );
            ws.push(w.max(cw.get(idx).copied().unwrap_or(20.0)));
        }
        beats_x.push(xs);
        beats_w.push(ws);
    }
    (beats_x, beats_w)
}

/// How the playback cursor moves (Preferences > Interface > Playing cursor style).
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, serde::Serialize, serde::Deserialize)]
pub enum PlayCursor {
    /// No line: only the notes being heard are highlighted.
    None,
    /// The line glides from note to note.
    #[default]
    Smooth,
    /// The line jumps to each note as it is played.
    EachNote,
    /// The line jumps on each metronome beat.
    Metronome,
}

/// How the notes playing now are marked (Preferences > Interface > Playing note highlight).
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, serde::Serialize, serde::Deserialize)]
pub enum PlayNote {
    /// A glow on each note, rest or sign.
    #[default]
    Glow,
    /// A box round them, on each staff.
    Box,
    /// An arrow above and below the line of music.
    Arrows,
    /// A shaded column through every track.
    Column,
    None,
}

pub struct DrawCtx<'a> {
    pub song: &'a Song,
    pub ti: usize,
    pub cursor: (usize, usize, usize),
    pub selection: Option<((usize, usize), (usize, usize))>,
    /// During playback: the bar and the exact tick being heard.
    pub play_tick: Option<(usize, f32)>,
    pub music_font: bool,
    pub show_cursor: bool,
    /// The voice being edited (0 = voice 1).
    pub voice: usize,
    /// Staff position of the cursor when it is in the standard notation.
    pub cursor_std: Option<i32>,
    /// Drawing for print or export: no page shadow, every track and voice in
    /// full black, and no bar-length warnings.
    pub printing: bool,
    /// For export only: leave the paper out (a transparent background).
    pub transparent: bool,
    /// How the playback line moves.
    pub play_cursor: PlayCursor,
    /// Shade the bar being played.
    pub play_bar: bool,
    /// How the notes playing now are marked.
    pub play_note: PlayNote,
    /// The colour of everything that marks playback (`PLAY` unless chosen otherwise).
    pub play_color: Color32,
    /// Which mistakes show a bar in red (`model::ERR_*` bits).
    pub bar_errors: u8,
    /// Bars playback never reaches (empty when not checked).
    pub unreached: &'a [bool],
    /// Ring the notes of the current track that have their own playback settings (while the
    /// Audio Note Settings window is open).
    pub ring_playback: bool,
}

/// Where a click landed: on a tab string or a position of the notation staff.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Tab(usize),
    Std(i32),
    /// The start of a bar: 0 = clef, 1 = key signature, 2 = time signature.
    Head(u8),
    /// Above the staves: 0 = section name row, 1 = chord and text row.
    Above(u8),
    /// A tempo marking.
    Tempo,
}

pub(crate) fn fid(size: f32) -> FontId {
    FontId::proportional(size)
}
pub(crate) fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
pub(crate) fn italic(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("italic".into()))
}
pub(crate) fn serif(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("serif".into()))
}
pub(crate) fn serif_bi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("serif-bi".into()))
}
pub(crate) fn music(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("music".into()))
}

pub fn track_short_name(t: &Track) -> String {
    if t.short_name.trim().is_empty() {
        short_name(&t.name)
    } else {
        t.short_name.clone()
    }
}

pub fn short_name(name: &str) -> String {
    let n: String = name
        .split_whitespace()
        .last()
        .unwrap_or(name)
        .chars()
        .take(5)
        .collect::<String>()
        .to_lowercase();
    format!("{n}.")
}

/// Draws rows of header or footer text; `dy` moves them down (page units).
fn draw_rows(p: &Painter, lay: &Layout, rows: &[HeaderRow], origin: Pos2, dy: f32) {
    let pz = lay.pz;
    let left = origin.x + lay.ml * pz;
    let right = origin.x + (lay.pw - lay.mr) * pz;
    for r in rows {
        let y = origin.y + (r.y + dy) * pz;
        for (text, al, f) in &r.items {
            let (x, a) = match al {
                0 => (left, Align2::LEFT_TOP),
                2 => (right, Align2::RIGHT_TOP),
                _ => ((left + right) * 0.5, Align2::CENTER_TOP),
            };
            p.text(Pos2::new(x, y), a, text, f.id(pz), INK);
        }
    }
}

pub fn draw_page(p: &Painter, lay: &Layout, dc: &DrawCtx, page: usize, origin: Pos2) {
    let pz = lay.pz;
    let song = dc.song;
    let st = &song.style;
    let page_rect = Rect::from_min_size(origin, Vec2::new(lay.page_w(), lay.page_h()));
    if !dc.printing {
        p.rect_filled(
            page_rect.translate(Vec2::new(2.0, 3.0)),
            1.0,
            Color32::from_black_alpha(30),
        );
    }
    if !dc.transparent {
        p.rect_filled(page_rect, 0.0, Color32::WHITE);
    }
    let left = origin.x + lay.ml * pz;
    let right = origin.x + (lay.pw - lay.mr) * pz;
    if page == 0 {
        draw_rows(p, lay, &lay.head.rows, origin, 0.0);
        // Track names and tunings.
        if st.tuning_show && st.tuning_pos == 0 {
            let lh = st.font_tuning.size * crate::style::PT * 1.3 * pz;
            let pad = if st.tuning_framed { 3.0 * pz } else { 0.0 };
            let mut ty = origin.y + lay.head.tuning_y * pz + pad;
            let mut lx = left + pad;
            let mut row = 0;
            for (k, blk) in lay.blocks.iter().enumerate() {
                let tr = &song.tracks[blk.ti];
                // A long list goes on to another row.
                let at = lay.head.tuning_rows.get(k).copied().unwrap_or(0);
                if at != row {
                    row = at;
                    lx = left + pad;
                    ty = origin.y
                        + (lay.head.tuning_y + row as f32 * lay.head.tuning_row_h) * pz
                        + pad;
                }
                let f = st.font_tuning.id(pz);
                let mut yy = ty;
                let mut w = p
                    .text(
                        Pos2::new(lx, yy),
                        Align2::LEFT_TOP,
                        &tr.name,
                        f.clone(),
                        INK,
                    )
                    .width();
                yy += lh;
                for line in tuning_lines(st, tr) {
                    w = w.max(
                        p.text(Pos2::new(lx, yy), Align2::LEFT_TOP, line, f.clone(), INK)
                            .width(),
                    );
                    yy += lh;
                }
                if tr.capo > 0 {
                    w = w.max(
                        p.text(
                            Pos2::new(lx, yy),
                            Align2::LEFT_TOP,
                            format!("Capo fret {}", tr.capo),
                            st.font_capo.id(pz),
                            INK,
                        )
                        .width(),
                    );
                    yy += lh;
                }
                if st.tuning_framed && tr.has_strings() {
                    let r = Rect::from_min_max(
                        Pos2::new(lx - pad, ty - pad),
                        Pos2::new(lx + w + pad, yy),
                    );
                    p.rect_stroke(
                        r,
                        0.0,
                        PStroke::new(0.8 * pz, INK),
                        egui::StrokeKind::Outside,
                    );
                }
                lx += w + 22.0 * pz + 2.0 * pad;
            }
        }
        // Chord diagrams on top of the score.
        if !lay.head.chords.is_empty() {
            let k = st.chords_top_size / 10.0;
            let mut x = left;
            let mut y = origin.y + lay.head.chords_y * pz;
            for &(ti, bi, j) in &lay.head.chords {
                let t = &song.tracks[ti];
                let Some(beat) = t.bars.get(bi).and_then(|b| b.beats.get(j)) else {
                    continue;
                };
                let (ch, w) = top_chord_cell(st, t.strings());
                if x + w * pz > right && x > left {
                    x = left;
                    y += ch * pz;
                }
                let top = Pos2::new(x + w * pz * 0.5, y + 18.0 * k * pz);
                if let Some(name) = beat.chord.as_ref().filter(|_| !beat.chord_name_hidden) {
                    let mut f = st.font_chord.id(pz * k.max(0.5));
                    if st.chord_style == 1 {
                        f = FontSpec::new("Ink Free", st.font_chord.size, true, false)
                            .id(pz * k.max(0.5));
                    }
                    p.text(
                        Pos2::new(top.x, top.y - 2.0 * pz),
                        Align2::CENTER_BOTTOM,
                        name,
                        f,
                        INK,
                    );
                }
                draw::draw_diagram(p, t, beat, top, pz * k, st.chord_style, INK);
                x += w * pz;
            }
        }
        let first_note = lay
            .systems
            .first()
            .and_then(|s| s.bars.first())
            .and_then(|b| b.beats_x.first())
            .and_then(|v| v.first())
            .copied();
        let tp = Pos2::new(
            first_note
                .map(|x| origin.x + x - 2.0 * lay.z)
                .unwrap_or(left + 30.0 * pz),
            origin.y + lay.head.tempo_y * pz,
        );
        draw_small_note(p, tp, pz, INK);
        let r = p.text(
            Pos2::new(tp.x + 9.0 * pz, tp.y),
            Align2::LEFT_CENTER,
            tempo_label(st, song.tempo),
            st.font_tempo.id(pz),
            INK,
        );
        if song.master[0].tempo_ramp {
            let next = song
                .tempo_points()
                .get(1)
                .map(|q| q.1)
                .unwrap_or(song.tempo);
            let word = if next > song.tempo {
                "accel."
            } else if next < song.tempo {
                "rit."
            } else {
                ""
            };
            p.text(
                Pos2::new(r.right() + 6.0 * pz, tp.y),
                Align2::LEFT_CENTER,
                word,
                serif_bi(12.0 * pz),
                INK,
            );
        }
    } else {
        let rows = text_rows(&st.other_header, &song_tokens(song, page, lay.pages), false);
        draw_rows(p, lay, &rows, origin, lay.mt);
    }
    // Footer: its last line sits a little above the page's bottom edge.
    let items = if page == 0 {
        &st.first_footer
    } else {
        &st.other_footer
    };
    let rows = text_rows(items, &song_tokens(song, page, lay.pages), true);
    let total: f32 = rows.iter().map(|r| r.h).sum();
    let bottom = lay.ph - (st.margin_bottom * MM * 0.6).max(10.0);
    draw_rows(p, lay, &rows, origin, bottom - total);
    for (si, sys) in lay.systems.iter().enumerate() {
        if sys.page == page {
            draw_system(p, lay, dc, si, origin);
        }
    }
}

/// Where a bar's section name goes (x from the page's left, y of its bottom
/// from the page's top when `y0` is the system's top): from just before the
/// bar's first note, above the bar number, or above the first track's chord
/// names and texts when the bar has some, as Guitar Pro places it.
fn section_anchor(song: &Song, lay: &Layout, bl: &BarLay, y0: f32, z: f32) -> (f32, f32) {
    let g0 = lay.systems[lay.bar_pos[bl.bar].0].blocks[0].g;
    let first = bl
        .beats_x
        .first()
        .and_then(|v| v.first())
        .copied()
        .unwrap_or(bl.x + 10.0 * z);
    let x = first - 5.0 * z;
    let beats = &song.tracks[lay.blocks[0].ti].bars[bl.bar].beats;
    // Nothing is written above numbers shown alone, so the name needn't make way.
    let words = !g0.num_only();
    let above = words && beats.iter().any(|b| b.chord.is_some() || b.text.is_some());
    let diagram = words
        && !song.tracks[lay.blocks[0].ti].hide_diagrams
        && beats.iter().any(|b| b.has_diagram())
        && song.style.chords_in_score;
    let y = if diagram {
        y0 + g0.chord_y
            - (46.0 + draw::fingers_row(&song.tracks[lay.blocks[0].ti]))
                * z
                * song.style.chords_in_score_size
                / 9.0
            - 18.0 * z
    } else if above {
        y0 + g0.chord_y - 15.0 * z
    } else {
        y0 + g0.staff_span().0 - 11.0 * z - g0.headroom
    };
    (x, y)
}

/// "= 120" (or "= 120.0" when the stylesheet shows the decimal).
fn tempo_label(st: &Stylesheet, bpm: u32) -> String {
    if st.tempo_decimal {
        format!("= {bpm}.0")
    } else {
        format!("= {bpm}")
    }
}

/// What the parts of one system's drawing share.
struct SystemView<'a> {
    p: &'a Painter,
    lay: &'a Layout,
    dc: &'a DrawCtx<'a>,
    si: usize,
    o: Pos2,
    z: f32,
    sys: &'a SysLay,
    song: &'a Song,
    y0: f32,
    x_start: f32,
    x_end: f32,
    st: &'a Stylesheet,
    fz: f32,
    line: PStroke,
    thick: PStroke,
    cg: Geom,
    first_top: f32,
    last_bottom: f32,
}

fn draw_system(p: &Painter, lay: &Layout, dc: &DrawCtx, si: usize, o: Pos2) {
    let z = lay.z;
    let sys = &lay.systems[si];
    let song = dc.song;
    let y0 = o.y + sys.y;
    let x_start = o.x + sys.bars[0].x;
    let last = sys.bars.last().unwrap();
    let x_end = o.x + last.x + last.w;
    let st = &song.style;
    let fz = lay.fz;
    let line = PStroke::new(
        (st.staff_line / 0.13 * 0.8 * z.max(0.8)).clamp(0.3, 6.0),
        Color32::from_gray(70),
    );
    let thick = PStroke::new(1.0 * z.max(1.0), INK);
    let cb = lay.cur_block;
    let cg = sys.blocks[cb].g;
    let first_top = sys.blocks[0].g.staff_span().0;
    let last_bottom = sys.blocks.last().unwrap().g.staff_span().1;
    let v = SystemView {
        p,
        lay,
        dc,
        si,
        o,
        z,
        sys,
        song,
        y0,
        x_start,
        x_end,
        st,
        fz,
        line,
        thick,
        cg,
        first_top,
        last_bottom,
    };

    draw_system_highlights(&v);
    draw_system_joins(&v);
    draw_system_names(&v);
    draw_system_bars(&v);
    draw_system_rings(&v);
    draw_system_cursor(&v);
    playing::draw_system_playing(&v);
}

/// The cursor.
fn draw_system_cursor(v: &SystemView<'_>) {
    let p = v.p;
    let dc = v.dc;
    let o = v.o;
    let z = v.z;
    let sys = v.sys;
    let song = v.song;
    let y0 = v.y0;
    let cg = v.cg;
    // The cursor: a yellow box in the staff being edited (notation or tab) and a
    // grey box on the same note in the other staff.
    if dc.show_cursor
        && let Some(bl) = sys.bars.iter().find(|b| {
            b.bar == dc.cursor.0 || (b.run > 1 && (b.bar..b.bar + b.run).contains(&dc.cursor.0))
        })
    {
        let track = &song.tracks[dc.ti];
        let (cxs, _) = bl.voice_xs(track.bars[dc.cursor.0].voice(dc.voice));
        if let (Some(&bx), Some(beat)) = (
            cxs.get(dc.cursor.1),
            track.bars[dc.cursor.0].voice(dc.voice).get(dc.cursor.1),
        ) {
            let key = song.master[dc.cursor.0].key;
            let x = o.x + bx;
            let std_y = |pos: i32| y0 + cg.pos_y(pos);
            let tab_c = |s: usize| Pos2::new(x, y0 + cg.string_y(s.min(cg.strings - 1)));
            const FILL: [(u8, u8, u8); 4] = [
                (255, 214, 110),
                (130, 215, 140),
                (240, 150, 200),
                (180, 150, 240),
            ];
            const EDGE: [(u8, u8, u8); 4] = [
                (196, 140, 30),
                (50, 140, 70),
                (180, 60, 130),
                (110, 70, 190),
            ];
            let (fr, fg, fb) = FILL[dc.voice.min(3)];
            let (er, eg, eb) = EDGE[dc.voice.min(3)];
            let yellow = |r: Rect| {
                p.rect_filled(r, 3.0 * z, Color32::from_rgba_unmultiplied(fr, fg, fb, 150));
                p.rect_stroke(
                    r,
                    3.0 * z,
                    PStroke::new(1.3, Color32::from_rgb(er, eg, eb)),
                    egui::StrokeKind::Outside,
                );
            };
            let grey = |r: Rect| {
                p.rect_filled(
                    r,
                    3.0 * z,
                    Color32::from_rgba_unmultiplied(150, 150, 150, 70),
                );
                p.rect_stroke(
                    r,
                    3.0 * z,
                    PStroke::new(1.0, Color32::from_gray(120)),
                    egui::StrokeKind::Outside,
                );
            };
            let tab_box =
                |s: usize| Rect::from_center_size(tab_c(s), Vec2::new(15.0 * z, cg.ts * 0.95));
            let std_box = |pos: i32| {
                Rect::from_center_size(Pos2::new(x, std_y(pos)), Vec2::new(14.0 * z, cg.ls * 1.25))
            };
            match dc.cursor_std {
                // Numbered notation alone: the box is on the beat's digit.
                _ if cg.num_only() => yellow(Rect::from_center_size(
                    Pos2::new(x, y0 + cg.num_y()),
                    Vec2::new(13.0 * z, 16.0 * z),
                )),
                Some(pos) if cg.std => {
                    yellow(std_box(pos));
                    if cg.tab
                        && let Some(n) = beat.notes.iter().find(|n| {
                            draw::note_staff_pos(
                                track,
                                track.clef_at(dc.cursor.0),
                                beat,
                                key,
                                n,
                                dc.song.style.capo_affects_std,
                            ) == pos
                        })
                    {
                        grey(tab_box(cg.tab_row(track, n)));
                    }
                }
                // On a drum strip the box is on the line of the note at the cursor, if there is one.
                _ if cg.tab && cg.drum => {
                    if let Some(n) = beat.note_on(num::fit::<u8>(dc.cursor.2)) {
                        yellow(tab_box(cg.tab_row(track, n)));
                    }
                }
                _ if cg.tab => {
                    yellow(tab_box(dc.cursor.2));
                    if cg.std
                        && let Some(n) = beat.note_on(num::fit::<u8>(dc.cursor.2))
                    {
                        grey(std_box(draw::note_staff_pos(
                            track,
                            track.clef_at(dc.cursor.0),
                            beat,
                            key,
                            n,
                            dc.song.style.capo_affects_std,
                        )));
                    }
                }
                _ => {
                    yellow(std_box(4));
                }
            }
        }
    }
}

/// A disc behind each note that has its own playback settings.
fn draw_system_rings(v: &SystemView<'_>) {
    let p = v.p;
    let dc = v.dc;
    let o = v.o;
    let z = v.z;
    let sys = v.sys;
    let song = v.song;
    let y0 = v.y0;
    let cg = v.cg;
    // A blue disc behind each note that has its own playback settings.
    if dc.ring_playback {
        let track = &song.tracks[dc.ti];
        for bl in &sys.bars {
            let beats = track.bars[bl.bar].voice(dc.voice);
            let (xs, _) = bl.voice_xs(beats);
            for (beat, &bx) in beats.iter().zip(xs.iter()) {
                for n in beat
                    .notes
                    .iter()
                    .filter(|n| n.playback != crate::model::NotePlayback::default())
                {
                    let disc = |y: f32| {
                        p.circle_filled(
                            Pos2::new(o.x + bx, y0 + y),
                            10.0 * z,
                            Color32::from_rgba_unmultiplied(60, 120, 235, 70),
                        );
                    };
                    if cg.std {
                        let pos = draw::note_staff_pos(
                            track,
                            track.clef_at(bl.bar),
                            beat,
                            song.master[bl.bar].key,
                            n,
                            song.style.capo_affects_std,
                        );
                        disc(cg.pos_y(pos));
                    }
                    if cg.tab {
                        disc(cg.string_y(cg.tab_row(track, n).min(cg.strings - 1)));
                    }
                    if cg.num_only() {
                        disc(cg.num_y());
                    }
                }
            }
        }
    }
}

/// What the parts of one bar of a system share.
struct BarView<'a> {
    sv: &'a SystemView<'a>,
    lyric_maps: &'a [std::collections::HashMap<(usize, usize), String>],
    kbar: usize,
    bl: &'a BarLay,
    bi: usize,
    mb: &'a MasterBar,
    bx: f32,
    ex: f32,
    top0: f32,
}

/// The bars of the system, each with its numbers, marks and tracks.
fn draw_system_bars(v: &SystemView<'_>) {
    let o = v.o;
    let sys = v.sys;
    let song = v.song;
    let y0 = v.y0;
    let lyric_maps: Vec<std::collections::HashMap<(usize, usize), String>> =
        sys.blocks.iter().map(|b| song.lyric_map(b.ti)).collect();
    for (kbar, bl) in sys.bars.iter().enumerate() {
        let bi = bl.bar;
        let mb = &song.master[bi];
        let bx = o.x + bl.x;
        let ex = bx + bl.w;
        let g0 = sys.blocks[0].g;
        let top0 = y0 + g0.staff_span().0;
        let bv = BarView {
            sv: v,
            lyric_maps: &lyric_maps,
            kbar,
            bl,
            bi,
            mb,
            bx,
            ex,
            top0,
        };
        draw_bar_marks(&bv);
        draw_bar_tracks(&bv);
    }
}

/// What the parts of one bar of one track share.
struct TrackBar<'a> {
    bv: &'a BarView<'a>,
    k: usize,
    blk: &'a Block,
    g: Geom,
    track: &'a Track,
    bar: &'a Bar,
    top: f32,
    bottom: f32,
    wrong: bool,
}

/// A bar in every track of the system.
fn draw_bar_tracks(v: &BarView<'_>) {
    let dc = v.sv.dc;
    let sys = v.sv.sys;
    let song = v.sv.song;
    let y0 = v.sv.y0;
    let bi = v.bi;
    let mb = v.mb;
    for (k, blk) in sys.blocks.iter().enumerate() {
        let g = blk.g;
        let track = &song.tracks[blk.ti];
        let bar = &track.bars[bi];
        let (top, bottom) = g.staff_span();
        let (top, bottom) = (y0 + top, y0 + bottom);
        let wrong = !dc.printing
            && ((dc.bar_errors & crate::model::ERR_LENGTH != 0 && bar.wrong_length(mb.ticks()))
                || bar.note_errors(track.frets) & dc.bar_errors != 0
                || (dc.bar_errors & crate::model::ERR_UNREACHABLE != 0
                    && dc.unreached.get(bi) == Some(&true)));
        let tb = TrackBar {
            bv: v,
            k,
            blk,
            g,
            track,
            bar,
            top,
            bottom,
            wrong,
        };
        draw_track_errors(&tb);
        draw_track_barlines(&tb);
        draw_track_header(&tb);
        draw_track_sound_label(&tb);
        if draw_track_run(&tb) || draw_track_simile(&tb) {
            continue;
        }
        draw_track_voices(&tb);
    }
}

/// Every voice with notes, on the same staff.
fn draw_track_voices(v: &TrackBar<'_>) {
    let p = v.bv.sv.p;
    let lay = v.bv.sv.lay;
    let dc = v.bv.sv.dc;
    let o = v.bv.sv.o;
    let z = v.bv.sv.z;
    let song = v.bv.sv.song;
    let y0 = v.bv.sv.y0;
    let st = v.bv.sv.st;
    let lyric_maps = v.bv.lyric_maps;
    let bl = v.bv.bl;
    let bi = v.bv.bi;
    let mb = v.bv.mb;
    let k = v.k;
    let blk = v.blk;
    let g = v.g;
    let track = v.track;
    let bar = v.bar;
    // Every voice with notes, on the same staff. Voices not being edited are grey.
    let multi = (1..STORED_VOICES).any(|v| bar.voice_used(v));
    let rhythm_voice = (0..STORED_VOICES).find(|&v| bar.voice_used(v)).unwrap_or(0);
    let rv_pos = tab_rhythm_pos(st, rhythm_voice, g.std);
    for v in 0..STORED_VOICES {
        let editing = blk.ti == dc.ti && v == dc.voice;
        if v > 0 && !bar.voice_used(v) && !editing {
            continue;
        }
        if v == 0 && multi && !bar.voice_used(0) && !editing && !g.grand {
            continue;
        }
        let vbar = Bar::new(bar.voice(v).clone());
        let (xs, ws) = if v == 0 {
            (bl.beats_x[k].clone(), bl.beats_w[k].clone())
        } else {
            bl.voice_xs(&vbar.beats)
        };
        let grey = multi && blk.ti == dc.ti && v != dc.voice && !dc.printing;
        let bctx = BarCtx {
            song,
            ti: blk.ti,
            bi,
            g,
            y0,
            o,
            z,
            xs: &xs,
            ws: &ws,
            music_font: dc.music_font,
            lay,
            block: k,
            lyrics: &lyric_maps[k],
            voice: v,
            vbar: &vbar,
            multi,
            rhythm: {
                let rp = tab_rhythm_pos(st, v, g.std);
                rp != 2 && (v == rhythm_voice || rp != rv_pos)
            },
            vbar_main_used: bar.voice_used(0),
            lower: false,
            ink: if grey { Color32::from_gray(150) } else { INK },
        };
        if g.grand {
            let split = |bar: &Bar| draw::split_grand(track, bar, mb.key, st.capo_affects_std);
            let (up, low) = split(&vbar);
            let on = grand_voices(|w| {
                let (u, l) = split(&Bar::new(bar.voice(w).clone()));
                (!u.is_empty(), !l.is_empty())
            });
            // Stems are turned apart only where a staff has more than one voice.
            let upper = BarCtx {
                vbar: &up,
                multi: on.iter().filter(|s| s.0).count() > 1,
                ..bctx
            };
            if on[v].0 {
                draw_bar_content(p, &upper);
            }
            let mut g2 = g;
            g2.std_top = g.std2_top;
            let lower = BarCtx {
                vbar: &low,
                g: g2,
                lower: true,
                multi: on.iter().filter(|s| s.1).count() > 1,
                ..upper
            };
            if on[v].1 {
                draw::draw_lower_staff(p, &lower);
            }
        } else {
            draw_bar_content(p, &bctx);
        }
    }
}

/// A repeat sign for the previous bar or two.
fn draw_track_simile(v: &TrackBar<'_>) -> bool {
    let p = v.bv.sv.p;
    let o = v.bv.sv.o;
    let z = v.bv.sv.z;
    let sys = v.bv.sv.sys;
    let y0 = v.bv.sv.y0;
    let kbar = v.bv.kbar;
    let bl = v.bv.bl;
    let bi = v.bv.bi;
    let bx = v.bv.bx;
    let k = v.k;
    let g = v.g;
    let track = v.track;
    let bar = v.bar;
    // A repeat sign for the previous bar (or two) stands in for the notes.
    if bar.simile != Simile::None {
        // A two-bar repeat has one sign, across the bar line between its bars, as in
        // Guitar Pro 8 (where the two are on one line of music).
        let second = bar.simile == Simile::Two
            && track.bars[..bi]
                .iter()
                .rev()
                .take_while(|b| b.simile == Simile::Two)
                .count()
                % 2
                == 1;
        if bar.simile == Simile::Two
            && !second
            && kbar + 1 < sys.bars.len()
            && track
                .bars
                .get(bi + 1)
                .is_some_and(|b| b.simile == Simile::Two)
        {
            return true;
        }
        let first_note = bl
            .beats_x
            .get(k)
            .and_then(|v| v.first())
            .copied()
            .unwrap_or(bl.x + 20.0 * z);
        let cx = if second && kbar > 0 {
            bx
        } else {
            o.x + (first_note + bl.x + bl.w) * 0.5 - 4.0 * z
        };
        let mut mids = vec![];
        for (sy, _) in g.std_staves() {
            mids.push((y0 + sy + 2.0 * g.ls, g.ls));
        }
        if g.tab {
            mids.push((
                y0 + g.tab_top + (g.strings as f32 - 1.0) * g.ts * 0.5,
                g.ts * 0.8,
            ));
        }
        // The numbered lane shows the sign too, as in Guitar Pro 8.
        if g.num {
            mids.push((y0 + g.num_y(), 7.0 * z));
        }
        for (my, sp) in mids {
            for s in 0..bar.simile as u8 {
                let dx = s as f32 * 7.0 * z - (f32::from(bar.simile as u8) - 1.0) * 3.5 * z;
                p.line_segment(
                    [
                        Pos2::new(cx - 5.0 * z + dx, my + sp),
                        Pos2::new(cx + 5.0 * z + dx, my - sp),
                    ],
                    PStroke::new(3.0 * z, INK),
                );
            }
            let half = f32::from(bar.simile as u8) * 3.5 * z + 4.0 * z;
            p.circle_filled(Pos2::new(cx - half, my - sp * 0.5), 1.8 * z, INK);
            p.circle_filled(Pos2::new(cx + half, my + sp * 0.5), 1.8 * z, INK);
        }
        return true;
    }
    false
}

/// Several empty bars shown as one.
fn draw_track_run(v: &TrackBar<'_>) -> bool {
    let p = v.bv.sv.p;
    let z = v.bv.sv.z;
    let y0 = v.bv.sv.y0;
    let bl = v.bv.bl;
    let bx = v.bv.bx;
    let ex = v.bv.ex;
    let g = v.g;
    // Several empty bars shown as one: a thick bar across the staff, and their number.
    if bl.run > 1 {
        let mut mids = vec![];
        for (sy, _) in g.std_staves() {
            mids.push((y0 + sy + 2.0 * g.ls, g.ls));
        }
        if g.tab {
            mids.push((
                y0 + g.tab_top + (g.strings as f32 - 1.0) * g.ts * 0.5,
                g.ts * 0.8,
            ));
        }
        if g.num_only() {
            mids.push((y0 + g.num_y(), 7.0 * z));
        }
        let (lx, rx) = (bx + 12.0 * z, ex - 12.0 * z);
        for (my, sp) in &mids {
            p.rect_filled(
                Rect::from_min_max(Pos2::new(lx, my - sp * 0.5), Pos2::new(rx, my + sp * 0.5)),
                0.0,
                INK,
            );
            for x in [lx, rx] {
                p.line_segment(
                    [Pos2::new(x, my - sp * 1.4), Pos2::new(x, my + sp * 1.4)],
                    PStroke::new(1.5 * z, INK),
                );
            }
        }
        if let Some((my, sp)) = mids.first() {
            p.text(
                Pos2::new((lx + rx) * 0.5, my - sp * 2.4),
                Align2::CENTER_BOTTOM,
                format!("{}", bl.run),
                serif_bi(15.0 * z),
                INK,
            );
        }
        return true;
    }
    false
}

/// The clef, key, time signature and repeat start at the front of a bar.
/// The name of the sound a track changes to, over the bar where it does (the first bar says so
/// only when the song starts with another than the track's first).
fn draw_track_sound_label(v: &TrackBar<'_>) {
    let (track, bi) = (v.track, v.bv.bi);
    let k = if bi == 0 {
        track.first_sound()
    } else {
        match track.bars[bi]
            .sound
            .map(usize::from)
            .filter(|&k| k < track.sound_count())
        {
            Some(k) => k,
            None => return,
        }
    };
    if !track.switches() || (bi == 0 && k == 0) {
        return;
    }
    let name = k
        .checked_sub(1)
        .and_then(|i| track.sounds.get(i))
        .map(|s| s.name.trim())
        .filter(|n| !n.is_empty())
        .map_or_else(|| track.sound_name(k), str::to_string);
    let z = v.bv.sv.z;
    v.bv.sv.p.text(
        // Under the track's last staff, which is clear of the chord names and section names above.
        Pos2::new(v.bv.bx + 4.0 * z, v.bottom + 8.0 * z),
        Align2::LEFT_TOP,
        name,
        serif_bi(11.0 * z),
        INK,
    );
}

fn draw_track_header(v: &TrackBar<'_>) {
    let p = v.bv.sv.p;
    let dc = v.bv.sv.dc;
    let z = v.bv.sv.z;
    let sys = v.bv.sv.sys;
    let song = v.bv.sv.song;
    let y0 = v.bv.sv.y0;
    let st = v.bv.sv.st;
    let line = v.bv.sv.line;
    let kbar = v.bv.kbar;
    let bl = v.bv.bl;
    let bi = v.bv.bi;
    let mb = v.bv.mb;
    let bx = v.bv.bx;
    let g = v.g;
    let track = v.track;
    let top = v.top;
    let bottom = v.bottom;
    let mut hx = bx + 4.0 * z;
    if bl.clef {
        // In the middle of a line, only the staves whose clef changes show it.
        let here = track.clef_at(bi);
        let redraw = kbar == 0 || (bi > 0 && here != track.clef_at(bi - 1));
        for (st, cl) in g.std_staves_in(here).into_iter().filter(|_| redraw) {
            clef(
                p,
                // A clef in the middle of a line stands clear of the bar line.
                Pos2::new(hx + if kbar == 0 { 10.0 } else { 15.0 } * z, y0 + st),
                &g,
                cl,
                dc.music_font,
                INK,
            );
        }
        if g.tab && kbar == 0 {
            let mid = y0 + g.tab_top + (g.strings as f32 - 1.0) * g.ts * 0.5;
            let sp = ((g.strings as f32 - 1.0) * g.ts / 3.2).min(13.0 * z);
            for (i, ch) in ["T", "A", "B"].iter().enumerate() {
                p.text(
                    Pos2::new(hx + 10.0 * z, mid + (i as f32 - 1.0) * sp),
                    Align2::CENTER_CENTER,
                    *ch,
                    bold(sp * 1.05),
                    INK,
                );
            }
        }
        hx += if kbar == 0 { 28.0 } else { 32.0 } * z;
    }
    // The numbered lane says which note is 1: "1=G".
    // Alone, Guitar Pro 8 says it at the start and where the key changes, not on every line.
    let new_key = bi == 0 || song.master[bi - 1].key != mb.key;
    let at_start = bl.clef && kbar == 0;
    if g.num && (at_start || bl.key_shown) && (!g.num_only() || new_key) {
        p.text(
            // In the clef's column at the start of a system, so the key and the repeat sign stay clear.
            Pos2::new(
                if at_start { bx + 3.0 * z } else { hx - 4.0 * z },
                y0 + g.num_top + g.num_base,
            ),
            Align2::LEFT_CENTER,
            format!(
                "1={}",
                draw::jianpu_tonic(written_key(mb.key, track.written_shift()))
            ),
            bold(11.0 * z),
            INK,
        );
    }
    let on_line: Vec<usize> = sys.blocks.iter().map(|b| b.ti).collect();
    let signs = key_signs(song, &on_line, mb.key);
    if bl.key_shown && signs > 0 {
        // In the middle of a line, only where this staff's clef or the key changes.
        let here = track.clef_at(bi);
        let again = kbar == 0
            || bi == 0
            || song.master[bi - 1].key != mb.key
            || here != track.clef_at(bi - 1);
        for (st, cl) in g.std_staves_in(here).into_iter().filter(|_| again) {
            if cl == Clef::Percussion {
                continue;
            }
            let wkey = written_key(mb.key, cl.shift());
            let glyph = if wkey > 0 { "\u{266F}" } else { "\u{266D}" };
            for (i, &pos) in draw::key_positions_on(wkey, cl.sign()).iter().enumerate() {
                let yy = y0 + st + 4.0 * g.ls - pos as f32 * g.ls * 0.5;
                p.text(
                    Pos2::new(hx + 5.0 * z + i as f32 * 9.0 * z, yy),
                    Align2::CENTER_CENTER,
                    glyph,
                    music(g.ls * 2.8),
                    INK,
                );
            }
        }
        hx += signs as f32 * 9.0 * z + 6.0 * z;
    }
    // With numbered notation alone, Guitar Pro 8 has the time signature before the
    // repeat sign.
    let time_first = g.num_only() && bl.time;
    if mb.repeat_open {
        let lx = if time_first {
            hx + 17.0 * z
        } else if kbar == 0 && !bl.clef {
            bx
        } else {
            hx
        };
        p.line_segment(
            [Pos2::new(lx, top), Pos2::new(lx, bottom)],
            PStroke::new(3.0 * z, INK),
        );
        p.line_segment(
            [
                Pos2::new(lx + 4.0 * z, top),
                Pos2::new(lx + 4.0 * z, bottom),
            ],
            line,
        );
        repeat_dots(p, &g, y0, lx + 9.0 * z, z, INK);
        hx += 10.0 * z;
    }
    if bl.time {
        // The repeat sign moved hx on; a time signature before it stays where hx was.
        let tx = hx + 8.0 * z
            - if time_first && mb.repeat_open {
                10.0 * z
            } else {
                0.0
            };
        if g.num_only() {
            for (n, dy) in [(mb.num, -6.5), (mb.den, 7.0)] {
                p.text(
                    Pos2::new(tx, y0 + g.num_y() + dy * z),
                    Align2::CENTER_CENTER,
                    n.to_string(),
                    bold(14.0 * z),
                    INK,
                );
            }
        }
        let common = st.common_time_c && matches!((mb.num, mb.den), (4, 4) | (2, 2));
        for (sy, _) in g.std_staves() {
            if common {
                let cut = mb.num == 2;
                if dc.music_font {
                    p.text(
                        Pos2::new(tx, y0 + sy + 2.0 * g.ls),
                        Align2::CENTER_CENTER,
                        if cut { "\u{1D135}" } else { "\u{1D134}" },
                        music(g.ls * 4.2),
                        INK,
                    );
                } else {
                    p.text(
                        Pos2::new(tx, y0 + sy + 2.0 * g.ls),
                        Align2::CENTER_CENTER,
                        "C",
                        bold(g.ls * 3.4),
                        INK,
                    );
                    if cut {
                        p.line_segment(
                            [
                                Pos2::new(tx, y0 + sy - 0.5 * g.ls),
                                Pos2::new(tx, y0 + sy + 4.5 * g.ls),
                            ],
                            PStroke::new(1.2 * z, INK),
                        );
                    }
                }
                continue;
            }
            let f = bold(g.ls * 2.6);
            p.text(
                Pos2::new(tx, y0 + sy + g.ls),
                Align2::CENTER_CENTER,
                format!("{}", mb.num),
                f.clone(),
                INK,
            );
            p.text(
                Pos2::new(tx, y0 + sy + 3.0 * g.ls),
                Align2::CENTER_CENTER,
                format!("{}", mb.den),
                f,
                INK,
            );
        }
        if g.tab {
            let h = (g.strings as f32 - 1.0) * g.ts;
            let f = bold((h * 0.42).min(26.0 * z));
            p.text(
                Pos2::new(tx, y0 + g.tab_top + h * 0.27),
                Align2::CENTER_CENTER,
                format!("{}", mb.num),
                f.clone(),
                INK,
            );
            p.text(
                Pos2::new(tx, y0 + g.tab_top + h * 0.73),
                Align2::CENTER_CENTER,
                format!("{}", mb.den),
                f,
                INK,
            );
        }
    }
}

/// The bar lines, repeat signs and ends.
fn draw_track_barlines(v: &TrackBar<'_>) {
    let p = v.bv.sv.p;
    let z = v.bv.sv.z;
    let sys = v.bv.sv.sys;
    let song = v.bv.sv.song;
    let y0 = v.bv.sv.y0;
    let st = v.bv.sv.st;
    let line = v.bv.sv.line;
    let bi = v.bv.bi;
    let mb = v.bv.mb;
    let ex = v.bv.ex;
    let k = v.k;
    let g = v.g;
    let top = v.top;
    let bottom = v.bottom;
    // Bar lines.
    if mb.repeat_close > 0 {
        p.line_segment(
            [
                Pos2::new(ex - 4.0 * z, top),
                Pos2::new(ex - 4.0 * z, bottom),
            ],
            line,
        );
        p.line_segment(
            [Pos2::new(ex, top), Pos2::new(ex, bottom)],
            PStroke::new(3.0 * z, INK),
        );
        repeat_dots(p, &g, y0, ex - 9.0 * z, z, INK);
        if mb.repeat_close > 2 && k == 0 {
            p.text(
                Pos2::new(ex - 2.0 * z, top - 4.0 * z),
                Align2::RIGHT_BOTTOM,
                format!("x{}", mb.repeat_close),
                fid(10.0 * z),
                INK,
            );
        }
    } else if mb.double_bar && bi + 1 != song.bar_count() {
        p.line_segment(
            [
                Pos2::new(ex - 3.5 * z, top),
                Pos2::new(ex - 3.5 * z, bottom),
            ],
            line,
        );
        p.line_segment([Pos2::new(ex, top), Pos2::new(ex, bottom)], line);
    } else if bi + 1 == song.bar_count() {
        p.line_segment(
            [
                Pos2::new(ex - 4.0 * z, top),
                Pos2::new(ex - 4.0 * z, bottom),
            ],
            line,
        );
        p.line_segment(
            [Pos2::new(ex, top), Pos2::new(ex, bottom)],
            PStroke::new(3.0 * z, INK),
        );
    } else if st.extended_barlines {
        if k == 0 {
            let lb = y0 + sys.blocks.last().unwrap().g.staff_span().1;
            p.line_segment([Pos2::new(ex, top), Pos2::new(ex, lb)], line);
        }
    } else if mb.free_time {
        // Free time: dotted bar lines.
        let mut spans = vec![];
        if g.std {
            let low = if g.grand { g.std2_top } else { g.std_top };
            spans.push((y0 + g.std_top, y0 + low + 4.0 * g.ls));
        }
        if g.tab {
            spans.push((y0 + g.tab_top, y0 + g.string_y(g.strings - 1)));
        }
        if g.num_only() {
            spans.push((top, bottom));
        }
        for (a, b) in spans {
            p.add(egui::Shape::dashed_line(
                &[Pos2::new(ex, a), Pos2::new(ex, b)],
                line,
                2.5 * z,
                2.0 * z,
            ));
        }
    } else {
        if g.std {
            let low = if g.grand { g.std2_top } else { g.std_top };
            p.line_segment(
                [
                    Pos2::new(ex, y0 + g.std_top),
                    Pos2::new(ex, y0 + low + 4.0 * g.ls),
                ],
                line,
            );
        }
        if g.tab {
            p.line_segment(
                [
                    Pos2::new(ex, y0 + g.tab_top),
                    Pos2::new(ex, y0 + g.string_y(g.strings - 1)),
                ],
                line,
            );
        }
    }
    // The numbered lane gets the bar line too (heavier at a repeat or the song's end).
    if g.num {
        let heavy = mb.repeat_close > 0 || bi + 1 == song.bar_count();
        // Joins the staff above to the tablature below, so the bar line runs unbroken.
        let low = if g.grand { g.std2_top } else { g.std_top };
        let a = if g.std {
            y0 + low + 4.0 * g.ls
        } else {
            y0 + g.num_top
        };
        let b = if g.tab {
            y0 + g.tab_top
        } else {
            y0 + g.num_top + g.num_lane
        };
        let w = if heavy { 2.5 * z } else { line.width };
        p.line_segment([Pos2::new(ex, a), Pos2::new(ex, b)], PStroke::new(w, INK));
    }
}

/// A bar of the wrong length shows in red, with how far off it is.
fn draw_track_errors(v: &TrackBar<'_>) {
    let p = v.bv.sv.p;
    let dc = v.bv.sv.dc;
    let z = v.bv.sv.z;
    let bi = v.bv.bi;
    let mb = v.bv.mb;
    let bx = v.bv.bx;
    let ex = v.bv.ex;
    let bar = v.bar;
    let top = v.top;
    let bottom = v.bottom;
    let wrong = v.wrong;
    // Bars that are too short or too long show in red (except the one being edited).
    if wrong && dc.cursor.0 != bi {
        p.rect_filled(
            Rect::from_min_max(
                Pos2::new(bx + 1.0, top - 3.0 * z),
                Pos2::new(ex - 1.0, bottom + 3.0 * z),
            ),
            0.0,
            Color32::from_rgba_unmultiplied(235, 60, 60, 30),
        );
        p.rect_filled(
            Rect::from_min_max(Pos2::new(bx + 1.0, top - 2.0 * z), Pos2::new(ex - 1.0, top)),
            0.0,
            Color32::from_rgba_unmultiplied(230, 60, 60, 160),
        );
    }
    // How far off the bar is: "+1 beat" to add, "-1/2 beat" to remove (for the first wrong voice).
    if wrong && let Some(&(_, d)) = bar.length_errors(mb.ticks()).first() {
        let words = crate::model::beats_words(num::fit::<u32>(d.unsigned_abs()), mb.den);
        let label = if d < 0 {
            format!("+{words} needed")
        } else {
            format!("\u{2212}{words} too many")
        };
        p.text(
            Pos2::new(ex - 4.0 * z, top - 4.0 * z),
            Align2::RIGHT_BOTTOM,
            label,
            bold(8.5 * z),
            Color32::from_rgb(210, 45, 45),
        );
    }
}

/// A bar's number, endings, feel, marker, directions and tempo, above the first track.
fn draw_bar_marks(v: &BarView<'_>) {
    let p = v.sv.p;
    let lay = v.sv.lay;
    let o = v.sv.o;
    let z = v.sv.z;
    let song = v.sv.song;
    let y0 = v.sv.y0;
    let st = v.sv.st;
    let fz = v.sv.fz;
    let kbar = v.kbar;
    let bl = v.bl;
    let bi = v.bi;
    let mb = v.mb;
    let bx = v.bx;
    let ex = v.ex;
    let top0 = v.top0;
    // Bar number, section name and tempo changes, above the first track.
    if st.bar_numbers == 0 || (st.bar_numbers == 1 && kbar == 0) {
        p.text(
            Pos2::new(bx + 2.0 * z, top0 - 3.0 * z),
            Align2::LEFT_BOTTOM,
            format!("{}", bi + 1),
            st.font_bar_number.id(fz),
            Color32::from_gray(100),
        );
    }
    if mb.endings != 0 {
        let ey = top0 - 13.0 * z;
        let first = bi == 0 || song.master[bi - 1].endings != mb.endings;
        let last = bi + 1 >= song.bar_count() || song.master[bi + 1].endings != mb.endings;
        let st = PStroke::new(1.0 * z, INK);
        p.line_segment(
            [Pos2::new(bx + 2.0 * z, ey), Pos2::new(ex - 3.0 * z, ey)],
            st,
        );
        if first {
            p.line_segment(
                [
                    Pos2::new(bx + 2.0 * z, ey),
                    Pos2::new(bx + 2.0 * z, ey + 8.0 * z),
                ],
                st,
            );
            let lab: Vec<String> = (0..8)
                .filter(|k| mb.endings & (1 << k) != 0)
                .map(|k| format!("{}.", k + 1))
                .collect();
            p.text(
                Pos2::new(bx + 5.0 * z, ey + 1.0 * z),
                Align2::LEFT_TOP,
                lab.join(" "),
                serif(11.0 * z),
                INK,
            );
        }
        if last {
            p.line_segment(
                [
                    Pos2::new(ex - 3.0 * z, ey),
                    Pos2::new(ex - 3.0 * z, ey + 8.0 * z),
                ],
                st,
            );
        }
    }
    let prev_feel = bi > 0 && song.master[bi - 1].triplet_feel;
    if mb.triplet_feel != prev_feel {
        let lab = if mb.triplet_feel {
            "Swing feel (\u{266B} = \u{2669}\u{00B3}\u{266A})"
        } else {
            "Straight feel"
        };
        p.text(
            Pos2::new(bx + 4.0 * z, y0 + 7.0 * z),
            Align2::LEFT_TOP,
            lab,
            serif_bi(11.0 * z),
            INK,
        );
    }
    if let Some(m) = &mb.marker {
        let framed = m.starts_with('[') && m.ends_with(']') && m.len() > 2;
        let label = if framed {
            &m[1..m.len() - 1]
        } else {
            m.as_str()
        };
        let (sx, sy) = section_anchor(song, lay, bl, y0, z);
        let r = p.text(
            Pos2::new(o.x + sx + if framed { 3.0 * z } else { 0.0 }, sy),
            Align2::LEFT_BOTTOM,
            label,
            st.font_section.id(fz),
            INK,
        );
        if framed {
            p.rect_stroke(
                r.expand2(Vec2::new(3.0 * z, 1.0 * z)),
                0.0,
                PStroke::new(1.0 * z, INK),
                egui::StrokeKind::Outside,
            );
        }
    }
    // Direction targets (Segno, Coda, Fine) at the start of the bar, jumps at its end.
    if mb.direction_target != DirTarget::None {
        let tx = bx + 6.0 * z;
        // Above the section name when the bar has one.
        let ty = if mb.marker.is_some() {
            section_anchor(song, lay, bl, y0, z).1 - 22.0 * z
        } else {
            top0 - 16.0 * z
        };
        match mb.direction_target {
            DirTarget::Fine => {
                p.text(
                    Pos2::new(tx, ty),
                    Align2::LEFT_CENTER,
                    "Fine",
                    serif_bi(13.0 * z),
                    INK,
                );
            }
            t => {
                let glyph = match t {
                    DirTarget::Segno => "\u{1D10B}",
                    DirTarget::SegnoSegno => "\u{1D10B}\u{1D10B}",
                    DirTarget::Coda => "\u{1D10C}",
                    _ => "\u{1D10C}\u{1D10C}",
                };
                let gx = if mb.marker.is_some() {
                    bx + bl.w * 0.5
                } else {
                    tx + 6.0 * z
                };
                p.text(
                    Pos2::new(gx, ty - 2.0 * z),
                    Align2::CENTER_CENTER,
                    glyph,
                    music(20.0 * z),
                    INK,
                );
            }
        }
    }
    if mb.direction_jump != DirJump::None {
        let mut lab = jump_label(mb.direction_jump).to_string();
        if matches!(mb.direction_jump, DirJump::DaCoda | DirJump::DaDoubleCoda) {
            lab.push_str(if mb.direction_jump == DirJump::DaCoda {
                " \u{1D10C}"
            } else {
                " \u{1D10C}\u{1D10C}"
            });
        }
        p.text(
            Pos2::new(ex - 4.0 * z, top0 - 14.0 * z),
            Align2::RIGHT_CENTER,
            lab,
            FontId::new(12.5 * z, FontFamily::Name("serif-bi".into())),
            INK,
        );
    }

    if let Some(t) = mb.tempo
        && bi != 0
    {
        let tp = Pos2::new(bx + 70.0 * z, y0 + 14.0 * z);
        draw_small_note(p, tp, z, INK);
        let r = p.text(
            Pos2::new(tp.x + 9.0 * z, tp.y),
            Align2::LEFT_CENTER,
            tempo_label(st, t),
            st.font_tempo.id(fz),
            INK,
        );
        if mb.tempo_ramp {
            let next = song
                .tempo_points()
                .into_iter()
                .find(|q| q.0 > bi)
                .map(|q| q.1)
                .unwrap_or(t);
            let word = if next > t {
                "accel."
            } else if next < t {
                "rit."
            } else {
                ""
            };
            p.text(
                Pos2::new(r.right() + 6.0 * z, tp.y),
                Align2::LEFT_CENTER,
                word,
                serif_bi(12.0 * z),
                INK,
            );
        }
    }
}

/// Brackets, track names and tunings, down the left of the system.
fn draw_system_names(v: &SystemView<'_>) {
    let p = v.p;
    let lay = v.lay;
    let dc = v.dc;
    let si = v.si;
    let z = v.z;
    let sys = v.sys;
    let song = v.song;
    let y0 = v.y0;
    let x_start = v.x_start;
    let x_end = v.x_end;
    let st = v.st;
    let fz = v.fz;
    let line = v.line;
    // Brackets: per track (notation with its tablature) or per group of similar instruments.
    let bracket = |a: f32, b: f32| {
        let bx = x_start - 6.0 * z;
        p.line_segment(
            [Pos2::new(bx, a - 3.0 * z), Pos2::new(bx, b + 3.0 * z)],
            PStroke::new(2.6 * z, INK),
        );
        p.line_segment(
            [
                Pos2::new(bx - 1.0 * z, a - 3.0 * z),
                Pos2::new(bx + 6.0 * z, a - 7.0 * z),
            ],
            PStroke::new(1.4 * z, INK),
        );
        p.line_segment(
            [
                Pos2::new(bx - 1.0 * z, b + 3.0 * z),
                Pos2::new(bx + 6.0 * z, b + 7.0 * z),
            ],
            PStroke::new(1.4 * z, INK),
        );
    };
    let mut bracket_room = 0.0;
    match st.brackets {
        1 => {
            for blk in &sys.blocks {
                if blk.g.std && blk.g.tab {
                    let (a, b) = blk.g.staff_span();
                    bracket(y0 + a, y0 + b);
                    bracket_room = 8.0 * z;
                }
            }
        }
        2 => {
            let mut k = 0;
            while k < sys.blocks.len() {
                let kind = song.tracks[sys.blocks[k].ti].kind();
                let mut e = k;
                while e + 1 < sys.blocks.len() && song.tracks[sys.blocks[e + 1].ti].kind() == kind {
                    e += 1;
                }
                if e > k {
                    bracket(
                        y0 + sys.blocks[k].g.staff_span().0,
                        y0 + sys.blocks[e].g.staff_span().1,
                    );
                    bracket_room = 8.0 * z;
                }
                k = e + 1;
            }
        }
        _ => {}
    }
    // Track names: which systems show them, full or short, upright or across.
    let single = sys.blocks.len() == 1;
    let (names_on, policy) = if single {
        (st.name_single, st.name_single_policy)
    } else {
        (st.name_multi, st.name_multi_policy)
    };
    let first_sys = si == 0;
    let first_on_page = si == 0 || lay.systems[si - 1].page != sys.page;
    let names_here = names_on
        && match policy {
            0 => first_sys,
            1 => first_on_page,
            _ => true,
        };
    // Tunings before each track: the string notes beside the tablature on the first system.
    let tuning_before = first_sys && st.tuning_show && st.tuning_pos == 1;
    for blk in sys.blocks.iter() {
        let g = blk.g;
        let track = &song.tracks[blk.ti];
        for (stf, _) in g.std_staves() {
            for i in 0..5 {
                let y = y0 + stf + i as f32 * g.ls;
                p.line_segment([Pos2::new(x_start, y), Pos2::new(x_end, y)], line);
            }
        }
        if g.grand {
            // The brace joining the two staves of a keyboard part.
            let (a, b) = (y0 + g.std_top, y0 + g.std2_top + 4.0 * g.ls);
            let m = (a + b) * 0.5;
            let bx = x_start - 5.0 * z;
            for (from, to) in [(a, m), (b, m)] {
                let mid = (from + to) * 0.5;
                let pts = [
                    Pos2::new(bx, from),
                    Pos2::new(bx - 7.0 * z, mid),
                    Pos2::new(bx - 1.0 * z, to - (to - from).signum() * 2.0 * z),
                ];
                p.add(egui::epaint::QuadraticBezierShape::from_points_stroke(
                    pts,
                    false,
                    Color32::TRANSPARENT,
                    PStroke::new(2.2 * z, INK),
                ));
                p.line_segment(
                    [
                        Pos2::new(bx - 1.0 * z, to - (to - from).signum() * 2.0 * z),
                        Pos2::new(bx - 4.0 * z, m),
                    ],
                    PStroke::new(1.6 * z, INK),
                );
            }
        }
        let mut name_room = if g.grand { 24.0 } else { 18.0 } * z + bracket_room;
        if g.tab {
            for s in 0..g.strings {
                let y = y0 + g.string_y(s);
                p.line_segment([Pos2::new(x_start, y), Pos2::new(x_end, y)], line);
            }
            if tuning_before && track.has_strings() {
                let f = FontSpec {
                    size: st.font_tuning.size * 0.85,
                    ..st.font_tuning.clone()
                }
                .id(fz);
                for s in 0..g.strings {
                    let n = pitch_name(track.tuning[s], track.tuning_flat);
                    p.text(
                        Pos2::new(x_start - 3.0 * z - bracket_room, y0 + g.string_y(s)),
                        Align2::RIGHT_CENTER,
                        n,
                        f.clone(),
                        INK,
                    );
                }
                name_room += 12.0 * z;
            }
        }
        if !names_here {
            continue;
        }
        let (t, b) = g.staff_span();
        let col = if blk.ti == dc.ti || dc.printing {
            INK
        } else {
            Color32::from_gray(90)
        };
        let mode = if first_sys {
            st.name_first_mode
        } else {
            st.name_other_mode
        };
        let name = if mode == 0 {
            track.name.clone()
        } else {
            track_short_name(track)
        };
        if first_sys && st.name_first_orient == 1 {
            p.text(
                Pos2::new(x_start - name_room + 10.0 * z, y0 + (t + b) * 0.5),
                Align2::RIGHT_CENTER,
                name,
                st.font_track_h.id(fz),
                col,
            );
        } else {
            // Upright name in the left margin.
            let gal = p.layout_no_wrap(name, st.font_track_v.id(fz), col);
            let w = gal.size().x;
            let pos = Pos2::new(
                x_start - name_room - gal.size().y * 0.5 + 6.0 * z,
                y0 + (t + b) * 0.5 + w * 0.5,
            );
            p.add(TextShape::new(pos, gal, col).with_angle(-std::f32::consts::FRAC_PI_2));
        }
    }
}

/// The line joining the staves, and the separator between systems.
fn draw_system_joins(v: &SystemView<'_>) {
    let p = v.p;
    let lay = v.lay;
    let si = v.si;
    let z = v.z;
    let sys = v.sys;
    let y0 = v.y0;
    let x_start = v.x_start;
    let st = v.st;
    let thick = v.thick;
    let first_top = v.first_top;
    let last_bottom = v.last_bottom;
    // The line joining all the staves at the start of the system.
    p.line_segment(
        [
            Pos2::new(x_start, y0 + first_top),
            Pos2::new(x_start, y0 + last_bottom),
        ],
        thick,
    );
    // "//" between systems of a full score.
    if st.separator && sys.blocks.len() > 1 && si > 0 && lay.systems[si - 1].page == sys.page {
        let sy = y0 + first_top - 26.0 * z;
        for dx in [0.0, 5.0] {
            p.line_segment(
                [
                    Pos2::new(x_start - 14.0 * z + dx * z, sy + 5.0 * z),
                    Pos2::new(x_start - 8.0 * z + dx * z, sy - 5.0 * z),
                ],
                PStroke::new(2.2 * z, INK),
            );
        }
    }
}

/// The current track marked under everything, and playback.
fn draw_system_highlights(v: &SystemView<'_>) {
    let p = v.p;
    let dc = v.dc;
    let o = v.o;
    let z = v.z;
    let sys = v.sys;
    let song = v.song;
    let y0 = v.y0;
    let cg = v.cg;
    // Highlights for the current track (under everything).
    for bl in &sys.bars {
        let (vxs, vws) = bl.voice_xs(song.tracks[dc.ti].bars[bl.bar].voice(dc.voice));
        for (bj, (&bx, &bw)) in vxs.iter().zip(vws.iter()).enumerate() {
            let col = Rect::from_min_max(
                Pos2::new(o.x + bx - bw * 0.35, y0 + cg.chord_y + 4.0 * z),
                Pos2::new(o.x + bx + bw * 0.65, y0 + cg.bottom - 4.0 * z),
            );
            if let Some((a, b)) = dc.selection {
                let k = (bl.bar, bj);
                if k >= a && k <= b {
                    p.rect_filled(col, 0.0, Color32::from_rgba_unmultiplied(80, 140, 240, 45));
                }
            }
        }
        // Playback: the bar being played is lightly marked, the column of the notes sounding
        // now is shaded if chosen (other highlights are in `playing.rs`), and a line moves
        // along.
        if let Some((pb, tick)) = dc.play_tick
            && pb == bl.bar
            && !bl.cols_t.is_empty()
        {
            let top = y0 + 20.0 * z;
            let bottom = y0 + sys.h - 18.0 * z;
            let bar_r = Rect::from_min_max(
                Pos2::new(o.x + bl.x, top),
                Pos2::new(o.x + bl.x + bl.w, bottom),
            );
            if dc.play_bar {
                p.rect_filled(bar_r, 0.0, tinted(dc.play_color, 14));
            }
            let k = bl
                .cols_t
                .partition_point(|&t| t as f32 <= tick)
                .saturating_sub(1);
            let cw = bl.cols_w.get(k).copied().unwrap_or(20.0);
            let cx = bl.cols_x.get(k).copied().unwrap_or(bl.cols_end);
            let col =
                Rect::from_min_max(Pos2::new(o.x + cx, top), Pos2::new(o.x + cx + cw, bottom));
            if dc.play_note == PlayNote::Column {
                p.rect_filled(col, 2.0, tinted(dc.play_color, 46));
            }
            let t0 = bl.cols_t[k] as f32;
            let t1 = bl
                .cols_t
                .get(k + 1)
                .map(|&t| t as f32)
                .unwrap_or(song.master[bl.bar].ticks() as f32)
                .max(t0 + 1.0);
            let x0 = o.x + cx + cw * 0.35;
            let x1 = o.x
                + bl.cols_x
                    .get(k + 1)
                    .map(|&x| x + bl.cols_w[k + 1] * 0.35)
                    .unwrap_or(bl.x + bl.w);
            let f = match dc.play_cursor {
                PlayCursor::EachNote | PlayCursor::None => 0.0,
                PlayCursor::Smooth => ((tick - t0) / (t1 - t0)).clamp(0.0, 1.0),
                PlayCursor::Metronome => {
                    // Jump on each beat of the time signature: where the line would be
                    // at the start of the beat being played.
                    let mb = &song.master[bl.bar];
                    let beat = (QUARTER * 4 / mb.den.max(1) as u32).max(1) as f32;
                    let at = (tick / beat).floor() * beat;
                    ((at - t0) / (t1 - t0)).clamp(0.0, 1.0)
                }
            };
            let x = x0 - 6.0 * z + (x1 - x0) * f;
            if dc.play_cursor != PlayCursor::None {
                p.line_segment(
                    [Pos2::new(x, top), Pos2::new(x, bottom)],
                    PStroke::new(2.0 * z, dc.play_color),
                );
            }
        }
    }
}

/// A colour seen through, as strongly as `alpha`.
fn tinted(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

/// Finds which track, beat and string a click on the page hits.
pub fn hit_test(
    lay: &Layout,
    song: &Song,
    voice: usize,
    page: usize,
    rel: Pos2,
) -> Option<(usize, usize, usize, Option<Hit>)> {
    for sys in lay.systems.iter().filter(|s| s.page == page) {
        if rel.y < sys.y || rel.y > sys.y + sys.h {
            continue;
        }
        let ry = rel.y - sys.y;
        let mut bk = sys.blocks.len() - 1;
        for (k, blk) in sys.blocks.iter().enumerate() {
            if ry <= blk.g.bottom {
                bk = k;
                break;
            }
        }
        let g = sys.blocks[bk].g;
        for bl in &sys.bars {
            if rel.x < bl.x || rel.x > bl.x + bl.w {
                continue;
            }
            let mut best = 0;
            let mut bd = f32::MAX;
            let (vxs, _) = bl.voice_xs(song.tracks[sys.blocks[bk].ti].bars[bl.bar].voice(voice));
            for (j, &bx) in vxs.iter().enumerate() {
                let d = (bx - rel.x).abs();
                if d < bd {
                    bd = d;
                    best = j;
                }
            }
            let mut hit = None;
            // Before the first beat of a bar showing a key or time signature.
            if let Some(&fx) = bl.beats_x[bk].first() {
                let w0 = bl.beats_w[bk].first().copied().unwrap_or(20.0);
                if rel.x < fx - w0 * 0.35 && (bl.time || bl.key_shown) {
                    let (t, b) = g.staff_span();
                    if ry >= t - 4.0 && ry <= b + 4.0 {
                        // Same order and widths as drawn: clef, key signature, repeat sign, time signature.
                        let z = lay.z;
                        let mb = &song.master[bl.bar];
                        let on_line: Vec<usize> = sys.blocks.iter().map(|b| b.ti).collect();
                        let signs = key_signs(song, &on_line, mb.key);
                        let clef_end = bl.x + 4.0 * z + if bl.clef { 28.0 * z } else { 0.0 };
                        let key_end = clef_end
                            + if bl.key_shown && signs > 0 {
                                signs as f32 * 9.0 * z + 6.0 * z
                            } else {
                                0.0
                            };
                        let time_start = key_end
                            + if mb.repeat_open && !g.num_only() {
                                10.0 * z
                            } else {
                                0.0
                            };
                        let part = if rel.x >= clef_end && rel.x < key_end {
                            1
                        } else if bl.time && rel.x >= time_start {
                            2
                        } else if rel.x < clef_end {
                            0
                        } else if bl.key_shown {
                            1
                        } else {
                            2
                        };
                        return Some((sys.blocks[bk].ti, bl.bar, 0, Some(Hit::Head(part))));
                    }
                }
            }
            // A tempo change marking at the top of the first track.
            if bk == 0
                && bl.bar > 0
                && song.master[bl.bar].tempo.is_some()
                && ry < g.top + 24.0 * lay.z
                && rel.x >= bl.x + 60.0 * lay.z
                && rel.x <= bl.x + 150.0 * lay.z
            {
                return Some((sys.blocks[bk].ti, bl.bar, 0, Some(Hit::Tempo)));
            }
            let staff_top = g.staff_span().0;
            if ry < staff_top - 12.0 * lay.z - g.headroom {
                // The section name sits just above the bar number, from the first note.
                let on_section = bk == 0 && song.master[bl.bar].marker.is_some() && {
                    let (sx, sy) = section_anchor(song, lay, bl, 0.0, lay.z);
                    ry <= sy + 2.0 * lay.z
                        && ry >= sy - 18.0 * lay.z
                        && rel.x >= sx - 4.0 * lay.z
                        && rel.x <= sx + 90.0 * lay.z
                };
                let zone = if on_section || (bk == 0 && ry < g.top + 22.0 * lay.z) {
                    0
                } else {
                    1
                };
                hit = Some(Hit::Above(zone));
            }
            if g.tab && hit.is_none() {
                let ty = ry - g.tab_top;
                if ty > -g.ts * 0.6 && ty < (g.strings as f32 - 0.4) * g.ts {
                    hit = Some(Hit::Tab(
                        num::whole::<usize>((ty / g.ts).round().max(0.0)).min(g.strings - 1),
                    ));
                }
            }
            if g.std && hit.is_none() {
                // Lines and spaces of the notation staff, with a few ledger lines either side.
                let bottom = g.std_top + 4.0 * g.ls;
                if g.grand && ry > (bottom + g.std2_top) * 0.5 {
                    let pos =
                        num::whole::<i32>(((g.std2_top + 4.0 * g.ls - ry) / (g.ls * 0.5)).round())
                            - 12;
                    if (-20..=-3).contains(&pos) && ry < g.lane_top {
                        hit = Some(Hit::Std(pos));
                    }
                } else {
                    let pos = num::whole::<i32>(((bottom - ry) / (g.ls * 0.5)).round());
                    let pos = if g.grand { pos.max(-2) } else { pos };
                    // Notes can be written far off the staff, drum sounds furthest.
                    let reach = if g.clef == Clef::Percussion {
                        -32..=34
                    } else {
                        -20..=22
                    };
                    if reach.contains(&pos) && ry < g.lane_top {
                        hit = Some(Hit::Std(pos));
                    }
                }
            }
            return Some((sys.blocks[bk].ti, bl.bar, best, hit));
        }
    }
    None
}

#[cfg(test)]
mod hit_tests {
    use super::*;

    #[test]
    fn a_line_of_music_makes_room_for_very_low_and_very_high_notes() {
        // Eight bars of one middle note each, but for a very low one in bar 1.
        let mut song = Song::new_blank();
        song.master = vec![
            MasterBar {
                line_break: false,
                ..MasterBar::default()
            };
            8
        ];
        song.master[3].line_break = true;
        let mut t = Track::default();
        let one = |s: u8, f: u8| {
            Bar::new(vec![Beat {
                notes: vec![Note::new(s, f)],
                ..Beat::rest(Dur::Whole)
            }])
        };
        t.bars = (0..8).map(|_| one(0, 3)).collect();
        t.bars[0] = one(5, 0);
        // Written a step higher instead of an octave, the low E is far under the staff.
        t.set_transposition(-2);
        t.bars[4] = one(0, 20);
        song.tracks = vec![t];
        let lay = layout(&song, &[0], 0, 1.0, Notation::Both);
        let g = |bar: usize| lay.systems[lay.bar_pos[bar].0].blocks[0].g;
        let gap = |bar: usize| g(bar).tab_top - g(bar).std_top;
        assert!(
            gap(0) > gap(4) + 15.0,
            "room under the low note: {} and {}",
            gap(0),
            gap(4)
        );
        // Its place is clear of the marks under the staff.
        let low = note_staff_pos(
            &song.tracks[0],
            song.tracks[0].clef_at(0),
            &song.tracks[0].bars[0].beats[0],
            0,
            &song.tracks[0].bars[0].beats[0].notes[0],
            false,
        );
        assert!(g(0).pos_y(low) < g(0).lane_top);
        // Back an octave higher than written, bar 5's note needs room over the staff.
        song.tracks[0].transpose = None;
        let lay = layout(&song, &[0], 0, 1.0, Notation::Both);
        let g = |bar: usize| lay.systems[lay.bar_pos[bar].0].blocks[0].g;
        assert!(g(4).headroom > 0.0 && g(0).headroom == 0.0);
    }

    #[test]
    fn a_line_of_music_makes_room_for_drum_sounds_far_off_the_staff() {
        // Every drum sound: bar 1 is a plain groove, bar 22 holds some written far off the staff.
        let song = crate::gpif::import_gp(&crate::fixture("gp8/Drum check.gp")).unwrap();
        let lay = layout(&song, &[0], 0, 1.0, Notation::Both);
        let line = |bar: usize| &lay.systems[lay.bar_pos[bar].0];
        let (plain, far) = (line(0), line(21));
        assert!(far.h > plain.h + 50.0, "{} and {}", far.h, plain.h);
        assert!(far.blocks[0].g.headroom > 0.0 && plain.blocks[0].g.headroom == 0.0);
        // The lines don't run into each other.
        for two in lay.systems.windows(2).filter(|w| w[0].page == w[1].page) {
            assert!(two[1].y >= two[0].y + two[0].h - 0.01);
        }
        // A click on a note far below the staff finds its place: the guiro, bar 21.
        let sys = line(20);
        let g = sys.blocks[0].g;
        let bl = &sys.bars[lay.bar_pos[20].1];
        let at = Pos2::new(bl.beats_x[0][0], sys.y + g.pos_y(-30));
        assert_eq!(
            hit_test(&lay, &song, 0, sys.page, at).and_then(|h| h.3),
            Some(Hit::Std(-30))
        );
    }

    #[test]
    fn a_drum_track_has_a_strip_of_six_lines_with_each_drum_on_its_own() {
        let mut song = crate::gpif::import_gp(&crate::fixture("gp8/Drum check.gp")).unwrap();
        // Guitar Pro 8 has the strip off in this file (its tab button is not lit), so there is none.
        assert!(!song.tracks[0].drum_tab());
        let lay = layout(&song, &[0], 0, 1.0, Notation::Both);
        assert!(!lay.systems[0].blocks[0].g.drum);
        song.tracks[0].show_tab = true;
        let track = &song.tracks[0];
        let lay = layout(&song, &[0], 0, 1.0, Notation::Both);
        let sys = &lay.systems[lay.bar_pos[0].0];
        let g = sys.blocks[0].g;
        assert!(g.tab && g.drum && g.strings == crate::model::DRUM_TAB_LINES);
        // The kick (the first note of bar 1, as the file has it) is on the bottom line, the cymbals on the top.
        let beat = &track.bars[0].beats[0];
        let kick = beat
            .notes
            .iter()
            .find(|n| track.pitch(n) == 36)
            .expect("a kick");
        assert_eq!(
            (track.drum_line(kick), g.tab_row(track, kick)),
            (0, crate::model::DRUM_TAB_LINES - 1)
        );
        let mut crash = kick.clone();
        crash.fret = 49;
        assert_eq!(g.tab_row(track, &crash), 0);
        // A line of its own, as a file can give a note, wins over the sound's.
        crash.fx.drum_line = 2;
        assert_eq!(
            (track.drum_line(&crash), g.tab_row(track, &crash)),
            (1, crate::model::DRUM_TAB_LINES - 2)
        );
        // A click on the kick's line of the strip finds that line.
        let bl = &sys.bars[lay.bar_pos[0].1];
        let at = Pos2::new(bl.beats_x[0][0], sys.y + g.string_y(g.tab_row(track, kick)));
        assert_eq!(
            hit_test(&lay, &song, 0, sys.page, at).and_then(|h| h.3),
            Some(Hit::Tab(crate::model::DRUM_TAB_LINES - 1))
        );
        // Standard notation alone has no strip.
        let lay = layout(&song, &[0], 0, 1.0, Notation::StandardOnly);
        assert!(!lay.systems[0].blocks[0].g.drum);
        // Tablature only shows the strip alone, with no percussion staff.
        let lay = layout(&song, &[0], 0, 1.0, Notation::TabOnly);
        let g = lay.systems[0].blocks[0].g;
        assert!(g.drum && g.tab && !g.std);
    }

    #[test]
    fn key_and_time_signature_clicks() {
        let song = Song::demo();
        let lay = layout(&song, &[0, 1], 0, 1.0, Notation::Both);
        let sys = &lay.systems[0];
        let bl = &sys.bars[0];
        let g = lay.blocks[0].g;
        let y = sys.y + g.std_top + 2.0 * g.ls;
        let z = lay.z;
        // Just after the clef: the key signature (one sharp in the demo).
        let key_x = bl.x + 4.0 * z + 28.0 * z + 4.0 * z;
        assert_eq!(
            hit_test(&lay, &song, 0, sys.page, Pos2::new(key_x, y)).map(|h| h.3),
            Some(Some(Hit::Head(1)))
        );
        // After the key signature and the repeat sign: the time signature.
        let time_x = bl.x + 4.0 * z + 28.0 * z + 15.0 * z + 10.0 * z + 8.0 * z;
        assert_eq!(
            hit_test(&lay, &song, 0, sys.page, Pos2::new(time_x, y)).map(|h| h.3),
            Some(Some(Hit::Head(2)))
        );
    }
}

/// Which voices a grand staff draws on its upper and lower staff, from the staves each voice has
/// notes on: a voice shows only where its notes are, so the other staff gets no rests for it. The
/// first voice stands for a staff that would otherwise be empty, with its rests.
fn grand_voices(
    has_notes: impl Fn(usize) -> (bool, bool),
) -> [(bool, bool); crate::model::STORED_VOICES] {
    let mut on: [(bool, bool); crate::model::STORED_VOICES] = std::array::from_fn(has_notes);
    let any = (on.iter().any(|s| s.0), on.iter().any(|s| s.1));
    on[0].0 |= !any.0;
    on[0].1 |= !any.1;
    on
}

#[cfg(test)]
mod grand_tests {
    use super::grand_voices;

    #[test]
    fn a_voice_shows_only_on_the_staff_its_notes_are_on() {
        // Right hand in the first voice, left hand in the second.
        let on = grand_voices(|v| (v == 0, v == 1));
        assert_eq!(on[..2], [(true, false), (false, true)]);
        // The right hand rests: the first voice's rest stands on the upper staff only.
        let on = grand_voices(|v| (false, v == 1));
        assert_eq!(on[..2], [(true, false), (false, true)]);
        // An empty bar rests on both.
        assert_eq!(grand_voices(|_| (false, false))[0], (true, true));
        // One voice with both hands.
        assert_eq!(grand_voices(|v| (v == 0, v == 0))[0], (true, true));
    }
}

#[cfg(test)]
mod multirest_tests {
    use super::*;

    /// A song of `n` empty bars on one track, with its multirest on.
    fn empty_song(n: usize) -> Song {
        let mut s = Song::new_blank();
        s.tracks.truncate(1);
        s.master = vec![MasterBar::default(); n];
        for t in &mut s.tracks {
            t.bars = (0..n).map(|_| Bar::empty()).collect();
            t.multirest = true;
        }
        s
    }

    #[test]
    fn empty_bars_join_until_something_needs_showing() {
        let mut s = empty_song(8);
        s.tracks[0].multirest = false;
        assert_eq!(s.multirest_len(0, 0), 1, "off until asked for");
        s.tracks[0].multirest = true;
        assert_eq!(s.multirest_len(0, 0), 8);
        assert_eq!(s.multirest_len(0, 3), 5);
        // A section name starts a new bar of its own; a tempo change too.
        s.master[4].marker = Some("Solo".into());
        assert_eq!(s.multirest_len(0, 0), 4);
        s.master[4].marker = None;
        s.master[6].tempo = Some(90);
        assert_eq!(s.multirest_len(0, 0), 6);
        s.master[6].tempo = None;
        // A repeat close ends the run after its own bar.
        s.master[3].repeat_close = 2;
        assert_eq!(s.multirest_len(0, 0), 4);
        s.master[3].repeat_close = 0;
        // A note stops it.
        s.tracks[0].bars[5].beats[0].notes = vec![Note::new(0, 3)];
        assert_eq!(s.multirest_len(0, 0), 5);
        // A track is judged on its own bars: another track's notes don't matter.
        let mut two = empty_song(4);
        let mut other = two.tracks[0].clone();
        other.bars[2].beats[0].notes = vec![Note::new(0, 3)];
        two.tracks.push(other);
        assert_eq!(two.multirest_len(0, 0), 4);
        // A single empty bar isn't a multirest.
        let mut one = empty_song(3);
        one.tracks[0].bars[1].beats[0].notes = vec![Note::new(0, 3)];
        assert_eq!(one.multirest_len(0, 0), 1);
    }

    #[test]
    fn a_bar_is_wide_enough_for_its_direction_signs() {
        let mut s = empty_song(8);
        s.tracks[0].multirest = false;
        s.master[3].direction_jump = DirJump::DaDoubleCoda;
        let lay = layout(&s, &[0], 0, 1.0, Notation::Both);
        let w = |bar: usize| {
            let (si, k) = lay.bar_pos[bar];
            lay.systems[si].bars[k].w
        };
        assert!(w(3) > 1.5 * w(2), "{} against {}", w(3), w(2));
    }

    #[test]
    fn the_first_bars_section_name_has_room_under_the_tempo() {
        let mut s = empty_song(2);
        let plain = layout(&s, &[0], 0, 1.0, Notation::Both).head.end;
        s.master[0].marker = Some("Intro".into());
        let named = layout(&s, &[0], 0, 1.0, Notation::Both).head.end;
        assert!(named >= plain + 20.0, "{named} against {plain}");
    }

    #[test]
    fn a_long_list_of_track_names_goes_on_more_rows() {
        let mut s = empty_song(2);
        s.tracks[0].name = "A track with a long name".into();
        let one = s.tracks[0].clone();
        s.tracks.extend((0..9).map(|_| one.clone()));
        let all: Vec<usize> = (0..10).collect();
        let lay = layout(&s, &all, 0, 1.0, Notation::Both);
        let rows = &lay.head.tuning_rows;
        assert_eq!(rows.len(), 10);
        assert!(
            rows.windows(2).all(|r| r[0] <= r[1]) && rows[9] > 0,
            "{rows:?}"
        );
        // Each row is as tall as the first, and the header has room for all of them.
        assert!(lay.head.tuning_h >= lay.head.tuning_row_h * (rows[9] + 1) as f32 - 0.01);
        // A few short names stay on one row.
        let few = layout(&empty_song(2), &[0], 0, 1.0, Notation::Both);
        assert_eq!(few.head.tuning_rows, [0]);
    }

    #[test]
    fn a_guitar_pro_file_with_multirest_on_shows_one_rest_and_the_last_bar() {
        // Saved by Guitar Pro 8: four bars, a note in the last, Bar > Multirest on.
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("Multi Rest.gp");
        let song =
            crate::gpif::import_gp(&std::fs::read(path).expect("tests/Multi Rest.gp")).unwrap();
        assert!(song.tracks[0].multirest);
        let lay = layout(&song, &[0], 0, 1.0, Notation::Both);
        let shown: Vec<(usize, usize)> = lay
            .systems
            .iter()
            .flat_map(|sy| sy.bars.iter().map(|b| (b.bar, b.run)))
            .collect();
        assert_eq!(shown, vec![(0, 3), (3, 1)]);
        // A file saved with it off says so.
        let off = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/gp8/Morning Walk Gp8.gp");
        let off = crate::gpif::import_gp(&std::fs::read(off).unwrap()).unwrap();
        assert!(off.tracks.iter().all(|t| !t.multirest));
        // Saved again, the setting stays on.
        let again = crate::gpif::import_gp(&crate::gpifwrite::export_gp(&song).unwrap()).unwrap();
        assert!(again.tracks[0].multirest);
    }

    #[test]
    fn a_multirest_is_one_bar_in_the_layout() {
        let mut s = empty_song(6);
        s.tracks[0].bars[5].beats[0].notes = vec![Note::new(0, 3)];
        let lay = layout(&s, &[0], 0, 1.0, Notation::Both);
        let shown: Vec<(usize, usize)> = lay
            .systems
            .iter()
            .flat_map(|sy| sy.bars.iter().map(|b| (b.bar, b.run)))
            .collect();
        // The five empty bars are one, then the bar with the note.
        assert_eq!(shown, vec![(0, 5), (5, 1)]);
        // Every hidden bar is found where the multirest is drawn.
        assert!((0..5).all(|b| lay.bar_pos[b] == lay.bar_pos[0]));
        // More than one track shown: no multirests (as in Guitar Pro's Multitrack view).
        s.tracks.push(s.tracks[0].clone());
        let multi = layout(&s, &[0, 1], 0, 1.0, Notation::Both);
        assert_eq!(
            multi.systems.iter().map(|sy| sy.bars.len()).sum::<usize>(),
            6
        );
    }
}

#[cfg(test)]
mod design_mode_tests {
    use super::*;

    /// Twelve bars of one rest, every line (as long as the page) laid out at natural width.
    fn twelve() -> Song {
        let mut song = Song::new_blank();
        song.master = vec![MasterBar::default(); 12];
        let t = Track {
            bars: (0..12)
                .map(|_| Bar::new(vec![Beat::rest(Dur::Whole)]))
                .collect(),
            ..Track::default()
        };
        song.tracks = vec![t];
        song
    }

    fn per_line(song: &Song) -> Vec<usize> {
        layout(song, &[0], 0, 1.0, Notation::Both)
            .systems
            .iter()
            .map(|s| s.bars.len())
            .collect()
    }

    #[test]
    fn a_wider_bar_takes_width_from_the_others_on_its_line() {
        let mut song = twelve();
        let lay = layout(&song, &[0], 0, 1.0, Notation::Both);
        let (s0, b) = (lay.bar_pos[1].0, lay.bar_pos[1].1);
        let before: Vec<f32> = lay.systems[s0].bars.iter().map(|b| b.w).collect();
        song.master[1].stretch = 2.0;
        let lay = layout(&song, &[0], 0, 1.0, Notation::Both);
        let after: Vec<f32> = lay.systems[s0].bars.iter().map(|b| b.w).collect();
        assert!(
            after[b] > before[b] * 1.3,
            "{} then {}",
            before[b],
            after[b]
        );
        assert!(
            after
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != b)
                .all(|(i, w)| *w < before[i]),
            "{before:?} then {after:?}"
        );
        // The line is still full: it ends where it did.
        let end = |l: &Layout| l.systems[s0].bars.last().map(|b| b.x + b.w).unwrap();
        assert!((end(&lay) - end(&layout(&twelve(), &[0], 0, 1.0, Notation::Both))).abs() < 0.5);
    }

    #[test]
    fn widths_in_millimetres_share_the_line_and_dragging_starts_from_what_is_drawn() {
        let mut song = twelve();
        let plain = layout(&song, &[0], 0, 1.0, Notation::Both);
        let line = &plain.systems[0].bars;
        let drawn: Vec<design::Drawn> = line.iter().map(|b| (b.bar, b.w, 1.0)).collect();
        // A drag of one pixel keeps every other bar the width it was.
        assert!(design::drag_boundary(
            &mut song,
            &drawn,
            0,
            1.0,
            line[0].mm_per_px
        ));
        design::freeze(&mut song, &[line.iter().map(|b| (b.bar, 1)).collect()]);
        let after = layout(&song, &[0], 0, 1.0, Notation::Both);
        for (i, (a, b)) in line.iter().zip(&after.systems[0].bars).enumerate() {
            let want = a.w + [1.0, -1.0].get(i).copied().unwrap_or(0.0);
            assert!((b.w - want).abs() < 0.5, "bar {i}: {} then {}", a.w, b.w);
        }
        // Widths twice another's give a bar twice the room.
        for (i, b) in after.systems[0].bars.iter().enumerate() {
            song.master[b.bar].width_mm = if i == 0 { 80.0 } else { 40.0 };
        }
        let lay = layout(&song, &[0], 0, 1.0, Notation::Both);
        let bars = &lay.systems[0].bars;
        assert!(
            (bars[0].w - 2.0 * bars[1].w).abs() < 0.5,
            "{} and {}",
            bars[0].w,
            bars[1].w
        );
    }

    #[test]
    fn joined_bars_stay_on_the_line_where_they_would_not_fit() {
        let mut song = twelve();
        let plain = per_line(&song);
        // Bring the next line's first bar up: the line takes one more than fits.
        let first = plain[0];
        song.master[first - 1].line_join = true;
        let more = per_line(&song);
        assert_eq!(more[0], first + 1, "{plain:?} then {more:?}");
    }

    #[test]
    fn a_moved_beat_moves_alone_and_the_bar_keeps_its_size() {
        let mut song = twelve();
        // Bar 0 gets four quarter notes.
        song.tracks[0].bars[0] = Bar::new(vec![Beat::rest(Dur::Quarter); 4]);
        let at = |song: &Song| {
            let lay = layout(song, &[0], 0, 1.0, Notation::Both);
            let bl = lay.systems[0].bars[0].clone();
            (bl.x, bl.w, bl.beats_x[0].clone())
        };
        let (x0, w0, before) = at(&song);
        let tick = layout(&song, &[0], 0, 1.0, Notation::Both).systems[0].bars[0].cols_t[2];
        song.master[0].set_shift(tick, 12.0);
        let (x1, w1, after) = at(&song);
        assert_eq!((x0, w0), (x1, w1));
        assert!(
            (after[2] - before[2] - 12.0).abs() < 0.01,
            "{before:?} then {after:?}"
        );
        assert!(after[0] == before[0] && after[1] == before[1] && after[3] == before[3]);
    }

    #[test]
    fn a_break_wins_over_a_join() {
        let mut song = twelve();
        song.master[1].line_join = true;
        song.master[1].line_break = true;
        assert_eq!(per_line(&song)[0], 2);
    }
}

#[cfg(test)]
mod jianpu_tests {
    use super::draw::jianpu_degree;

    #[test]
    fn degrees_follow_the_key() {
        let of = |pitch, key| jianpu_degree(pitch, 0, key);
        assert_eq!(of(60, 0), (1, 0, 0), "middle C in C is 1");
        assert_eq!(of(67, 0), (5, 0, 0));
        assert_eq!(of(72, 0), (1, 0, 1), "an octave up: a dot above");
        assert_eq!(
            of(59, 0),
            (7, 0, -1),
            "just under the tonic: 7 with a dot below"
        );
        assert_eq!(of(61, 0), (1, 1, 0), "C sharp is a sharp 1");
        assert_eq!(of(67, 1), (1, 0, 0), "G in G major (one sharp) is 1");
        assert_eq!(of(66, 1), (7, 0, -1));
        assert_eq!(of(65, -1), (1, 0, 0), "F in F major (one flat) is 1");
        assert_eq!(of(70, -1), (4, 0, 0), "B flat in F major is 4");
        assert_eq!(of(63, -3), (1, 0, 0), "E flat in E flat major is 1");
        // As in the owner's pictures of Guitar Pro 8: the low F natural in G major is a flat 7
        // three octaves down, and the A sharp a sharp 2.
        assert_eq!(of(41, 1), (7, -1, -3));
        assert_eq!(of(58, 1), (2, 1, -1));
        // Every key's own notes carry no sign.
        for key in -7..=7i8 {
            for degree in 1..=7u8 {
                let pitch = super::draw::jianpu_pitch(degree, key, 0);
                assert_eq!(of(pitch, key), (degree, 0, 0), "key {key}");
            }
        }
    }
}

#[cfg(test)]
mod staff_position_tests {
    use super::*;
    use crate::model::{Bar, BarClef, ClefSign, Dur, Note, Song};

    /// Where notes stand in each clef. A guitar is written an octave above the sound.
    #[test]
    fn notes_stand_where_their_clef_puts_them() {
        let mut t = crate::model::Track {
            bars: vec![Bar::empty()],
            ..Default::default()
        };
        // Middle C written: it sounds an octave lower (fret 3 of the A string).
        let c = Note::new(4, 3);
        let beat = Beat {
            notes: vec![c.clone()],
            ..Beat::rest(Dur::Quarter)
        };
        let at = |t: &Track| note_staff_pos(t, t.clef_at(0), &beat, 0, &c, false);
        // Staff positions count half-spaces up from the bottom line.
        for (sign, pos) in [
            (ClefSign::G2, -2),
            (ClefSign::F4, 10),
            (ClefSign::C3, 4),
            (ClefSign::C4, 6),
        ] {
            t.set_clef(0, BarClef { sign, ottava: 0 });
            assert_eq!(at(&t), pos, "{sign:?}");
        }
        // Under an 8va the note is written an octave lower.
        t.set_clef(
            0,
            BarClef {
                sign: ClefSign::G2,
                ottava: 1,
            },
        );
        assert_eq!(at(&t), -9);
        // And a click gives back the pitch written there.
        assert_eq!(staff_pos_pitch(t.clef_at(0), 0, 0, -9), t.pitch(&c) as i32);
    }

    /// A transposed track is written where its notes sit in the new key, not where they sound.
    #[test]
    fn a_transposed_track_is_written_apart_from_how_it_sounds() {
        let mut song = Song::demo();
        song.tracks[0].set_transposition(-2);
        let t = &song.tracks[0];
        let beat = &t.bars[0].beats[0];
        let n = &beat.notes[0];
        assert_eq!(t.pitch(n), 43);
        assert_eq!(
            written_name(t, t.clef_at(0), beat, song.master[0].key, n),
            "A 2"
        );
        // A click on that place gives the same sounding pitch.
        let place = note_staff_pos(t, t.clef_at(0), beat, song.master[0].key, n, false);
        assert_eq!(
            staff_pos_pitch(t.clef_at(0), song.master[0].key, 0, place),
            43
        );
    }
}
