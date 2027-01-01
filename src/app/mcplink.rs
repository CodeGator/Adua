//! The window's end of the link with the MCP server (`mcp/link.rs`): it answers an AI app's
//! questions about the score showing, and shows each change asked for until the person presses
//! Apply or Cancel. Nothing is listened for unless Preferences allows it.

use super::App;
use super::stylesheet::BLUE;
use crate::mcp::{link, score, write};
use crate::model::Song;
use egui::{Align2, Color32, RichText, Vec2};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Link {
    listener: Option<link::Listener>,
    /// Listening couldn't be started, so it isn't tried at every frame.
    failed: bool,
    /// The change waiting for the person's answer.
    asked: Option<Asked>,
}

/// A change an AI app asks for, and the score it was asked about.
struct Asked {
    request: link::Request,
    /// What it would do, in words.
    done: String,
    title: String,
    path: Option<PathBuf>,
    song: Song,
}

/// What a request calls for: a reply at once, or the person's say.
enum Answer {
    Say(String),
    Ask(String),
}

/// Whether the music is as it was, whatever has been done to the mixer or the view since.
fn same_music(now: &Song, was: &Song) -> bool {
    let mut now = now.clone();
    now.view = was.view;
    for (t, w) in now.tracks.iter_mut().zip(&was.tracks) {
        (t.volume, t.pan, t.mute, t.solo, t.visible) = (w.volume, w.pan, w.mute, w.solo, w.visible);
    }
    now == *was
}

/// The first bar a change names, counted from 0.
fn first_bar(arguments: &serde_json::Value) -> usize {
    let bar = [
        &arguments["bars"][0]["bar"],
        &arguments["chords"][0]["bar"],
        &arguments["from"],
    ]
    .into_iter()
    .find_map(serde_json::Value::as_u64)
    .unwrap_or(1);
    usize::try_from(bar).unwrap_or(1).saturating_sub(1)
}

impl App {
    /// Starts or stops listening as Preferences has it, and deals with what has come.
    pub(super) fn poll_link(&mut self, ctx: &egui::Context) {
        let wanted = self.prefs.mcp_on
            && self.prefs.mcp_open
            && self.demo.screenshot.is_none()
            && crate::surroundings::is_the_persons_app();
        if !wanted {
            // Anything waiting goes too: its asker is told the window no longer answers.
            if self.link.listener.is_some() || self.link.failed {
                self.link = Link::default();
            }
            return;
        }
        if self.link.listener.is_none() && !self.link.failed {
            let wake = ctx.clone();
            let started = link::folder().and_then(|dir| {
                link::Listener::start(&dir, &std::process::id().to_string(), move || {
                    wake.request_repaint();
                })
                .ok()
            });
            self.link.failed = started.is_none();
            self.link.listener = started;
        }
        if let Some(listener) = &self.link.listener
            && ctx.input(|i| i.focused)
        {
            listener.used();
        }
        while let Some(request) = self.link.listener.as_ref().and_then(|l| l.next()) {
            self.take_request(ctx, request);
        }
    }

