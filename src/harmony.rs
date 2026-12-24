//! A harmony part made from a track: the same rhythm, each note moved by an
//! interval of the key. It becomes a new track (`make`), or goes into a voice of
//! a track that exists (`add`).
//!
//! A note of the key moves along the key signature's scale, so a third is
//! major or minor as the key has it. A note outside the key takes the third or
//! sixth that its letter would give, where that is major or minor.
//!
//! Following the chords, a harmony note that clashes with the chord in force
//! moves to a note of that chord, where the melody's note matters: one that is
//! in the chord, longer than a quarter, or on a strong beat. Short notes
//! passing between keep to the key.

use crate::model::{
    Bar, Beat, Note, QUARTER, STORED_VOICES, Simile, Song, TRACK_COLORS, Track, split_ticks,
};
use crate::num;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Interval {
    #[default]
    ThirdAbove,
    ThirdBelow,
    SixthAbove,
    SixthBelow,
    OctaveAbove,
    OctaveBelow,
}

impl Interval {
    pub const ALL: [Interval; 6] = [
        Interval::ThirdAbove,
        Interval::ThirdBelow,
        Interval::SixthAbove,
        Interval::SixthBelow,
        Interval::OctaveAbove,
        Interval::OctaveBelow,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Interval::ThirdAbove => "A third above",
            Interval::ThirdBelow => "A third below",
            Interval::SixthAbove => "A sixth above",
            Interval::SixthBelow => "A sixth below",
            Interval::OctaveAbove => "An octave above",
            Interval::OctaveBelow => "An octave below",
        }
    }

    /// How many notes of the scale it moves, up or down.
    fn steps(self) -> i32 {
        match self {
            Interval::ThirdAbove => 2,
            Interval::ThirdBelow => -2,
            Interval::SixthAbove => 5,
            Interval::SixthBelow => -5,
            Interval::OctaveAbove => 7,
            Interval::OctaveBelow => -7,
        }
    }
}

/// Half steps of a major scale from its first note.
const SCALE: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

/// The harmony note for a sounding pitch (a MIDI number) in a key signature
/// (sharps above 0, flats below). `spell` is the note's chosen sign, as in
/// `Note::spell`.
pub fn harmony_pitch(pitch: i32, key: i8, spell: u8, interval: Interval) -> i32 {
    let steps = interval.steps();
    if steps.abs() == 7 {
        return pitch + 12 * steps.signum();
    }
    let root = (key as i32 * 7).rem_euclid(12);
    let rel = (pitch - root).rem_euclid(12);
    let base = pitch - rel;
    // The pitch some steps along the scale from a degree of this octave.
    let along = |degree: i32| {
        let to = degree + steps;
        base + to.div_euclid(7) * 12 + SCALE[to.rem_euclid(7) as usize]
    };
    if let Some(degree) = SCALE.iter().position(|&s| s == rel) {
        return along(num::fit::<i32>(degree));
    }
    // Outside the key: a flat third or seventh is usually the note above,
    // lowered; the others the note below, raised.
    let lowered = match spell {
        2 | 3 => true,
        1 | 4 => false,
        _ => rel == 3 || rel == 10,
    };
    let below = num::fit::<i32>(SCALE.iter().rposition(|&s| s < rel).unwrap_or(0));
    let natural = along(below + lowered as i32);
    let sizes = if steps.abs() == 2 { [3, 4] } else { [8, 9] };
    let choices = sizes.map(|s| pitch + s * steps.signum());
    let in_key = |p: i32| SCALE.contains(&(p - root).rem_euclid(12));
    if choices.contains(&natural) {
        natural
    } else {
        choices
            .into_iter()
            .find(|&p| in_key(p))
            .unwrap_or(choices[0])
    }
}

/// The notes of a chord, as half steps above C. None when the name can't be read.
fn chord_notes(name: &str) -> Option<Vec<i32>> {
    let name = name.replace('\u{266F}', "#").replace('\u{266D}', "b");
    let (root, rest, _) = crate::chart::split_chord(&name)?;
    let formula = crate::chordshape::formula(&rest)?;
    Some(
        formula
            .tones
            .iter()
            .map(|t| (root + t.0).rem_euclid(12))
            .collect(),
    )
}

/// How far a chord's name is from what sounds: on a track with a capo it may name
/// the shape played, so the beat's own notes decide.
fn name_shift(t: &Track, beat: &Beat, notes: &[i32]) -> i32 {
    let capo = t.capo as i32;
    if capo == 0 {
        return 0;
    }
    let matching = |shift: i32| {
        beat.notes
            .iter()
            .filter(|n| !n.dead && notes.contains(&(t.pitch(n) as i32 - shift).rem_euclid(12)))
            .count()
    };
    if matching(capo) > matching(0) {
        capo
    } else {
        0
    }
}

/// The chords named in a score, by where each begins. None: a name that can't be
/// read ("N.C."), after which there is no chord to follow.
type Chords = BTreeMap<(usize, u32), Option<Vec<i32>>>;

/// The chords of every track; where two begin together, track `first` has its say.
fn chords(song: &Song, first: usize) -> Chords {
    let mut out = Chords::new();
    let others = (0..song.tracks.len()).filter(|&i| i != first);
    for ti in std::iter::once(first).chain(others) {
        let t = &song.tracks[ti];
        for (bi, bar) in t.bars.iter().enumerate() {
            for v in 0..STORED_VOICES {
                let mut at = 0;
                for beat in bar.voice(v) {
                    if let Some(name) = beat.chord.as_deref().filter(|n| !n.trim().is_empty()) {
                        out.entry((bi, at)).or_insert_with(|| {
                            let notes = chord_notes(name)?;
                            let shift = name_shift(t, beat, &notes);
                            Some(notes.iter().map(|n| (n + shift).rem_euclid(12)).collect())
                        });
                    }
                    at += beat.ticks();
                }
            }
        }
    }
    out
}

