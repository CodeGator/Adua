//! Design mode's edits of how bars are laid out: how many bars go on a line, and how wide each is.
//!
//! The layout fills lines greedily; the first time a line's size is changed here every line is
//! "frozen" at its present size (the last bar of a line gets `line_break`, the others `line_join`),
//! as Guitar Pro 8 keeps an explicit list of bars per line. Later changes then move one bar between
//! two lines and leave the rest alone.
//!
//! A line is given as `(bar, run)` for each bar drawn on it (`run` > 1 for a multirest). The flags
//! of a multirest sit on the last bar it stands for.

use super::{STRETCH_MAX, STRETCH_MIN};
use crate::model::Song;

/// One line of music: the bars on it, as `(first bar, bars it stands for)`.
pub type Line = Vec<(usize, usize)>;

fn last(e: (usize, usize)) -> usize {
    e.0 + e.1 - 1
}

fn end_line(song: &mut Song, bar: usize) {
    song.master[bar].line_break = true;
    song.master[bar].line_join = false;
}

fn keep_going(song: &mut Song, bar: usize) {
    song.master[bar].line_break = false;
    song.master[bar].line_join = true;
}

/// Pins every line at its present size.
pub fn freeze(song: &mut Song, lines: &[Line]) {
    for line in lines {
        for (i, &e) in line.iter().enumerate() {
            if i + 1 == line.len() {
                end_line(song, last(e));
            } else {
                keep_going(song, last(e));
            }
        }
    }
}

/// Can line `li` take the first bar of the next line?
pub fn can_add(lines: &[Line], li: usize) -> bool {
    li + 1 < lines.len()
}

/// Can line `li` give its last bar to the next line (or to a new line after it)?
pub fn can_remove(lines: &[Line], li: usize) -> bool {
    lines.get(li).is_some_and(|l| l.len() > 1)
}

/// Line `li` takes the first bar of the line after it.
pub fn add_bar(song: &mut Song, lines: &[Line], li: usize) {
    if !can_add(lines, li) {
        return;
    }
    freeze(song, lines);
    let Some(&own) = lines[li].last() else { return };
    let taken = lines[li + 1][0];
    keep_going(song, last(own));
    end_line(song, last(taken));
}

/// Line `li` gives its last bar to the start of the line after it; the last line starts a new one.
pub fn remove_bar(song: &mut Song, lines: &[Line], li: usize) {
    if !can_remove(lines, li) {
        return;
    }
    freeze(song, lines);
    let line = &lines[li];
    let given = line[line.len() - 1];
    let stays = line[line.len() - 2];
    end_line(song, last(stays));
    if li + 1 < lines.len() {
        keep_going(song, last(given));
    } else {
        song.master[last(given)].line_break = false;
        song.master[last(given)].line_join = false;
    }
}

/// Gives the bars of a line their natural widths and beat places again.
pub fn reset_spacing(song: &mut Song, line: &Line) {
    for &(b, run) in line {
        for m in &mut song.master[b..b + run] {
            m.stretch = 1.0;
            m.beat_shift.clear();
        }
    }
}

/// Gives every bar its natural width and beat places again.
pub fn reset_all_spacing(song: &mut Song) {
    for m in &mut song.master {
        m.stretch = 1.0;
        m.beat_shift.clear();
    }
}

/// Has the bar been given a width or had a beat moved?
pub fn bar_changed(song: &Song, bar: usize) -> bool {
    let m = &song.master[bar];
    m.stretch != 1.0 || !m.beat_shift.is_empty()
}

/// Is any bar of the song changed?
pub fn any_changed(song: &Song) -> bool {
    (0..song.bar_count()).any(|b| bar_changed(song, b))
}

/// Moves the beat of column `col` of a bar `dx` pixels (given as `(col, dx)`) to the right (negative: left) at zoom `z`.
/// `cols_x` are the columns' present x positions and `end` where the bar's columns end: a beat stays
/// clear of its neighbours (and the first of the start of the bar). Returns the move made.
pub fn drag_beat(song: &mut Song, bar: usize, ticks: &[u32], cols_x: &[f32], end: f32, (col, dx): (usize, f32), z: f32) -> f32 {
    const GAP: f32 = 6.0;
    let lo = if col == 0 { cols_x[0] } else { cols_x[col - 1] + GAP };
    let hi = cols_x.get(col + 1).copied().unwrap_or(end) - GAP;
    let moved = dx.clamp(lo - cols_x[col], (hi - cols_x[col]).max(lo - cols_x[col]));
    let m = &mut song.master[bar];
    let now = m.shift_at(ticks[col]);
    m.set_shift(ticks[col], now + moved / z.max(0.01));
    moved
}

