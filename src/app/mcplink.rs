//! The window's end of the link with the MCP server (`mcp/link.rs`): it answers an AI app's
//! questions about the score or chart showing, and shows each change asked for until the person presses
//! Apply or Cancel. Nothing is listened for unless Preferences allows it.

use super::App;
use super::chartui::ChartState;
use super::document::Document;
use super::stylesheet::BLUE;
use crate::chart::ChordChart;
use crate::mcp::{chart, link, score, write};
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

/// A change an AI app asks for, and what it was asked about.
struct Asked {
    request: link::Request,
    /// What it would do, in words.
    done: String,
    title: String,
    path: Option<PathBuf>,
    base: Base,
}

/// What a change starts from.
enum Base {
    Score(Box<Song>),
    Chart(Box<ChordChart>),
    /// Nothing: a new chart.
    NewChart,
}

/// What a request calls for: a reply at once, or the person's say.
enum Answer {
    Say(String),
    Ask(String, Base),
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
            Ok(Answer::Ask(done, base)) => {
                let new = matches!(base, Base::NewChart);
                self.link.asked = Some(Asked {
                    request,
                    done,
                    title: self.open_title(),
                    path: self.doc.path.clone().filter(|_| !new),
                    base,
                });
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                    egui::UserAttentionType::Informational,
                ));
                ctx.request_repaint();
            }
        }
    }

    /// What the file showing is called.
    fn open_title(&self) -> String {
        self.doc
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| match &self.doc.chart {
                Some(chart) => chart.doc.title.clone(),
                None => self.doc.song.title.clone(),
            })
    }

    /// Runs a tool on the file showing. A change is only tried out, on a copy.
    fn consider(&self, request: &link::Request) -> Result<Answer, String> {
        let (tool, arguments) = (request.tool.as_str(), &request.arguments);
        let waiting = || {
            if self.link.asked.is_some() {
                Err("Adua is still asking the person about an earlier change.".to_string())
            } else {
                Ok(())
            }
        };
        let unchanged = |why: String| format!("{why} Nothing was changed.");
        // A new chart needs nothing open.
        if chart::wants_new(tool, arguments) {
            waiting()?;
            let (_, done) = chart::make(arguments).map_err(unchanged)?;
            return Ok(Answer::Ask(done, Base::NewChart));
        }
        if self.open.tabs.is_empty() {
            return Err("Nothing is open in Adua.".into());
        }
        if let Some(open) = &self.doc.chart {
            if tool == "read_chart" {
                return Ok(Answer::Say(score::chart_text(&open.doc)));
            }
            waiting()?;
            let mut copy = open.doc.clone();
            let done = chart::change(&mut copy, tool, arguments).map_err(unchanged)?;
            return Ok(Answer::Ask(done, Base::Chart(Box::new(open.doc.clone()))));
        }
        if tool == "read_chart" || tool == chart::NAME {
            return Err("The tab showing in Adua is a score, not a chord chart.".into());
        }
        if score::has(tool) {
            let text = score::answer(&self.doc.song, tool, arguments)?;
            return Ok(Answer::Say(format!(
                "The score open in Adua, \"{}\", with any unsaved changes.\n\n{text}",
                self.open_title()
            )));
        }
        waiting()?;
        let mut copy = self.doc.song.clone();
        let (done, _) = write::change(&mut copy, tool, arguments).map_err(unchanged)?;
        Ok(Answer::Ask(
            done,
            Base::Score(Box::new(self.doc.song.clone())),
        ))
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

    /// Shows the tab holding what the change was asked about, if it is still as it was.
    fn go_to(&mut self, is_it: impl Fn(&Document) -> bool) -> Result<(), String> {
        if !is_it(&self.doc) {
            let parked = self
                .open
                .tabs
                .iter()
                .position(|d| d.as_ref().is_some_and(&is_it));
            let Some(tab) = parked else {
                return Err(
                    "What was open was changed or closed after this was asked for, so nothing was \
                     changed. Ask again."
                        .into(),
                );
            };
            self.switch_to(tab);
        }
        self.browse.show = false;
        // A window working on what was there mustn't put it back; a question stays.
        if self.pending.is_none() {
            self.close_doc_windows();
        }
        Ok(())
    }

    fn make_change(&mut self, asked: &Asked) -> Result<String, String> {
        let (tool, arguments) = (asked.request.tool.as_str(), &asked.request.arguments);
        let unchanged = |why: String| format!("{why} Nothing was changed.");
        let done = match &asked.base {
            Base::NewChart => {
                let (new, done) = chart::make(arguments).map_err(unchanged)?;
                self.begin_new_doc();
                self.doc.chart = Some(ChartState::new(new));
                self.doc.path = None;
                self.doc.dirty = true;
                self.browse.show = false;
                done
            }
            Base::Chart(was) => {
                self.go_to(|d| {
                    d.path == asked.path && d.chart.as_ref().is_some_and(|c| c.doc == **was)
                })?;
                let Some(open) = &mut self.doc.chart else {
                    return Err("The chart is gone, so nothing was changed.".into());
                };
                let mut next = open.doc.clone();
                let done = chart::change(&mut next, tool, arguments).map_err(unchanged)?;
                open.replace(next);
                self.doc.dirty = true;
                done
            }
            Base::Score(was) => {
                self.go_to(|d| {
                    d.chart.is_none() && d.path == asked.path && same_music(&d.song, was)
                })?;
                // Made again on the song as it is, which keeps what the mixer has been set to.
                let mut song = self.doc.song.clone();
                let (done, changed) =
                    write::change(&mut song, tool, arguments).map_err(unchanged)?;
                song.normalize();
                self.snapshot();
                self.doc.song = song;
                // Show what changed.
                let cursor = &mut self.doc.cursor;
                cursor.track = changed.first().copied().unwrap_or(cursor.track);
                cursor.bar = first_bar(arguments);
                (cursor.beat, cursor.string, cursor.voice) = (0, 0, 0);
                (cursor.sel_anchor, cursor.std) = (None, None);
                self.doc.clamp_cursor();
                self.play.total_secs = self.song_seconds();
                self.view.scroll_to_cursor = true;
                done
            }
        };
        Ok(format!(
            "{done}\nThe person pressed Apply. It is in Adua now, not saved yet."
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
                let what = match asked.base {
                    Base::NewChart => "An AI app asks to make a new chord chart:".to_string(),
                    _ => format!("An AI app asks to change \"{}\":", asked.title),
                };
                ui.label(text(what));
                ui.add_space(6.0);
                egui::ScrollArea::vertical()
                    .max_height(220.0)
                    .show(ui, |ui| {
                        ui.add(egui::Label::new(text(asked.done.clone()).strong()).wrap());
                    });
                ui.add_space(6.0);
                ui.label(
                    RichText::new(if matches!(asked.base, Base::NewChart) {
                        "Apply opens it in a new tab. Nothing is saved until you save."
                    } else {
                        "Apply makes it one step, which Undo takes back. Nothing is saved until \
                         you save."
                    })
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