/// Whether the score names a chord that a harmony can follow.
pub fn has_chords(song: &Song) -> bool {
    chords(song, 0).values().any(|c| c.is_some())
}

/// The harmony note moved onto the chord: the chord's note nearest to it that
/// stays about the interval away from the melody. Unchanged when it is in the
/// chord already, when there is none to move to, and for octaves.
fn onto_chord(melody: i32, note: i32, chord: &[i32], interval: Interval) -> i32 {
    let steps = interval.steps();
    let has = |p: i32| chord.contains(&p.rem_euclid(12));
    let reach = match steps.abs() {
        2 => 3..=7,
        5 => 7..=12,
        _ => return note,
    };
    if has(note) {
        return note;
    }
    reach
        .map(|d| melody + d * steps.signum())
        .filter(|&p| has(p))
        .min_by_key(|&p| ((p - note).abs(), (p - melody).abs()))
        .unwrap_or(note)
}

/// What a beat's harmony goes by.
#[derive(Clone, Copy)]
struct Moment<'a> {
    key: i8,
    /// The chord to follow, if any.
    chord: Option<&'a [i32]>,
    /// The beat starts the bar or its second half.
    strong: bool,
}

/// A stretch of a song: from a tick of a bar up to (not including) a tick of a bar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Span {
    pub from: (usize, u32),
    pub to: (usize, u32),
}

impl Span {
    fn holds(self, at: (usize, u32)) -> bool {
        at >= self.from && at < self.to
    }
}

/// A track with a harmony written: a new one, or one that was there.
pub struct Harmony {
    pub track: Track,
    /// How many harmony notes were written.
    pub notes: usize,
    /// How many of the notes asked for didn't fit on the instrument.
    pub left_out: usize,
    /// How many notes the chords moved away from the key's interval.
    pub moved: usize,
    /// How many notes already in the track the harmony replaced.
    pub replaced: usize,
}

/// What happened to a beat's notes besides being written.
#[derive(Clone, Copy, Default)]
struct Count {
    left_out: usize,
    moved: usize,
}

/// The string and fret for a pitch: the first of the wanted strings, then the
/// nearest others, that is free and long enough. With no string wanted (the note
/// comes from an instrument without them), the lowest fret.
fn place(t: &Track, pitch: i32, wanted: Option<u8>, taken: &[Note]) -> Option<(u8, u8)> {
    let mut strings: Vec<usize> = (0..t.strings()).collect();
    match wanted {
        Some(w) => strings.sort_by_key(|&s| (num::fit::<i32>(s) - w as i32).abs()),
        None => {
            strings.sort_by_key(|&s| (pitch - t.tuning[s] as i32 - t.capo_at(s) as i32).max(-1))
        }
    }
    strings.into_iter().find_map(|s| {
        let fret = pitch - t.tuning[s] as i32 - t.capo_at(s) as i32;
        let free = !taken.iter().any(|n| n.string as usize == s);
        (free && (0..=t.frets as i32).contains(&fret))
            .then_some((num::fit::<u8>(s), num::fit::<u8>(fret)))
    })
}

/// What a voice's last notes became: for each of the source's strings, the
/// harmony's string and pitch (for ties).
type Held = HashMap<u8, (u8, i32)>;

/// Turns one beat of the source's track `from` into its harmony, on the strings
/// of `t`.
fn harmonize(
    from: &Track,
    t: &Track,
    beat: &mut Beat,
    moment: Moment,
    interval: Interval,
    held: &mut Held,
    count: &mut Count,
) {
    // Chord names and text stay with the part they were written on.
    beat.chord = None;
    beat.chord_diagram = false;
    beat.chord_frets = None;
    beat.chord_name_hidden = false;
    beat.text = None;
    let mut out: Vec<Note> = vec![];
    let mut sounding: Vec<i32> = vec![];
    let mut next = Held::new();
    let long = beat.ticks() > QUARTER;
    let key = moment.key;
    for n in std::mem::take(&mut beat.notes) {
        // A tie goes on with the note it holds, even over a change of key.
        let before = n.tie.then(|| held.get(&n.string).copied()).flatten();
        let mut moved = false;
        let pitch = before.map(|h| h.1).unwrap_or_else(|| {
            let melody = from.pitch(&n) as i32;
            let plain = harmony_pitch(melody, key, n.spell, interval);
            let Some(chord) = moment.chord else {
                return plain;
            };
            if !(long || moment.strong || chord.contains(&melody.rem_euclid(12))) {
                return plain;
            }
            let fitted = onto_chord(melody, plain, chord, interval);
            moved = fitted != plain;
            fitted
        });
        // Two notes moved onto the same one are written once.
        if moment.chord.is_some() && sounding.contains(&pitch) {
            continue;
        }
        // A string means nothing to an instrument that has none.
        let strung = from.has_strings() || !t.has_strings();
        let wanted = before.map(|h| h.0).or_else(|| strung.then_some(n.string));
        let Some((string, fret)) = place(t, pitch, wanted, &out) else {
            count.left_out += 1;
            continue;
        };
        sounding.push(pitch);
        count.moved += moved as usize;
        let source = n.string;
        // A grace note or trill fret moves with the note, where it fits the new string.
        let other = |f: u8| {
            let played = from.pitch(&Note::new(source, f)) as i32;
            let to = harmony_pitch(played, key, 0, interval)
                - t.tuning[string as usize] as i32
                - t.capo_at(string as usize) as i32;
            (0..=t.frets as i32)
                .contains(&to)
                .then_some(num::fit::<u8>(to))
        };
        let grace = n.grace.and_then(other);
        let trill = if n.trill > 0 {
            other(n.trill).unwrap_or(0)
        } else {
            0
        };
        let mut m = n;
        (m.string, m.fret, m.grace, m.trill) = (string, fret, grace, trill);
        m.tie = before.is_some();
        m.spell = 0;
        // Harmonics sound where the string allows, not where a harmony wants them.
        m.harmonic = false;
        m.pinch_harmonic = false;
        m.fx.art_harmonic = 0;
        next.insert(source, (string, pitch));
        out.push(m);
    }
    out.sort_by_key(|n| n.string);
    beat.notes = out;
    *held = next;
}

