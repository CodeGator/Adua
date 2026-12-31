//! One open file: its song or chord chart, where it is kept, where editing happens in it and
//! what can be undone. The tab showing holds one, and so does every other tab. Nothing here
//! needs a window, so it can be tested as it is.

use super::chartui::ChartState;
use crate::markup::Markup;
use crate::model::{Beat, Song, Track};
use std::path::PathBuf;

/// The most steps of undo a song keeps.
const MOST_UNDO: usize = 200;

/// Where editing happens.
#[derive(Clone, Copy, Default)]
pub struct Cursor {
    pub track: usize,
    pub bar: usize,
    pub beat: usize,
    pub string: usize,
    /// The voice being edited (0 = voice 1).
    pub voice: usize,
    pub sel_anchor: Option<(usize, usize)>,
    /// Staff position of the cursor when it is in the notation staff (None = in the tab).
    pub std: Option<i32>,
}

/// Undo and redo.
#[derive(Default)]
pub struct History {
    pub undo: Vec<Song>,
    pub redo: Vec<Song>,
}

/// Everything that belongs to one open file.
#[derive(Default)]
pub struct Document {
    pub song: Song,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    /// Where to suggest saving a Guitar Pro file opened in another format.
    pub save_hint: Option<PathBuf>,
    pub cursor: Cursor,
    pub history: History,
    /// The chord chart, when the file is one (the song is then not looked at).
    pub chart: Option<ChartState>,
    /// Colour laid over the score: never saved, with undo of its own (`markup.rs`).
    pub markup: Markup,
}

impl Document {
    /// Gives this file away, leaving an empty one. The cursor's place is left behind too,
    /// without its selection.
    pub fn take(&mut self) -> Document {
        let left = Document {
            cursor: Cursor {
                sel_anchor: None,
                std: None,
                ..self.cursor
            },
            ..Document::default()
        };
        std::mem::replace(self, left)
    }

    /// The track at the cursor.
    pub fn track(&self) -> &Track {
        &self.song.tracks[self.cursor.track]
    }

    /// The beat at the cursor.
    pub fn beat(&self) -> &Beat {
        let c = &self.cursor;
        &self.song.tracks[c.track].bars[c.bar].voice(c.voice)[c.beat]
    }

    /// Brings the cursor back onto the song.
    pub fn clamp_cursor(&mut self) {
        let c = &mut self.cursor;
        c.track = c.track.min(self.song.tracks.len() - 1);
        c.bar = c.bar.min(self.song.bar_count() - 1);
        let track = &self.song.tracks[c.track];
        let beats = track.bars[c.bar].voice(c.voice).len();
        c.beat = c.beat.min(beats.saturating_sub(1));
        c.string = c.string.min(track.strings() - 1);
    }

    /// The selection from its first beat to its last, each as (bar, beat).
    pub fn selection(&self) -> Option<((usize, usize), (usize, usize))> {
        let a = self.cursor.sel_anchor?;
        let c = (self.cursor.bar, self.cursor.beat);
        (a != c).then(|| (a.min(c), a.max(c)))
    }

    /// Call before changing the song: what it is now can be gone back to.
    pub fn snapshot(&mut self) {
        self.history.undo.push(self.song.clone());
        if self.history.undo.len() > MOST_UNDO {
            self.history.undo.remove(0);
        }
        self.history.redo.clear();
        self.dirty = true;
    }

    /// One undoable change to the song. `f` is given the cursor's track, bar, beat and
    /// string; the voice being edited is where voice 1 usually is while it runs.
    pub fn edit(&mut self, f: impl FnOnce(&mut Song, usize, usize, usize, usize)) {
        self.snapshot();
        let c = self.cursor;
        self.song.swap_in(c.track, c.voice);
        f(&mut self.song, c.track, c.bar, c.beat, c.string);
        self.song.swap_out_all();
        self.song.normalize();
        self.clamp_cursor();
    }

    /// Takes back the last change. False when there is none.
    pub fn undo(&mut self) -> bool {
        let Some(s) = self.history.undo.pop() else {
            return false;
        };
        self.history.redo.push(std::mem::replace(&mut self.song, s));
        self.settle();
        true
    }

    /// Makes again the change last taken back. False when there is none.
    pub fn redo(&mut self) -> bool {
        let Some(s) = self.history.redo.pop() else {
            return false;
        };
        self.history.undo.push(std::mem::replace(&mut self.song, s));
        self.settle();
        true
    }

    /// After the song has been swapped for another.
    fn settle(&mut self) {
        self.song.normalize();
        self.clamp_cursor();
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo() -> Document {
        Document {
            song: Song::demo(),
            ..Document::default()
        }
    }

    #[test]
    fn a_change_is_undone_and_made_again() {
        let mut d = demo();
        let was = d.song.clone();
        d.edit(|s, _, _, _, _| s.title = "Other".into());
        assert!(d.dirty && d.song.title == "Other");
        assert!(d.undo());
        assert_eq!(d.song.title, was.title);
        assert!(d.redo());
        assert_eq!(d.song.title, "Other");
        assert!(!d.redo());
        // A new change forgets what had been taken back.
        d.undo();
        d.edit(|_, _, _, _, _| {});
        assert!(!d.redo());
    }

    #[test]
    fn the_oldest_steps_of_undo_are_let_go() {
        let mut d = demo();
        for _ in 0..MOST_UNDO + 5 {
            d.snapshot();
        }
        assert_eq!(d.history.undo.len(), MOST_UNDO);
    }

    #[test]
    fn the_cursor_is_kept_on_the_song() {
        let mut d = demo();
        d.cursor = Cursor {
            track: 99,
            bar: 999,
            beat: 999,
            string: 99,
            ..Cursor::default()
        };
        d.clamp_cursor();
        assert_eq!(d.cursor.track, d.song.tracks.len() - 1);
        assert_eq!(d.cursor.bar, d.song.bar_count() - 1);
        assert!(d.cursor.string < d.track().strings());
        d.beat();
    }

    #[test]
    fn a_file_given_away_leaves_an_empty_one_at_the_same_place() {
        let mut d = demo();
        d.dirty = true;
        d.cursor.bar = 3;
        d.cursor.sel_anchor = Some((1, 0));
        d.snapshot();
        let given = d.take();
        assert_eq!((given.cursor.bar, given.history.undo.len()), (3, 1));
        assert!(given.cursor.sel_anchor.is_some() && given.dirty);
        assert_eq!((d.cursor.bar, d.history.undo.len()), (3, 0));
        assert!(d.cursor.sel_anchor.is_none() && !d.dirty && d.path.is_none());
    }
}
