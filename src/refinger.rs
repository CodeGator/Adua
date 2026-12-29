//! Re-fingering: new strings and frets for a stretch of one voice, the same
//! pitches and rhythm, chosen over the whole phrase so the hand moves little.
//!
//! Each beat with notes can be played in some number of shapes (a string for
//! each note), and each shape from some positions of the hand (the fret under
//! the first finger). The cheapest path through them all is found by dynamic
//! programming, so a beat is placed with what comes before and after it in
//! mind. The beats around the stretch are part of the path but stay as they
//! are, so the phrase joins up with them.
//!
//! A note whose string is part of how it sounds (a slide, a hammer-on, a bend,
//! a harmonic and so on) or was chosen by hand (a finger, a shown string
//! number) stays where it is. A tied note goes where the note it holds goes.

use crate::model::{Beat, Instrument, Note, QUARTER, STORED_VOICES, Simile, Track};
use crate::num;

/// What to re-finger and how.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// The voice whose notes are placed.
    pub voice: usize,
    /// The first and last beat placed, as (bar, beat); none for the whole track.
    pub span: Option<((usize, usize), (usize, usize))>,
    /// A fret the hand should stay near.
    pub around: Option<u8>,
    /// Whether to use open strings as freely as fretted ones.
    pub open_strings: bool,
    /// Where a line keeps coming back to one note, put that note and the others
    /// on different strings, so both can ring.
    pub apart: bool,
}

/// A beat whose notes move.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub bar: usize,
    pub beat: usize,
    /// The beat's notes in their new places.
    pub notes: Vec<Note>,
}

/// The result: the beats that change, and how many notes move.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Refingered {
    pub changes: Vec<Change>,
    pub moved: usize,
}

/// Beats before and after the stretch that the path starts from and leads into.
const CONTEXT: usize = 4;
/// The fret above which a hand asked to stay there is away from the open strings.
const UP_THE_NECK: u8 = 3;
/// What is left of the cost of a shift made while an open string sounds.
const OPEN_SHIFT: f32 = 0.25;
/// The cost of playing an alternating note on the same string as its neighbour.
const SAME_STRING: f32 = 2.0;
/// How many times a note has to come back to count as one a line alternates with.
const RUN: usize = 4;
/// What each fret past the first position costs a note moved onto the third
/// string or lower, for each string below the second.
const UP_A_LOWER_STRING: f32 = 0.3;
/// The most shapes of one beat that are weighed.
const MOST_SHAPES: usize = 120;

/// One beat with notes.
struct Event<'a> {
    bar: usize,
    index: usize,
    beat: &'a Beat,
    /// Which notes stay where they are.
    locked: Vec<bool>,
    /// For a tied note, the note of the event before that it holds.
    tied: Vec<Option<usize>>,
    /// Strings another voice is sounding meanwhile.
    taken: u32,
    /// A single note the line keeps coming back to.
    pedal: bool,
}

/// A way to play a beat: a string and fret for each of its notes.
struct Shape {
    places: Vec<(u8, u8)>,
    /// The lowest and highest fret pressed, counted from the nut.
    pressed: Option<(i32, i32)>,
}

/// Whether a note's place matters beyond its pitch.
fn keeps_its_place(n: &Note) -> bool {
    n.dead
        || n.harmonic
        || n.pinch_harmonic
        || n.fx.art_harmonic != 0
        || n.trill != 0
        || n.grace.is_some()
        || n.bend != 0
        || !n.bend_points.is_empty()
        || n.slide
        || n.slide_in
        || n.slide_out
        || n.fx.shift_slide
        || n.fx.slide_in_above
        || n.fx.slide_out_up
        || n.hammer
        || n.fx.legato
        || n.fx.lh_finger != 0
        || n.fx.string_number
}

/// Whether a note leads into the next one on its string.
fn leads_on(n: &Note) -> bool {
    n.hammer || n.slide || n.fx.legato || n.fx.shift_slide
}

/// The strings the other voices of a bar sound between two ticks.
fn strings_taken(t: &Track, bar: usize, voice: usize, from: u32, to: u32) -> u32 {
    let mut taken = 0;
    for v in (0..STORED_VOICES).filter(|&v| v != voice) {
        let mut at = 0;
        for b in t.bars[bar].voice(v) {
            let end = at + b.ticks();
            if at < to && end > from {
                for n in &b.notes {
                    taken |= 1u32.checked_shl(u32::from(n.string)).unwrap_or(0);
                }
            }
            at = end;
        }
    }
    taken
}

