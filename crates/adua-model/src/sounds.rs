//! A track that changes instrument during a song: the further sounds it holds besides its
//! first, and the changes between them at the start of bars. Matched to files Guitar Pro 8
//! saved (`tests/fixtures/gp8/Sound change.gp`): a track lists its `<Sound>`s, and each
//! change is a `Sound` automation whose value names one as "path;name;role".

use crate::effects::Effect;
use crate::model::{Patch, Track};
use serde::{Deserialize, Serialize};

/// A sound of a track besides its first. `path`, `name` and `role` are Guitar Pro's, empty
/// for one chosen here until the song is saved.
#[derive(Clone, Serialize, Deserialize, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct TrackSound {
    /// The MIDI sound.
    pub patch: Patch,
    /// Guitar Pro's path to the sound.
    pub path: String,
    /// Guitar Pro's name for it.
    pub name: String,
    /// Guitar Pro's role for it.
    pub role: String,
    /// For a copy made here of another of the track's sounds, how the copy is told from it: Guitar
    /// Pro's "path;name;role" of the original, or empty for the track's first sound.
    pub copy_of: Option<String>,
    /// Its effect pedals, in order.
    pub effects: Vec<Effect>,
}

impl Track {
    /// The effect pedals of sound `k`, in order.
    pub fn sound_effects(&self, k: usize) -> &[Effect] {
        match k.checked_sub(1) {
            None => &self.effects,
            Some(i) => self.sounds.get(i).map_or(&[], |s| &s.effects),
        }
    }

    /// How many sounds the track has.
    pub fn sound_count(&self) -> usize {
        1 + self.sounds.len()
    }

    /// Sound `k`: 0 is the track's first, 1 onwards the further ones.
    pub fn sound_patch(&self, k: usize) -> Patch {
        k.checked_sub(1)
            .and_then(|i| self.sounds.get(i))
            .map_or_else(|| self.patch(), |s| s.patch.clone())
    }

    /// The beats the sound changes are on: the first voice's, which while another voice is swapped in
    /// (as when it is played) is the one swapped out.
    fn sound_beats(&self, bar: usize) -> &[crate::model::Beat] {
        let Some(b) = self.bars.get(bar) else {
            return &[];
        };
        match self.swapped.checked_sub(1).and_then(|i| b.voices.get(i)) {
            Some(v) => v,
            None => &b.beats,
        }
    }

    /// The name of sound `k` as the track shows it: a drum track's kit by its own name, any other
    /// sound by its General MIDI instrument.
    pub fn sound_name(&self, k: usize) -> String {
        let own = if k == 0 {
            self.patch().label
        } else {
            k.checked_sub(1)
                .and_then(|i| self.sounds.get(i))
                .map(|s| {
                    if s.name.trim().is_empty() {
                        s.patch.label.clone()
                    } else {
                        s.name.clone()
                    }
                })
                .unwrap_or_default()
        };
        if self.kind() == crate::model::InstrumentType::Drums {
            return if own.trim().is_empty() {
                "Drum Kit".to_string()
            } else {
                own
            };
        }
        crate::gm::name(self.sound_patch(k).program).to_string()
    }

    /// A change that names a sound the track has. (A bar pasted from another track may name
    /// one it doesn't.)
    fn change_at(&self, bar: usize) -> Option<usize> {
        self.bars
            .get(bar)
            .and_then(|b| b.sound)
            .map(usize::from)
            .filter(|&k| k < self.sound_count())
    }

    /// The sound a track changes to part-way through bar `bar`, on or inside its beat `beat`. (On
    /// the first beat itself it is the bar's own change, so only one inside that beat counts.)
    fn change_on_beat(&self, bar: usize, beat: usize) -> Option<usize> {
        let x = self.sound_beats(bar).get(beat)?;
        if beat == 0 && x.fx.sound_offset == 0 {
            return None;
        }
        let k = x.fx.sound.map(usize::from)?;
        (k < self.sound_count()).then_some(k)
    }

    /// The ticks from the start of bar `bar` to the change on its beat `beat`: where the beat begins,
    /// and the part of it before the change when that falls between this voice's beats.
    fn change_tick(&self, bar: usize, beat: usize) -> u32 {
        let inside = self.sound_beats(bar).get(beat).map_or(0, |x| {
            u32::from(x.fx.sound_offset).min(x.ticks().saturating_sub(1))
        });
        self.beat_start(bar, beat) + inside
    }

