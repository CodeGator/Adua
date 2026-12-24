//! Design mode's edits of how bars are laid out: how many bars go on a line, and how wide each is.
//!
//! The layout fills lines greedily; the first time a line's size is changed here every line is
//! "frozen" at its present size (the last bar of a line gets `line_break`, the others `line_join`),
//! as Guitar Pro 8 keeps an explicit list of bars per line. Later changes then move one bar between
//! two lines and leave the rest alone.
//!
//! A line is given as `(bar, run)` for each bar drawn on it (`run` > 1 for a multirest). The flags
//! of a multirest sit on the last bar it stands for.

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

/// Widths were measured on the line a bar was on, so lines whose bars change lose them.
fn forget_widths(song: &mut Song, lines: &[Line], li: usize) {
    for &(b, run) in lines.iter().skip(li).take(2).flatten() {
        for m in &mut song.master[b..b + run] {
            m.width_mm = 0.0;
            m.width_by_hand = false;
        }
    }
}

/// Line `li` takes the first bar of the line after it.
pub fn add_bar(song: &mut Song, lines: &[Line], li: usize) {
    if !can_add(lines, li) {
        return;
    }
    freeze(song, lines);
    forget_widths(song, lines, li);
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
    forget_widths(song, lines, li);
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
            m.reset_spacing();
        }
    }
}

/// Gives every bar its natural width and beat places again.
pub fn reset_all_spacing(song: &mut Song) {
    for m in &mut song.master {
        m.reset_spacing();
    }
}

/// Has the bar been given a width or had a beat moved?
pub fn bar_changed(song: &Song, bar: usize) -> bool {
    let m = &song.master[bar];
    let own = song.layout_at(bar);
    m.stretch != 1.0 || own.width_by_hand || !m.beat_shift.is_empty() || !own.beat_pos.is_empty()
}

/// Is any bar of the song changed?
pub fn any_changed(song: &Song) -> bool {
    (0..song.bar_count()).any(|b| bar_changed(song, b))
}

/// Moves the beat of column `col` of a bar `dx` pixels (given as `(col, dx)`) to the right
/// (negative: left). `at` are the places the columns' notes are drawn at now, `start` where the
/// first would be if it hadn't been moved and `end` where the bar's beats end. A beat stays clear
/// of its neighbours (and the first of the start of the bar). Returns the move made.
pub fn drag_beat(
    song: &mut Song,
    bar: usize,
    ticks: &[u32],
    at: &[f32],
    (start, end): (f32, f32),
    (col, dx): (usize, f32),
) -> f32 {
    const GAP: f32 = 6.0;
    if end - start <= 1.0 {
        return 0.0;
    }
    let lo = if col == 0 { start } else { at[col - 1] + GAP };
    let hi = at.get(col + 1).copied().unwrap_or(end) - GAP;
    let moved = dx.clamp((lo - at[col]).min(0.0), (hi - at[col]).max(0.0));
    if moved != 0.0 {
        song.master[bar].set_place(ticks[col], (at[col] + moved - start) / (end - start));
    }
    moved
}

/// A bar of a line as it is drawn now: its number, its width in pixels, and the smallest it can be.
pub type Drawn = (usize, f32, f32);

/// Moves `dx` pixels of width from the bar at `i` on a line to the bar after it (negative: the
/// other way), the pair keeping their total. Every bar of the line is given its width in
/// millimetres, `mm` of them to a pixel. Returns false when either bar would be too small.
pub fn drag_boundary(song: &mut Song, line: &[Drawn], i: usize, dx: f32, mm: f32) -> bool {
    let (Some(&a), Some(&b)) = (line.get(i), line.get(i + 1)) else {
        return false;
    };
    let dx = dx.clamp((a.2 - a.1).min(0.0), (b.1 - b.2).max(0.0));
    if dx == 0.0 || mm <= 0.0 {
        return false;
    }
    for (k, &(bar, w, _)) in line.iter().enumerate() {
        let w = if k == i {
            w + dx
        } else if k == i + 1 {
            w - dx
        } else {
            w
        };
        let m = &mut song.master[bar];
        m.width_mm = w * mm;
        m.stretch = 1.0;
    }
    song.master[a.0].width_by_hand = true;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::MasterBar;

    fn song(n: usize) -> Song {
        Song {
            master: vec![MasterBar::default(); n],
            ..Song::default()
        }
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
        let (ticks, at) = ([0u32, 960, 1920], [100.0f32, 150.0, 200.0]);
        assert_eq!(
            drag_beat(&mut s, 0, &ticks, &at, (100.0, 250.0), (1, 20.0)),
            20.0
        );
        // 170 of the way from 100 to 250.
        assert!((s.master[0].place_at(960).unwrap() - 70.0 / 150.0).abs() < 1e-5);
        // It can't go onto the next beat.
        assert_eq!(
            drag_beat(&mut s, 0, &ticks, &at, (100.0, 250.0), (1, 100.0)),
            44.0
        );
        // The first beat can't go left of the bar's start.
        assert_eq!(
            drag_beat(&mut s, 0, &ticks, &at, (100.0, 250.0), (0, -30.0)),
            0.0
        );
        assert!(s.master[0].place_at(0).is_none() && bar_changed(&s, 0));
        reset_all_spacing(&mut s);
        assert!(!bar_changed(&s, 0));
    }

    #[test]
    fn dragging_a_boundary_gives_the_whole_line_widths() {
        let mut s = song(3);
        let line = [(0, 100.0, 30.0), (1, 100.0, 30.0), (2, 180.0, 30.0)];
        // Half a millimetre to a pixel: 190 mm in all.
        assert!(drag_boundary(&mut s, &line, 0, 40.0, 0.5));
        let mm: Vec<f32> = s.master.iter().map(|m| m.width_mm).collect();
        assert_eq!(mm, vec![70.0, 30.0, 90.0]);
        assert!(s.master[0].width_by_hand && !s.master[1].width_by_hand);
        // It stops at the smallest.
        assert!(drag_boundary(&mut s, &line, 0, 500.0, 0.5));
        assert_eq!(s.master[1].width_mm, 15.0);
        reset_all_spacing(&mut s);
        assert!(!any_changed(&s) && s.master.iter().all(|m| m.width_mm == 0.0));
    }
}