/// The bar whose notes bar `bi` plays, through any repeat signs.
fn played(t: &Track, mut bi: usize) -> usize {
    loop {
        match t.bars[bi].simile {
            Simile::One if bi >= 1 => bi -= 1,
            Simile::Two if bi >= 2 => bi -= 2,
            _ => return bi,
        }
    }
}

/// Whether a beat takes a syllable of the lyrics (as `Song::lyric_map` counts them).
fn takes_syllable(b: &Beat) -> bool {
    !b.is_rest() && !b.notes.iter().all(|n| n.tie)
}

/// Lyrics text that splits back into these syllables.
fn join_syllables(syllables: &[String]) -> String {
    let mut out = String::new();
    for (i, s) in syllables.iter().enumerate() {
        match s.as_str() {
            // A first syllable can't be skipped, so it is a blank one.
            "" if i == 0 => out.push_str("+ "),
            "" => out.push(' '),
            s => {
                let word = s.replace(' ', "+");
                out.push_str(&word);
                if !word.ends_with('-') {
                    out.push(' ');
                }
            }
        }
    }
    out.trim_end().to_string()
}

/// The harmony track gets the syllables of the beats it sings.
fn set_lyrics(song: &Song, ti: usize, new: &mut Track) {
    let sung = song.lyric_map(ti);
    let mut syllables = vec![];
    let mut first = None;
    let mut same = true;
    let source = &song.tracks[ti];
    for bi in source.lyrics_bar.min(new.bars.len())..new.bars.len() {
        let (was, is) = (&source.bars[bi].beats, &new.bars[bi].beats);
        same &= was.len() == is.len()
            && was
                .iter()
                .zip(is)
                .all(|(a, b)| takes_syllable(a) == takes_syllable(b));
        for (bj, b) in is.iter().enumerate() {
            if takes_syllable(b) {
                first.get_or_insert(bi);
                syllables.push(sung.get(&(bi, bj)).cloned().unwrap_or_default());
            }
        }
    }
    // Sung on the same beats as the source, the text stays as it was typed.
    if same {
        return;
    }
    while syllables.last().is_some_and(|s| s.is_empty()) {
        syllables.pop();
    }
    new.lyrics = join_syllables(&syllables);
    new.lyrics_bar = first.unwrap_or(0);
}

/// The source track with its bars turned into the harmony, placed on the
/// strings of `on`. With `only`, just that voice is turned.
fn build(
    song: &Song,
    ti: usize,
    on: &Track,
    only: Option<usize>,
    interval: Interval,
    span: Option<Span>,
    follow_chords: bool,
) -> (Track, Count) {
    let source = &song.tracks[ti];
    let mut t = source.clone();
    let chords = if follow_chords {
        chords(song, ti)
    } else {
        Chords::new()
    };
    let mut count = Count::default();
    let mut held: [Held; STORED_VOICES] = Default::default();
    for (bi, master) in song.master.iter().enumerate().take(t.bars.len()) {
        let from = played(source, bi);
        // Whether any beat starting in this bar is wanted.
        let wanted = |at: u32| span.is_none_or(|s| s.holds((bi, at)));
        let touched = (0..STORED_VOICES).any(|v| {
            let mut at = 0;
            source.bars[from].voice(v).iter().any(|b| {
                let hit = wanted(at);
                at += b.ticks();
                hit
            })
        });
        let (done, rest) = t.bars.split_at_mut(bi);
        let bar = &mut rest[0];
        if !touched {
            *bar = Bar {
                clef: bar.clef,
                sound: bar.sound,
                kept: bar.kept.take(),
                ..Bar::empty()
            };
            held = Default::default();
            continue;
        }
        // A bar under a repeat sign is written out, then compared with the one it repeats.
        let sign = (from != bi).then(|| bar.clone());
        if sign.is_some() {
            bar.beats = source.bars[from].beats.clone();
            bar.voices = source.bars[from].voices.clone();
            bar.simile = Simile::None;
        }
        let mut here = Count::default();
        for (v, held) in held.iter_mut().enumerate() {
            if v >= 1 && bar.voices.len() < v {
                break;
            }
            if only.is_some_and(|o| o != v) {
                continue;
            }
            let mut at = 0;
            for beat in bar.voice_mut(v) {
                let length = beat.ticks();
                if wanted(at) {
                    let moment = Moment {
                        key: master.key,
                        chord: chords
                            .range(..=(bi, at))
                            .next_back()
                            .and_then(|c| c.1.as_deref()),
                        strong: at == 0
                            || (master.num >= 4
                                && master.num.is_multiple_of(2)
                                && at * 2 == master.ticks()),
                    };
                    harmonize(source, on, beat, moment, interval, held, &mut here);
                } else {
                    *beat = Beat {
                        dotted: beat.dotted,
                        double_dot: beat.double_dot,
                        tuplet: beat.tuplet,
                        ..Beat::rest(beat.dur)
                    };
                    held.clear();
                }
                at += length;
            }
        }
        // The sign stays when it would play the very same harmony.
        match sign {
            Some(sign)
                if span.is_none()
                    && done[from].beats == bar.beats
                    && done[from].voices == bar.voices =>
            {
                *bar = sign
            }
            _ => {
                count.left_out += here.left_out;
                count.moved += here.moved;
            }
        }
    }
    (t, count)
}

