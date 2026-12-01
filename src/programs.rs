//! The system's own programs that Adua runs. On Windows a bare name is looked
//! for in the program's folder before the system's, so a `curl.exe` put beside a
//! portable copy of Adua would run in place of Windows' own (and be handed
//! whatever curl is handed). They are named by their full paths instead.

use std::ffi::OsString;

/// A program Windows keeps under its own folder.
#[cfg(windows)]
fn in_windows(path: &[&str]) -> OsString {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let mut full = std::path::PathBuf::from(root);
    full.extend(path);
    full.into_os_string()
}

/// `curl`, which Adua goes online with.
pub fn curl() -> OsString {
    #[cfg(windows)]
    return in_windows(&["System32", "curl.exe"]);
    #[cfg(not(windows))]
    return "curl".into();
}

/// The program that opens a folder, a web page or a Settings page: Explorer on
/// Windows, `open` on a Mac, `xdg-open` elsewhere.
pub fn opener() -> OsString {
    #[cfg(windows)]
    return in_windows(&["explorer.exe"]);
    #[cfg(target_os = "macos")]
    return "/usr/bin/open".into();
    #[cfg(not(any(windows, target_os = "macos")))]
    return "xdg-open".into();
}

#[cfg(test)]
mod tests {
    #[cfg(windows)]
    #[test]
    fn windows_programs_are_named_in_full() {
        for program in [super::curl(), super::opener()] {
            let path = std::path::PathBuf::from(program);
            assert!(path.is_absolute() && path.is_file(), "{}", path.display());
        }
    }
}
