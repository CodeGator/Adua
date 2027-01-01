//! Help > Check for Updates...: asks GitHub which release of Adua is the newest
//! and says whether this copy is up to date. It looks when the person asks, or at start
//! when they chose so in Preferences > General (then the window only appears if there is
//! a newer version). Nothing about the person or their files is sent.
//! An installed Windows copy can then update itself, when the person says so ("Update now";
//! see `updater.rs`).
//! The web request goes through the `curl` program that comes with Windows, macOS and
//! most Linux systems, on a separate thread so the window never freezes.

use super::{App, Pending};
use crate::updater::{self, Package, Ready, Scope, UpdateError};
use egui::{Align2, Color32, RichText, Vec2};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};

/// Where the newest release is announced.
const LATEST_RELEASE: &str = "https://api.github.com/repos/CodeGator/Adua/releases/latest";
/// The page to open when there is no better link.
const RELEASES_PAGE: &str = "https://github.com/CodeGator/Adua/releases";

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// This copy is the newest (or newer: a build made before the release).
    UpToDate { latest: String },
    /// A newer release exists.
    Newer {
        latest: String,
        url: String,
        notes: String,
        package: Option<Package>,
    },
    /// Nothing has been published yet.
    NoReleases,
    /// The check couldn't be done (offline, blocked, no curl...).
    Failed(String),
}

#[derive(Default)]
pub struct UpdateState {
    pub open: bool,
    checking: bool,
    /// A check started by itself: the window opens only for a newer version.
    quiet: bool,
    outcome: Option<Outcome>,
    rx: Option<Receiver<Outcome>>,
    /// Set when this copy was installed, so it can update itself.
    scope: Option<Scope>,
    download: Option<Download>,
    /// Why the last try to update didn't go ahead.
    problem: Option<String>,
    /// Downloaded and checked: installed as Adua closes.
    ready: Option<Ready>,
}

/// An update on its way down.
struct Download {
    size: u64,
    got: u64,
    cancel: Arc<AtomicBool>,
    rx: Receiver<Progress>,
}

enum Progress {
    Got(u64),
    Done(Result<Ready, UpdateError>),
}

/// The installer of release `latest` among the answer's files, if it and the checksums are there.
fn package_of(release: &serde_json::Value, latest: &str) -> Option<Package> {
    // The version goes into a file name.
    if !latest
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        return None;
    }
    let assets = release.get("assets")?.as_array()?;
    let find = |name: &str| {
        let asset = assets
            .iter()
            .find(|a| a.get("name").and_then(|n| n.as_str()) == Some(name))?;
        let url = asset
            .get("browser_download_url")?
            .as_str()
            .filter(|u| u.starts_with(updater::DOWNLOADS))?;
        Some((
            url.to_string(),
            asset
                .get("size")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0),
        ))
    };
    let name = format!("adua-{latest}-windows-x64.msi");
    let (url, size) = find(&name)?;
    let (sums_url, _) = find(updater::SUMS)?;
    let (signature_url, _) = find(updater::SIGNATURE)?;
    Some(Package {
        name,
        url,
        sums_url,
        signature_url,
        size,
    })
}

/// "v1.2.3" / "1.2.3-beta" -> [1, 2, 3]; missing or odd parts count as 0.
fn version_parts(v: &str) -> Vec<u64> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let v = v.split(['-', '+']).next().unwrap_or("");
    let mut parts: Vec<u64> = v
        .split('.')
        .map(|p| p.trim().parse().unwrap_or(0))
        .collect();
    while parts.len() < 3 {
        parts.push(0);
    }
    parts
}

/// Is `latest` a higher version than `current`?
pub fn is_newer(latest: &str, current: &str) -> bool {
    version_parts(latest) > version_parts(current)
}

/// Reads GitHub's answer for "the latest release" and compares it with `current`.
pub fn read_release(json: &str, current: &str) -> Outcome {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return Outcome::Failed("GitHub's answer wasn't something Adua understands.".into());
    };
    let Some(tag) = v.get("tag_name").and_then(|t| t.as_str()) else {
        // A repository without releases answers "Not Found".
        return if v.get("message").and_then(|m| m.as_str()) == Some("Not Found") {
            Outcome::NoReleases
        } else {
            Outcome::Failed(
                v.get("message")
                    .and_then(|m| m.as_str())
                    .unwrap_or("GitHub's answer had no version in it.")
                    .to_string(),
            )
        };
    };
    let latest = tag.trim_start_matches(['v', 'V']).to_string();
    if is_newer(&latest, current) {
        let url = v
            .get("html_url")
            .and_then(|u| u.as_str())
            .filter(|u| u.starts_with("https://github.com/"))
            .unwrap_or(RELEASES_PAGE)
            .to_string();
        let notes = v.get("body").and_then(|b| b.as_str()).unwrap_or("").trim();
        let notes: String = notes.chars().take(600).collect();
        let package = package_of(&v, &latest);
        Outcome::Newer {
            latest,
            url,
            notes,
            package,
        }
    } else {
        Outcome::UpToDate { latest }
    }
}

