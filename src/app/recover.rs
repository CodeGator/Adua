//! Keeping unsaved work safe while Adua runs, and opening what the last run left
//! when it ended unexpectedly (see `recovery.rs`).
//!
//! Turning a long song into a file takes long enough to be felt, so the window
//! only copies what is open. A thread makes the files from those copies and
//! writes them.

use super::App;
use super::chartui::ChartState;
use crate::chart::{self, ChordChart};
use crate::model::Song;
use crate::recovery::{self, Item, Session};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

/// How often unsaved work is copied, in seconds.
const EVERY: f64 = 30.0;

#[derive(Default)]
pub struct Recovery {
    /// None in tests and pictures, and once the app is closing.
    worker: Option<Worker>,
    /// When the work was last copied.
    last: f64,
}

/// A file with unsaved changes, as it was when the copy was asked for.
struct Snapshot {
    what: What,
    from: Option<PathBuf>,
}

enum What {
    Song(Box<Song>),
    Chart(Box<ChordChart>),
}

impl Snapshot {
    fn new(song: &Song, chart: Option<&ChartState>, path: Option<&PathBuf>) -> Self {
        Snapshot {
            what: match chart {
                Some(c) => What::Chart(Box::new(c.doc.clone())),
                None => What::Song(Box::new(song.clone())),
            },
            from: path.cloned(),
        }
    }

    /// The file's contents as it would be saved.
    fn item(self) -> Option<Item> {
        let (data, ending) = match self.what {
            What::Chart(doc) => (doc.to_json().ok()?.into_bytes(), chart::EXT),
            What::Song(song) => (
                crate::gpifwrite::export_gp(&song).ok()?,
                crate::fileio::GP_EXT,
            ),
        };
        Some(Item {
            data,
            ending,
            from: self.from,
        })
    }
}

enum Job {
    Keep(Vec<Snapshot>),
    /// The app is closing: the copies aren't needed.
    Finish,
}

/// Writes every copy asked for, answering each with whether all of it worked.
/// Ending without `Finish` leaves the copies for the next start.
fn work(mut session: Session, jobs: Receiver<Job>, done: Sender<bool>) {
    for job in jobs {
        let Job::Keep(snapshots) = job else {
            session.finish();
            return;
        };
        let asked = snapshots.len();
        let items: Vec<Item> = snapshots.into_iter().filter_map(Snapshot::item).collect();
        let whole = items.len() == asked;
        // Nobody listening is no reason to stop writing.
        let _ = done.send(session.keep(&items).is_ok() && whole);
    }
}

/// The thread that owns this run's copies.
struct Worker {
    /// None only while being dropped.
    jobs: Option<Sender<Job>>,
    done: Receiver<bool>,
    thread: Option<JoinHandle<()>>,
    /// Copies asked for and not yet answered.
    pending: usize,
}

impl Worker {
    fn start(session: Session) -> Option<Worker> {
        let (jobs, to_do) = channel();
        let (answers, done) = channel();
        let thread = std::thread::Builder::new()
            .name("recovery".into())
            .spawn(move || work(session, to_do, answers))
            .ok()?;
        Some(Worker {
            jobs: Some(jobs),
            done,
            thread: Some(thread),
            pending: 0,
        })
    }

    fn send(&mut self, job: Job) -> bool {
        self.jobs.as_ref().is_some_and(|j| j.send(job).is_ok())
    }
}

impl Drop for Worker {
    /// Waits for what was asked for to be written.
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl App {
    /// Opens anything a run that ended unexpectedly left under `root`, as
    /// unsaved files, and starts this run's own copies there.
    pub(super) fn start_recovery(&mut self, root: &Path) {
        let left = recovery::left_behind(root);
        self.recovery.worker = Session::start(root).ok().and_then(Worker::start);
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

    /// Every file with unsaved changes, copied.
    fn snapshots(&self) -> Vec<Snapshot> {
        let shown = (self.doc.dirty && !self.open.tabs.is_empty()).then(|| {
            Snapshot::new(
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
            .map(|d| Snapshot::new(&d.song, d.chart.as_ref(), d.path.as_ref()));
        shown.into_iter().chain(parked).collect()
    }

    /// Asks for every file with unsaved changes to be copied, without waiting.
    /// False when it couldn't be asked.
    fn ask_to_keep(&mut self) -> bool {
        if self.recovery.worker.is_none() {
            return false;
        }
        let job = Job::Keep(self.snapshots());
        let Some(worker) = &mut self.recovery.worker else {
            return false;
        };
        let sent = worker.send(job);
        worker.pending += usize::from(sent);
        sent
    }

    /// Copies every file with unsaved changes and waits until they are written.
    /// False when that couldn't be done.
    pub(super) fn keep_unsaved(&mut self) -> bool {
        if !self.ask_to_keep() {
            return false;
        }
        let Some(worker) = &mut self.recovery.worker else {
            return false;
        };
        let mut kept = false;
        while worker.pending > 0 {
            let Ok(answer) = worker.done.recv() else {
                return false;
            };
            worker.pending -= 1;
            kept = answer;
        }
        kept
    }

    fn not_kept(&mut self) {
        if self.any_dirty() {
            self.status = super::notice::failed(
                "Couldn't keep a recovery copy of your unsaved work. Save it soon.".to_string(),
            );
        }
    }

    /// Called every frame: copies unsaved work when it is time.
    pub(super) fn autosave(&mut self, ctx: &egui::Context) {
        let Some(worker) = &mut self.recovery.worker else {
            return;
        };
        let mut failed = false;
        while let Ok(kept) = worker.done.try_recv() {
            worker.pending -= 1;
            failed |= !kept;
        }
        let busy = worker.pending > 0;
        if failed {
            self.not_kept();
        }
        let now = ctx.input(|i| i.time);
        // One at a time: a slow disk mustn't pile them up.
        if now - self.recovery.last >= EVERY && !busy {
            self.recovery.last = now;
            if !self.ask_to_keep() {
                self.not_kept();
            }
        }
        // An untouched window still gets its turn, and hears how it went.
        if self.any_dirty() {
            let wait = if self.recovery.worker.as_ref().is_some_and(|w| w.pending > 0) {
                1.0
            } else {
                (self.recovery.last + EVERY - now).max(1.0)
            };
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
        }
    }

    /// The app is closing in the usual way, every question answered.
    pub(super) fn finish_recovery(&mut self) {
        if let Some(mut worker) = self.recovery.worker.take() {
            worker.send(Job::Finish);
        }
    }
}
