//! The score views stored in a .gp file ("Content/ScoreViews/N.gpsv"): the lowest
//! numbered (0 or 1; Guitar Pro 8 has saved both) is the full score and lists only the tracks that are shown (a track hidden
//! with its eye icon is left out); views 1.. are each track on its own. They
//! are small protocol-buffer messages; the layout here follows files saved by
//! Guitar Pro 8. Each staff is named by (track, kind), kind 0 for standard
//! notation and 1 for tablature.

use crate::model::QUARTER;

fn varint(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let b = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

fn num(out: &mut Vec<u8>, field: u64, v: u64) {
    varint(out, field << 3);
    varint(out, v);
}

fn bytes(out: &mut Vec<u8>, field: u64, b: &[u8]) {
    varint(out, (field << 3) | 2);
    varint(out, b.len() as u64);
    out.extend_from_slice(b);
}

/// A staff: track number and kind (both left out when 0).
fn staff_key(t: usize, s: usize) -> Vec<u8> {
    let mut k = vec![];
    if t > 0 {
        num(&mut k, 1, t as u64);
    }
    if s > 0 {
        num(&mut k, 3, s as u64);
    }
    k
}

/// A place in the score: a label, the staff, and the bar (left out when 0).
fn place(label: &[u8], t: usize, s: usize, bar: usize, extra_empty5: bool) -> Vec<u8> {
    let mut p = vec![];
    bytes(&mut p, 1, label);
    bytes(&mut p, 2, &staff_key(t, s));
    if bar > 0 {
        num(&mut p, 3, bar as u64);
    }
    if extra_empty5 {
        bytes(&mut p, 5, &[]);
    }
    p
}

/// Wraps a place twice in field 1 (as the files do).
fn wrap2(p: &[u8]) -> Vec<u8> {
    let mut a = vec![];
    bytes(&mut a, 1, p);
    let mut b = vec![];
    bytes(&mut b, 1, &a);
    b
}

fn view_number(name: &str) -> Option<u32> {
    name.strip_prefix("Content/ScoreViews/")?
        .strip_suffix(".gpsv")?
        .parse()
        .ok()
}

/// The views among these archive entries in order: the full score's, then each track's own.
pub fn view_names<'a>(names: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut views: Vec<(u32, &str)> = names.filter_map(|n| Some((view_number(n)?, n))).collect();
    views.sort();
    views.into_iter().map(|v| v.1).collect()
}

/// `per_line` bars on each line, the last one taking what is left.
pub fn uniform(nbars: usize, per_line: usize) -> Vec<usize> {
    let per_line = per_line.max(1);
    (0..nbars.div_ceil(per_line))
        .map(|i| per_line.min(nbars - i * per_line))
        .collect()
}