fn note_count(beats: &[Beat]) -> usize {
    beats.iter().map(|b| b.notes.len()).sum()
}

/// A harmony track for track `ti`: the whole of it, or the beats starting in
/// `span` (the rest are rests). It follows the key, and the score's chord names
/// as well when `follow_chords` is set.
pub fn make(
    song: &Song,
    ti: usize,
    interval: Interval,
    span: Option<Span>,
    follow_chords: bool,
) -> Harmony {
    let source = &song.tracks[ti];
    let (mut t, count) = build(song, ti, source, None, interval, span, follow_chords);
    t.id = Default::default();
    t.name = format!("{} harmony", source.name);
    t.short_name = String::new();
    t.color = TRACK_COLORS[song.tracks.len() % TRACK_COLORS.len()];
    // A little quieter than the part it sits with.
    t.volume = source.volume * 0.8;
    (t.mute, t.solo, t.visible) = (false, false, true);
    // It gets channels of its own.
    t.midi = None;
    set_lyrics(song, ti, &mut t);
    let notes = t
        .bars
        .iter()
        .map(|b| {
            (0..STORED_VOICES)
                .map(|v| note_count(b.voice(v)))
                .sum::<usize>()
        })
        .sum();
    Harmony {
        track: t,
        notes,
        left_out: count.left_out,
        moved: count.moved,
        replaced: 0,
    }
}

/// Where a harmony goes in a track that exists, and which voice it comes from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Place {
    pub from_voice: usize,
    pub track: usize,
    pub voice: usize,
}

/// Where each beat of a voice begins.
fn onsets(beats: &[Beat]) -> Vec<u32> {
    let mut at = 0;
    beats
        .iter()
        .map(|b| {
            let start = at;
            at += b.ticks();
            start
        })
        .collect()
}

fn rests(ticks: u32) -> impl Iterator<Item = Beat> {
    split_ticks(ticks).into_iter().map(|(dur, dotted)| Beat {
        dotted,
        ..Beat::rest(dur)
    })
}

/// A bar's voice with the harmony written into it.
struct Splice {
    beats: Vec<Beat>,
    /// Where the harmony's own beats begin.
    sung: Vec<u32>,
    /// The harmony notes written.
    notes: usize,
    /// The notes that were there and are gone.
    replaced: usize,
}

/// Writes the harmony's beats that start in `window` over what is there. The
/// beats of `old` outside them stay; chord names and text on the ones replaced
/// stay too, on the beat now in their place.
fn splice(old: &[Beat], new: &[Beat], window: (u32, u32)) -> Splice {
    let new_at = onsets(new);
    let old_at = onsets(old);
    let inside: Vec<usize> = (0..new.len())
        .filter(|&i| new_at[i] >= window.0 && new_at[i] < window.1)
        .collect();
    let sung: Vec<u32> = inside.iter().map(|&i| new_at[i]).collect();
    let notes = inside.iter().map(|&i| new[i].notes.len()).sum();
    let empty = old.iter().all(|b| b.is_rest());
    let mut gone: Vec<usize> = (0..old.len()).collect();
    let beats = match (inside.first(), inside.last()) {
        // Part of a bar that has notes: the others stay where they are.
        (Some(&first), Some(&last)) if !empty && window != (0, u32::MAX) => {
            let (from, to) = (new_at[first], new_at[last] + new[last].ticks());
            let before: Vec<usize> = (0..old.len())
                .filter(|&i| old_at[i] + old[i].ticks() <= from)
                .collect();
            let after: Vec<usize> = (0..old.len()).filter(|&i| old_at[i] >= to).collect();
            gone.retain(|i| !before.contains(i) && !after.contains(i));
            let kept = before
                .last()
                .map(|&i| old_at[i] + old[i].ticks())
                .unwrap_or(0);
            let end = old.iter().map(|b| b.ticks()).sum::<u32>();
            let resume = after.first().map(|&i| old_at[i]).unwrap_or(end);
            let mut out: Vec<Beat> = before.iter().map(|&i| old[i].clone()).collect();
            out.extend(rests(from.saturating_sub(kept)));
            out.extend(inside.iter().map(|&i| new[i].clone()));
            out.extend(rests(resume.saturating_sub(to)));
            out.extend(after.iter().map(|&i| old[i].clone()));
            out
        }
        _ => new.to_vec(),
    };
    let mut out = Splice {
        beats,
        sung,
        notes,
        replaced: 0,
    };
    let at = onsets(&out.beats);
    for i in gone {
        let was = &old[i];
        out.replaced += was.notes.len();
        if was.chord.is_none() && was.text.is_none() {
            continue;
        }
        let Some(j) = at.iter().rposition(|&t| t <= old_at[i]) else {
            continue;
        };
        let now = &mut out.beats[j];
        if now.chord.is_none() && was.chord.is_some() {
            now.chord = was.chord.clone();
            (now.chord_diagram, now.chord_frets, now.chord_name_hidden) =
                (was.chord_diagram, was.chord_frets, was.chord_name_hidden);
        }
        if now.text.is_none() {
            now.text = was.text.clone();
        }
    }
    out
}