    /// The changes inside bar `bar` (not at its start), as (ticks from its start, sound), in order.
    pub fn changes_in_bar(&self, bar: usize) -> Vec<(u32, usize)> {
        let beats = self.sound_beats(bar).len();
        (0..beats)
            .filter_map(|j| {
                self.change_on_beat(bar, j)
                    .map(|k| (self.change_tick(bar, j), k))
            })
            .collect()
    }

    /// The sound that plays `tick` ticks into bar `bar`: that of the last change at or before it,
    /// or the one the bar begins with.
    pub fn sound_at_tick(&self, bar: usize, tick: u32) -> usize {
        self.changes_in_bar(bar)
            .into_iter()
            .rev()
            .find(|&(at, _)| at <= tick)
            .map_or_else(|| self.sound_at(bar), |(_, k)| k)
    }

    /// The last sound bar `bar` changes to, whether at its start or inside it.
    fn last_change_in(&self, bar: usize) -> Option<usize> {
        let beats = self.sound_beats(bar).len();
        (0..beats)
            .rev()
            .find_map(|j| self.change_on_beat(bar, j))
            .or_else(|| self.change_at(bar))
    }

    /// The sound the song starts with. A change on the first bar takes the place of the
    /// starting choice, as when bars before it are deleted.
    pub fn first_sound(&self) -> usize {
        self.change_at(0).unwrap_or_else(|| {
            Some(self.start_sound as usize)
                .filter(|&k| k < self.sound_count())
                .unwrap_or(0)
        })
    }

    /// The sound bar `bar` begins with: that of the last change before it, or on its first beat.
    pub fn sound_at(&self, bar: usize) -> usize {
        let last = bar.min(self.bars.len().saturating_sub(1));
        self.change_at(last)
            .filter(|_| last > 0)
            .or_else(|| (0..last).rev().find_map(|b| self.last_change_in(b)))
            .unwrap_or_else(|| self.first_sound())
    }

    /// The sound beat `beat` of bar `bar` begins with. A change inside an earlier beat counts, one
    /// inside this beat itself does not yet.
    pub fn sound_in(&self, bar: usize, beat: usize) -> usize {
        let beats = self.sound_beats(bar).len();
        // Past its last beat is the end of the bar, which counts every change in it.
        let at = if beat >= beats {
            u32::MAX
        } else {
            self.beat_start(bar, beat)
        };
        self.sound_at_tick(bar, at)
    }

    /// The ticks from the start of bar `bar` to where its beat `beat` begins.
    pub fn beat_start(&self, bar: usize, beat: usize) -> u32 {
        self.sound_beats(bar)
            .iter()
            .take(beat)
            .map(|x| x.ticks())
            .sum()
    }

    /// Whether any bar is played with another sound than the track's first.
    pub fn switches(&self) -> bool {
        !self.sounds.is_empty()
            && (self.first_sound() != 0
                || (1..self.bars.len()).any(|b| self.change_at(b).is_some())
                || (0..self.bars.len()).any(|b| {
                    (0..self.sound_beats(b).len()).any(|j| self.change_on_beat(b, j).is_some())
                }))
    }

    /// Every change after the start, as (bar, beat, sound), in song order. Beat 0 is the bar's own.
    pub fn changes(&self) -> Vec<(usize, usize, usize)> {
        let mut all = Vec::new();
        for (i, b) in self.bars.iter().enumerate() {
            for j in 0..b.beats.len().max(1) {
                // The first beat lists the bar's own change, or else one inside that beat.
                let k = if j == 0 {
                    self.change_at(i).or_else(|| self.change_on_beat(i, 0))
                } else {
                    self.change_on_beat(i, j)
                };
                if let Some(k) = k.filter(|_| (i, j) != (0, 0)) {
                    all.push((i, j, k));
                }
            }
        }
        all
    }

