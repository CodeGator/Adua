//! `cargo xtask version`: the one version, `version` under `[package]` in the root Cargo.toml.

use std::fs;
use std::io::Write;
use std::ops::Range;
use std::path::Path;
use std::process::Command;

/// The version, if it is one that can be released.
pub fn get(root: &Path) -> Result<String, String> {
    let manifest = read(&root.join("Cargo.toml"))?;
    let version = &manifest[find(&manifest)?];
    check(version)?;
    Ok(version.to_string())
}

/// Changes the version and then Cargo.lock; if the lock can't follow, nothing changes.
pub fn set(
    root: &Path,
    new: &str,
    update_lock: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    check(new)?;
    let path = root.join("Cargo.toml");
    let old = read(&path)?;
    let mut changed = old.clone();
    changed.replace_range(find(&old)?, new);
    replace(&path, &changed)?;
    update_lock(root).map_err(|e| match replace(&path, &old) {
        Ok(()) => format!("{e}; Cargo.toml is left as it was"),
        Err(restore) => format!("{e}; and Cargo.toml couldn't be restored: {restore}"),
    })
}

/// Brings the workspace's own entries in Cargo.lock up to date, leaving dependencies alone.
pub fn update_lock(root: &Path) -> Result<(), String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    // Offline first; go online only if the local cache isn't enough.
    for extra in [&["--offline"][..], &[]] {
        let status = Command::new(&cargo)
            .current_dir(root)
            .args(["update", "--workspace"])
            .args(extra)
            .status()
            .map_err(|e| format!("couldn't run cargo: {e}"))?;
        if status.success() {
            return Ok(());
        }
    }
    Err("`cargo update --workspace` failed".into())
}

/// Accepts MAJOR.MINOR.PATCH[-PRERELEASE] (semver without build metadata) within the limits
/// of a Windows Installer version.
fn check(version: &str) -> Result<(), String> {
    let bad = |why: &str| Err(format!("invalid version {version:?}: {why}"));
    let (numbers, pre) = match version.split_once('-') {
        Some((numbers, pre)) => (numbers, Some(pre)),
        None => (version, None),
    };
    let numbers: Vec<&str> = numbers.split('.').collect();
    let [major, minor, patch] = numbers[..] else {
        return bad("expected MAJOR.MINOR.PATCH, such as 1.2.3 or 1.2.3-rc.1");
    };
    for (number, max) in [(major, 255), (minor, 255), (patch, 65535)] {
        if !is_number(number) {
            return bad("each part must be a number without leading zeros");
        }
        if !number.parse::<u32>().is_ok_and(|n| n <= max) {
            return bad("an installer allows at most 255.255.65535");
        }
    }
    for id in pre.into_iter().flat_map(|p| p.split('.')) {
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return bad("the pre-release part must be letters, digits and '-', separated by '.'");
        }
        if id.bytes().all(|b| b.is_ascii_digit()) && !is_number(id) {
            return bad("a numeric pre-release identifier can't have a leading zero");
        }
    }
    Ok(())
}

fn is_number(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && (s == "0" || !s.starts_with('0'))
}

/// Where the text of `version = "..."` under `[package]` is in a manifest.
fn find(manifest: &str) -> Result<Range<usize>, String> {
    let mut in_package = false;
    let mut end = 0;
    for line in manifest.split_inclusive('\n') {
        end += line.len();
        let text = line.trim_start();
        if text.starts_with('[') {
            in_package = text
                .split('#')
                .next()
                .is_some_and(|t| t.trim() == "[package]");
        } else if in_package
            && let Some(rest) = text.strip_prefix("version")
            && let Some(value) = rest.trim_start().strip_prefix('=')
            && let value = value.trim_start()
            && let Some(quoted) = value.strip_prefix(['"', '\''])
            && let Some(length) = quoted.find(&value[..1])
        {
            // `quoted` runs to the end of the line.
            let start = end - quoted.len();
            return Ok(start..start + length);
        }
    }
    Err("Cargo.toml has no `version = \"...\"` under [package]".into())
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("couldn't read {}: {e}", path.display()))
}