    /// Answers a request, or puts its change to the person.
    pub(super) fn take_request(&mut self, ctx: &egui::Context, request: link::Request) {
        let answer = catch_unwind(AssertUnwindSafe(|| self.consider(&request)))
            .unwrap_or_else(|_| Err("Adua couldn't work with that score.".into()));
        match answer {
            Ok(Answer::Say(text)) => request.reply(&Ok(text)),
            Err(why) => request.reply(&Err(why)),
            Ok(Answer::Ask(done)) => {
                self.link.asked = Some(Asked {
                    request,
                    done,
                    title: self.open_title(),
                    path: self.doc.path.clone(),
                    song: self.doc.song.clone(),
                });
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                    egui::UserAttentionType::Informational,
                ));
                ctx.request_repaint();
            }
        }
    }

    /// What the score showing is called.
    fn open_title(&self) -> String {
        self.doc
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map_or_else(
                || self.doc.song.title.clone(),
                |n| n.to_string_lossy().into_owned(),
            )
    }

    /// Runs a tool on the file showing. A change is only tried out, on a copy.
    fn consider(&self, request: &link::Request) -> Result<Answer, String> {
        let (tool, arguments) = (request.tool.as_str(), &request.arguments);
        if self.open.tabs.is_empty() {
            return Err("No score is open in Adua.".into());
        }
        if let Some(chart) = &self.doc.chart {
            return if tool == "read_chart" {
                Ok(Answer::Say(score::chart_text(&chart.doc)))
            } else {
                Err(
                    "The tab showing in Adua is a chord chart: read it with read_chart. Charts \
                     can't be changed."
                        .into(),
                )
            };
        }
        if tool == "read_chart" {
            return Err("The tab showing in Adua isn't a chord chart.".into());
        }
        if score::has(tool) {
            let text = score::answer(&self.doc.song, tool, arguments)?;
            return Ok(Answer::Say(format!(
                "The score open in Adua, \"{}\", with any unsaved changes.\n\n{text}",
                self.open_title()
            )));
        }
        if self.link.asked.is_some() {
            return Err("Adua is still asking the person about an earlier change.".into());
        }
        let mut copy = self.doc.song.clone();
        let (done, _) = write::change(&mut copy, tool, arguments)
            .map_err(|why| format!("{why} Nothing was changed."))?;
        Ok(Answer::Ask(done))
    }

    /// Cancel: nothing changes, and the AI app is told.
    pub(super) fn refuse_asked(&mut self) {
        if let Some(asked) = self.link.asked.take() {
            asked.request.reply(&Err(
                "The person pressed Cancel, so nothing was changed.".into()
            ));
        }
    }

    /// Apply: makes the change as one step of Undo, and tells the AI app.
    pub(super) fn apply_asked(&mut self) {
        let Some(asked) = self.link.asked.take() else {
            return;
        };
        let said = self.make_change(&asked);
        self.status = match &said {
            Ok(_) => "Applied the AI app's change. Undo takes it back.".into(),
            Err(why) => why.clone(),
        };
        asked.request.reply(&said);
    }

    fn make_change(&mut self, asked: &Asked) -> Result<String, String> {
        let is_it = |d: &super::document::Document| {
            d.chart.is_none() && d.path == asked.path && same_music(&d.song, &asked.song)
        };
        if !is_it(&self.doc) {
            let parked = self
                .open
                .tabs
                .iter()
                .position(|d| d.as_ref().is_some_and(is_it));
            let Some(tab) = parked else {
                return Err(
                    "The score was changed or closed after this was asked for, so nothing was \
                     changed. Ask again."
                        .into(),
                );
            };
            self.switch_to(tab);
        }
        // Made again on the song as it is, which keeps what the mixer has been set to since.
        let mut song = self.doc.song.clone();
        let (done, changed) =
            write::change(&mut song, &asked.request.tool, &asked.request.arguments)
                .map_err(|why| format!("{why} Nothing was changed."))?;
        song.normalize();
        self.browse.show = false;
        // A window working on the old notes mustn't put them back; a question stays.
        if self.pending.is_none() {
            self.close_doc_windows();
        }
        self.snapshot();
        self.doc.song = song;
        // Show what changed.
        let cursor = &mut self.doc.cursor;
        cursor.track = changed.first().copied().unwrap_or(cursor.track);
        cursor.bar = first_bar(&asked.request.arguments);
        (cursor.beat, cursor.string, cursor.voice) = (0, 0, 0);
        (cursor.sel_anchor, cursor.std) = (None, None);
        self.doc.clamp_cursor();
        self.play.total_secs = self.song_seconds();
        self.view.scroll_to_cursor = true;
        Ok(format!(
            "{done}\nThe person pressed Apply. The change is in the open score, which is not saved \
             yet."
        ))
    }

    /// The change waiting for an answer, on top of whatever else shows.
    pub(super) fn link_window(&mut self, ctx: &egui::Context) {
        let Some(asked) = &self.link.asked else {
            return;
        };
        let (mut apply, mut cancel) = (false, false);
        egui::Window::new("A change from an AI app")
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(460.0);
                let text = |t: String| RichText::new(t).size(15.5);
                ui.label(text(format!(
                    "An AI app asks to change \"{}\":",
                    asked.title
                )));
                ui.add_space(6.0);
                egui::ScrollArea::vertical()
                    .max_height(220.0)
                    .show(ui, |ui| {
                        ui.add(egui::Label::new(text(asked.done.clone()).strong()).wrap());
                    });
                ui.add_space(6.0);
                ui.label(
                    RichText::new(
                        "Apply makes it one step, which Undo takes back. Nothing is saved until \
                         you save.",
                    )
                    .size(13.5)
                    .color(Color32::from_gray(170)),
                );
                ui.add_space(8.0);
                // Only a click answers: a key pressed while editing must not.
                ui.horizontal(|ui| {
                    let size = Vec2::new(110.0, 30.0);
                    let yes = egui::Button::new(text("Apply".into()).color(Color32::WHITE))
                        .fill(BLUE)
                        .min_size(size);
                    apply = ui.add(yes).clicked();
                    cancel = ui
                        .add(egui::Button::new(text("Cancel".into())).min_size(size))
                        .clicked();
                });
            });
        if apply {
            self.apply_asked();
        } else if cancel {
            self.refuse_asked();
        }
    }
}