    /// Every change after the start as (bar, ticks into the bar, sound), in song order: those at a
    /// bar's start, then those inside it. (The song's very start is the starting sound.)
    pub fn change_list(&self) -> Vec<(usize, u32, usize)> {
        let mut all = Vec::new();
        for i in 0..self.bars.len() {
            if i > 0
                && let Some(k) = self.change_at(i)
            {
                all.push((i, 0, k));
            }
            all.extend(
                self.changes_in_bar(i)
                    .into_iter()
                    .map(|(tick, k)| (i, tick, k)),
            );
        }
        all
    }

    /// The ticks in bar `bar`.
    pub fn bar_ticks(&self, bar: usize) -> u32 {
        self.sound_beats(bar).iter().map(|x| x.ticks()).sum()
    }

    /// Replaces every change with `list` (bar, ticks into it, sound) and the starting sound.
    pub fn set_changes(&mut self, start: usize, list: &[(usize, u32, usize)]) {
        for b in &mut self.bars {
            b.sound = None;
            for x in &mut b.beats {
                (x.fx.sound, x.fx.sound_offset) = (None, 0);
            }
        }
        self.set_start_sound(start);
        for &(bar, tick, k) in list {
            if bar > 0 || tick > 0 {
                self.put_at_tick(bar, tick, crate::num::fit::<u8>(k));
            }
        }
    }

    /// Sets or takes away the change at a beat. Does nothing at the song's very start (that is
    /// the starting sound) or where there is no such beat.
    pub fn set_change(&mut self, bar: usize, beat: usize, k: Option<usize>) {
        if (bar, beat) == (0, 0) {
            return;
        }
        let k = k.map(crate::num::fit::<u8>);
        let Some(b) = self.bars.get_mut(bar) else {
            return;
        };
        if beat == 0 {
            b.sound = k;
            // One inside the first beat goes too: this is the change at the first beat.
            if let Some(x) = b.beats.first_mut().filter(|x| x.fx.sound_offset > 0) {
                (x.fx.sound, x.fx.sound_offset) = (None, 0);
            }
        } else if let Some(x) = b.beats.get_mut(beat) {
            // Set here, it is on the beat.
            (x.fx.sound, x.fx.sound_offset) = (k, 0);
        }
    }

    /// Sets the sound from the start of the song.
    pub fn set_start_sound(&mut self, k: usize) {
        self.start_sound = u8::try_from(k.min(self.sound_count() - 1)).unwrap_or(u8::MAX);
        if let Some(first) = self.bars.first_mut() {
            first.sound = None;
        }
    }

    /// Adds a copy of sound `k` as a further sound and returns its number. As Guitar Pro 8 does, the
    /// copy has the original's name with (1) after it, or (2) and so on if that is taken, and is
    /// otherwise the same sound.
    pub fn copy_sound(&mut self, k: usize) -> usize {
        let original = k.checked_sub(1).and_then(|i| self.sounds.get(i)).cloned();
        let base = match &original {
            Some(s) if !s.name.trim().is_empty() => s.name.clone(),
            _ => self.sound_name(k),
        };
        // The copy of a copy is a copy of the first.
        let base = base
            .rsplit_once('(')
            .filter(|(_, n)| n.trim_end_matches(')').parse::<u32>().is_ok() && n.ends_with(')'))
            .map_or(base.clone(), |(b, _)| b.to_string());
        let mut n = 1;
        while self.sounds.iter().any(|s| s.name == format!("{base}({n})")) {
            n += 1;
        }
        let (path, role, source) = match original {
            Some(s) => (
                s.path.clone(),
                s.role.clone(),
                Some(if s.path.is_empty() {
                    s.name
                } else {
                    format!("{};{};{}", s.path, s.name, s.role)
                }),
            ),
            None => (String::new(), String::new(), Some(String::new())),
        };
        self.sounds.push(TrackSound {
            patch: self.sound_patch(k),
            path,
            name: format!("{base}({n})"),
            role,
            copy_of: source,
            effects: self.sound_effects(k).to_vec(),
        });
        self.sounds.len()
    }

    /// The kit a drum track plays in sound `k`: the one its name stands for.
    pub fn kit_of(&self, k: usize) -> crate::drums::DrumKit {
        crate::drums::DrumKit::of_name(&self.sound_name(k))
    }