/// Fetches the page with `curl`.
fn fetch(url: &str) -> Result<String, String> {
    let mut cmd = std::process::Command::new(crate::programs::curl());
    // "--disable" comes first: the person's .curlrc is left out. Only https, also
    // after a redirect, and no more than a release's description can be.
    cmd.args([
        "--disable",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--max-filesize",
        "10485760",
    ])
    .args(["--silent", "--location", "--max-time", "15"])
    .args(["--header", "Accept: application/vnd.github+json"])
    .args(["--header", "User-Agent: Adua"])
    .arg(url);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window flashing up
    }
    let out = cmd
        .output()
        .map_err(|_| "Adua couldn't start the program it uses to go online (curl).".to_string())?;
    if !out.status.success() {
        return Err("Couldn't reach GitHub. Check the internet connection and try again.".into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Opens a web page in the person's browser.
fn open_page(url: &str) {
    #[cfg(windows)]
    let r = std::process::Command::new(crate::programs::opener())
        .arg(url)
        .spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(url).spawn();
    #[cfg(not(any(windows, target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(url).spawn();
    let _ = r;
}

impl App {
    /// Help > Check for Updates...: opens the window and starts looking.
    pub(super) fn check_for_updates(&mut self, ctx: &egui::Context) {
        self.help.update.problem = None;
        self.help.update.open = true;
        self.help.update.quiet = false;
        self.start_check(ctx);
    }

    /// The check at start (Preferences > General > Look for a new version).
    pub(super) fn check_for_updates_quietly(&mut self, ctx: &egui::Context) {
        self.help.update.quiet = true;
        self.start_check(ctx);
    }

    fn start_check(&mut self, ctx: &egui::Context) {
        if self.help.update.checking {
            return;
        }
        self.help.update.checking = true;
        self.help.update.outcome = None;
        self.help.update.scope = updater::installed_scope();
        let (tx, rx) = channel();
        self.help.update.rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let outcome = match fetch(LATEST_RELEASE) {
                Ok(body) => read_release(&body, env!("CARGO_PKG_VERSION")),
                Err(e) => Outcome::Failed(e),
            };
            let _ = tx.send(outcome);
            ctx.request_repaint();
        });
    }

    /// "Update now": fetches the installer on a thread of its own.
    fn start_download(&mut self, ctx: &egui::Context, package: Package, scope: Scope) {
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = channel();
        self.help.update.problem = None;
        // A server an AI app is running holds the program file, as an open window does.
        crate::mcp::ask_to_stop();
        self.help.update.download = Some(Download {
            size: package.size,
            got: 0,
            cancel: cancel.clone(),
            rx,
        });
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let progress = |got| {
                let _ = tx.send(Progress::Got(got));
                ctx.request_repaint();
            };
            let done = updater::download(&package, scope, &cancel, &progress);
            let _ = tx.send(Progress::Done(done));
            ctx.request_repaint();
        });
    }

    /// Takes in what the download has done, and once it is ready asks to quit.
    fn follow_update(&mut self, ctx: &egui::Context) {
        // Quitting was called off (a question about unsaved changes was cancelled, or saving
        // failed): the update is too.
        if self.help.update.ready.is_some() && self.pending.is_none() && !self.win.quitting {
            self.help.update.ready = None;
            self.status = "The update was cancelled; nothing was changed.".into();
        }
        let Some(download) = &mut self.help.update.download else {
            return;
        };
        let mut done = None;
        while let Ok(p) = download.rx.try_recv() {
            match p {
                Progress::Got(got) => download.got = got,
                Progress::Done(d) => done = Some(d),
            }
        }
        let Some(done) = done else { return };
        let cancelled = download.cancel.load(Ordering::Relaxed);
        self.help.update.download = None;
        match done {
            _ if cancelled => {}
            Err(why) => self.help.update.problem = Some(why.to_string()),
            Ok(_) if updater::others_running() => {
                self.help.update.problem = Some(
                    "Another Adua window, or an AI app using Adua, is still open. Close it, then click Update now again."
                        .into(),
                );
            }
            Ok(_) if self.job.is_some() => {
                self.help.update.problem =
                    Some("Adua is busy. When it has finished, click Update now again.".into());
            }
            Ok(ready) => {
                self.help.update.open = false;
                self.help.update.ready = Some(ready);
                self.request(Pending::Quit);
                if self.win.quitting {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    /// Called as the window closes for good. False when a waiting update couldn't be started,
    /// so Adua should stay open and say so.
    pub(super) fn install_waiting_update(&mut self) -> bool {
        let Some(ready) = self.help.update.ready.take() else {
            return true;
        };
        match updater::start_helper(&ready) {
            Ok(()) => true,
            Err(e) => {
                self.win.quitting = false;
                self.help.update.open = true;
                self.help.update.problem = Some(format!("The update couldn't be started: {e}"));
                false
            }
        }
    }

    /// At the start after an update: says how it went (`code` is the installer's).
    pub(super) fn after_update(&mut self, code: i32) {
        let version = env!("CARGO_PKG_VERSION");
        self.status = match updater::failure(code) {
            None => format!("Adua was updated. This is version {version}."),
            Some(why) => super::notice::failed(format!(
                "The update wasn't installed: {why}. This is still Adua {version}."
            )),
        };
    }

    /// For tests: a download that has just finished well.
    #[cfg(test)]
    pub(super) fn finish_a_download(&mut self) {
        let (tx, rx) = channel();
        let _ = tx.send(Progress::Done(Ok(Ready::sample())));
        self.help.update.download = Some(Download {
            size: 1,
            got: 1,
            cancel: Arc::default(),
            rx,
        });
    }

    /// For tests: whether an update waits for Adua to close, and why one didn't go ahead.
    #[cfg(test)]
    pub(super) fn update_state(&self) -> (bool, Option<&str>) {
        (
            self.help.update.ready.is_some(),
            self.help.update.problem.as_deref(),
        )
    }

    pub(super) fn update_window(&mut self, ctx: &egui::Context) {
        self.follow_update(ctx);
        if let Some(Ok(o)) = self.help.update.rx.as_ref().map(|rx| rx.try_recv()) {
            self.help.update.outcome = Some(o);
            self.help.update.checking = false;
            self.help.update.rx = None;
            if self.help.update.quiet
                && matches!(self.help.update.outcome, Some(Outcome::Newer { .. }))
            {
                self.help.update.open = true;
            }
        }
        if !self.help.update.open {
            return;
        }
        let mut open = true;
        let mut again = false;
        let mut go: Option<String> = None;
        let mut install: Option<(Package, Scope)> = None;
        let mut stop = false;
        egui::Window::new("Check for Updates")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .fixed_size(Vec2::new(super::widgets::DIALOG_W, 0.0))
            .constrain(true)
            .show(ctx, |ui| {
                let current = env!("CARGO_PKG_VERSION");
                ui.label(
                    RichText::new(format!("You have Adua {current}."))
                        .color(Color32::from_gray(200)),
                );
                ui.add_space(8.0);
                match &self.help.update.outcome {
                    None => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Looking for a newer version...");
                        });
                    }
                    Some(Outcome::UpToDate { latest }) => {
                        ui.label(
                            RichText::new(format!(
                                "Adua is up to date (the newest version is {latest})."
                            ))
                            .color(Color32::from_rgb(110, 200, 130)),
                        );
                    }
                    Some(Outcome::Newer {
                        latest,
                        url,
                        notes,
                        package,
                    }) => {
                        ui.label(
                            RichText::new(format!("A new version is available: Adua {latest}."))
                                .strong()
                                .color(Color32::from_rgb(240, 180, 80)),
                        );
                        if !notes.is_empty() {
                            ui.add_space(6.0);
                            egui::ScrollArea::vertical()
                                .max_height(140.0)
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(notes.as_str())
                                            .size(12.5)
                                            .color(Color32::from_gray(170)),
                                    );
                                });
                        }
                        ui.add_space(8.0);
                        if let Some(d) = &self.help.update.download {
                            let part = if d.size > 0 {
                                crate::num::single(d.got as f64 / d.size as f64)
                            } else {
                                0.0
                            };
                            ui.add(
                                egui::ProgressBar::new(part.min(1.0))
                                    .show_percentage()
                                    .text("Downloading..."),
                            );
                            stop = ui.button("Cancel").clicked();
                        } else {
                            ui.horizontal(|ui| {
                                if let (Some(package), Some(scope)) =
                                    (package, self.help.update.scope)
                                    && ui
                                        .button("Update now")
                                        .on_hover_text(
                                            "Downloads and installs it, then starts Adua again",
                                        )
                                        .clicked()
                                {
                                    install = Some((package.clone(), scope));
                                }
                                if ui.button("Open the download page").clicked() {
                                    go = Some(url.clone());
                                }
                            });
                        }
                        if let Some(why) = &self.help.update.problem {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(why.as_str()).color(Color32::from_rgb(230, 120, 110)),
                            );
                        }
                    }
                    Some(Outcome::NoReleases) => {
                        ui.label(
                            "No version has been published yet, so there is nothing newer to get.",
                        );
                    }
                    Some(Outcome::Failed(why)) => {
                        ui.label(
                            RichText::new(why.as_str()).color(Color32::from_rgb(230, 120, 110)),
                        );
                    }
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let idle = !self.help.update.checking && self.help.update.download.is_none();
                    if ui
                        .add_enabled(idle, egui::Button::new("Check again"))
                        .clicked()
                    {
                        again = true;
                    }
                    if ui.button("Close").clicked() {
                        self.help.update.open = false;
                    }
                });
            });
        if !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.help.update.open = false;
        }
        if let Some(u) = go {
            open_page(&u);
        }
        if let Some((package, scope)) = install {
            self.start_download(ctx, package, scope);
        }
        // Closing the window calls the download off too.
        if (stop || !self.help.update.open)
            && let Some(d) = &self.help.update.download
        {
            d.cancel.store(true, Ordering::Relaxed);
        }
        if again {
            self.check_for_updates(ctx);
        }
    }

    /// For pictures and tests: shows the window with a ready-made answer.
    pub(super) fn show_update_outcome(&mut self, o: Outcome) {
        self.help.update.open = true;
        self.help.update.checking = false;
        self.help.update.outcome = Some(o);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number_not_by_text() {
        assert!(is_newer("0.10.0", "0.9.0"));
        assert!(is_newer("v1.0.0", "0.4.0"));
        assert!(!is_newer("0.4.0", "0.4.0"));
        assert!(!is_newer("0.3.9", "0.4.0"));
        assert!(!is_newer("0.4.0-beta", "0.4.0"));
        assert!(is_newer("0.4.1", "0.4"));
    }

    #[test]
    fn a_release_answer_says_newer_or_up_to_date() {
        let newer = r#"{"tag_name":"v0.5.0","html_url":"https://github.com/CodeGator/Adua/releases/tag/v0.5.0","body":"New things"}"#;
        match read_release(newer, "0.4.0") {
            Outcome::Newer {
                latest,
                url,
                notes,
                package,
            } => {
                assert_eq!(package, None, "no files are listed");
                assert_eq!(latest, "0.5.0");
                assert!(url.ends_with("v0.5.0"));
                assert_eq!(notes, "New things");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(
            read_release(newer, "0.5.0"),
            Outcome::UpToDate {
                latest: "0.5.0".into()
            }
        );
    }

    #[test]
    fn the_installer_is_offered_only_with_its_checksums_and_from_adua_s_releases() {
        let answer = |base: &str, files: &[&str]| {
            let assets: Vec<String> = files
                .iter()
                .map(|f| {
                    format!(
                        r#"{{"name":"{f}","size":7,"browser_download_url":"{base}v0.5.0/{f}"}}"#
                    )
                })
                .collect();
            let json = format!(r#"{{"tag_name":"v0.5.0","assets":[{}]}}"#, assets.join(","));
            match read_release(&json, "0.4.0") {
                Outcome::Newer { package, .. } => package,
                other => panic!("{other:?}"),
            }
        };
        let both = [
            "adua-0.5.0-windows-x64.msi",
            updater::SUMS,
            updater::SIGNATURE,
        ];
        let found = answer(updater::DOWNLOADS, &both).expect("a package");
        assert_eq!((found.name.as_str(), found.size), (both[0], 7));
        assert!(found.sums_url.ends_with(updater::SUMS));
        assert!(found.signature_url.ends_with(updater::SIGNATURE));
        assert_eq!(answer(updater::DOWNLOADS, &both[..1]), None, "no checksums");
        assert_eq!(answer(updater::DOWNLOADS, &both[..2]), None, "not signed");
        assert_eq!(answer("https://example.com/", &both), None, "elsewhere");
    }

    #[test]
    fn odd_answers_are_explained_not_crashed_on() {
        assert_eq!(
            read_release(r#"{"message":"Not Found"}"#, "0.4.0"),
            Outcome::NoReleases
        );
        assert!(matches!(
            read_release("<html>", "0.4.0"),
            Outcome::Failed(_)
        ));
        assert!(
            matches!(read_release(r#"{"message":"API rate limit exceeded"}"#, "0.4.0"), Outcome::Failed(m) if m.contains("rate limit"))
        );
        // A link that isn't on GitHub is never opened.
        let odd = r#"{"tag_name":"v9.0.0","html_url":"https://example.com/x"}"#;
        assert!(
            matches!(read_release(odd, "0.4.0"), Outcome::Newer { url, .. } if url.starts_with("https://github.com/"))
        );
    }
}
