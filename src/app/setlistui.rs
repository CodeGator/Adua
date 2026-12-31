//! Tools > Set List: the charts to play, in order. Every change is saved at once to the
//! list's file; a list not given a name yet is kept in the settings folder.

use super::App;
use crate::setlist::{self, SetList};
use egui::{Align2, Color32, Context, RichText, Vec2};
use std::path::{Path, PathBuf};

pub struct SetListWindow {
    pub list: SetList,
    /// The list's file, which every change is written to.
    pub path: PathBuf,
    pub selected: usize,
}

/// Where the list lives until it is given a name.
fn unnamed() -> Option<PathBuf> {
    Some(super::home::app_dir()?.join(format!("My Set List.{}", setlist::EXT)))
}

fn stem(p: &Path) -> String {
    p.file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// What a button of the window asks for.
#[derive(Clone, Copy, PartialEq)]
enum Do {
    New,
    Open,
    SaveAs,
    AddFiles,
    AddOpen,
    Move(i32),
    Remove,
    Start,
    /// Allow songs from the servers the list names.
    Allow,
}

impl App {
    /// Opens the window on a list, or else on the one shown last.
    pub(super) fn open_set_list(&mut self, file: Option<PathBuf>) {
        let last = self.prefs.set_list.clone().filter(|p| p.exists());
        let Some(path) = file.or(last).or_else(unnamed) else {
            return;
        };
        // The unnamed list doesn't exist before its first song.
        let list = if path.exists() {
            SetList::load(&path)
        } else {
            Ok(SetList::default())
        };
        match list {
            Ok(list) => {
                self.remember_set_list(&path);
                self.tools.set_list = Some(SetListWindow {
                    list,
                    path,
                    selected: 0,
                });
            }
            Err(e) => {
                self.status = super::notice::failed(format!("Couldn't open the set list: {e}"))
            }
        }
    }

    fn remember_set_list(&mut self, path: &Path) {
        if self.prefs.set_list.as_deref() != Some(path) {
            self.prefs.set_list = Some(path.to_path_buf());
            if self.demo.screenshot.is_none() {
                self.prefs.save();
            }
        }
    }

    fn save_set_list(&mut self) {
        if let Some(w) = &self.tools.set_list
            && self.demo.screenshot.is_none()
            && let Err(e) = w.list.save(&w.path)
        {
            self.status = super::notice::failed(format!("Couldn't save the set list: {e}"));
        }
    }

    /// Adds songs to the end of the list. The selection stays, so that a new list starts
    /// from its first song.
    pub(super) fn add_to_set_list(&mut self, songs: Vec<PathBuf>) {
        // Chosen by the person, so their servers are allowed.
        let hosts: Vec<String> = songs
            .iter()
            .filter_map(|s| setlist::network_host(s))
            .collect();
        self.allow_hosts(hosts);
        let Some(w) = &mut self.tools.set_list else {
            return;
        };
        w.list.songs.extend(
            songs
                .into_iter()
                .filter(|s| setlist::is_song_path(s))
                .map(|s| super::full_path(&s)),
        );
        self.save_set_list();
    }

    fn allow_hosts(&mut self, hosts: Vec<String>) {
        let mut changed = false;
        for host in hosts {
            if !self.prefs.network_hosts.contains(&host) {
                self.prefs.network_hosts.push(host);
                changed = true;
            }
        }
        if changed && self.demo.screenshot.is_none() {
            self.prefs.save();
        }
    }

    /// The servers the list names that haven't been allowed, each once.
    fn waiting_hosts(&self) -> Vec<String> {
        let Some(w) = &self.tools.set_list else {
            return vec![];
        };
        let mut hosts: Vec<String> = w
            .list
            .songs
            .iter()
            .filter_map(|s| setlist::waits_for_leave(s, &w.path, &self.prefs.network_hosts))
            .collect();
        hosts.sort();
        hosts.dedup();
        hosts
    }

    /// Stage mode with the list from the selected song on. All the songs are read first, so
    /// that a missing one is found out now and not in the middle of playing.
    pub(super) fn start_set_list(&mut self, ctx: &Context) {
        let waiting = self.waiting_hosts();
        if !waiting.is_empty() {
            self.refuse(format!("The list names songs on a network that you haven't allowed: {}. Press Allow in the Set List window if you trust it.", waiting.join(", ")));
            return;
        }
        let Some(w) = &self.tools.set_list else {
            return;
        };
        let mut songs = vec![];
        let mut bad = vec![];
        for p in w.list.songs.iter().skip(w.selected) {
            match setlist::load_song(p) {
                Ok(c) => songs.push(c),
                Err(_) => bad.push(stem(p)),
            }
        }
        if !bad.is_empty() {
            self.refuse(format!("These songs can't be read: {}. Remove them from the set list, or add them again from where they are now.", bad.join(", ")));
            return;
        }
        self.start_stage(ctx, songs);
    }

    fn set_list_action(&mut self, ctx: &Context, what: Do) {
        match what {
            Do::Start => self.start_set_list(ctx),
            Do::Allow => {
                let hosts = self.waiting_hosts();
                self.allow_hosts(hosts);
            }
            Do::AddOpen => {
                if let Some(p) = self.doc.path.clone() {
                    self.add_to_set_list(vec![p]);
                }
            }
            Do::Move(dir) => {
                if let Some(w) = &mut self.tools.set_list {
                    w.selected = w.list.move_song(w.selected, dir);
                }
                self.save_set_list();
            }
            Do::Remove => {
                if let Some(w) = &mut self.tools.set_list
                    && w.selected < w.list.songs.len()
                {
                    w.list.songs.remove(w.selected);
                    w.selected = w.selected.min(w.list.songs.len().saturating_sub(1));
                }
                self.save_set_list();
            }
            // The rest ask for files, which never happens while taking a picture.
            _ if self.demo.screenshot.is_some() => {}
            Do::AddFiles => {
                let mut kinds = vec![crate::chart::EXT];
                kinds.extend(crate::chordpro::EXTS);
                if let Some(files) = self
                    .file_dialog()
                    .set_title("Add Songs")
                    .add_filter("Chord charts and ChordPro files", &kinds)
                    .pick_files()
                {
                    self.add_to_set_list(files);
                }
            }
            Do::Open => {
                if let Some(p) = self
                    .file_dialog()
                    .add_filter("Set lists", &[setlist::EXT])
                    .pick_file()
                {
                    self.open_set_list(Some(p));
                }
            }
            Do::New | Do::SaveAs => {
                let title = if what == Do::New {
                    "New Set List"
                } else {
                    "Save Set List As"
                };
                let picked = self
                    .file_dialog()
                    .set_title(title)
                    .add_filter("Set lists", &[setlist::EXT])
                    .set_file_name(format!("Set list.{}", setlist::EXT))
                    .save_file();
                let Some(p) = picked else { return };
                let p = if setlist::is_set_list_path(&p) {
                    p
                } else {
                    p.with_extension(setlist::EXT)
                };
                if let Some(w) = &mut self.tools.set_list {
                    if what == Do::New {
                        w.list = SetList::default();
                        w.selected = 0;
                    }
                    w.path = p.clone();
                }
                self.save_set_list();
                self.remember_set_list(&p);
            }
        }
    }

    pub(super) fn set_list_window(&mut self, ctx: &Context) {
        let open_chart =
            self.doc.chart.is_some() && self.doc.path.as_deref().is_some_and(setlist::is_song_path);
        let waiting = self.waiting_hosts();
        let allowed = self.prefs.network_hosts.clone();
        // MIDI switches move the selection, unless a question or Preferences is in front.
        let turns = std::mem::take(&mut self.midi_in.turns);
        let turns = if self.pending.is_some() {
            vec![]
        } else {
            turns
        };
        let Some(w) = &mut self.tools.set_list else {
            return;
        };
        let was = w.selected;
        for forward in turns {
            let last = w.list.songs.len().saturating_sub(1);
            w.selected = if forward {
                (w.selected + 1).min(last)
            } else {
                w.selected.saturating_sub(1)
            };
        }
        let moved = w.selected != was;
        let name = if Some(&w.path) == unnamed().as_ref() {
            "Not named yet".to_string()
        } else {
            stem(&w.path)
        };
        let mut open = true;
        let mut action = None;
        let button = |ui: &mut egui::Ui, on: bool, text: &str| {
            ui.add_enabled(
                on,
                egui::Button::new(RichText::new(text).size(15.0)).min_size(Vec2::new(0.0, 28.0)),
            )
        };
        egui::Window::new("Set List")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(name).size(18.0).strong())
                        .on_hover_text(w.path.display().to_string());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if button(ui, true, "Save As\u{2026}")
                            .on_hover_text("Keep this list under a new name")
                            .clicked()
                        {
                            action = Some(Do::SaveAs);
                        }
                        if button(ui, true, "Open\u{2026}").clicked() {
                            action = Some(Do::Open);
                        }
                        if button(ui, true, "New\u{2026}")
                            .on_hover_text("Name a new, empty list")
                            .clicked()
                        {
                            action = Some(Do::New);
                        }
                    });
                });
                ui.separator();
                ui.set_width(500.0);
                // Room for several songs, less in a small window.
                let rows = (ui.ctx().content_rect().height() - 360.0).clamp(120.0, 320.0);
                egui::ScrollArea::vertical()
                    .id_salt("set-list")
                    .min_scrolled_height(rows)
                    .max_height(rows)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if w.list.songs.is_empty() {
                            ui.label(
                                RichText::new("No songs yet. Add chord charts or ChordPro files.")
                                    .size(15.0)
                                    .weak(),
                            );
                        }
                        for (i, song) in w.list.songs.iter().enumerate() {
                            // A server not allowed isn't even asked whether the file is there.
                            let held = setlist::waits_for_leave(song, &w.path, &allowed).is_some();
                            let there = !held && song.exists();
                            let note = if held {
                                "  (on a network: not opened)"
                            } else if there {
                                ""
                            } else {
                                "  (file not found)"
                            };
                            let mut text =
                                RichText::new(format!("{}.  {}{note}", i + 1, stem(song)))
                                    .size(17.0);
                            if !there {
                                text = text.color(Color32::from_rgb(240, 160, 80));
                            }
                            let row = ui
                                .selectable_label(w.selected == i, text)
                                .on_hover_text(song.display().to_string());
                            if moved && w.selected == i {
                                row.scroll_to_me(None);
                            }
                            if row.clicked() {
                                w.selected = i;
                            }
                            if row.double_clicked() {
                                w.selected = i;
                                action = Some(Do::Start);
                            }
                        }
                    });
                if !waiting.is_empty() {
                    ui.separator();
                    ui.colored_label(
                        Color32::from_rgb(240, 160, 80),
                        format!(
                            "This list has songs on {}. Opening them signs in to that computer.",
                            waiting.join(", ")
                        ),
                    );
                    if button(ui, true, "Allow")
                        .on_hover_text("Only if you know and trust it. Adua remembers your answer.")
                        .clicked()
                    {
                        action = Some(Do::Allow);
                    }
                }
                ui.separator();
                let (n, sel) = (w.list.songs.len(), w.selected);
                ui.horizontal(|ui| {
                    if button(ui, true, "Add Songs\u{2026}").clicked() {
                        action = Some(Do::AddFiles);
                    }
                    if button(ui, open_chart, "Add Open Chart")
                        .on_disabled_hover_text("Open a saved chord chart first")
                        .clicked()
                    {
                        action = Some(Do::AddOpen);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if button(ui, n > 0, "Remove")
                            .on_hover_text("Take the song off the list (its file stays)")
                            .clicked()
                        {
                            action = Some(Do::Remove);
                        }
                        if button(ui, sel + 1 < n, "Down").clicked() {
                            action = Some(Do::Move(1));
                        }
                        if button(ui, sel > 0 && n > 0, "Up").clicked() {
                            action = Some(Do::Move(-1));
                        }
                    });
                });
                ui.add_space(6.0);
                let start = if sel > 0 {
                    format!("\u{25B6}  Start Stage Mode at Song {}", sel + 1)
                } else {
                    "\u{25B6}  Start Stage Mode".to_string()
                };
                let start = egui::Button::new(RichText::new(start).size(17.0).strong())
                    .fill(super::panels::BLUE)
                    .min_size(Vec2::new(ui.available_width(), 36.0));
                if ui.add_enabled(n > 0, start).clicked() {
                    action = Some(Do::Start);
                }
            });
        if !open || super::widgets::escape_pressed(ctx) {
            self.tools.set_list = None;
        }
        if let Some(a) = action {
            self.set_list_action(ctx, a);
        }
    }
}