    /// Adds `kit` to a drum track as a further sound and returns its number. It is made as Guitar
    /// Pro 8 makes a copy of the track's first sound, then named for the kit ("Jazz", or "Jazz(1)"
    /// and so on if the track has one), which is how a file of its own names Jazz and Metal.
    pub fn add_kit(&mut self, kit: crate::drums::DrumKit) -> usize {
        let k = self.copy_sound(0);
        let name = kit.name();
        let mut n = 0;
        let mut chosen = name.to_string();
        while self.sounds.iter().any(|s| s.name == chosen) {
            n += 1;
            chosen = format!("{name}({n})");
        }
        // Guitar Pro 8 shows a kit by its label, which is the kit's name (a copy "Jazz(1)" keeps "Jazz").
        self.sounds[k - 1].patch.label = name.to_string();
        self.sounds[k - 1].name = chosen;
        k
    }

    /// Adds a further sound and returns its number.
    pub fn add_sound(&mut self, program: u8) -> usize {
        self.sounds.push(TrackSound {
            patch: Patch {
                program,
                ..Patch::default()
            },
            ..TrackSound::default()
        });
        self.sounds.len()
    }

    /// Takes away further sound `k` (1 onwards) with the changes to it.
    pub fn remove_sound(&mut self, k: usize) {
        if k == 0 || k >= self.sound_count() {
            return;
        }
        self.sounds.remove(k - 1);
        // The sounds after it move up a place.
        let after = |s: u8| if s as usize > k { s - 1 } else { s };
        self.start_sound = if self.start_sound as usize == k {
            0
        } else {
            after(self.start_sound)
        };
        for b in &mut self.bars {
            b.sound = b.sound.filter(|&s| s as usize != k).map(after);
            for beat in &mut b.beats {
                beat.fx.sound = beat.fx.sound.filter(|&s| s as usize != k).map(after);
            }
        }
    }

    /// The track as it sounds in bar `bar`, for playing a single note there.
    pub fn as_heard_at(&self, bar: usize) -> std::borrow::Cow<'_, Track> {
        let k = self.sound_at(bar);
        if k == 0 {
            return std::borrow::Cow::Borrowed(self);
        }
        let mut t = self.clone();
        t.patch = Some(self.sound_patch(k));
        // A drum track's other sounds are other kits, which its first sound's label names.
        if self.kind() == crate::model::InstrumentType::Drums {
            t.patch = Some(Patch {
                label: self.sound_name(k),
                ..self.sound_patch(k)
            });
        }
        std::borrow::Cow::Owned(t)
    }
}

/// Puts the changes read from a file on the track.
pub fn place(track: &mut Track, changes: &[(usize, u8)]) {
    for &(bar, k) in changes {
        if bar == 0 {
            track.start_sound = k;
        } else if let Some(b) = track.bars.get_mut(bar) {
            b.sound = Some(k);
        }
    }
}

/// Puts the changes within bars read from a file on the track, each as (bar, quarter notes from
/// the bar's start, sound): on the beat that begins there, or the one it falls inside (with how far
/// into it). A change at the first beat's start is the bar's own, placed from its start.
pub fn place_inside(track: &mut Track, changes: &[(usize, f64, u8)]) {
    for &(bar, quarters, k) in changes {
        track.put_at_tick(
            bar,
            crate::num::whole::<u32>((quarters * f64::from(crate::model::QUARTER)).round()),
            k,
        );
    }
}

