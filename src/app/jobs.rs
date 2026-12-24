//! Slow work (opening a song, exporting, printing) done on a thread of its own, so that the
//! window keeps answering. One job runs at a time, and the window takes no clicks or keys
//! until it is done.

use super::App;
use egui::{Color32, Event, Id, RichText};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

/// What a job leaves to be done on the window's thread.
pub(super) type Done = Box<dyn FnOnce(&mut App) + Send>;

/// Whether the window may close while a job runs.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Closing {
    Allowed,
    /// The job is writing something, and stopping it would lose that.
    Waits,
}

pub(super) struct Job {
    /// What the person is told is happening.
    label: String,
    closing: Closing,
    done: Receiver<Done>,
    since: Instant,
}

/// A job quicker than this shows no message, so that nothing flashes.
const QUIET: Duration = Duration::from_millis(250);

impl App {
    pub(super) fn start_job(
        &mut self,
        label: impl Into<String>,
        closing: Closing,
        work: impl FnOnce() -> Done + Send + 'static,
    ) {
        if self.job.is_some() {
            self.refuse("Wait for what is under way to finish.");
            return;
        }
        let (tx, done) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(work());
        });
        self.job = Some(Job {
            label: label.into(),
            closing,
            done,
            since: Instant::now(),
        });
    }

    /// Takes in a job that has ended.
    pub(super) fn poll_job(&mut self) {
        let Some(job) = &self.job else { return };
        match job.done.try_recv() {
            Ok(done) => {
                self.job = None;
                done(self);
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                let label = job.label.trim_end_matches('\u{2026}').to_string();
                self.job = None;
                self.status = super::notice::failed(format!("{label} didn't finish."));
            }
        }
    }

    /// Waits for the job under way, and takes it in.
    #[cfg(test)]
    pub(super) fn finish_job(&mut self) {
        if let Some(job) = self.job.take() {
            let done = job.done.recv().expect("the job ends");
            done(self);
        }
    }

    /// Whether a request to close the window has to wait.
    pub(super) fn job_holds_close(&self) -> bool {
        self.job
            .as_ref()
            .is_some_and(|j| j.closing == Closing::Waits)
    }

    /// While a job runs, keys and typing are dropped.
    pub(super) fn drop_keys_while_busy(&self, ctx: &egui::Context) {
        if self.job.is_some() {
            ctx.input_mut(|i| {
                i.events.retain(|e| {
                    !matches!(
                        e,
                        Event::Key { .. }
                            | Event::Text(_)
                            | Event::Paste(_)
                            | Event::Copy
                            | Event::Cut
                    )
                })
            });
        }
    }

    /// Covers the window while a job runs, with a message if it takes a while.
    pub(super) fn job_cover(&self, ctx: &egui::Context) {
        let Some(job) = &self.job else { return };
        let slow = job.since.elapsed() >= QUIET;
        let mut cover = egui::Modal::new(Id::new("job"));
        if !slow {
            cover = cover
                .backdrop_color(Color32::TRANSPARENT)
                .frame(egui::Frame::NONE);
        }
        cover.show(ctx, |ui| {
            if slow {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(&job.label).size(15.0));
                });
            }
        });
        ctx.request_repaint_after(Duration::from_millis(30));
    }
}