/// One view: its name, the staves it shows (track, kind), the number of bars,
/// and how many bars go on each line of music (`lines`, adding up to the bars).
///
/// # Panics
///
/// If `staves` is empty.
pub fn view(name: &str, staves: &[(usize, usize)], nbars: usize, lines: &[usize]) -> Vec<u8> {
    let mut out = vec![];
    bytes(&mut out, 2, name.as_bytes());
    // One entry per bar.
    for b in 0..nbars {
        let mut m = vec![];
        if b > 0 {
            num(&mut m, 1, b as u64);
        }
        num(&mut m, 2, b as u64 + 1);
        bytes(&mut m, 6, &[]);
        bytes(&mut out, 3, &m);
    }
    if staves.is_empty() {
        return out;
    }
    let (ft, fs) = staves[0];
    let (lt, ls) = *staves.last().unwrap();
    // Lines of music.
    let mut start = 0;
    for &n in lines {
        let first_line = start == 0;
        let mut sys = vec![];
        let mut range = vec![];
        let mut a = vec![];
        bytes(&mut a, 2, &staff_key(ft, fs));
        if start > 0 {
            num(&mut a, 3, start as u64);
        }
        bytes(&mut range, 1, &a);
        let mut z = vec![];
        bytes(&mut z, 2, &staff_key(lt, ls));
        num(&mut z, 3, n as u64);
        bytes(&mut range, 1, &z);
        bytes(&mut sys, 1, &range);
        if start > 0 {
            num(&mut sys, 10, start as u64);
        }
        num(&mut sys, 11, n as u64);
        // Line header.
        let mut h = vec![];
        bytes(&mut h, 9, &[]);
        bytes(&mut h, 11, &[]);
        bytes(&mut h, 12, &[]);
        bytes(&mut sys, 13, &h);
        let empties = if first_line { 3 } else { 2 };
        for &(t, s) in staves {
            let mut st = vec![];
            bytes(&mut st, 9, &staff_key(t, s));
            if s == 0 {
                for b in start..start + n {
                    let mut e = wrap2(&place(b"50", t, s, b, false));
                    num(&mut e, 9, 50);
                    bytes(&mut st, 10, &e);
                }
            }
            for _ in 0..empties {
                bytes(&mut st, 10, &[]);
            }
            if s == 0 {
                let mut e = vec![];
                bytes(&mut e, 11, &[]);
                bytes(&mut e, 11, &[]);
                bytes(&mut st, 11, &e);
                let mut nine = vec![];
                bytes(&mut nine, 9, &[]);
                let mut f = vec![];
                bytes(&mut f, 11, &nine);
                bytes(&mut f, 11, &nine);
                bytes(&mut st, 12, &f);
            } else {
                bytes(&mut st, 11, &[]);
                let mut nine = vec![];
                bytes(&mut nine, 9, &[]);
                let mut f = vec![];
                bytes(&mut f, 11, &nine);
                bytes(&mut st, 12, &f);
            }
            bytes(&mut sys, 13, &st);
        }
        if first_line {
            bytes(&mut sys, 16, &[]);
        }
        bytes(&mut out, 4, &sys);
        start += n;
    }
    debug_assert_eq!(start, nbars, "the lines must add up to the bars");
    // Each staff, bar by bar.
    for &(t, s) in staves {
        let mut st = vec![];
        bytes(&mut st, 1, &staff_key(t, s));
        for b in 0..nbars {
            let mut e = wrap2(&place(b"0", t, s, b, false));
            if b == 0 {
                let mut m = wrap2(&place(b"0", t, s, 0, true));
                num(&mut m, 19, 1);
                bytes(&mut e, 13, &m);
                let mut inner = vec![];
                bytes(&mut inner, 16, &wrap2(&place(b"0", t, s, 0, true)));
                bytes(&mut e, if s == 0 { 16 } else { 17 }, &inner);
            }
            bytes(&mut st, 2, &e);
        }
        bytes(&mut out, 5, &st);
    }
    out
}

/// One field of a message: its number and wire type, and where its value is.
struct Field<'a> {
    number: u64,
    wire: u64,
    value: u64,
    body: &'a [u8],
    /// The whole field as it was written.
    raw: &'a [u8],
}

fn read_varint(data: &[u8], at: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let b = *data.get(*at)?;
        *at += 1;
        v |= u64::from(b & 0x7f) << shift;
        if b < 0x80 {
            return Some(v);
        }
    }
    None
}

/// The fields of a message, or `None` when it isn't one that can be read.
fn fields(data: &[u8]) -> Option<Vec<Field<'_>>> {
    let mut at = 0;
    let mut out = vec![];
    while at < data.len() {
        let start = at;
        let key = read_varint(data, &mut at)?;
        let (number, wire) = (key >> 3, key & 7);
        let (mut value, mut body) = (0, &data[..0]);
        match wire {
            0 => value = read_varint(data, &mut at)?,
            1 | 2 | 5 => {
                let len = match wire {
                    1 => 8,
                    5 => 4,
                    _ => usize::try_from(read_varint(data, &mut at)?).ok()?,
                };
                body = data.get(at..at.checked_add(len)?)?;
                at += len;
            }
            _ => return None,
        }
        out.push(Field {
            number,
            wire,
            value,
            body,
            raw: &data[start..at],
        });
    }
    Some(out)
}

fn float(out: &mut Vec<u8>, field: u64, v: f32) {
    varint(out, (field << 3) | 5);
    out.extend_from_slice(&v.to_le_bytes());
}

