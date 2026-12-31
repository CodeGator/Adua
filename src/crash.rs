//! A note of where Adua was when it closed unexpectedly. The program has no console on
//! Windows, so without one a crash leaves nothing to go on. The next start says it happened.
//!
//! Only the place in the code is written, with the version: a panic's message could name a
//! file or hold some of a song.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Written as Adua dies, and waiting to be told.
const NOTE: &str = "crash.txt";
/// The note once the person has been told, kept so that it can be sent to someone.
const TOLD: &str = "last-crash.txt";

/// From now on, a panic on the window's thread leaves a note in `dir`.
pub fn install(dir: PathBuf) {
    static WRITTEN: AtomicBool = AtomicBool::new(false);
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // A panic on a worker thread doesn't close Adua; the work just reports that it
        // didn't finish. Of several on the window's thread, the first is the cause.
        if std::thread::current().name() == Some("main") && !WRITTEN.swap(true, Ordering::Relaxed) {
            let at = info.location().map(ToString::to_string);
            // Nothing can be done about a failure here.
            let _ = write(&dir, at.as_deref().unwrap_or("an unknown place"));
        }
        usual(info);
    }));
}

fn write(dir: &Path, at: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let note = format!("Adua {} stopped at {at}\n", env!("CARGO_PKG_VERSION"));
    std::fs::write(dir.join(NOTE), note)
}

/// The note the last crash left in `dir`, if the person hasn't been told of it yet. It is told
/// once: the note is put aside and its new place given.
pub fn take(dir: &Path) -> Option<PathBuf> {
    let (note, told) = (dir.join(NOTE), dir.join(TOLD));
    std::fs::rename(note, &told).ok()?;
    Some(told)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_is_told_of_once_and_its_note_kept() {
        let dir = std::env::temp_dir().join(format!("adua-crash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(take(&dir), None);
        write(&dir, "src/score.rs:12:5").unwrap();
        let told = take(&dir).expect("there is a note");
        assert_eq!(
            std::fs::read_to_string(&told).unwrap(),
            format!(
                "Adua {} stopped at src/score.rs:12:5\n",
                env!("CARGO_PKG_VERSION")
            )
        );
        assert_eq!(take(&dir), None);
        assert!(told.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
