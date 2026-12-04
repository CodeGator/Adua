//! What of the person's computer the app may touch. Tests run the whole app, so they are held
//! back here, in one place, rather than by each part for itself. (Sound and the microphone are
//! refused the same way in `adua-audio`.)
//!
//! It is decided when the program is built, so that nothing can forget to say it is a test:
//! one once saved its settings over the person's own.

use std::path::PathBuf;

/// Adua's settings folder: in APPDATA, otherwise in HOME. Tests get a folder of their own.
pub fn settings_dir() -> Option<PathBuf> {
    if cfg!(test) {
        return Some(std::env::temp_dir().join(format!("Adua-tests-{}", std::process::id())));
    }
    let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("HOME"))?;
    Some(PathBuf::from(base).join("Adua"))
}

/// Whether this is the app a person runs: it starts with their settings, keeps the open files
/// for next time and may open other programs. Not so under test.
pub const fn is_the_persons_app() -> bool {
    !cfg!(test)
}