fn read_float(f: &Field) -> Option<f32> {
    let v = f32::from_le_bytes(f.body.try_into().ok()?);
    (f.wire == 5 && v.is_finite()).then_some(v)
}

/// What a view says about how one bar is spaced (Design mode).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BarSpacing {
    /// Width in millimetres; 0 when the view gives none.
    pub width: f32,
    /// This bar's triangle was the one dragged.
    pub by_hand: bool,
    /// Beats placed by hand: tick in the bar, and place (see `MasterBar::beat_pos`).
    pub beats: Vec<(u32, f32)>,
}

/// The tick of a time given as a fraction of quarter notes.
fn tick_of(time: &[u8]) -> Option<u32> {
    let f = fields(time)?;
    let part = |n| f.iter().find(|f| f.number == n).map_or(0, |f| f.value);
    let (num, den) = (part(1), part(2).max(1));
    u32::try_from(num.checked_mul(u64::from(QUARTER))? / den).ok()
}

/// The spacing of each bar of a view, in the bars' order.
pub fn bar_spacing(view: &[u8]) -> Vec<BarSpacing> {
    let Some(top) = fields(view) else {
        return vec![];
    };
    top.iter()
        .filter(|f| f.number == 3)
        .map(|bar| {
            let mut s = BarSpacing::default();
            for f in fields(bar.body).unwrap_or_default() {
                let inner = fields(f.body).unwrap_or_default();
                if f.number == 4 {
                    for w in &inner {
                        match w.number {
                            1 => s.width = read_float(w).unwrap_or(0.0).clamp(0.0, 2000.0),
                            2 => s.by_hand = w.value != 0,
                            _ => {}
                        }
                    }
                } else if f.number == 6 {
                    for beat in inner.iter().filter(|b| b.number == 1) {
                        let parts = fields(beat.body).unwrap_or_default();
                        let tick = parts
                            .iter()
                            .find(|p| p.number == 1)
                            .and_then(|p| tick_of(p.body));
                        let place = parts.iter().find(|p| p.number == 2).and_then(read_float);
                        if let (Some(tick), Some(place)) = (tick, place) {
                            s.beats.push((tick, place.clamp(-1.0, 2.0)));
                        }
                    }
                }
            }
            s.beats.sort_by_key(|b| b.0);
            s
        })
        .collect()
}

/// The greatest common divisor.
pub(crate) fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// A bar's entry with its spacing replaced; everything else in it stays as it was.
fn respaced(bar: &[u8], s: &BarSpacing) -> Option<Vec<u8>> {
    let old = fields(bar)?;
    let mut out = vec![];
    for f in old.iter().filter(|f| f.number < 4) {
        out.extend_from_slice(f.raw);
    }
    if s.width > 0.0 {
        let mut w = vec![];
        float(&mut w, 1, s.width);
        if s.by_hand {
            num(&mut w, 2, 1);
        }
        bytes(&mut out, 4, &w);
    }
    for f in old.iter().filter(|f| f.number == 5) {
        out.extend_from_slice(f.raw);
    }
    let mut six = vec![];
    for &(tick, place) in &s.beats {
        let g = gcd(tick, QUARTER).max(1);
        let mut time = vec![];
        if tick > 0 {
            num(&mut time, 1, u64::from(tick / g));
        }
        num(&mut time, 2, u64::from(QUARTER / g));
        let mut beat = vec![];
        bytes(&mut beat, 1, &time);
        float(&mut beat, 2, place);
        bytes(&mut six, 1, &beat);
    }
    for f in old.iter().filter(|f| f.number == 6) {
        for kept in fields(f.body)?.iter().filter(|k| k.number != 1) {
            six.extend_from_slice(kept.raw);
        }
    }
    bytes(&mut out, 6, &six);
    for f in old.iter().filter(|f| f.number > 6) {
        out.extend_from_slice(f.raw);
    }
    Some(out)
}