/// Every beat of the voice that has notes, with what holds each note in place.
fn events(t: &Track, voice: usize) -> Vec<Event<'_>> {
    let mut out: Vec<Event> = vec![];
    // Strings on which the next note is reached from the one before.
    let mut arriving: Vec<u8> = vec![];
    for (bar, b) in t.bars.iter().enumerate() {
        // A repeat sign's bar shows no notes of its own.
        if b.simile != Simile::None {
            continue;
        }
        let mut at = 0;
        for (index, beat) in b.voice(voice).iter().enumerate() {
            let from = at;
            at += beat.ticks();
            if beat.is_rest() {
                arriving.clear();
                continue;
            }
            let before = out.last().map(|e| e.beat);
            let tied: Vec<Option<usize>> = beat
                .notes
                .iter()
                .map(|n| {
                    before
                        .filter(|_| n.tie)
                        .and_then(|p| p.notes.iter().position(|m| m.string == n.string))
                })
                .collect();
            let locked = beat
                .notes
                .iter()
                .map(|n| {
                    beat.chord_frets.is_some() || keeps_its_place(n) || arriving.contains(&n.string)
                })
                .collect();
            arriving = beat
                .notes
                .iter()
                .filter(|n| leads_on(n))
                .map(|n| n.string)
                .collect();
            out.push(Event {
                bar,
                index,
                beat,
                locked,
                tied,
                taken: strings_taken(t, bar, voice, from, at),
                pedal: false,
            });
        }
    }
    mark_pedals(t, &mut out);
    // A note held by a tie that stays put stays put as well.
    for i in (1..out.len()).rev() {
        for k in 0..out[i].tied.len() {
            if let Some(m) = out[i].tied[k]
                && out[i].locked[k]
            {
                out[i - 1].locked[m] = true;
            }
        }
    }
    out
}

/// Frets the fingers cover without stretching, above the first finger's. It
/// goes by how long the neck is and how it is usually played.
fn reach(t: &Track) -> i32 {
    match t.instrument {
        // Two frets to a finger, as on a violin.
        Instrument::Mandolin => 6,
        // A short neck.
        Instrument::Ukulele => 4,
        // A long one, where three frets fill the hand.
        Instrument::Bass => 2,
        // One finger to a fret.
        _ => 3,
    }
}

/// The pitch of a beat that is a single note.
fn single(t: &Track, e: &Event) -> Option<u8> {
    match e.beat.notes.as_slice() {
        [n] => Some(t.pitch(n)),
        _ => None,
    }
}

/// Marks the notes a line alternates with: one that comes back after every
/// other note, four times or more, while the notes between change. A turn or a
/// trill about a note is not that.
fn mark_pedals(t: &Track, events: &mut [Event]) {
    let pitches: Vec<Option<u8>> = events.iter().map(|e| single(t, e)).collect();
    // Whether the note at `i` and the one two on are the same, another between.
    let comes_back = |i: usize| {
        i + 2 < pitches.len()
            && pitches[i].is_some()
            && pitches[i] == pitches[i + 2]
            && pitches[i + 1].is_some_and(|p| Some(p) != pitches[i])
    };
    for start in 0..pitches.len() {
        // Only from where such a run begins.
        if start >= 2 && comes_back(start - 2) {
            continue;
        }
        let mut end = start;
        while comes_back(end) {
            end += 2;
        }
        let mut between: Vec<Option<u8>> =
            (start + 1..end).step_by(2).map(|i| pitches[i]).collect();
        between.dedup();
        if end - start >= (RUN - 1) * 2 && between.len() > 1 {
            for e in events[start..=end].iter_mut().step_by(2) {
                e.pedal = true;
            }
        }
    }
}

/// The fret counted from the nut, or none for an open string.
fn pressed(t: &Track, s: u8, fret: u8) -> Option<i32> {
    (fret > 0).then(|| i32::from(fret) + i32::from(t.capo_at(usize::from(s))))
}