/// Replaces a file in one step (write beside it, then rename), so a crash can't leave half.
fn replace(path: &Path, text: &str) -> Result<(), String> {
    let temp = path.with_extension("toml.tmp");
    let write = || {
        let mut file = fs::File::create(&temp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    };
    write().map_err(|e: std::io::Error| format!("couldn't write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const MANIFEST: &str = "[workspace.package]\r\nversion = \"9.9.9\"\r\n\r\n\
        [package]  # the app\r\nname = \"adua\"\r\nrust-version = \"1.95\"\r\n\
        version=\"0.1.0\" # the one place\r\n\r\n\
        [package.metadata.x]\r\nversion = \"8.8.8\"\r\n\r\n\
        [dependencies]\r\nserde = { version = \"1\" }\r\n\r\n\
        [dependencies.zip]\r\nversion = \"2\"\r\n";

    /// An empty folder holding the given files, removed afterwards.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str, files: &[(&str, &str)]) -> Folder {
            let dir =
                std::env::temp_dir().join(format!("adua-xtask-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            for (file, text) in files {
                let path = dir.join(file);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, text).unwrap();
            }
            Folder(dir)
        }
        fn read(&self, file: &str) -> String {
            fs::read_to_string(self.0.join(file)).unwrap()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn accepts_releasable_versions() {
        for v in [
            "0.0.0",
            "0.15.0",
            "255.255.65535",
            "1.2.3-rc.1",
            "1.2.3-0",
            "1.2.3-alpha-2.x",
            "1.2.3-0a.-",
        ] {
            assert_eq!(check(v), Ok(()), "{v}");
        }
    }

    #[test]
    fn rejects_other_versions() {
        for v in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "v1.2.3",
            "+1.2.3",
            "-1.2.3",
            "1.2.x",
            "1..3",
            "01.2.3",
            "1.02.3",
            "1.2.03",
            "256.0.0",
            "0.256.0",
            "0.0.65536",
            "0.0.99999999999",
            "1.2.3+build",
            "1.2.3-rc.1+build",
            "1.2.3-",
            "1.2.3-rc..1",
            "1.2.3-01",
            "1.2.3-rc.00",
            "1.2.3-rc_1",
            "1.2.3-é",
            " 1.2.3",
            "1.2.3 ",
            "1.2.3\n",
            "1.2.3\nkey=value",
            "1.2.3-$(id)",
            "1.2.3\"",
        ] {
            assert!(check(v).is_err(), "{v:?}");
        }
    }

    #[test]
    fn changes_only_the_package_version() {
        let folder = Folder::new("set", &[("Cargo.toml", MANIFEST)]);
        assert_eq!(get(&folder.0).unwrap(), "0.1.0");
        set(&folder.0, "2.0.0-rc.1", |_| Ok(())).unwrap();
        assert_eq!(
            folder.read("Cargo.toml"),
            MANIFEST.replace("\"0.1.0\"", "\"2.0.0-rc.1\"")
        );
        assert!(!folder.0.join("Cargo.toml.tmp").exists());
    }

    #[test]
    fn leaves_the_manifest_when_refused() {
        let folder = Folder::new("refused", &[("Cargo.toml", MANIFEST)]);
        assert!(set(&folder.0, "v2.0.0", |_| panic!("the lock isn't touched")).is_err());
        let error = set(&folder.0, "2.0.0", |_| Err("no network".into())).unwrap_err();
        assert!(error.contains("no network"), "{error}");
        assert_eq!(folder.read("Cargo.toml"), MANIFEST);
    }

    #[test]
    fn needs_a_package_version() {
        assert!(find("[dependencies]\nversion = \"1.0.0\"\n").is_err());
        assert!(find("[package]\nversion.workspace = true\n").is_err());
        let literal = "[package]\nversion = '1.0.0'";
        assert_eq!(&literal[find(literal).unwrap()], "1.0.0");
    }

    #[test]
    fn this_repository_has_a_valid_version() {
        get(crate::repository()).unwrap();
    }

    #[test]
    fn brings_the_lock_file_along() {
        let folder = Folder::new(
            "lock",
            &[
                (
                    "Cargo.toml",
                    "[workspace]\n[package]\nname = \"sample\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
                ),
                ("src/lib.rs", ""),
            ],
        );
        update_lock(&folder.0).unwrap();
        set(&folder.0, "0.2.0-rc.1", update_lock).unwrap();
        assert!(
            folder
                .read("Cargo.lock")
                .contains("version = \"0.2.0-rc.1\"")
        );
    }
}