/// The view with its bars spaced as given. A view that can't be read is returned unchanged, as is
/// one whose spacing is already this.
pub fn with_bar_spacing(view: &[u8], spacing: &[BarSpacing]) -> Vec<u8> {
    let now = bar_spacing(view);
    let Some(top) = fields(view) else {
        return view.to_vec();
    };
    let mut out = vec![];
    let mut bar = 0;
    for f in top {
        if f.number != 3 {
            out.extend_from_slice(f.raw);
            continue;
        }
        match (spacing.get(bar), now.get(bar)) {
            (Some(new), Some(old)) if new != old => match respaced(f.body, new) {
                Some(entry) => bytes(&mut out, 3, &entry),
                None => out.extend_from_slice(f.raw),
            },
            _ => out.extend_from_slice(f.raw),
        }
        bar += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The entries Guitar Pro 8 wrote for a dragged line and for a moved beat (from files saved by
    /// it, 7 Dec 2026), rebuilt byte for byte.
    #[test]
    fn writes_spacing_as_guitar_pro_does() {
        let entry = |s: &BarSpacing| respaced(&[0x10, 0x01, 0x32, 0x00], s).unwrap();
        let wide = BarSpacing {
            width: 58.24,
            by_hand: true,
            beats: vec![],
        };
        let mut want = vec![0x10, 0x01, 0x22, 0x07, 0x0d];
        want.extend_from_slice(&58.24f32.to_le_bytes());
        want.extend_from_slice(&[0x10, 0x01, 0x32, 0x00]);
        assert_eq!(entry(&wide), want);
        // The beat at seven halves of a quarter.
        let moved = BarSpacing {
            width: 0.0,
            by_hand: false,
            beats: vec![(QUARTER * 7 / 2, 0.9494)],
        };
        let mut want = vec![
            0x10, 0x01, 0x32, 0x0d, 0x0a, 0x0b, 0x0a, 0x04, 0x08, 0x07, 0x10, 0x02, 0x15,
        ];
        want.extend_from_slice(&0.9494f32.to_le_bytes());
        assert_eq!(entry(&moved), want);
    }

    #[test]
    fn spacing_written_to_a_view_reads_back() {
        let plain = view("Full score", &[(0, 0)], 3, &[3]);
        assert_eq!(bar_spacing(&plain), vec![BarSpacing::default(); 3]);
        let mut spaced = vec![BarSpacing::default(); 3];
        spaced[0] = BarSpacing {
            width: 58.24,
            by_hand: false,
            beats: vec![(0, 0.1), (QUARTER * 7 / 2, 0.9494)],
        };
        spaced[1] = BarSpacing {
            width: 68.5496,
            by_hand: true,
            beats: vec![],
        };
        let written = with_bar_spacing(&plain, &spaced);
        assert_eq!(bar_spacing(&written), spaced);
        // Taking it away again gives the view as it was.
        assert_eq!(
            with_bar_spacing(&written, &vec![BarSpacing::default(); 3]),
            plain
        );
        // Nothing to change: not a byte differs. Rubbish is left alone.
        assert_eq!(with_bar_spacing(&written, &spaced), written);
        assert_eq!(with_bar_spacing(&[0xff, 0xff], &spaced), vec![0xff, 0xff]);
    }

    fn part(name: &str) -> Vec<u8> {
        let data = crate::fixture("gp8/Morning Walk Gp8.gp");
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(data)).unwrap();
        let mut v = vec![];
        std::io::Read::read_to_end(&mut z.by_name(name).unwrap(), &mut v).unwrap();
        v
    }

    /// Against the demo song saved by Guitar Pro 8 (two tracks, 12 bars). Its part views
    /// were never opened, so they hold only the track's name; the full score view starts
    /// with the bar list, then layout this file doesn't let us check (Guitar Pro 8 adds
    /// more there than Adua writes).
    #[test]
    fn matches_views_saved_by_guitar_pro() {
        assert_eq!(
            view("Steel Guitar", &[], 0, &[]),
            part("Content/ScoreViews/2.gpsv")
        );
        assert_eq!(
            view("Electric Bass", &[], 0, &[]),
            part("Content/ScoreViews/3.gpsv")
        );
        let full = part("Content/ScoreViews/1.gpsv");
        let ours = view("Full score", &[], 12, &uniform(12, 4));
        assert!(full.starts_with(&ours), "the name and the 12 bars differ");
    }
}
