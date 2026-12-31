//! File > Batch Converter: turns many song files into another format at once
//! (Guitar Pro .gp/.gpx/.gp5, MIDI, MusicXML, ASCII tab or PDF), saved next to
//! each file or in one folder. Scores only: chord charts aren't converted.

use super::App;
use crate::render::PrintSpec;
use egui::{Align2, Color32, RichText, Vec2};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// Formats the converter can write: (name shown, file extension).
pub const FORMATS: [(&str, &str); 7] = [
    ("Guitar Pro (.gp)", "gp"),
    ("Guitar Pro 6 (.gpx)", "gpx"),
    ("Guitar Pro 5 (.gp5)", "gp5"),
    ("MIDI (.mid)", "mid"),
    ("MusicXML (.musicxml)", "musicxml"),
    ("ASCII tab (.txt)", "txt"),
    ("PDF (.pdf)", "pdf"),
];

/// Song files the converter can read.
pub const READS: [&str; 14] = [
    "gp", "gpx", "gp3", "gp4", "gp5", "ptb", "tef", "mid", "midi", "musicxml", "xml", "mxl", "txt",
    "tab",
];

/// What happened to one file: its name, and the new file's or why there is none.
pub type Outcome = (String, Result<String, String>);

#[derive(Default)]
pub struct BatchDlg {
    pub files: Vec<PathBuf>,
    pub format: usize,
    /// Save everything here; None: next to each file.
    pub folder: Option<PathBuf>,
    /// Write over files that are already there (never over one being converted).
    pub replace: bool,
    /// What happened to each file: (file name, Ok(new file) or Err(why)).
    pub results: Vec<Outcome>,
    /// A conversion under way: its results as they come, and how many there will be.
    /// Dropping it (closing the window) stops after the file in hand.
    pub job: Option<(Receiver<Outcome>, usize)>,
}

/// A path's file name, as the window shows it.
fn short(p: &Path) -> String {
    p.file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
}