/// Moves `dx` pixels of width from bar `b` to the bar after it (negative: the other way), the pair
/// keeping their total. `wa` and `wb` are the two bars' present widths in pixels. Returns false when
/// the change would take either below its smallest.
pub fn drag_boundary(song: &mut Song, a: usize, b: usize, wa: f32, wb: f32, dx: f32) -> bool {
    let (wa2, wb2) = (wa + dx, wb - dx);
    if wa <= 1.0 || wb <= 1.0 || wa2 <= 1.0 || wb2 <= 1.0 {
        return false;
    }
    let (sa, sb) = (song.master[a].stretch * wa2 / wa, song.master[b].stretch * wb2 / wb);
    if !(STRETCH_MIN..=STRETCH_MAX).contains(&sa) || !(STRETCH_MIN..=STRETCH_MAX).contains(&sb) {
        return false;
    }
    song.master[a].stretch = sa;
    song.master[b].stretch = sb;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::MasterBar;

    fn song(n: usize) -> Song {
        Song { master: vec![MasterBar::default(); n], ..Song::default() }
    }

    fn lines(sizes: &[usize]) -> Vec<Line> {
        let mut at = 0;
        sizes
            .iter()
            .map(|&n| {
                let l = (at..at + n).map(|b| (b, 1)).collect();
                at += n;
                l
            })
            .collect()
    }

    /// The line sizes the flags describe.
    fn sizes(s: &Song) -> Vec<usize> {
        let mut out = vec![];
        let mut n = 0;
        for m in &s.master {
            n += 1;
            if m.line_break {
                out.push(n);
                n = 0;
            }
        }
        if n > 0 {
            out.push(n);
        }
        out
    }

    #[test]
    fn freezing_keeps_the_lines() {
        let mut s = song(10);
        freeze(&mut s, &lines(&[3, 3, 3, 1]));
        assert_eq!(sizes(&s), vec![3, 3, 3, 1]);
    }

    #[test]
    fn plus_takes_a_bar_from_the_next_line_and_leaves_the_rest() {
        let mut s = song(12);
        add_bar(&mut s, &lines(&[3, 3, 3, 3]), 0);
        assert_eq!(sizes(&s), vec![4, 2, 3, 3]);
    }

    #[test]
    fn minus_gives_a_bar_to_the_next_line() {
        let mut s = song(12);
        remove_bar(&mut s, &lines(&[3, 3, 3, 3]), 1);
        assert_eq!(sizes(&s), vec![3, 2, 4, 3]);
    }

    #[test]
    fn minus_on_the_last_line_starts_a_new_one() {
        let mut s = song(12);
        remove_bar(&mut s, &lines(&[3, 3, 3, 3]), 3);
        assert_eq!(sizes(&s), vec![3, 3, 3, 2, 1]);
    }

    #[test]
    fn plus_can_swallow_a_whole_short_line() {
        let mut s = song(7);
        add_bar(&mut s, &lines(&[3, 3, 1]), 1);
        assert_eq!(sizes(&s), vec![3, 4]);
    }

    #[test]
    fn the_last_line_cannot_grow_and_a_single_bar_cannot_shrink() {
        let l = lines(&[3, 1]);
        assert!(!can_add(&l, 1));
        assert!(!can_remove(&l, 1));
        assert!(can_remove(&l, 0) && can_add(&l, 0));
    }

    #[test]
    fn a_multirest_carries_its_flags_on_its_last_bar() {
        let mut s = song(6);
        // Bars 1-3 are one multirest on a line of bars 0, (1..=3), 4.
        let l = vec![vec![(0, 1), (1, 3), (4, 1)], vec![(5, 1)]];
        freeze(&mut s, &l);
        assert!(s.master[4].line_break && !s.master[1].line_break && !s.master[3].line_break);
        assert!(s.master[3].line_join);
    }

    #[test]
    fn a_dragged_beat_stays_between_its_neighbours_and_resets() {
        let mut s = song(1);
        let (ticks, xs) = ([0u32, 480, 960], [100.0f32, 150.0, 200.0]);
        // Right by 20 pixels at zoom 2: 10 units.
        assert_eq!(drag_beat(&mut s, 0, &ticks, &xs, 250.0, (1, 20.0), 2.0), 20.0);
        assert!((s.master[0].shift_at(480) - 10.0).abs() < 1e-5);
        // It can't go onto the next beat: the room left is 200 - 6 - 150 = 44, 20 already used here
        // is not counted (the positions given are the present ones), so a drag of 100 stops at 44.
        assert_eq!(drag_beat(&mut s, 0, &ticks, &xs, 250.0, (1, 100.0), 2.0), 44.0);
        // The first beat can't go left of the bar's start.
        assert_eq!(drag_beat(&mut s, 0, &ticks, &xs, 250.0, (0, -30.0), 2.0), 0.0);
        assert!(bar_changed(&s, 0));
        reset_all_spacing(&mut s);
        assert!(!bar_changed(&s, 0));
    }

    #[test]
    fn dragging_a_boundary_keeps_the_pair_total() {
        let mut s = song(3);
        assert!(drag_boundary(&mut s, 0, 1, 100.0, 100.0, 40.0));
        assert!((s.master[0].stretch - 1.4).abs() < 1e-5 && (s.master[1].stretch - 0.6).abs() < 1e-5);
        assert_eq!(s.master[2].stretch, 1.0);
        // Not past the smallest.
        assert!(!drag_boundary(&mut s, 0, 1, 100.0, 100.0, 99.5));
        reset_all_spacing(&mut s);
        assert!(!any_changed(&s));
    }
}
