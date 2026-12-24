//! Writing a file so that a crash, a power cut or a full disk can't leave half
//! of it where a whole one was: the new contents go into a file beside it, are
//! flushed to the disk, and then take its name in one step.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/// A name for the new contents, beside the file and unlike any other's.
fn beside(path: &Path) -> PathBuf {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    // Part of the name is enough to tell whose it is, and keeps long names legal.
    let name: String = path
        .file_name()
        .map(|n| n.to_string_lossy().chars().take(40).collect())
        .unwrap_or_default();
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    path.with_file_name(format!(".{name}.{}-{n}.tmp", std::process::id()))
}

/// Writes `data` as the whole of the file at `path`. On an error the file that
/// was there is as it was.
///
/// # Errors
///
/// The file can't be written or put in place.
pub fn write(path: &Path, data: impl AsRef<[u8]>) -> io::Result<()> {
    // A link stays a link: the file it leads to is the one written.
    let target = match fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => fs::canonicalize(path)?,
        _ => path.to_path_buf(),
    };
    let was = fs::metadata(&target).ok();
    if let Some(m) = &was {
        if m.is_dir() {
            return Err(io::Error::other("a folder has that name"));
        }
        if m.permissions().readonly() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "the file is read-only",
            ));
        }
    }
    let (temp, mut file) = loop {
        let temp = beside(&target);
        match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => break (temp, file),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    };
    let done = (|| {
        file.write_all(data.as_ref())?;
        file.sync_all()?;
        drop(file);
        if let Some(m) = &was {
            fs::set_permissions(&temp, m.permissions())?;
        }
        replace(&temp, &target)
    })();
    if done.is_err() {
        let _ = fs::remove_file(&temp);
    }
    done
}

/// Gives the new file the old one's name. On Windows another program (a virus
/// scanner, a file synchronizer) may hold the old one for a moment.
fn replace(from: &Path, to: &Path) -> io::Result<()> {
    let mut tries = 0;
    loop {
        match fs::rename(from, to) {
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied && tries < 5 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(40 * tries));
            }
            done => return done,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("adua-safefile-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn names(d: &Path) -> Vec<String> {
        let mut out: Vec<String> = fs::read_dir(d)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        out.sort();
        out
    }

    #[test]
    fn a_file_is_written_and_replaced_with_nothing_left_beside_it() {
        let d = folder("replace");
        let f = d.join("song.gp");
        write(&f, b"first").unwrap();
        write(&f, b"second, and longer").unwrap();
        assert_eq!(fs::read(&f).unwrap(), b"second, and longer");
        write(&f, b"3").unwrap();
        assert_eq!(fs::read(&f).unwrap(), b"3");
        assert_eq!(names(&d), ["song.gp"]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_write_that_fails_leaves_what_was_there() {
        let d = folder("fail");
        let f = d.join("song.gp");
        write(&f, b"precious").unwrap();
        let mut p = fs::metadata(&f).unwrap().permissions();
        p.set_readonly(true);
        fs::set_permissions(&f, p.clone()).unwrap();
        assert!(write(&f, b"new").is_err());
        assert_eq!(fs::read(&f).unwrap(), b"precious");
        assert_eq!(names(&d), ["song.gp"]);
        #[allow(clippy::permissions_set_readonly_false)]
        p.set_readonly(false);
        fs::set_permissions(&f, p).unwrap();
        // A folder in the way, and a folder that isn't there.
        assert!(write(&d, b"x").is_err());
        assert!(write(&d.join("none").join("song.gp"), b"x").is_err());
        assert_eq!(names(&d), ["song.gp"]);
        let _ = fs::remove_dir_all(&d);
    }
}
