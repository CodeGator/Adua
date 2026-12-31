//! The editing cursor in the standard-notation staff (as opposed to the tab).
//! In the notation the cursor sits on a line or space; in the tab on a string.

use super::App;
use crate::model::*;
use crate::num;
use crate::score;

impl App {
    fn key_here(&self) -> i8 {
        self.doc.song.master[self.doc.cursor.bar].key
    }

    /// Staff position of a note of the current beat.
    pub(super) fn staff_pos_of(&self, n: &Note) -> i32 {
        score::note_staff_pos(
            self.tr(),
            self.tr().clef_at(self.doc.cursor.bar),
            self.cur_beat(),
            self.key_here(),
            n,
            self.doc.song.style.capo_affects_std,
        )
    }

    /// The note of the current beat sitting on the notation cursor's line or space.
    pub(super) fn note_at_std(&self) -> Option<Note> {
        let pos = self.doc.cursor.std?;
        self.cur_beat()
            .notes
            .iter()
            .find(|n| self.staff_pos_of(n) == pos)
            .cloned()
    }

    /// Keeps the cursor in a staff that is shown, and the string in step with the note under it.
    pub(super) fn fix_cursor_mode(&mut self) {
        if self.numbers_only() {
            // The cursor is on the beat's number: the note on the lowest string.
            self.doc.cursor.std = None;
            if let Some(n) = self.cur_beat().notes.iter().max_by_key(|n| n.string) {
                self.doc.cursor.string = n.string as usize;
            }
            return;
        }
        let (std, tab) = score::staves(self.tr(), self.notation);
        if !std {
            self.doc.cursor.std = None;
        } else if !tab && self.doc.cursor.std.is_none() {
            self.enter_std();
        }
        if let Some(n) = self.note_at_std() {
            self.doc.cursor.string = n.string as usize;
        }
    }

    /// Moves the cursor into the notation staff, onto the note of the current string if there is one.
    pub(super) fn enter_std(&mut self) {
        let pos = self
            .cur_beat()
            .note_on(num::fit::<u8>(self.doc.cursor.string))
            .cloned()
            .map(|n| self.staff_pos_of(&n))
            .unwrap_or(4);
        self.doc.cursor.std = Some(pos);
    }

    /// Up/down in the notation: one line or space at a time.
    pub(super) fn std_step(&mut self, dir: i32) {
        if let Some(p) = self.doc.cursor.std {
            let drums = self.tr().clef() == Clef::Percussion;
            let (low, high) = if drums { (-32, 34) } else { (-20, 22) };
            self.doc.cursor.std = Some((p + dir).clamp(low, high));
            self.last_digit = None;
        }
    }

    /// Tab key: notation and tab of a track, then the next track.
    pub(super) fn tab_key(&mut self, dir: i32) {
        let (std, tab) = score::staves(self.tr(), self.notation);
        let both = std && tab;
        match (self.doc.cursor.std.is_some(), dir > 0, both) {
            (true, true, true) => self.doc.cursor.std = None,
            (false, false, true) => self.enter_std(),
            (true, false, true) => {
                self.next_staff(-1);
                self.doc.cursor.std = None;
            }
            _ => {
                let in_std = self.doc.cursor.std.is_some();
                self.next_staff(dir);
                if in_std || (both && dir > 0) {
                    self.enter_std();
                }
            }
        }
    }