fn shape(t: &Track, places: Vec<(u8, u8)>) -> Shape {
    let frets = places.iter().filter_map(|&(s, f)| pressed(t, s, f));
    let pressed = frets.clone().min().zip(frets.max());
    Shape { places, pressed }
}

/// Adds to `out` every way to place the notes from `places.len()` on.
fn fill(t: &Track, e: &Event, places: &mut Vec<(u8, u8)>, out: &mut Vec<Shape>) {
    let k = places.len();
    let Some(n) = e.beat.notes.get(k) else {
        let made = shape(t, places.clone());
        // No hand covers more than a stretch of one fret past its reach.
        if made.pressed.is_none_or(|(lo, hi)| hi - lo <= reach(t) + 1) {
            out.push(made);
        }
        return;
    };
    let used = |places: &[(u8, u8)], s: u8| places.iter().any(|p| p.0 == s);
    if e.locked[k] {
        if !used(places, n.string) {
            places.push((n.string, n.fret));
            fill(t, e, places, out);
            places.pop();
        }
        return;
    }
    let pitch = i32::from(t.pitch(n));
    for s in 0..t.strings() {
        let fret = pitch - i32::from(t.tuning[s]) - i32::from(t.capo_at(s));
        let string = num::fit::<u8>(s);
        let other_voice = e.taken & 1u32.checked_shl(u32::from(string)).unwrap_or(0) != 0;
        if !(0..=i32::from(t.frets)).contains(&fret)
            || used(places, string)
            || (other_voice && string != n.string)
        {
            continue;
        }
        places.push((string, num::fit::<u8>(fret)));
        fill(t, e, places, out);
        places.pop();
    }
}

/// The ways to play a beat. The way it is written is always the first.
fn shapes(t: &Track, e: &Event, fixed: bool) -> Vec<Shape> {
    let written: Vec<(u8, u8)> = e.beat.notes.iter().map(|n| (n.string, n.fret)).collect();
    let mut out = vec![shape(t, written)];
    if fixed {
        return out;
    }
    let mut others = vec![];
    fill(t, e, &mut vec![], &mut others);
    others.retain(|s| s.places != out[0].places);
    others.sort_by_key(|s| s.pressed.map_or(0, |(lo, hi)| lo + hi));
    others.truncate(MOST_SHAPES - 1);
    out.extend(others);
    out
}

/// Where the first finger can be for a shape.
fn positions(s: &Shape, highest: i32, reach: i32) -> std::ops::RangeInclusive<i32> {
    match s.pressed {
        // Open strings alone leave the hand wherever it likes.
        None => 1..=highest,
        Some((lo, hi)) => {
            let low = (hi - reach - 1).max(1);
            low.min(lo)..=lo
        }
    }
}

/// What it costs to play a shape with the hand at `p`, on its own.
fn cost_of(e: &Event, s: &Shape, p: i32, reach: i32, o: &Options) -> f32 {
    let mut cost = 0.0;
    if let Some((lo, hi)) = s.pressed {
        // Stretching, a wide shape, and being far up the neck.
        if hi - p > reach {
            cost += 1.5;
        }
        // A wide shape is measured against the hand.
        cost += (hi - lo) as f32 * 0.6 / reach as f32;
    }
    cost += p as f32 * 0.08;
    if let Some(a) = o.around {
        cost += (p - i32::from(a)).abs() as f32 * 1.5;
    }
    for (n, &(string, fret)) in e.beat.notes.iter().zip(&s.places) {
        if fret == 0 && !o.open_strings {
            cost += 6.0;
        }
        // Nor is it near a hand asked to stay up the neck.
        if fret == 0 && o.around.is_some_and(|a| a > UP_THE_NECK) {
            cost += 2.0;
        }
        // Far up a low string is a last resort: the sound is duller and the same
        // note lies nearer on a higher one. The top two are both at home there.
        if o.around.is_none() && (string, fret) != (n.string, n.fret) {
            let past = (i32::from(fret) - reach - 1).max(0);
            let down = string.saturating_sub(1).min(2);
            cost += past as f32 * f32::from(down) * UP_A_LOWER_STRING;
        }
        // An open string sounds and mutes unlike a fretted one, so a note changes
        // from one to the other only to save real movement.
        if (fret == 0) != (n.fret == 0) {
            cost += 1.5;
        }
        // An open string can't be shaken.
        if fret == 0 && (n.vibrato || n.wide_vibrato) && n.fret != 0 {
            cost += 6.0;
        }
        // A finger is work; an open string is free.
        if fret > 0 {
            cost += 0.3;
        }
        // A note moves only when that saves something worth having.
        if (string, fret) != (n.string, n.fret) {
            cost += 0.4;
        }
    }
    cost
}

