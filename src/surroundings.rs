//! What of the person's computer the app may touch. Tests run the whole app, so they are held
//! back here, in one place, rather than by each part for itself. (Sound and the microphone are
//! refused the same way in `adua-audio`.)
//!
//! It is decided when the program is built, so that nothing can forget to say it is a test:
//! one once saved its settings over the person's own.

use std::path::PathBuf;

/// Adua's settings folder: `CodeGator\Adua` in APPDATA, otherwise in HOME. Tests get a folder of
/// their own.
pub fn settings_dir() -> Option<PathBuf> {
    if cfg!(test) {
        static TIDIED: std::sync::Once = std::sync::Once::new();
        TIDIED.call_once(|| remove_old_test_folders(&std::env::temp_dir(), A_DAY));
        return Some(std::env::temp_dir().join(format!("Adua-tests-{}", std::process::id())));
    }
    let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("HOME"))?;
    Some(PathBuf::from(base).join("CodeGator").join("Adua"))
}

/// How old a test run's settings folder must be before it is deleted: certainly no longer in use.
const A_DAY: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

/// Delete the settings folders that earlier test runs left in `temp` and that are older than
/// `age`. (A test process has no way to delete its own at the end.)
fn remove_old_test_folders(temp: &std::path::Path, age: std::time::Duration) {
    let Ok(entries) = std::fs::read_dir(temp) else {
        return;
    };
    for entry in entries.flatten() {
        let stale = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|m| m.elapsed().ok())
            .is_some_and(|old| old > age);
        if stale
            && entry
                .file_name()
                .to_string_lossy()
                .starts_with("Adua-tests-")
        {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Whether this is the app a person runs: it starts with their settings, keeps the open files
/// for next time and may open other programs. Not so under test.
pub const fn is_the_persons_app() -> bool {
    !cfg!(test)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn only_old_test_folders_are_removed() {
        let temp = std::env::temp_dir().join(format!("adua-tidy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        let (ours, other) = (temp.join("Adua-tests-1"), temp.join("Adua-other-1"));
        for folder in [&ours, &other] {
            std::fs::create_dir_all(folder).unwrap();
        }
        // Newer than the limit: kept.
        remove_old_test_folders(&temp, Duration::from_secs(3600));
        assert!(ours.exists() && other.exists());
        // Older than the limit: only the test settings folder goes.
        remove_old_test_folders(&temp, Duration::ZERO);
        assert!(!ours.exists() && other.exists());
        let _ = std::fs::remove_dir_all(&temp);
    }
}