    /// Why the current track's clef can't be changed, if it can't.
    pub(super) fn clef_refusal(&self) -> Option<&'static str> {
        if self.tr().clef() == Clef::Percussion {
            Some("A drum track keeps its own clef.")
        } else if self.tr().grand() {
            Some("A track with two staves keeps its clefs.")
        } else {
            None
        }
    }

    /// Sets the clef from the current bar to the next change. With `transpose` the notes keep
    /// their pitch; without it they keep their places on the staff and take the pitch the new
    /// clef gives those places.
    pub(super) fn change_clef(&mut self, clef: BarClef, transpose: bool) {
        if let Some(why) = self.clef_refusal() {
            self.refuse(why);
            return;
        }
        let mut after = self.tr().clone();
        after.set_clef(self.doc.cursor.bar, clef);
        if after
            .bars
            .iter()
            .zip(&self.tr().bars)
            .all(|(a, b)| a.clef == b.clef)
        {
            return;
        }
        let mut stuck = 0;
        if !transpose {
            let before = self.tr();
            let capo_std = self.doc.song.style.capo_affects_std;
            for bi in self.doc.cursor.bar..after.bars.len() {
                let (old, new) = (before.clef_at(bi), after.clef_at(bi));
                if old == new {
                    continue;
                }
                let key = self.doc.song.master[bi].key;
                for v in 0..STORED_VOICES {
                    if v > 0 && !after.bars[bi].voice_used(v) {
                        continue;
                    }
                    for (j, beat) in before.bars[bi].voice(v).iter().enumerate() {
                        let mut notes = beat.notes.clone();
                        for k in 0..notes.len() {
                            let n = &beat.notes[k];
                            // The note's line or space, and its sharp or flat against the key.
                            let place = score::note_staff_pos(before, old, beat, key, n, capo_std);
                            let letter = (place + old.bottom()).rem_euclid(7);
                            let sign = score::written_alter(before, old, beat, key, n).unwrap_or(0)
                                - score::key_alter(written_key(key, old.shift()), letter);
                            let capo = if capo_std {
                                0
                            } else {
                                before.capo_at(n.string as usize) as i32
                            };
                            let pitch = score::staff_pos_pitch(new, key, beat.ottava, place)
                                + sign as i32
                                + capo;
                            // On its own string if it can be, otherwise the free one with the
                            // lowest fret.
                            let fret = |s: usize| {
                                pitch - before.tuning[s] as i32 - before.capo_at(s) as i32
                            };
                            let fits = |s: usize| (0..=before.frets as i32).contains(&fret(s));
                            let free = |s: usize| {
                                notes
                                    .iter()
                                    .enumerate()
                                    .all(|(i, o)| i == k || o.string as usize != s)
                            };
                            let string = Some(n.string as usize)
                                .filter(|&s| fits(s) && free(s))
                                .or_else(|| {
                                    (0..before.strings())
                                        .filter(|&s| fits(s) && free(s))
                                        .min_by_key(|&s| fret(s))
                                });
                            match string {
                                Some(s) => {
                                    notes[k].string = num::fit::<u8>(s);
                                    notes[k].fret = num::fit::<u8>(fret(s));
                                    notes[k].spell = 0;
                                }
                                None => stuck += 1,
                            }
                        }
                        after.bars[bi].voice_mut(v)[j].notes = notes;
                    }
                }
            }
        }
        self.snapshot();
        self.doc.song.tracks[self.doc.cursor.track] = after;
        self.doc.song.normalize();
        self.clamp_cursor();
        self.doc.cursor.std = None;
        if stuck > 0 {
            self.refuse(format!(
                "{stuck} note(s) couldn't be played in the new clef and were left as they were."
            ));
        }
    }

    /// Whether the current track shows numbered notation alone.
    pub(super) fn numbers_only(&self) -> bool {
        score::has_numbered(self.tr()) && score::staves(self.tr(), self.notation) == (false, false)
    }

    /// A digit in numbered notation shown alone, as Guitar Pro 8 takes it: 1 to 7 is that note
    /// of the key, in place of whatever the beat held, on the string with the lowest fret. It
    /// keeps the octave of the note it replaces (on a rest, of the note before); where that
    /// can't be played, the octave written without dots (for a guitar, from the G on the
    /// second line of its staff up). 0 makes a rest.
    pub(super) fn num_digit(&mut self, d: u8) {
        if self.doc.cursor.voice != 0 {
            // Another voice's notes wouldn't show.
            self.refuse("Numbered notation shows voice 1 only.".to_string());
            return;
        }
        if d > 7 {
            self.refuse("Numbered notation uses 1 to 7, and 0 for a rest.".to_string());
            return;
        }
        if d == 0 {
            if !self.cur_beat().is_rest() {
                self.edit(|s, t, b, j, _| s.tracks[t].bars[b].beats[j].notes.clear());
            }
            return;
        }
        let track = self.tr();
        // The number a beat shows, with the note it stands for.
        let shown = |beat: &Beat| beat.notes.iter().max_by_key(|n| n.string).cloned();
        let old = shown(self.cur_beat());
        let before = || {
            (0..=self.doc.cursor.bar).rev().find_map(|bi| {
                let beats = track.bars[bi].voice(self.doc.cursor.voice);
                let end = if bi == self.doc.cursor.bar {
                    self.doc.cursor.beat.min(beats.len())
                } else {
                    beats.len()
                };
                beats[..end]
                    .iter()
                    .rev()
                    .find_map(|b| shown(b).map(|n| (n, bi)))
            })
        };
        // Numbers and their octaves are of the written note, in the written key.
        let shift = track.written_shift();
        let octave_of = |n: &Note, bi: usize| {
            score::jianpu_degree(
                track.pitch(n) as i32 + shift,
                n.spell,
                written_key(self.doc.song.master[bi].key, shift),
            )
            .2
        };
        let kept = match &old {
            Some(n) => Some(octave_of(n, self.doc.cursor.bar)),
            None => before().map(|(n, bi)| octave_of(&n, bi)),
        };
        // Then the octave written without dots, then the octaves further from it.
        let key = written_key(self.key_here(), shift);
        let found = kept
            .into_iter()
            .chain([0, -1, 1, -2, 2, -3, 3, -4, 4])
            .find_map(|octave| {
                let pitch = score::jianpu_pitch(d, key, octave) - shift;
                (0..track.strings())
                    .map(|s| (s, pitch - track.tuning[s] as i32 - track.capo_at(s) as i32))
                    .filter(|&(_, fret)| (0..=track.frets as i32).contains(&fret))
                    .min_by_key(|&(_, fret)| fret)
            });
        let Some((string, fret)) = found else {
            self.refuse("That note can't be played on this instrument.".to_string());
            return;
        };
        let mut note = old.unwrap_or_else(|| Note::new(0, 0));
        note.string = num::fit::<u8>(string);
        note.fret = num::fit::<u8>(fret);
        note.tie = false;
        note.spell = 0;
        self.edit(move |s, t, b, j, _| s.tracks[t].bars[b].beats[j].notes = vec![note]);
        self.doc.cursor.string = string;
    }

    /// A digit in the notation: put the note at the cursor's pitch on string 1-9 (0 = best string).
    pub(super) fn std_digit(&mut self, d: u8) {
        let Some(pos) = self.doc.cursor.std else {
            return;
        };
        let track = self.tr().clone();
        // On drums, keys 1 to 9 choose among the sounds written on the line.
        if track.clef() == Clef::Percussion && d > 0 {
            self.drum_digit(pos, d);
            return;
        }
        // Without strings, any digit just puts the note in.
        let d = if track.has_strings() { d } else { 0 };
        let existing = self.note_at_std();
        let pitch = existing
            .as_ref()
            .map(|n| track.pitch(n) as i32)
            .unwrap_or_else(|| {
                score::staff_pos_pitch(
                    track.clef_at(self.doc.cursor.bar),
                    self.key_here(),
                    self.cur_beat().ottava,
                    pos,
                )
            });
        let fret_on = |s: usize| pitch - track.tuning[s] as i32 - track.capo_at(s) as i32;
        let fits = |s: usize| (0..=track.frets as i32).contains(&fret_on(s));
        let free = |s: usize| {
            self.cur_beat()
                .note_on(num::fit::<u8>(s))
                .map(|n| Some(n.string) == existing.as_ref().map(|e| e.string))
                .unwrap_or(true)
        };
        let string = if d == 0 {
            match (0..track.strings())
                .filter(|&s| fits(s) && free(s))
                .min_by_key(|&s| fret_on(s))
            {
                Some(s) => s,
                None => {
                    self.refuse(format!(
                        "{} can't be played on this instrument.",
                        note_name_oct(pitch.clamp(0, 127) as u8)
                    ));
                    return;
                }
            }
        } else {
            let s = d as usize - 1;
            if s >= track.strings() {
                self.refuse(format!("This track has {} strings.", track.strings()));
                return;
            }
            if !fits(s) {
                self.refuse(format!(
                    "{} can't be played on string {}.",
                    note_name_oct(pitch.clamp(0, 127) as u8),
                    s + 1
                ));
                return;
            }
            s
        };
        // Moving an existing note to another string: one undo step for both changes.
        let moved = match &existing {
            Some(e) if e.string as usize != string => {
                let es = e.string;
                self.edit(move |so, t, b, j, _| {
                    so.tracks[t].bars[b].beats[j]
                        .notes
                        .retain(|n| n.string != es)
                });
                true
            }
            _ => false,
        };
        self.set_fret(string, num::fit::<u8>(fret_on(string)));
        if moved {
            self.doc.history.undo.pop();
        }
        self.doc.cursor.string = string;
        self.doc.cursor.std = Some(pos);
    }

    fn drum_digit(&mut self, pos: i32, d: u8) {
        let line = crate::drums::drums_on_line(pos);
        let Some(&sound) = line.get(d as usize - 1) else {
            self.refuse(match line.len() {
                0 => "There are no drum sounds on this line.".to_string(),
                1 => "This line has one drum sound: press 1.".to_string(),
                n => format!("Keys 1 to {n} choose the sounds on this line."),
            });
            return;
        };
        if !self
            .cur_beat()
            .notes
            .iter()
            .any(|n| self.tr().pitch(n) == sound)
        {
            let replace = self.note_at_std().map(|n| n.string);
            self.put_drum(sound, replace);
        }
        self.doc.cursor.std = Some(pos);
    }

    /// Delete in the notation removes only the note under the cursor.
    pub(super) fn std_delete(&mut self) {
        if self.selection().is_some() {
            self.delete_at_cursor();
            return;
        }
        if let Some(n) = self.note_at_std() {
            let s = n.string;
            self.edit(move |so, t, b, j, _| {
                so.tracks[t].bars[b].beats[j]
                    .notes
                    .retain(|x| x.string != s)
            });
        } else if self.cur_beat().is_rest()
            && self.doc.song.tracks[self.doc.cursor.track].bars[self.doc.cursor.bar]
                .voice(self.doc.cursor.voice)
                .len()
                > 1
        {
            self.edit(|so, t, b, j, _| {
                so.tracks[t].bars[b].beats.remove(j);
            });
        }
    }

    /// Name of the note (or notation line/space) under the cursor, for the toolbar display.
    pub(super) fn cursor_note_name(&self) -> Option<String> {
        let track = self.tr();
        let beat = self.cur_beat();
        let key = self.key_here();
        match self.doc.cursor.std {
            Some(pos) => Some(match self.note_at_std() {
                Some(n) => {
                    score::written_name(track, track.clef_at(self.doc.cursor.bar), beat, key, &n)
                }
                None => score::staff_pos_name(track.clef_at(self.doc.cursor.bar), key, pos),
            }),
            None => beat
                .note_on(num::fit::<u8>(self.doc.cursor.string))
                .map(|n| {
                    score::written_name(track, track.clef_at(self.doc.cursor.bar), beat, key, n)
                }),
        }
    }
}