fn readable(p: &Path) -> bool {
    p.extension()
        .map(|e| READS.contains(&e.to_string_lossy().to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Whether two paths name the same file, however they are spelled.
fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// The new file's name as the window lists it, with what a Guitar Pro 5 file left behind.
fn made(from: &Path, to: &Path, ext: &str) -> String {
    let lost = if ext == "gp5" {
        crate::fileio::load_song(from)
            .map(|song| crate::fileio::gp5_losses(&song))
            .unwrap_or_default()
    } else {
        vec![]
    };
    if lost.is_empty() {
        short(to)
    } else {
        format!("{} (not kept: {})", short(to), lost.join(", "))
    }
}

/// Converts several files in turn; what became of each goes to `report`, in
/// order, which says whether to go on. A file of the list is never written over,
/// nor is one written earlier in the same run.
pub fn convert_each(
    files: &[PathBuf],
    ext: &str,
    folder: Option<&Path>,
    replace: bool,
    report: &mut dyn FnMut(&Path, Result<PathBuf, String>) -> bool,
) {
    let mut written: Vec<PathBuf> = vec![];
    for f in files {
        let done = convert(f, ext, folder, replace, &|dst| {
            if files.iter().any(|s| s != f && same_file(s, dst)) {
                Some("one of the files being converted")
            } else if written.iter().any(|w| same_file(w, dst)) {
                Some("already made from another file of this list")
            } else {
                None
            }
        });
        if let Ok(dst) = &done {
            written.push(dst.clone());
        }
        if !report(f, done) {
            break;
        }
    }
}

/// Converts one file; returns the new file's path. A file already there is left
/// alone unless `replace` is set, and always when `kept` gives a reason.
fn convert(
    src: &Path,
    ext: &str,
    folder: Option<&Path>,
    replace: bool,
    kept: &dyn Fn(&Path) -> Option<&'static str>,
) -> Result<PathBuf, String> {
    let song = crate::fileio::load_song(src)?;
    let stem = src
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Untitled".into());
    let dir = folder
        .map(|f| f.to_path_buf())
        .or_else(|| src.parent().map(|p| p.to_path_buf()))
        .unwrap_or_default();
    let dst = dir.join(format!("{stem}.{ext}"));
    // Also true of "Song.GP" and "Song.gp" where names ignore capitals.
    if dst == src || same_file(&dst, src) {
        return Err("it is already in this format here (choose another folder)".into());
    }
    let name = dst
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    if let Some(why) = kept(&dst) {
        return Err(format!("{name} is {why}"));
    }
    if !replace && dst.try_exists().map_err(|e| e.to_string())? {
        return Err(format!("{name} is already there"));
    }
    if ext == "pdf" {
        let mut shown: Vec<usize> = (0..song.tracks.len())
            .filter(|&i| song.tracks[i].visible)
            .collect();
        if shown.is_empty() {
            shown = (0..song.tracks.len()).collect();
        }
        let spec = PrintSpec {
            song: &song,
            shown,
            track: 0,
            notation: crate::score::Notation::Both,
            ink: &[],
        };
        let pages: Vec<usize> = (0..spec.pages()).collect();
        let imgs = crate::render::render_pages(&spec, &pages, 200.0, false);
        let (w, h) = spec.page_mm();
        crate::safefile::write(&dst, crate::render::pdf(&imgs, w, h, &song.title))
            .map_err(|e| e.to_string())?;
    } else {
        crate::fileio::export_song(&song, &dst)?;
    }
    Ok(dst)
}

impl App {
    pub(super) fn open_batch(&mut self) {
        if self.tools.batch.is_none() {
            self.tools.batch = Some(BatchDlg::default());
        }
    }

    /// Takes in what the conversion under way has done.
    fn poll_batch(&mut self) {
        let Some(dlg) = &mut self.tools.batch else {
            return;
        };
        let Some((rx, total)) = &dlg.job else { return };
        let total = *total;
        loop {
            match rx.try_recv() {
                Ok(result) => dlg.results.push(result),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => break,
            }
        }
        dlg.job = None;
        let ok = dlg.results.iter().filter(|r| r.1.is_ok()).count();
        self.status = format!("Batch Converter: {ok} of {total} files converted.");
    }

    pub(super) fn batch_window(&mut self, ctx: &egui::Context) {
        self.poll_batch();
        let shot = self.demo.screenshot.is_some();
        let start_dir = self.dialog_dir();
        let Some(dlg) = &mut self.tools.batch else {
            return;
        };
        let mut open = true;
        let mut run = false;
        egui::Window::new("Batch Converter")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(520.0);
                ui.label(
                    RichText::new("Convert many song files to another format at once.")
                        .color(Color32::from_gray(190)),
                );
                ui.add_space(6.0);
                ui.label(RichText::new(format!("Files to convert ({})", dlg.files.len())).strong());
                egui::Frame::new()
                    .fill(Color32::from_rgb(28, 30, 36))
                    .corner_radius(4.0)
                    .inner_margin(egui::Margin::same(6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical()
                            .max_height(170.0)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                if dlg.files.is_empty() {
                                    ui.label(
                                        RichText::new("No files yet: add files or a folder.")
                                            .weak(),
                                    );
                                }
                                let mut remove = None;
                                for (k, f) in dlg.files.iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        if ui
                                            .small_button("\u{2715}")
                                            .on_hover_text("Take this file off the list")
                                            .clicked()
                                        {
                                            remove = Some(k);
                                        }
                                        let name = f
                                            .file_name()
                                            .map(|s| s.to_string_lossy().to_string())
                                            .unwrap_or_default();
                                        ui.label(name).on_hover_text(f.display().to_string());
                                    });
                                }
                                if let Some(k) = remove {
                                    dlg.files.remove(k);
                                }
                            });
                    });
                ui.horizontal(|ui| {
                    if ui.button("Add Files\u{2026}").clicked() && !shot {
                        let mut d = rfd::FileDialog::new().add_filter("Song files", &READS);
                        if let Some(dir) = &start_dir {
                            d = d.set_directory(dir);
                        }
                        for p in d.pick_files().unwrap_or_default() {
                            if !dlg.files.contains(&p) {
                                dlg.files.push(p);
                            }
                        }
                    }
                    if ui
                        .button("Add Folder\u{2026}")
                        .on_hover_text("Every song file in a folder")
                        .clicked()
                        && !shot
                    {
                        let mut d = rfd::FileDialog::new();
                        if let Some(dir) = &start_dir {
                            d = d.set_directory(dir);
                        }
                        if let Some(dir) = d.pick_folder() {
                            let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
                                .map(|r| {
                                    r.filter_map(|e| e.ok().map(|e| e.path()))
                                        .filter(|p| p.is_file() && readable(p))
                                        .collect()
                                })
                                .unwrap_or_default();
                            found.sort();
                            for p in found {
                                if !dlg.files.contains(&p) {
                                    dlg.files.push(p);
                                }
                            }
                        }
                    }
                    if ui
                        .add_enabled(!dlg.files.is_empty(), egui::Button::new("Clear"))
                        .clicked()
                    {
                        dlg.files.clear();
                        dlg.results.clear();
                    }
                });
                ui.add_space(6.0);
                egui::Grid::new("batch")
                    .num_columns(2)
                    .spacing(Vec2::new(10.0, 8.0))
                    .show(ui, |ui| {
                        ui.label("Convert to:");
                        egui::ComboBox::from_id_salt("batch-format")
                            .width(220.0)
                            .selected_text(FORMATS[dlg.format].0)
                            .show_ui(ui, |ui| {
                                for (k, (name, _)) in FORMATS.iter().enumerate() {
                                    ui.selectable_value(&mut dlg.format, k, *name);
                                }
                            });
                        ui.end_row();
                        ui.label("Save in:");
                        ui.vertical(|ui| {
                            let mut here = dlg.folder.is_none();
                            if ui.radio(here, "The same folder as each file").clicked() {
                                here = true;
                                dlg.folder = None;
                            }
                            ui.horizontal(|ui| {
                                if ui.radio(!here, "This folder:").clicked() && dlg.folder.is_none()
                                {
                                    dlg.folder = start_dir.clone();
                                }
                                let shown = dlg
                                    .folder
                                    .as_ref()
                                    .map(|f| f.display().to_string())
                                    .unwrap_or_else(|| "(none chosen)".into());
                                ui.add(egui::Label::new(RichText::new(&shown).weak()).truncate())
                                    .on_hover_text(&shown);
                                if ui.button("Choose\u{2026}").clicked() && !shot {
                                    let mut d = rfd::FileDialog::new();
                                    if let Some(dir) = dlg.folder.as_ref().or(start_dir.as_ref()) {
                                        d = d.set_directory(dir);
                                    }
                                    if let Some(f) = d.pick_folder() {
                                        dlg.folder = Some(f);
                                    }
                                }
                            });
                        });
                        ui.end_row();
                        ui.label("");
                        ui.checkbox(&mut dlg.replace, "Replace files that are already there")
                            .on_hover_text("The files being converted are never replaced.");
                        ui.end_row();
                    });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let ready = !dlg.files.is_empty() && dlg.job.is_none();
                        if ui
                            .add_enabled(
                                ready,
                                egui::Button::new(RichText::new("Convert").color(Color32::WHITE))
                                    .fill(super::panels::BLUE),
                            )
                            .clicked()
                        {
                            run = true;
                        }
                        if let Some((_, total)) = &dlg.job {
                            ui.label(format!(
                                "Converting {} of {total}\u{2026}",
                                (dlg.results.len() + 1).min(*total)
                            ));
                            ui.spinner();
                        }
                    });
                });
                if !dlg.results.is_empty() {
                    ui.separator();
                    let ok = dlg.results.iter().filter(|r| r.1.is_ok()).count();
                    ui.label(
                        RichText::new(format!("{ok} of {} converted", dlg.results.len())).strong(),
                    );
                    egui::ScrollArea::vertical()
                        .id_salt("batch-results")
                        .max_height(140.0)
                        .show(ui, |ui| {
                            for (name, r) in &dlg.results {
                                match r {
                                    Ok(out) => ui.label(
                                        RichText::new(format!("\u{2714} {name} \u{2192} {out}"))
                                            .color(Color32::from_rgb(120, 200, 130)),
                                    ),
                                    Err(e) => ui.label(
                                        RichText::new(format!("\u{2716} {name}: {e}"))
                                            .color(Color32::from_rgb(235, 120, 110)),
                                    ),
                                };
                            }
                        });
                }
            });
        if run && !shot {
            let ext = FORMATS[dlg.format].1;
            let (files, folder, replace) = (dlg.files.clone(), dlg.folder.clone(), dlg.replace);
            let (tx, rx) = channel();
            dlg.results.clear();
            dlg.job = Some((rx, files.len()));
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                convert_each(
                    &files,
                    ext,
                    folder.as_deref(),
                    replace,
                    &mut |from, done| {
                        let done = done.map(|p| made(from, &p, ext));
                        let sent = tx.send((short(from), done)).is_ok();
                        ctx.request_repaint();
                        sent
                    },
                );
                // The channel closes first, so that the last frame sees the end.
                drop(tx);
                ctx.request_repaint();
            });
        }
        if !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.tools.batch = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("adua-batch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn all(files: &[PathBuf], ext: &str, replace: bool) -> Vec<Result<PathBuf, String>> {
        let mut out = vec![];
        super::convert_each(files, ext, None, replace, &mut |_, done| {
            out.push(done);
            true
        });
        out
    }

    fn one(src: &std::path::Path, ext: &str, replace: bool) -> Result<PathBuf, String> {
        all(&[src.to_path_buf()], ext, replace).remove(0)
    }

    #[test]
    fn converts_between_formats() {
        let d = folder("formats");
        let src = d.join("song.gp");
        crate::fileio::save_song(&crate::model::Song::demo(), &src).unwrap();
        for (_, ext) in super::FORMATS.iter().filter(|f| f.1 != "gp") {
            let out = one(&src, ext, false).unwrap_or_else(|e| panic!("{ext}: {e}"));
            assert!(
                out.exists() && std::fs::metadata(&out).unwrap().len() > 0,
                "{ext}"
            );
        }
        // Converting a file into its own format in its own folder is refused.
        assert!(one(&src, "gp", true).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn files_already_there_are_left_alone_unless_asked() {
        let d = folder("keep");
        let (old, src) = (d.join("song.gp"), d.join("song.gp5"));
        std::fs::write(&old, b"PRECIOUS").unwrap();
        crate::fileio::save_song(&crate::model::Song::demo(), &src).unwrap();
        let why = one(&src, "gp", false).unwrap_err();
        assert!(why.contains("already there"), "{why}");
        assert_eq!(std::fs::read(&old).unwrap(), b"PRECIOUS");
        assert!(one(&src, "gp", true).is_ok());
        assert!(std::fs::read(&old).unwrap() != b"PRECIOUS");
        // A file in the list is kept even when replacing.
        std::fs::write(&old, std::fs::read(&src).unwrap()).unwrap();
        crate::fileio::save_song(&crate::model::Song::demo(), &old).unwrap();
        let before = std::fs::read(&old).unwrap();
        let both = all(&[src, old.clone()], "gp", true);
        assert!(both[0].is_err() && both[1].is_err(), "{both:?}");
        assert_eq!(std::fs::read(&old).unwrap(), before);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn two_files_of_one_name_don_t_write_over_each_other() {
        let d = folder("twins");
        let (a, b) = (d.join("song.gp5"), d.join("song.mid"));
        crate::fileio::save_song(&crate::model::Song::demo(), &a).unwrap();
        crate::fileio::export_song(&crate::model::Song::demo(), &b).unwrap();
        let both = all(&[a, b], "gp", true);
        assert!(both[0].is_ok());
        assert!(
            both[1].as_ref().unwrap_err().contains("another file"),
            "{both:?}"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[test]
    fn capitals_don_t_hide_a_file_from_itself() {
        let d = folder("capitals");
        let up = d.join("Other.GP");
        crate::fileio::save_song(&crate::model::Song::demo(), &d.join("Other.gp")).unwrap();
        std::fs::rename(d.join("Other.gp"), &up).unwrap();
        let before = std::fs::read(&up).unwrap();
        assert!(one(&up, "gp", true).is_err());
        assert_eq!(std::fs::read(&up).unwrap(), before);
        let _ = std::fs::remove_dir_all(&d);
    }
}