fn middle_string(s: &Shape) -> f32 {
    s.places.iter().map(|p| f32::from(p.0)).sum::<f32>() / s.places.len().max(1) as f32
}

/// What it costs to go from one shape and position to the next.
fn cost_between(
    t: &Track,
    (before, a, p): (&Event, &Shape, i32),
    (after, b, q): (&Event, &Shape, i32),
    apart: bool,
) -> Option<f32> {
    // A tie stays on its string.
    for (k, tie) in after.tied.iter().enumerate() {
        if let Some(m) = *tie
            && b.places[k].0 != a.places[m].0
        {
            return None;
        }
    }
    let mut cost = 0.0;
    if p != q {
        // A shift, harder the less time there is for it. While only open strings
        // sound, on either side of it, the hand is free to move.
        let time = if a.pressed.is_none() || b.pressed.is_none() {
            OPEN_SHIFT
        } else if before.beat.ticks() < QUARTER {
            1.5
        } else {
            1.0
        };
        cost += (1.5 + (p - q).abs() as f32) * time;
    }
    cost += (middle_string(a) - middle_string(b)).abs() * 0.1;
    if apart
        && (before.pedal || after.pedal)
        && let (Some(x), Some(y)) = (single(t, before), single(t, after))
        && x != y
        && a.places[0].0 == b.places[0].0
    {
        cost += SAME_STRING;
    }
    // A string left to ring is better not used again at once.
    for (n, &(string, fret)) in before.beat.notes.iter().zip(&a.places) {
        let rings = n.let_ring || t.auto_let_ring;
        let cut = after
            .tied
            .iter()
            .zip(&b.places)
            .any(|(tie, x)| tie.is_none() && x.0 == string && x.1 != fret);
        if rings && cut {
            cost += 2.0;
        }
    }
    Some(cost)
}

