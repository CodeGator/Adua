//! How the MCP server, a program apart, reaches the score open in an Adua window: small files in
//! the `link` folder of the settings folder, which only this person's programs can write.
//!
//! - `<window>.here`: that window is listening. Rewritten every second; holds when the window last
//!   had the keyboard, so that the one used last is the one asked.
//! - `<window>.<asker>.ask`: a request.
//! - `<window>.<asker>.answer`: the window's reply.

use crate::surroundings::settings_dir;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// What a tool is given as its path to mean the score showing in Adua.
pub const OPEN: &str = "open";

/// How often a listening window says it is there.
const BEAT: Duration = Duration::from_secs(1);
/// How often each side looks for the other's file.
const LOOK: Duration = Duration::from_millis(100);
/// A window that hasn't said it is there for this long has gone.
const SILENT: Duration = Duration::from_secs(5);
/// Files left behind are removed once this old.
const OLD: Duration = Duration::from_secs(600);
/// The largest request or reply read.
const MOST_BYTES: u64 = 4 << 20;

/// Whether the arguments ask for the score showing in Adua.
pub fn wants_open(arguments: &Value) -> bool {
    arguments["path"]
        .as_str()
        .is_some_and(|p| p.trim().eq_ignore_ascii_case(OPEN))
}

/// The folder the files are left in.
pub fn folder() -> Option<PathBuf> {
    settings_dir().map(|d| d.join("link"))
}

/// A file's text as JSON, if it is there, whole and not too large.
fn read(file: &Path) -> Option<Value> {
    if fs::metadata(file).ok()?.len() > MOST_BYTES {
        return None;
    }
    serde_json::from_slice(&fs::read(file).ok()?).ok()
}

/// How long ago a file was written; `None` when it isn't there.
fn age(file: &Path) -> Option<Duration> {
    let written = fs::metadata(file).ok()?.modified().ok()?;
    Some(written.elapsed().unwrap_or_default())
}

/// The files in `dir` whose names end in `.ending`, with their names without it.
fn ending(dir: &Path, ending: &str) -> Vec<(String, PathBuf)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return vec![];
    };
    entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let stem = name.strip_suffix(ending)?.strip_suffix('.')?;
            // A file still being written has a name beginning with a full stop.
            (!stem.starts_with('.')).then(|| (stem.to_string(), e.path()))
        })
        .collect()
}

// ------------------------------------------------------------ the window's end

/// One request to the window.
pub struct Request {
    pub tool: String,
    pub arguments: Value,
    answer: PathBuf,
}

impl Request {
    /// A request that will be answered in the file at `answer`.
    pub fn new(tool: &str, arguments: Value, answer: PathBuf) -> Request {
        Request {
            tool: tool.to_string(),
            arguments,
            answer,
        }
    }

    /// Sends the reply: what was done or read, or why not.
    pub fn reply(self, said: &Result<String, String>) {
        let (ok, text) = match said {
            Ok(text) => (true, text),
            Err(text) => (false, text),
        };
        // If it can't be written the asker is told that no reply came.
        let _ = crate::safefile::write(&self.answer, json!({ "ok": ok, "text": text }).to_string());
    }
}

/// Takes a request out of its file.
fn take(ask: &Path) -> Option<Request> {
    let message = read(ask);
    let _ = fs::remove_file(ask);
    let message = message?;
    Some(Request::new(
        message["tool"].as_str()?,
        message["arguments"].clone(),
        ask.with_extension("answer"),
    ))
}

/// A window listening for requests, on a thread of its own so that an idle window hears them.
pub struct Listener {
    stop: Arc<AtomicBool>,
    used: Arc<AtomicU64>,
    requests: Receiver<Request>,
    thread: Option<JoinHandle<()>>,
}

impl Listener {
    /// Starts listening as `window` in `dir`. `wake` is called when a request has come.
    pub fn start(
        dir: &Path,
        window: &str,
        wake: impl Fn() + Send + 'static,
    ) -> std::io::Result<Listener> {
        fs::create_dir_all(dir)?;
        for entry in fs::read_dir(dir)?.flatten() {
            if age(&entry.path()).is_some_and(|a| a > OLD) {
                let _ = fs::remove_file(entry.path());
            }
        }
        let here = dir.join(format!("{window}.here"));
        fs::write(&here, "0")?;
        let stop = Arc::new(AtomicBool::new(false));
        let used = Arc::new(AtomicU64::new(0));
        let (send, requests) = channel();
        let (dir, mine) = (dir.to_path_buf(), format!("{window}."));
        let (stopped, last_used) = (stop.clone(), used.clone());
        let thread = std::thread::Builder::new()
            .name("mcp-link".into())
            .spawn(move || {
                let mut beat = Instant::now();
                let mut told = 0;
                while !stopped.load(Ordering::Relaxed) {
                    let used = last_used.load(Ordering::Relaxed);
                    if used != told || beat.elapsed() >= BEAT {
                        let _ = fs::write(&here, used.to_string());
                        (beat, told) = (Instant::now(), used);
                    }
                    for (name, file) in ending(&dir, "ask") {
                        if name.starts_with(&mine)
                            && let Some(request) = take(&file)
                            && send.send(request).is_ok()
                        {
                            wake();
                        }
                    }
                    std::thread::sleep(LOOK);
                }
                let _ = fs::remove_file(&here);
            })?;
        Ok(Listener {
            stop,
            used,
            requests,
            thread: Some(thread),
        })
    }

