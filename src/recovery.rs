//! Copies of unsaved work, so that a crash or a power cut doesn't lose it.
//!
//! Each running Adua has a folder of its own under the recovery folder, with the
//! files that have unsaved changes and a list of them. It holds a lock there for
//! as long as it runs, and removes the folder when it closes in the usual way.
//! A folder that can be locked therefore belongs to a run that ended without
//! saying goodbye, and the next start opens what it left.

use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};

const LOCK: &str = "lock";
const LIST: &str = "files.json";

/// An unsaved file: its contents, the ending of its kind, and where it was
/// opened from.
#[derive(Hash)]
pub struct Item {
    pub data: Vec<u8>,
    pub ending: &'static str,
    pub from: Option<PathBuf>,
}

#[derive(Serialize, Deserialize)]
struct Listed {
    file: String,
    from: Option<PathBuf>,
}

/// This run's folder.
pub struct Session {
    dir: PathBuf,
    lock: File,
    /// What was last written, to leave it alone while nothing changes.
    written: Option<u64>,
    round: u32,
}

impl Session {
    pub fn start(root: &Path) -> io::Result<Session> {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        let dir = root.join(format!("{}-{stamp}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join(LOCK))?;
        lock.try_lock().map_err(io::Error::other)?;
        Ok(Session {
            dir,
            lock,
            written: None,
            round: 0,
        })
    }

    /// Makes the folder hold these files and no others.
    pub fn keep(&mut self, items: &[Item]) -> io::Result<()> {
        let mut hash = DefaultHasher::new();
        items.hash(&mut hash);
        let hash = hash.finish();
        if self.written == Some(hash) {
            return Ok(());
        }
        // New names, so that the old list stays true until the new one replaces it.
        self.round += 1;
        let mut list = vec![];
        for (k, item) in items.iter().enumerate() {
            let file = format!("{}-{k}.{}", self.round, item.ending);
            crate::safefile::write(&self.dir.join(&file), &item.data)?;
            list.push(Listed {
                file,
                from: item.from.clone(),
            });
        }
        crate::safefile::write(&self.dir.join(LIST), serde_json::to_vec(&list)?)?;
        for entry in fs::read_dir(&self.dir)?.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name != LOCK && name != LIST && !list.iter().any(|l| l.file == name) {
                let _ = fs::remove_file(entry.path());
            }
        }
        self.written = Some(hash);
        Ok(())
    }

    /// The run is ending in the usual way: nothing is left to recover.
    pub fn finish(self) {
        drop(self.lock);
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// What a run that ended unexpectedly left. It stays locked, so that no other
/// run takes it too, until it is removed or dropped.
pub struct Left {
    dir: PathBuf,
    lock: File,
    /// Each file and where it was opened from.
    pub files: Vec<(PathBuf, Option<PathBuf>)>,
}

impl Left {
    pub fn remove(self) {
        drop(self.lock);
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// The folders under `root` that no running Adua holds, with files to recover.
/// Those with nothing in them are cleared away.
pub fn left_behind(root: &Path) -> Vec<Left> {
    let Ok(folders) = fs::read_dir(root) else {
        return vec![];
    };
    let mut folders: Vec<PathBuf> = folders
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    folders.sort();
    let mut out = vec![];
    for dir in folders {
        // Without a lock file it may be a run just starting.
        let Ok(lock) = OpenOptions::new().write(true).open(dir.join(LOCK)) else {
            continue;
        };
        if lock.try_lock().is_err() {
            continue;
        }
        let list: Vec<Listed> = fs::read(dir.join(LIST))
            .ok()
            .and_then(|d| serde_json::from_slice(&d).ok())
            .unwrap_or_default();
        let files: Vec<(PathBuf, Option<PathBuf>)> = list
            .into_iter()
            // Only files of the folder itself, whatever the list says.
            .filter(|l| {
                Path::new(&l.file)
                    .file_name()
                    .is_some_and(|n| n == l.file.as_str())
            })
            .map(|l| (dir.join(l.file), l.from))
            .filter(|f| f.0.is_file())
            .collect();
        let left = Left { dir, lock, files };
        if left.files.is_empty() {
            left.remove();
        } else {
            out.push(left);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(text: &str) -> Item {
        Item {
            data: text.into(),
            ending: "gcx",
            from: Some("C:/songs/one.gcx".into()),
        }
    }

    #[test]
    fn work_is_found_only_after_a_run_ends_unexpectedly() {
        let root = std::env::temp_dir().join(format!("adua-recovery-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let mut run = Session::start(&root).unwrap();
        run.keep(&[item("first"), item("second")]).unwrap();
        // Still running: nobody else may take it.
        assert!(left_behind(&root).is_empty());
        run.keep(&[item("changed")]).unwrap();
        // Gone without finishing.
        drop(run);
        let mut left = left_behind(&root);
        assert_eq!(left.len(), 1);
        let one = left.remove(0);
        assert_eq!(one.files.len(), 1);
        assert_eq!(fs::read_to_string(&one.files[0].0).unwrap(), "changed");
        assert_eq!(
            one.files[0].1.as_deref(),
            Some(Path::new("C:/songs/one.gcx"))
        );
        // Held while it is being recovered.
        assert!(left_behind(&root).is_empty());
        one.remove();
        assert!(left_behind(&root).is_empty());
        // A run that finishes leaves nothing; one with nothing unsaved neither.
        let mut tidy = Session::start(&root).unwrap();
        tidy.keep(&[item("x")]).unwrap();
        tidy.finish();
        let mut empty = Session::start(&root).unwrap();
        empty.keep(&[]).unwrap();
        drop(empty);
        assert!(left_behind(&root).is_empty());
        assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
        let _ = fs::remove_dir_all(&root);
    }
}