/// New places for the notes of a track, as `o` asks. Only the beats that change
/// are returned. A track without strings has none.
pub fn refinger(t: &Track, o: Options) -> Refingered {
    let mut out = Refingered::default();
    if !t.has_strings() {
        return out;
    }
    let all = events(t, o.voice);
    let inside = |e: &Event| {
        o.span
            .is_none_or(|(a, b)| (e.bar, e.index) >= a && (e.bar, e.index) <= b)
    };
    let Some(first) = all.iter().position(inside) else {
        return out;
    };
    let last = all.iter().rposition(inside).unwrap_or(first);
    let path = &all[first.saturating_sub(CONTEXT)..(last + 1 + CONTEXT).min(all.len())];
    let highest = i32::from(t.frets) + 1;

    let choices: Vec<Vec<Shape>> = path.iter().map(|e| shapes(t, e, !inside(e))).collect();
    // For each beat: each (shape, position) with its cheapest cost so far and the
    // state of the beat before that it came from.
    let mut steps: Vec<Vec<(usize, i32, f32, usize)>> = vec![];
    for (i, e) in path.iter().enumerate() {
        let mut here = vec![];
        for (s, sh) in choices[i].iter().enumerate() {
            for p in positions(sh, highest, reach(t)) {
                // Beats that stay as they are cost the same whatever is chosen,
                // bar the getting to and from them.
                let own = cost_of(e, sh, p, reach(t), &o);
                let best = match steps.last() {
                    None => Some((0.0, 0)),
                    Some(prev) => prev
                        .iter()
                        .enumerate()
                        .filter_map(|(j, &(ps, pp, cost, _))| {
                            let from = (&path[i - 1], &choices[i - 1][ps], pp);
                            cost_between(t, from, (e, sh, p), o.apart).map(|c| (cost + c, j))
                        })
                        .min_by(|a, b| a.0.total_cmp(&b.0)),
                };
                if let Some((cost, from)) = best {
                    here.push((s, p, cost + own, from));
                }
            }
        }
        // A stretch that can't be joined up (which the written one always can)
        // is left alone.
        if here.is_empty() {
            return out;
        }
        steps.push(here);
    }

    let Some(mut at) = steps
        .last()
        .and_then(|l| (0..l.len()).min_by(|&a, &b| l[a].2.total_cmp(&l[b].2)))
    else {
        return out;
    };
    for i in (0..path.len()).rev() {
        let (s, _, _, from) = steps[i][at];
        at = from;
        let e = &path[i];
        let places = &choices[i][s].places;
        let mut notes = e.beat.notes.clone();
        let mut moved = 0;
        for (n, &(string, fret)) in notes.iter_mut().zip(places) {
            if (n.string, n.fret) != (string, fret) {
                (n.string, n.fret) = (string, fret);
                moved += 1;
            }
        }
        if moved > 0 {
            notes.sort_by_key(|n| n.string);
            out.moved += moved;
            out.changes.push(Change {
                bar: e.bar,
                beat: e.index,
                notes,
            });
        }
    }
    out.changes.reverse();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Bar, Dur, Song};

    /// The demo's guitar with one bar of eighth notes, a note or chord each.
    fn guitar(beats: &[&[(u8, u8)]]) -> Track {
        let mut t = Song::demo().tracks.remove(0);
        t.capo = 0;
        t.auto_let_ring = false;
        let beats = beats
            .iter()
            .map(|notes| {
                let mut b = Beat::rest(Dur::Eighth);
                b.notes = notes.iter().map(|&(s, f)| Note::new(s, f)).collect();
                b
            })
            .collect();
        t.bars = vec![Bar::new(beats)];
        t
    }

    fn whole() -> Options {
        Options {
            voice: 0,
            span: None,
            around: None,
            open_strings: true,
            apart: false,
        }
    }

    fn done(mut t: Track, o: Options) -> Vec<Vec<(u8, u8)>> {
        for c in refinger(&t, o).changes {
            t.bars[c.bar].beats[c.beat].notes = c.notes;
        }
        t.bars[0]
            .beats
            .iter()
            .map(|b| b.notes.iter().map(|n| (n.string, n.fret)).collect())
            .collect()
    }

    fn pitches(t: &Track, places: &[Vec<(u8, u8)>]) -> Vec<Vec<u8>> {
        places
            .iter()
            .map(|b| {
                let mut p: Vec<u8> = b.iter().map(|&(s, f)| t.pitch(&Note::new(s, f))).collect();
                p.sort_unstable();
                p
            })
            .collect()
    }

    #[test]
    fn a_line_that_leaps_about_the_neck_comes_into_one_place() {
        // C D E F G, the D and the F each far from the rest.
        let t = guitar(&[&[(1, 1)], &[(3, 12)], &[(0, 0)], &[(3, 15)], &[(0, 3)]]);
        let now = done(t.clone(), whole());
        assert_eq!(
            now,
            [[(1, 1)], [(1, 3)], [(0, 0)], [(0, 1)], [(0, 3)]].map(Vec::from)
        );
        let was = [[(1, 1)], [(3, 12)], [(0, 0)], [(3, 15)], [(0, 3)]].map(Vec::from);
        assert_eq!(pitches(&t, &now), pitches(&t, &was));
    }

    #[test]
    fn the_hand_stays_around_the_fret_asked_for() {
        let t = guitar(&[&[(1, 1)], &[(1, 3)], &[(0, 0)], &[(0, 1)]]);
        let o = Options {
            around: Some(7),
            ..whole()
        };
        let now = done(t, o);
        assert!(
            now.iter().flatten().all(|&(_, f)| (5..=10).contains(&f)),
            "{now:?}"
        );
    }

    #[test]
    fn a_good_fingering_is_left_alone() {
        let t = guitar(&[&[(4, 3)], &[(3, 2)], &[(2, 0)], &[(1, 1)], &[(0, 0)]]);
        assert_eq!(refinger(&t, whole()), Refingered::default());
    }

    #[test]
    fn open_chords_picked_string_by_string_are_left_alone() {
        // E minor, then G into A sus, as the sample song has them.
        let t = guitar(&[
            &[(5, 0)],
            &[(3, 2)],
            &[(2, 0)],
            &[(1, 0)],
            &[(2, 0)],
            &[(3, 2)],
            &[(2, 0)],
            &[(1, 0)],
            &[(0, 3), (5, 3)],
            &[(0, 0)],
            &[(2, 2)],
            &[(2, 2)],
            &[(2, 4)],
        ]);
        assert_eq!(refinger(&t, whole()), Refingered::default());
    }

    #[test]
    fn fretted_shapes_are_not_opened_to_save_a_finger() {
        // A G5 power chord picked over and over.
        let chord: &[(u8, u8)] = &[(4, 5), (5, 3)];
        let t = guitar(&[chord, chord, chord, chord]);
        assert_eq!(refinger(&t, whole()), Refingered::default());
    }

    #[test]
    fn an_open_string_gives_time_to_shift() {
        let t = guitar(&[&[(0, 12)], &[(0, 0)], &[(0, 1)]]);
        let all = events(&t, 0);
        let played: Vec<Shape> = all.iter().map(|e| shapes(&t, e, true).remove(0)).collect();
        let shift = |i: usize, p: i32, j: usize, q: i32| {
            cost_between(
                &t,
                (&all[i], &played[i], p),
                (&all[j], &played[j], q),
                false,
            )
            .unwrap()
        };
        let fretted = shift(0, 12, 2, 1);
        // Into the open string or out of it.
        assert!(shift(0, 12, 1, 1) < fretted / 3.0);
        assert!(shift(1, 12, 2, 1) < fretted / 3.0);
    }

    #[test]
    fn the_hands_reach_goes_by_the_instrument() {
        let mut t = guitar(&[&[(0, 2), (1, 7)]]);
        let stretches = |t: &Track| {
            let e = &events(t, 0)[0];
            let written = shapes(t, e, true).remove(0);
            !positions(&written, 24, reach(t)).any(|p| 7 - p <= reach(t))
        };
        // Frets 2 to 7 are more than a guitarist's hand covers, not a mandolinist's.
        assert!(stretches(&t));
        t.instrument = Instrument::Mandolin;
        t.tuning = crate::model::MANDOLIN.to_vec();
        assert!(!stretches(&t));
        t.instrument = Instrument::Bass;
        assert_eq!(reach(&t), 2);
    }

    #[test]
    fn alternating_notes_can_be_kept_on_different_strings() {
        // A line coming back to the open top E of a mandolin, as in Bach's Preludio.
        let line = [0, 12, 11, 9, 7, 0, 9, 0, 7, 0, 5, 0];
        let notes: Vec<[(u8, u8); 1]> = line.iter().map(|&f| [(0, f)]).collect();
        let mut t = guitar(&notes.iter().map(|n| n.as_slice()).collect::<Vec<_>>());
        t.instrument = Instrument::Mandolin;
        t.tuning = crate::model::MANDOLIN.to_vec();
        assert_eq!(refinger(&t, whole()), Refingered::default());
        let o = Options {
            apart: true,
            ..whole()
        };
        let now = done(t, o);
        println!("{now:?}");
        for i in [5, 7, 9] {
            assert!(now[i][0].0 != now[i - 1][0].0, "{now:?}");
            assert!(now[i][0].0 != now[i + 1][0].0, "{now:?}");
        }
    }

    /// A mandolin with a bar of sixteenth notes for each line, as (string, fret).
    fn mandolin(bars: &[&[(u8, u8)]]) -> Track {
        let mut t = guitar(&[]);
        t.instrument = Instrument::Mandolin;
        t.tuning = crate::model::MANDOLIN.to_vec();
        t.bars = bars
            .iter()
            .map(|notes| {
                let beats = notes.iter().map(|&(s, f)| {
                    let mut b = Beat::rest(Dur::Sixteenth);
                    b.notes = vec![Note::new(s, f)];
                    b
                });
                Bar::new(beats.collect())
            })
            .collect();
        t
    }

    fn played(mut t: Track) -> Vec<Vec<(u8, u8)>> {
        let o = Options {
            apart: true,
            ..whole()
        };
        for c in refinger(&t, o).changes {
            t.bars[c.bar].beats[c.beat].notes = c.notes;
        }
        t.bars
            .iter()
            .map(|b| {
                b.beats
                    .iter()
                    .map(|b| (b.notes[0].string, b.notes[0].fret))
                    .collect()
            })
            .collect()
    }

    /// Bars 9 to 12 of Bach's Preludio (BWV 1006) on a mandolin, and the
    /// placing of them that was preferred to having all on the top string.
    #[test]
    fn a_line_alternating_with_one_note_is_spread_over_two_strings() {
        let written = |frets: [u8; 12]| frets.map(|f| (0, f));
        let t = mandolin(&[
            &written([12, 7, 5, 7, 4, 7, 5, 7, 4, 7, 2, 7]),
            &written([0, 12, 11, 9, 7, 0, 9, 0, 7, 0, 5, 0]),
            &written([4, 7, 2, 7, 4, 7, 5, 7, 4, 7, 2, 7]),
            &written([0, 12, 11, 9, 7, 0, 9, 0, 7, 0, 5, 0]),
        ]);
        let (e, a) = (0, 1);
        let wanted: [[(u8, u8); 12]; 4] = [
            [
                (e, 12),
                (e, 7),
                (a, 12),
                (e, 7),
                (a, 11),
                (e, 7),
                (a, 12),
                (e, 7),
                (a, 11),
                (e, 7),
                (a, 9),
                (e, 7),
            ],
            [
                (e, 0),
                (e, 12),
                (e, 11),
                (e, 9),
                (a, 14),
                (e, 0),
                (a, 16),
                (e, 0),
                (a, 14),
                (e, 0),
                (a, 12),
                (e, 0),
            ],
            [
                (a, 11),
                (e, 7),
                (a, 9),
                (e, 7),
                (a, 11),
                (e, 7),
                (a, 12),
                (e, 7),
                (a, 11),
                (e, 7),
                (a, 9),
                (e, 7),
            ],
            [
                (a, 7),
                (e, 12),
                (e, 11),
                (e, 9),
                (a, 14),
                (e, 0),
                (a, 16),
                (e, 0),
                (a, 14),
                (e, 0),
                (a, 12),
                (e, 0),
            ],
        ];
        let now = played(t);
        for bar in 0..3 {
            assert_eq!(now[bar], wanted[bar], "bar {}", bar + 9);
        }
        // Either place will do for the E that begins the last bar.
        assert_eq!(now[3][1..], wanted[3][1..], "bar 12");
    }

    #[test]
    fn a_turn_about_a_note_is_left_where_it_is() {
        // Bars 1, 2 and 7 of the same piece.
        for bar in [
            &[(0, 12), (0, 11), (0, 12), (0, 7), (1, 11), (0, 7)][..],
            &[
                (0, 0),
                (0, 2),
                (0, 0),
                (1, 6),
                (0, 0),
                (1, 2),
                (2, 6),
                (1, 2),
            ][..],
            &[
                (2, 2),
                (2, 4),
                (2, 6),
                (1, 0),
                (1, 2),
                (1, 4),
                (1, 6),
                (0, 0),
                (0, 2),
                (0, 4),
                (0, 5),
                (0, 2),
            ][..],
        ] {
            assert_eq!(played(mandolin(&[bar]))[0], bar);
        }
    }

    #[test]
    fn notes_of_a_chord_keep_to_different_strings() {
        let t = guitar(&[&[(2, 9), (3, 10), (4, 10)]]);
        let now = done(t, whole());
        let mut strings: Vec<u8> = now[0].iter().map(|p| p.0).collect();
        strings.dedup();
        assert_eq!(strings.len(), 3, "{now:?}");
    }

    #[test]
    fn a_hammer_on_keeps_both_notes_where_they_are() {
        let mut t = guitar(&[&[(2, 19)], &[(2, 21)]]);
        t.bars[0].beats[0].notes[0].hammer = true;
        assert_eq!(refinger(&t, whole()), Refingered::default());
    }

    #[test]
    fn a_tie_moves_with_the_note_it_holds() {
        let mut t = guitar(&[&[(2, 19)], &[(2, 19)]]);
        t.bars[0].beats[1].notes[0].tie = true;
        let now = done(t, whole());
        assert!(now[0] != [(2, 19)] && now[0] == now[1], "{now:?}");
    }

    #[test]
    fn only_the_beats_of_the_span_move() {
        let t = guitar(&[&[(2, 19)], &[(2, 19)], &[(2, 19)]]);
        let o = Options {
            span: Some(((0, 1), (0, 1))),
            ..whole()
        };
        let r = refinger(&t, o);
        assert!(r.changes.iter().all(|c| c.beat == 1), "{r:?}");
    }
}
