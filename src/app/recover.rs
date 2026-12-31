//! Keeping unsaved work safe while Adua runs, and opening what the last run left
//! when it ended unexpectedly (see `recovery.rs`).

use super::App;
use super::chartui::ChartState;
use crate::chart::{self, ChordChart};
use crate::model::Song;
use crate::recovery::{self, Item, Session};
use std::path::{Path, PathBuf};

/// How often unsaved work is copied, in seconds.
const EVERY: f64 = 30.0;

#[derive(Default)]
pub struct Recovery {
    /// None in tests and pictures, and once the app is closing.
    session: Option<Session>,
    /// When the work was last copied.
    last: f64,
}

/// A file's contents as it would be saved.
fn item(song: &Song, chart: Option<&ChartState>, path: Option<&PathBuf>) -> Option<Item> {
    let (data, ending) = match chart {
        Some(c) => (c.doc.to_json().ok()?.into_bytes(), chart::EXT),
        None => (
            crate::gpifwrite::export_gp(song).ok()?,
            crate::fileio::GP_EXT,
        ),
    };
    Some(Item {
        data,
        ending,
        from: path.cloned(),
    })
}

impl App {
    /// Opens anything a run that ended unexpectedly left under `root`, as
    /// unsaved files, and starts this run's own copies there.
    pub(super) fn start_recovery(&mut self, root: &Path) {
        let left = recovery::left_behind(root);
        self.recovery.session = Session::start(root).ok();
        let (mut found, mut failed) = (0, vec![]);
        for folder in left {
            let mut all = true;
            for (file, from) in &folder.files {
                if self.recover(file, from.clone()) {
                    found += 1;
                } else {
                    all = false;
                    failed.push(file.display().to_string());
                }
            }
            // The old copies go once this run has its own.
            if all && self.keep_unsaved() {
                folder.remove();
            }
        }
        if !failed.is_empty() {
            self.status = super::notice::failed(format!(
                "Some unsaved work from the last run couldn't be opened. It is still in {}.",
                failed.join(", ")
            ));
        } else if found > 0 {
            let files = if found == 1 {
                "an unsaved file".into()
            } else {
                format!("{found} unsaved files")
            };
            self.status =
                format!("Recovered {files} from the last run. Save what you want to keep.");
        }
    }

    /// Opens one recovered file in a tab of its own. It has no file to save over:
    /// where it came from is only suggested.
    fn recover(&mut self, file: &Path, from: Option<PathBuf>) -> bool {
        if chart::is_chart_path(file) {
            let Ok(doc) = ChordChart::load(file) else {
                return false;
            };
            self.begin_new_doc();
            self.doc.chart = Some(ChartState::new(doc));
            self.doc.path = None;
        } else {
            let Ok(song) = crate::fileio::load_song(file) else {
                return false;
            };
            self.begin_new_doc();
            self.doc.song = song;
            self.doc.path = None;
            self.reset_after_load();
        }
        self.doc.save_hint = from.map(|p| {
            p.with_extension(if self.doc.chart.is_some() {
                chart::EXT
            } else {
                crate::fileio::GP_EXT
            })
        });
        self.doc.dirty = true;
        self.browse.show = false;
        true
    }

    /// Copies every file with unsaved changes. False when that couldn't be done.
    pub(super) fn keep_unsaved(&mut self) -> bool {
        if self.recovery.session.is_none() {
            return false;
        }
        let mut items = vec![];
        let mut whole = true;
        let shown = (self.doc.dirty && !self.open.tabs.is_empty()).then(|| {
            item(
                &self.doc.song,
                self.doc.chart.as_ref(),
                self.doc.path.as_ref(),
            )
        });
        let parked = self
            .open
            .tabs
            .iter()
            .flatten()
            .filter(|d| d.dirty)
            .map(|d| item(&d.song, d.chart.as_ref(), d.path.as_ref()));
        for made in shown.into_iter().chain(parked) {
            match made {
                Some(i) => items.push(i),
                None => whole = false,
            }
        }
        let Some(session) = &mut self.recovery.session else {
            return false;
        };
        session.keep(&items).is_ok() && whole
    }

    /// Called every frame: copies unsaved work when it is time.
    pub(super) fn autosave(&mut self, ctx: &egui::Context) {
        if self.recovery.session.is_none() {
            return;
        }
        let now = ctx.input(|i| i.time);
        if now - self.recovery.last >= EVERY {
            self.recovery.last = now;
            if !self.keep_unsaved() && self.any_dirty() {
                self.status = super::notice::failed(
                    "Couldn't keep a recovery copy of your unsaved work. Save it soon.".to_string(),
                );
            }
        }
        // An untouched window still gets its turn.
        if self.any_dirty() {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                (self.recovery.last + EVERY - now).max(1.0),
            ));
        }
    }

    /// The app is closing in the usual way, every question answered.
    pub(super) fn finish_recovery(&mut self) {
        if let Some(session) = self.recovery.session.take() {
            session.finish();
        }
    }
}