    /// Notes that the window has the keyboard now.
    pub fn used(&self) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        self.used.store(now, Ordering::Relaxed);
    }

    /// The next request waiting, if any.
    pub fn next(&self) -> Option<Request> {
        self.requests.try_recv().ok()
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

// ------------------------------------------------------------ the server's end

/// Why no reply came.
#[derive(Debug, PartialEq)]
pub enum Unanswered {
    /// No window is listening.
    NoWindow,
    /// The window went away before it answered.
    Closed,
    /// The time ran out; the window may answer yet.
    Waiting,
}

/// The listening window that had the keyboard last.
fn window_in(dir: &Path) -> Option<String> {
    ending(dir, "here")
        .into_iter()
        .filter(|(_, file)| age(file).is_some_and(|a| a < SILENT))
        .max_by_key(|(_, file)| {
            fs::read_to_string(file)
                .ok()
                .and_then(|t| t.parse::<u64>().ok())
                .unwrap_or(0)
        })
        .map(|(window, _)| window)
}

/// Asks the window to run a tool, and waits up to `wait` for its reply. `asker` is a name no
/// other request has.
pub fn ask(
    dir: &Path,
    asker: &str,
    tool: &str,
    arguments: &Value,
    wait: Duration,
) -> Result<Result<String, String>, Unanswered> {
    let window = window_in(dir).ok_or(Unanswered::NoWindow)?;
    let here = dir.join(format!("{window}.here"));
    let ask = dir.join(format!("{window}.{asker}.ask"));
    let answer = ask.with_extension("answer");
    let message = json!({ "tool": tool, "arguments": arguments }).to_string();
    crate::safefile::write(&ask, message).map_err(|_| Unanswered::NoWindow)?;
    let until = Instant::now() + wait;
    loop {
        if let Some(reply) = read(&answer) {
            let _ = fs::remove_file(&answer);
            let text = reply["text"].as_str().unwrap_or_default().to_string();
            return Ok(if reply["ok"] == true {
                Ok(text)
            } else {
                Err(text)
            });
        }
        if age(&here).is_none_or(|a| a >= SILENT) {
            let _ = fs::remove_file(&ask);
            return Err(Unanswered::Closed);
        }
        if Instant::now() >= until {
            return Err(Unanswered::Waiting);
        }
        std::thread::sleep(LOOK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder_for(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("adua-link-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    /// Waits for the next request, as a window's frames do.
    fn wait_for(listener: &Listener) -> Request {
        for _ in 0..100 {
            if let Some(request) = listener.next() {
                return request;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("no request came");
    }

    #[test]
    fn the_window_used_last_is_asked_and_its_reply_comes_back() {
        let dir = folder_for("round");
        let long = Duration::from_secs(10);
        assert_eq!(
            ask(&dir, "a", "read_bars", &json!({}), long),
            Err(Unanswered::NoWindow)
        );
        let first = Listener::start(&dir, "1", || {}).unwrap();
        let second = Listener::start(&dir, "2", || {}).unwrap();
        second.used();
        std::thread::sleep(Duration::from_millis(400));
        let asking = {
            let dir = dir.clone();
            std::thread::spawn(move || {
                ask(&dir, "a", "read_bars", &json!({ "path": "open" }), long)
            })
        };
        let request = wait_for(&second);
        assert_eq!(request.tool, "read_bars");
        assert!(wants_open(&request.arguments));
        assert!(first.next().is_none());
        request.reply(&Err("No score is open.".into()));
        assert_eq!(asking.join().unwrap(), Ok(Err("No score is open.".into())));

        // A window that doesn't answer in time, and one that has closed.
        let short = Duration::from_millis(300);
        assert_eq!(
            ask(&dir, "b", "read_bars", &json!({}), short),
            Err(Unanswered::Waiting)
        );
        drop(first);
        drop(second);
        assert_eq!(
            ask(&dir, "c", "read_bars", &json!({}), short),
            Err(Unanswered::NoWindow)
        );
        let _ = fs::remove_dir_all(dir);
    }
}