/// A track's syllables by bar and the tick where their beat begins.
fn syllables_at(song: &Song, ti: usize) -> HashMap<(usize, u32), String> {
    let bars = &song.tracks[ti].bars;
    song.lyric_map(ti)
        .into_iter()
        .map(|((bi, bj), word)| ((bi, bars[bi].beat_start(0, bj)), word))
        .collect()
}

/// After a harmony went into voice 1, the track's lyrics: its own words where
/// its own notes are, and the source's on the harmony's.
fn merged_lyrics(song: &Song, ti: usize, to: Place, new: &mut Track, sung: &HashSet<(usize, u32)>) {
    let theirs = if to.from_voice == 0 {
        syllables_at(song, ti)
    } else {
        HashMap::new()
    };
    let ours = syllables_at(song, to.track);
    if theirs.is_empty() && ours.is_empty() {
        return;
    }
    let mut words: Vec<(usize, String)> = vec![];
    for (bi, bar) in new.bars.iter().enumerate() {
        let at = onsets(&bar.beats);
        for (j, b) in bar.beats.iter().enumerate() {
            if takes_syllable(b) {
                let place = (bi, at[j]);
                let from = if sung.contains(&place) {
                    &theirs
                } else {
                    &ours
                };
                words.push((bi, from.get(&place).cloned().unwrap_or_default()));
            }
        }
    }
    // The text starts at the bar of the first word.
    let first = words.iter().find(|w| !w.1.is_empty()).map(|w| w.0);
    let mut syllables: Vec<String> = words
        .into_iter()
        .filter(|w| first.is_some_and(|f| w.0 >= f))
        .map(|w| w.1)
        .collect();
    while syllables.last().is_some_and(|s| s.is_empty()) {
        syllables.pop();
    }
    new.lyrics = join_syllables(&syllables);
    new.lyrics_bar = first.unwrap_or(0);
}