impl Track {
    /// Puts a change to sound `k` `want` ticks into bar `bar`: at the bar's start it is the bar's
    /// own, else on the beat that begins there or the one it falls inside (with how far into it).
    fn put_at_tick(&mut self, bar: usize, want: u32, k: u8) {
        let Some(b) = self.bars.get_mut(bar) else {
            return;
        };
        if want == 0 {
            b.sound = Some(k);
            return;
        }
        let mut start = 0;
        for x in &mut b.beats {
            let end = start + x.ticks();
            if want < end {
                x.fx.sound = Some(k);
                x.fx.sound_offset = crate::num::fit::<u16>(want - start);
                return;
            }
            start = end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Song;
    use crate::num;

    /// The demo song with a trombone on its guitar from bar 5 to bar 8.
    fn changing() -> Song {
        let mut song = Song::demo();
        let t = &mut song.tracks[0];
        let trombone = t.add_sound(57);
        t.bars[4].sound = Some(num::fit::<u8>(trombone));
        t.bars[8].sound = Some(0);
        song
    }

    fn heard(t: &Track) -> Vec<usize> {
        (0..t.bars.len()).map(|b| t.sound_at(b)).collect()
    }

    #[test]
    fn a_change_lasts_until_the_next() {
        let mut song = changing();
        let t = &mut song.tracks[0];
        assert_eq!(heard(t), [0, 0, 0, 0, 1, 1, 1, 1, 0, 0, 0, 0]);
        assert!(t.switches() && !Song::demo().tracks[0].switches());
        t.set_start_sound(1);
        assert_eq!(heard(t)[..5], [1; 5]);
        // A change that comes to the first bar sets how the song begins.
        t.bars.drain(..8);
        assert_eq!((t.first_sound(), heard(t)), (0, vec![0; 4]));
    }

    #[test]
    fn removing_a_sound_removes_its_changes() {
        let mut song = changing();
        let t = &mut song.tracks[0];
        let organ = num::fit::<u8>(t.add_sound(19));
        t.bars[10].sound = Some(organ);
        t.remove_sound(1);
        assert_eq!(t.sound_count(), 2);
        assert_eq!(heard(t)[3..], [0, 0, 0, 0, 0, 0, 0, 1, 1]);
        assert_eq!(t.sound_patch(1).program, 19);
        t.remove_sound(0);
        assert_eq!(t.sound_count(), 2, "the first sound stays");
        // A change naming a sound the track doesn't have counts for nothing.
        t.bars[2].sound = Some(7);
        assert_eq!(t.sound_at(2), 0);
    }

    #[test]
    fn changes_inside_bars_are_listed_and_set() {
        let mut song = changing();
        let t = &mut song.tracks[0];
        assert_eq!(t.changes(), [(4, 0, 1), (8, 0, 0)]);
        t.set_change(2, 1, Some(1));
        t.set_change(0, 0, Some(1));
        assert_eq!(t.changes(), [(2, 1, 1), (4, 0, 1), (8, 0, 0)]);
        assert_eq!(
            (t.sound_in(2, 0), t.sound_in(2, 1), t.sound_at(3)),
            (0, 1, 1)
        );
        t.set_change(2, 1, None);
        assert_eq!(t.changes().len(), 2);
    }

    /// A track with a trombone, four quarter notes in its first bar and a bar after it.
    fn four_quarters() -> (Track, usize) {
        use crate::model::{Beat, Dur, Note};
        let mut t = Track::default();
        let trombone = t.add_sound(57);
        let beats = (0..4)
            .map(|_| Beat {
                notes: vec![Note::new(0, 3)],
                ..Beat::rest(Dur::Quarter)
            })
            .collect();
        t.bars = vec![crate::model::Bar::new(beats), crate::model::Bar::empty()];
        (t, trombone)
    }

    #[test]
    fn a_change_between_beats_is_kept_where_it_falls() {
        let q = crate::model::QUARTER;
        let (mut t, trombone) = four_quarters();
        let k = num::fit::<u8>(trombone);
        // Half a quarter note after the second beat begins: inside that beat, not moved to the next.
        place_inside(&mut t, &[(0, 1.5, k)]);
        let fx = &t.bars[0].beats[1].fx;
        assert_eq!((fx.sound, u32::from(fx.sound_offset)), (Some(k), q / 2));
        assert_eq!(t.changes_in_bar(0), [(q + q / 2, trombone)]);
        // It sounds from where it falls: not at the start of its beat, but from the next beat on.
        assert_eq!(
            (
                t.sound_at_tick(0, q + q / 2 - 1),
                t.sound_at_tick(0, q + q / 2)
            ),
            (0, trombone)
        );
        assert_eq!(
            (t.sound_in(0, 1), t.sound_in(0, 2), t.sound_at(1)),
            (0, trombone, trombone)
        );
        assert!(t.switches());
        // One on a beat has no offset.
        let (mut t, trombone) = four_quarters();
        let k = num::fit::<u8>(trombone);
        place_inside(&mut t, &[(0, 2.0, k)]);
        assert_eq!(
            (
                t.bars[0].beats[2].fx.sound,
                t.bars[0].beats[2].fx.sound_offset
            ),
            (Some(k), 0)
        );
        // One inside the first beat is kept there, apart from the bar's own change.
        place_inside(&mut t, &[(0, 0.5, k)]);
        assert_eq!(t.changes_in_bar(0), [(q / 2, trombone), (2 * q, trombone)]);
        assert_eq!(
            (t.sound_at_tick(0, q / 2 - 1), t.sound_at_tick(0, q / 2)),
            (0, trombone)
        );
        // The window lists one inside a later bar's first beat as at that beat, and setting that beat clears it.
        place_inside(&mut t, &[(1, 0.5, k)]);
        assert_eq!(t.changes(), [(0, 2, trombone), (1, 0, trombone)]);
        t.set_change(1, 0, None);
        assert_eq!(t.changes(), [(0, 2, trombone)]);

        // A change set by hand is on its beat.
        let (mut t, trombone) = four_quarters();
        place_inside(&mut t, &[(0, 1.5, num::fit::<u8>(trombone))]);
        t.set_change(0, 1, Some(trombone));
        assert_eq!(t.bars[0].beats[1].fx.sound_offset, 0);
        assert_eq!(t.changes_in_bar(0), [(q, trombone)]);
    }

    #[test]
    fn the_changes_are_listed_and_set_by_ticks() {
        let q = crate::model::QUARTER;
        let (mut t, trombone) = four_quarters();
        // A change at the start of the second bar, one a beat and a half into the first, and one
        // inside the first beat of the second.
        t.set_changes(
            0,
            &[(1, 0, trombone), (0, q + q / 2, trombone), (1, q / 2, 0)],
        );
        assert_eq!(
            t.change_list(),
            [(0, q + q / 2, trombone), (1, 0, trombone), (1, q / 2, 0)]
        );
        assert_eq!(t.sound_at_tick(0, q + q / 2), trombone);
        assert_eq!(t.sound_at_tick(1, q / 2), 0);
        // Setting a list replaces what was there, and the starting sound.
        t.set_changes(trombone, &[(0, 2 * q, 0)]);
        assert_eq!(
            (t.first_sound(), t.change_list()),
            (trombone, vec![(0, 2 * q, 0)])
        );
        assert_eq!(t.bar_ticks(0), 4 * q);
    }

    #[test]
    fn a_drum_tracks_sounds_are_kits_told_by_their_names() {
        use crate::drums::DrumKit;
        use crate::model::Instrument;
        assert_eq!(DrumKit::of_name("Jazz"), DrumKit::Jazz);
        assert_eq!(DrumKit::of_name(" metal "), DrumKit::Metal);
        assert_eq!(DrumKit::of_name("Jazz(1)"), DrumKit::Jazz);
        assert_eq!(DrumKit::of_name("Metal(12)"), DrumKit::Metal);
        // Anything else (Guitar Pro 8's library kits, an empty name) is the standard kit.
        for other in [
            "",
            "Drumkit",
            "Drum Kit",
            "Kit Samba",
            "Jazz()",
            "Jazz(x)",
            "Jazzy",
        ] {
            assert_eq!(DrumKit::of_name(other), DrumKit::Standard, "{other:?}");
        }
        let mut t = Track::of_instrument(Instrument::Drums, "Drums");
        t.bars = (0..2).map(|_| crate::model::Bar::empty()).collect();
        assert_eq!(t.kit_of(0), DrumKit::Standard);
        let jazz = t.add_kit(DrumKit::Jazz);
        let metal = t.add_kit(DrumKit::Metal);
        let again = t.add_kit(DrumKit::Jazz);
        assert_eq!(
            [t.sound_name(jazz), t.sound_name(metal), t.sound_name(again)],
            ["Jazz", "Metal", "Jazz(1)"]
        );
        assert_eq!(
            [t.kit_of(jazz), t.kit_of(metal), t.kit_of(again)],
            [DrumKit::Jazz, DrumKit::Metal, DrumKit::Jazz]
        );
        // Heard in a bar that changes to Metal, a single note is on that kit.
        t.bars[1].sound = Some(num::fit::<u8>(metal));
        assert_eq!(t.as_heard_at(0).kit_of(0), DrumKit::Standard);
        assert_eq!(t.as_heard_at(1).kit_of(0), DrumKit::Metal);
    }
}