/// The track `to` names, with a harmony to one voice of track `ti` written into
/// one of its voices. Bars where there is nothing to harmonize stay as they are.
pub fn add(
    song: &Song,
    ti: usize,
    to: Place,
    interval: Interval,
    span: Option<Span>,
    follow_chords: bool,
) -> Harmony {
    let dest = &song.tracks[to.track];
    let mut done = Harmony {
        track: dest.clone(),
        notes: 0,
        left_out: 0,
        moved: 0,
        replaced: 0,
    };
    // A voice can't be harmonized into itself.
    if to.track == ti && to.voice == to.from_voice {
        return done;
    }
    let (part, count) = build(
        song,
        ti,
        dest,
        Some(to.from_voice),
        interval,
        span,
        follow_chords,
    );
    let parts: Vec<Option<&[Beat]>> = (0..part.bars.len())
        .map(|bi| {
            let beats: &[Beat] = part.bars[played(&part, bi)].voice(to.from_voice);
            (note_count(beats) > 0).then_some(beats)
        })
        .collect();
    let out = &mut done.track;
    // A bar under a repeat sign is written out when it, or a bar it repeats, changes.
    for bi in 0..out.bars.len() {
        let origin = played(dest, bi);
        let changes =
            (origin..=bi).any(|b| parts[b].is_some() && (b == bi || played(dest, b) == origin));
        if origin != bi && changes {
            out.bars[bi].beats = dest.bars[origin].beats.clone();
            out.bars[bi].voices = dest.bars[origin].voices.clone();
            out.bars[bi].simile = Simile::None;
        }
    }
    let mut sung = HashSet::new();
    for (bi, part) in parts.iter().enumerate() {
        let Some(part) = part else { continue };
        let window = match span {
            Some(s) => (
                if bi == s.from.0 { s.from.1 } else { 0 },
                if bi == s.to.0 { s.to.1 } else { u32::MAX },
            ),
            None => (0, u32::MAX),
        };
        let bar = &mut out.bars[bi];
        let old = bar.voice_mut(to.voice).clone();
        let new = splice(&old, part, window);
        done.notes += new.notes;
        done.replaced += new.replaced;
        sung.extend(new.sung.iter().map(|&t| (bi, t)));
        *bar.voice_mut(to.voice) = new.beats;
    }
    if to.voice == 0 {
        merged_lyrics(song, ti, to, &mut done.track, &sung);
    }
    done.left_out = count.left_out;
    done.moved = count.moved;
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Dur, Instrument, MasterBar, split_lyrics};

    /// A vocal track in C major with one bar of quarter notes for each list of pitches.
    fn song(bars: &[&[u8]]) -> Song {
        let mut s = Song::new_blank();
        let mut t = Track::of_instrument(Instrument::LeadVocals, "Voice");
        t.bars = bars
            .iter()
            .map(|b| {
                Bar::new(
                    b.iter()
                        .map(|&p| Beat {
                            notes: vec![Note::new(0, p)],
                            ..Beat::rest(Dur::Quarter)
                        })
                        .collect(),
                )
            })
            .collect();
        s.master = bars.iter().map(|_| MasterBar::default()).collect();
        s.tracks = vec![t];
        s.normalize();
        s
    }

    fn pitches(t: &Track, bar: usize) -> Vec<Option<u8>> {
        t.bars[bar]
            .beats
            .iter()
            .map(|b| b.notes.first().map(|n| t.pitch(n)))
            .collect()
    }

    #[test]
    fn notes_of_the_key_follow_its_scale() {
        use Interval::*;
        let up = |p, i| harmony_pitch(p, 0, 0, i);
        // C D E G: E F G B.
        assert_eq!(
            [60, 62, 64, 67].map(|p| up(p, ThirdAbove)),
            [64, 65, 67, 71]
        );
        assert_eq!(
            [60, 62, 64, 67].map(|p| up(p, ThirdBelow)),
            [57, 59, 60, 64]
        );
        assert_eq!([60, 71].map(|p| up(p, SixthAbove)), [69, 79]);
        assert_eq!([60, 71].map(|p| up(p, SixthBelow)), [52, 62]);
        assert_eq!([up(60, OctaveAbove), up(60, OctaveBelow)], [72, 48]);
        // D major: F sharp up a third is A, and C sharp is E.
        assert_eq!(
            [66, 61].map(|p| harmony_pitch(p, 2, 0, ThirdAbove)),
            [69, 64]
        );
        // B flat major: D down a third is B flat.
        assert_eq!(harmony_pitch(62, -2, 0, ThirdBelow), 58);
    }

    #[test]
    fn notes_outside_the_key_take_a_true_third() {
        use Interval::*;
        let p = |pitch, i| harmony_pitch(pitch, 0, 0, i);
        // B flat: D above, G below.
        assert_eq!([p(70, ThirdAbove), p(70, ThirdBelow)], [74, 67]);
        // E flat: G above, C below.
        assert_eq!([p(63, ThirdAbove), p(63, ThirdBelow)], [67, 60]);
        // G sharp (A minor's raised seventh): B above, E below.
        assert_eq!([p(68, ThirdAbove), p(68, ThirdBelow)], [71, 64]);
        // F sharp and C sharp.
        assert_eq!([p(66, ThirdAbove), p(66, ThirdBelow)], [69, 62]);
        assert_eq!([p(61, ThirdAbove), p(61, ThirdBelow)], [64, 57]);
        // The same pitch written as D sharp takes the other way.
        assert_eq!(harmony_pitch(63, 0, 1, ThirdAbove), 67);
        // Whatever the note, key and interval, the move is the right size.
        for key in -7i8..=7 {
            for pitch in 48..72 {
                for (i, sizes) in [
                    (ThirdAbove, 2..=5),
                    (ThirdBelow, -5..=-2),
                    (SixthAbove, 7..=10),
                    (SixthBelow, -10..=-7),
                ] {
                    let moved = harmony_pitch(pitch, key, 0, i) - pitch;
                    assert!(sizes.contains(&moved), "{pitch} {key} {i:?}: {moved}");
                }
            }
        }
    }

    #[test]
    fn the_whole_track_keeps_its_rhythm_and_words() {
        let mut s = song(&[&[60, 62, 64, 67], &[65, 64, 62, 60]]);
        s.tracks[0].lyrics = "[Verse] one two three four five".into();
        s.tracks[0].bars[0].beats[0].chord = Some("C".into());
        let h = make(&s, 0, Interval::ThirdAbove, None, false);
        assert_eq!((h.notes, h.left_out), (8, 0));
        assert_eq!(h.track.name, "Voice harmony");
        assert_eq!(pitches(&h.track, 0), [64, 65, 67, 71].map(Some));
        assert_eq!(pitches(&h.track, 1), [69, 67, 65, 64].map(Some));
        assert_eq!(h.track.lyrics, s.tracks[0].lyrics);
        assert_eq!(h.track.bars[0].beats[0].chord, None);
        assert!(h.track.volume < s.tracks[0].volume);
    }

    #[test]
    fn a_stretch_is_harmonized_and_sings_its_own_words() {
        let mut s = song(&[&[60, 62, 64, 67], &[65, 64, 62, 60], &[60, 60, 60, 60]]);
        s.tracks[0].lyrics = "one two three four five six se-ven".into();
        // From the third beat of bar 1 up to the third beat of bar 2.
        let q = Dur::Quarter.ticks();
        let h = make(
            &s,
            0,
            Interval::ThirdAbove,
            Some(Span {
                from: (0, 2 * q),
                to: (1, 2 * q),
            }),
            false,
        );
        assert_eq!(pitches(&h.track, 0), [None, None, Some(67), Some(71)]);
        assert_eq!(pitches(&h.track, 1), [Some(69), Some(67), None, None]);
        assert!(h.track.bars[2].is_empty());
        assert_eq!(h.track.bars[0].ticks(), s.tracks[0].bars[0].ticks());
        let mut with = s.clone();
        with.tracks.push(h.track);
        let (lead, part) = (with.lyric_map(0), with.lyric_map(1));
        assert_eq!(part.len(), 4);
        assert!(part.iter().all(|(at, word)| lead[at] == *word), "{part:?}");
    }

    #[test]
    fn joined_syllables_split_back() {
        for text in ["Hel-lo my+friend  la", "one two", "a-   b"] {
            let syllables = split_lyrics(text);
            assert_eq!(
                split_lyrics(&join_syllables(&syllables)),
                syllables,
                "{text}"
            );
        }
        // A skipped first syllable becomes a blank one.
        let blank = split_lyrics(&join_syllables(&["".into(), "two".into()]));
        assert_eq!(blank, [" ", "two"]);
    }

    #[test]
    fn a_tie_holds_its_note_over_a_change_of_key() {
        let mut s = song(&[&[64, 64, 64, 64], &[64, 65, 67, 69]]);
        s.tracks[0].bars[1].beats[0].notes[0].tie = true;
        s.master[1].key = -2;
        let h = make(&s, 0, Interval::ThirdAbove, None, false);
        assert_eq!(pitches(&h.track, 1)[0], pitches(&h.track, 0)[3]);
        assert!(h.track.bars[1].beats[0].notes[0].tie);
        // Cut off from the note it held, a tie is an ordinary note.
        let part = make(
            &s,
            0,
            Interval::ThirdAbove,
            Some(Span {
                from: (1, 0),
                to: (2, 0),
            }),
            false,
        );
        assert!(!part.track.bars[1].beats[0].notes[0].tie);
    }

    #[test]
    fn a_repeat_sign_is_written_out_when_the_key_changes() {
        let mut s = song(&[&[60, 62, 64, 65], &[60]]);
        s.tracks[0].bars[1] = Bar {
            simile: Simile::One,
            ..Bar::empty()
        };
        assert_eq!(
            make(&s, 0, Interval::ThirdAbove, None, false).track.bars[1].simile,
            Simile::One
        );
        // A change of key that makes no difference to these notes leaves the sign.
        s.master[1].key = -1;
        assert_eq!(
            make(&s, 0, Interval::ThirdAbove, None, false).track.bars[1].simile,
            Simile::One
        );
        // G major's F sharp does.
        s.master[1].key = 1;
        let h = make(&s, 0, Interval::ThirdAbove, None, false);
        assert_eq!(h.track.bars[1].simile, Simile::None);
        assert_eq!(pitches(&h.track, 1), [64, 66, 67, 69].map(Some));
    }

    #[test]
    fn following_the_chords_moves_clashing_notes_onto_them() {
        // The example we gave: over C, a third above C D E G ends on C, not B.
        let mut s = song(&[&[60, 62, 64, 67]]);
        s.tracks[0].bars[0].beats[0].chord = Some("C".into());
        let plain = make(&s, 0, Interval::ThirdAbove, None, false);
        assert_eq!(pitches(&plain.track, 0), [64, 65, 67, 71].map(Some));
        let h = make(&s, 0, Interval::ThirdAbove, None, true);
        assert_eq!(pitches(&h.track, 0), [64, 65, 67, 72].map(Some));
        assert_eq!((h.moved, plain.moved), (1, 0));
        // Below: under C the A is not in the chord, so it goes to G.
        let below = make(&s, 0, Interval::ThirdBelow, None, true);
        assert_eq!(pitches(&below.track, 0)[0], Some(55));
        // An octave is an octave whatever the chord.
        assert_eq!(make(&s, 0, Interval::OctaveAbove, None, true).moved, 0);
    }

    #[test]
    fn chords_come_from_any_track_and_last_until_the_next() {
        // A third above B is D in the key; E major has no D, so the harmony goes up to E.
        let mut s = song(&[&[71, 71], &[71, 71], &[71, 71]]);
        let mut band = Track {
            bars: vec![Bar::empty(), Bar::empty(), Bar::empty()],
            ..Track::default()
        };
        band.bars[0].beats[0].chord = Some("E".into());
        band.bars[2].beats[0].chord = Some("N.C.".into());
        s.tracks.push(band);
        s.normalize();
        assert!(has_chords(&s));
        let h = make(&s, 0, Interval::ThirdAbove, None, true);
        // D is not in E major: up to E. The chord holds into the second bar, and
        // "N.C." ends it.
        assert_eq!(pitches(&h.track, 0), [76, 76].map(Some));
        assert_eq!(pitches(&h.track, 1), [76, 76].map(Some));
        assert_eq!(pitches(&h.track, 2), [74, 74].map(Some));
    }

    #[test]
    fn a_chord_on_a_capo_track_is_read_by_its_notes() {
        // With the capo on 2, a shape called C sounds D.
        let mut t = Track {
            capo: 2,
            ..Track::default()
        };
        t.bars = vec![Bar::new(vec![Beat {
            notes: vec![Note::new(4, 3), Note::new(3, 2), Note::new(2, 0)],
            chord: Some("C".into()),
            ..Beat::rest(Dur::Whole)
        }])];
        let mut s = song(&[&[69]]);
        s.tracks.push(t);
        s.normalize();
        assert_eq!(chords(&s, 0)[&(0, 0)], Some(vec![2, 6, 9]));
        // Without notes to go by, the name is taken as it is.
        s.tracks[1].bars[0].beats[0].notes.clear();
        assert_eq!(chords(&s, 0)[&(0, 0)], Some(vec![0, 4, 7]));
    }

    #[test]
    fn a_repeat_sign_is_written_out_when_the_chord_changes() {
        let mut s = song(&[&[60, 62, 64, 67], &[60]]);
        s.tracks[0].bars[1] = Bar {
            simile: Simile::One,
            ..Bar::empty()
        };
        s.tracks[0].bars[0].beats[0].chord = Some("C".into());
        assert_eq!(
            make(&s, 0, Interval::ThirdAbove, None, true).track.bars[1].simile,
            Simile::One
        );
        s.tracks[0].bars[1].beats[0].chord = Some("G".into());
        let h = make(&s, 0, Interval::ThirdAbove, None, true);
        assert_eq!(h.track.bars[1].simile, Simile::None);
        assert!(pitches(&h.track, 1) != pitches(&h.track, 0));
    }

    /// A second track of the same kind, with these notes in each bar.
    fn add_track(s: &mut Song, name: &str, bars: &[&[u8]]) {
        let mut t = song(bars).tracks.remove(0);
        t.name = name.into();
        s.tracks.push(t);
        s.normalize();
    }

    fn into(track: usize, voice: usize) -> Place {
        Place {
            from_voice: 0,
            track,
            voice,
        }
    }

    #[test]
    fn a_harmony_goes_into_a_second_voice_of_the_same_track() {
        let mut s = song(&[&[60, 62, 64, 67], &[65, 64, 62, 60]]);
        s.tracks[0].lyrics = "one two three four".into();
        let h = add(&s, 0, into(0, 1), Interval::ThirdAbove, None, false);
        assert_eq!((h.notes, h.replaced), (8, 0));
        assert_eq!(h.track.name, "Voice");
        // The melody and its words stay; voice 2 has the harmony.
        assert_eq!(h.track.bars[0].beats, s.tracks[0].bars[0].beats);
        assert_eq!(h.track.lyrics, s.tracks[0].lyrics);
        let second: Vec<u8> = h.track.bars[0]
            .voice(1)
            .iter()
            .map(|b| h.track.pitch(&b.notes[0]))
            .collect();
        assert_eq!(second, [64, 65, 67, 71]);
        // A voice can't be written over by its own harmony.
        assert!(add(&s, 0, into(0, 0), Interval::ThirdAbove, None, false).track == s.tracks[0]);
    }

    #[test]
    fn a_harmony_replaces_only_the_bars_and_beats_it_sings() {
        let mut s = song(&[&[60, 62, 64, 67], &[65, 64, 62, 60]]);
        add_track(&mut s, "Backing", &[&[48, 48, 48, 48], &[50, 50, 50, 50]]);
        s.tracks[1].bars[0].beats[2].chord = Some("C".into());
        // The third and fourth beats of the first bar.
        let q = Dur::Quarter.ticks();
        let span = Some(Span {
            from: (0, 2 * q),
            to: (0, 4 * q),
        });
        let h = add(&s, 0, into(1, 0), Interval::ThirdAbove, span, false);
        assert_eq!((h.notes, h.replaced), (2, 2));
        assert_eq!(pitches(&h.track, 0), [48, 48, 67, 71].map(Some));
        assert_eq!(h.track.bars[1], s.tracks[1].bars[1]);
        assert_eq!(h.track.bars[0].ticks(), s.tracks[1].bars[0].ticks());
        // The chord name stays where it was.
        assert_eq!(h.track.bars[0].beats[2].chord.as_deref(), Some("C"));
    }

    #[test]
    fn a_bar_with_nothing_to_harmonize_is_left_alone() {
        let mut s = song(&[&[60], &[60]]);
        s.tracks[0].bars[1] = Bar::empty();
        add_track(&mut s, "Other", &[&[48], &[50]]);
        let h = add(&s, 0, into(1, 0), Interval::ThirdAbove, None, false);
        assert_eq!(pitches(&h.track, 0), [Some(64)]);
        assert_eq!(pitches(&h.track, 1), [Some(50)]);
    }

    #[test]
    fn part_of_a_longer_note_is_filled_with_rests() {
        let mut s = song(&[&[60, 62, 64, 67]]);
        add_track(&mut s, "Pad", &[&[48]]);
        s.tracks[1].bars[0].beats[0].dur = Dur::Whole;
        let q = Dur::Quarter.ticks();
        let h = add(
            &s,
            0,
            into(1, 0),
            Interval::ThirdAbove,
            Some(Span {
                from: (0, q),
                to: (0, 2 * q),
            }),
            false,
        );
        let bar = &h.track.bars[0];
        assert_eq!(bar.ticks(), 4 * q);
        assert_eq!(pitches(&h.track, 0)[..2], [None, Some(65)]);
        assert!(bar.beats[2..].iter().all(|b| b.is_rest()));
        assert_eq!(h.replaced, 1);
    }

    #[test]
    fn a_repeat_of_a_changed_bar_is_written_out() {
        let mut s = song(&[&[60], &[60]]);
        s.tracks[0].bars[1] = Bar::empty();
        add_track(&mut s, "Other", &[&[48], &[48]]);
        s.tracks[1].bars[1] = Bar {
            simile: Simile::One,
            ..Bar::empty()
        };
        let h = add(&s, 0, into(1, 0), Interval::ThirdAbove, None, false);
        // The second bar still plays what it did before.
        assert_eq!(h.track.bars[1].simile, Simile::None);
        assert_eq!(pitches(&h.track, 1), [Some(48)]);
    }

    #[test]
    fn words_follow_the_notes_into_a_first_voice() {
        let mut s = song(&[&[60, 62], &[64, 65]]);
        s.tracks[0].lyrics = "la le li lo".into();
        add_track(&mut s, "Backing", &[&[48, 48], &[50, 50]]);
        s.tracks[1].lyrics = "oh ah ee oo".into();
        let q = Dur::Quarter.ticks();
        // Only the second bar's second beat.
        let h = add(
            &s,
            0,
            into(1, 0),
            Interval::ThirdAbove,
            Some(Span {
                from: (1, q),
                to: (1, 2 * q),
            }),
            false,
        );
        assert_eq!(split_lyrics(&h.track.lyrics), ["oh", "ah", "ee", "lo"]);
    }

    #[test]
    fn a_sung_line_goes_onto_strings_at_the_low_frets() {
        let mut s = song(&[&[60]]);
        s.tracks.push(Track::default());
        s.normalize();
        let h = add(&s, 0, into(1, 0), Interval::ThirdAbove, None, false);
        // E4 is the open top string.
        let n = &h.track.bars[0].beats[0].notes[0];
        assert_eq!((n.string, n.fret), (0, 0));
    }

    #[test]
    fn notes_off_the_instrument_are_left_out() {
        let mut s = Song::new_blank();
        let mut t = Track::default();
        let low = Beat {
            notes: vec![Note::new(5, 0)],
            ..Beat::rest(Dur::Whole)
        };
        let high = Beat {
            notes: vec![Note::new(0, 3)],
            ..Beat::rest(Dur::Whole)
        };
        t.bars = vec![Bar::new(vec![low]), Bar::new(vec![high])];
        s.master = vec![MasterBar::default(), MasterBar::default()];
        s.tracks = vec![t];
        s.normalize();
        let h = make(&s, 0, Interval::ThirdBelow, None, false);
        assert_eq!((h.notes, h.left_out), (1, 1));
        assert!(h.track.bars[0].beats[0].is_rest());
    }
}
