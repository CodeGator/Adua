//! Getting and installing a newer Adua (the window is in `app/update.rs`). Only a copy put there
//! by the Windows installer updates itself.
//!
//! The installer can't replace a running program, so Adua first checks that the release's
//! `SHA256SUMS.txt` is signed with the owner's minisign key (`update-key.pub`, signed by hand with
//! `tools/sign-release.ps1`), downloads the installer, checks it against those sums, copies itself to a folder of its own under the temporary files and
//! starts that copy as a helper (`--finish-update`). Adua then closes; the helper waits for that,
//! runs the installer and starts Adua again with `--after-update=<the installer's exit code>`.

use minisign_verify::{PublicKey, Signature};
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The only place an update is downloaded from.
pub const DOWNLOADS: &str = "https://github.com/CodeGator/Adua/releases/download/";
/// The name of a release's list of checksums.
pub const SUMS: &str = "SHA256SUMS.txt";
/// The release file holding the owner's signature of [`SUMS`].
pub const SIGNATURE: &str = "SHA256SUMS.txt.minisig";
/// The key that signs releases (minisign's `.pub` file). Only sums it signed are believed.
const UPDATE_KEY: &str = include_str!("update-key.pub");
/// The longest list of sums that is read. An SLH-DSA signature, which `minisign` 2 makes, is
/// about 10 000 bytes written out as text, so that file's limit is larger.
const MOST_SUMS: u64 = 64 * 1024;
const MOST_SIGNATURE: u64 = 32 * 1024;
/// The first argument of a run that is the helper.
pub const FINISH: &str = "--finish-update";
/// Starts the argument that tells a restarted Adua how the installer ended.
pub const AFTER: &str = "--after-update=";
/// The ending the helper reports when it didn't run the installer: the file was no longer the
/// one that had been checked. (The installer's own endings are never negative, but for -1
/// when it couldn't be started.)
const CHANGED: i32 = -2;
/// Begins the name of each folder an update is prepared in.
const FOLDER: &str = "Adua-update-";
/// An installer larger than this isn't Adua's.
const LARGEST: u64 = 500 * 1024 * 1024;

/// What a release offers a copy installed on Windows.
#[derive(Clone, Debug, PartialEq)]
pub struct Package {
    /// The installer's file name.
    pub name: String,
    pub url: String,
    pub sums_url: String,
    pub signature_url: String,
    /// In bytes, for showing how far the download is.
    pub size: u64,
}

/// Who the installed copy that is running was installed for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scope {
    User,
    Machine,
}

impl Scope {
    fn word(self) -> &'static str {
        match self {
            Scope::User => "user",
            Scope::Machine => "machine",
        }
    }
}

/// An installer downloaded and checked, ready to run once Adua has closed.
#[derive(Clone, Debug)]
pub struct Ready {
    msi: PathBuf,
    /// The installer's signed checksum, for the helper to hold it to.
    sum: String,
    helper: PathBuf,
    scope: Scope,
}

#[cfg(test)]
impl Ready {
    /// For tests: one whose helper doesn't exist, so nothing can be run.
    pub fn sample() -> Ready {
        let nowhere = std::env::temp_dir().join("adua-no-such-folder");
        Ready {
            msi: nowhere.join("a.msi"),
            sum: "0".repeat(64),
            helper: nowhere.join("adua-update.exe"),
            scope: Scope::User,
        }
    }
}

/// Why an update wasn't fetched, checked or made ready. `Display` is what the person reads.
#[derive(Debug)]
pub enum UpdateError {
    /// The person called it off.
    Cancelled,
    /// A release named a file somewhere other than [`DOWNLOADS`].
    Elsewhere,
    /// `curl` couldn't be started.
    NoCurl,
    /// A file didn't arrive.
    Download,
    /// The release has no signature.
    Unsigned,
    /// The key built into this copy isn't one.
    NoKey,
    /// The signature isn't a signature.
    UnreadableSignature,
    /// The signature isn't Adua's key's signature of these sums.
    WrongSignature,
    /// The signed sums don't name the installer.
    NotListed,
    /// The installer isn't the file the sums are of.
    Mismatch,
    /// This computer's side failed: what was being done, and why it couldn't be.
    Io(&'static str, std::io::Error),
}

impl std::fmt::Display for UpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            UpdateError::Cancelled => "Cancelled.",
            UpdateError::Elsewhere => "The release's files aren't where Adua expects them.",
            UpdateError::NoCurl => "Adua couldn't start the program it uses to go online (curl).",
            UpdateError::Download => {
                "The download didn't finish. Check the internet connection and try again."
            }
            UpdateError::Unsigned => "The release isn't signed, so it wasn't installed.",
            UpdateError::NoKey => {
                "This copy of Adua has no valid key to check updates with, so none was installed."
            }
            UpdateError::UnreadableSignature => {
                "The release's signature couldn't be read, so it wasn't installed."
            }
            UpdateError::WrongSignature => {
                "The release's checksums aren't signed with Adua's key, so it wasn't installed."
            }
            UpdateError::NotListed => {
                "The release's list of checksums doesn't name the installer, so it wasn't installed."
            }
            UpdateError::Mismatch => {
                "The download doesn't match the release's checksum, so it wasn't installed."
            }
            UpdateError::Io(what, e) => return write!(f, "{what}: {e}"),
        })
    }
}

impl std::error::Error for UpdateError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            UpdateError::Io(_, e) => Some(e),
            _ => None,
        }
    }
}

/// The sum `SHA256SUMS.txt` gives for the file `name`, in lower case.
pub fn expected_sum(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (sum, file) = line.split_once(char::is_whitespace)?;
        let file = file.trim().trim_start_matches('*');
        (file == name && sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| sum.to_ascii_lowercase())
    })
}

fn sha256_of(mut file: impl Read) -> std::io::Result<String> {
    let mut hash = Sha256::new();
    let mut block = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut block)?;
        if n == 0 {
            return Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect());
        }
        hash.update(&block[..n]);
    }
}

/// Checks that `signature` is `key`'s signature of exactly `sums`. Only sums that pass are
/// believed.
fn verify_sums(sums: &str, signature: &str, key: &str) -> Result<(), UpdateError> {
    let key = PublicKey::decode(key).map_err(|_| UpdateError::NoKey)?;
    let signature = Signature::decode(signature).map_err(|_| UpdateError::UnreadableSignature)?;
    // Not `allow_legacy`: only the signatures `minisign` makes today.
    key.verify(sums.as_bytes(), &signature, false)
        .map_err(|_| UpdateError::WrongSignature)
}

/// Whether the file at `path` is the one the list of sums names `name`. Gives its sum.
fn check(path: &Path, sums: &str, name: &str) -> Result<String, UpdateError> {
    let want = expected_sum(sums, name).ok_or(UpdateError::NotListed)?;
    let got = std::fs::File::open(path)
        .and_then(sha256_of)
        .map_err(|e| UpdateError::Io("The download couldn't be read", e))?;
    if got == want {
        Ok(got)
    } else {
        Err(UpdateError::Mismatch)
    }
}

/// The installer, if it is still the file with `sum`, held so that it can't be written over,
/// renamed or removed for as long as this is kept. It waited in a folder any program of the
/// person's can write to while Adua closed, and an installer for everyone gets the person's
/// permission to change the computer.
fn hold(msi: &Path, sum: &str) -> Option<std::fs::File> {
    let mut open = std::fs::OpenOptions::new();
    open.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ alone: others (the installer) may read it, and no more.
        open.share_mode(1);
    }
    let mut file = open.open(msi).ok()?;
    (sha256_of(&mut file).ok()? == sum).then_some(file)
}

/// Fetches `url` into the file `to` with `curl`, calling `progress` with the bytes so far.
fn fetch_file(
    url: &str,
    to: &Path,
    most: u64,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64),
) -> Result<(), UpdateError> {
    if !url.starts_with(DOWNLOADS) {
        return Err(UpdateError::Elsewhere);
    }
    let mut cmd = Command::new(crate::programs::curl());
    // As for the version check; a download that stalls for a minute is given up.
    cmd.args([
        "--disable",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--max-filesize",
    ])
    .arg(most.to_string())
    .args([
        "--silent",
        "--location",
        "--fail",
        "--connect-timeout",
        "20",
        "--speed-limit",
        "100",
        "--speed-time",
        "60",
    ])
    .args(["--header", "User-Agent: Adua", "--output"])
    .arg(to)
    .arg(url);
    no_console(&mut cmd);
    let mut child = cmd.spawn().map_err(|_| UpdateError::NoCurl)?;
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(UpdateError::Cancelled);
        }
        progress(std::fs::metadata(to).map_or(0, |m| m.len()));
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(None) => std::thread::sleep(Duration::from_millis(150)),
            _ => return Err(UpdateError::Download),
        }
    }
}

fn no_console(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window flashing up
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

/// A new, empty folder to prepare an update in; those of earlier updates are removed.
fn new_folder() -> std::io::Result<PathBuf> {
    let temp = std::env::temp_dir();
    for old in std::fs::read_dir(&temp)?.flatten() {
        if old.file_name().to_string_lossy().starts_with(FOLDER) {
            // One still in use stays.
            let _ = std::fs::remove_dir_all(old.path());
        }
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let folder = temp.join(format!("{FOLDER}{}-{stamp}", std::process::id()));
    std::fs::create_dir(&folder)?;
    Ok(folder)
}

/// Downloads the installer and its checksum, checks one against the other and sets out the
/// helper. Takes a while: call it away from the window's thread.
pub fn download(
    package: &Package,
    scope: Scope,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64),
) -> Result<Ready, UpdateError> {
    let folder =
        new_folder().map_err(|e| UpdateError::Io("There was nowhere to put the download", e))?;
    let made = prepare(package, scope, &folder, cancel, progress);
    if made.is_err() {
        let _ = std::fs::remove_dir_all(&folder);
    }
    made
}

fn prepare(
    package: &Package,
    scope: Scope,
    folder: &Path,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64),
) -> Result<Ready, UpdateError> {
    let sums = folder.join(SUMS);
    fetch_file(&package.sums_url, &sums, MOST_SUMS, cancel, &|_| {})?;
    let signature = folder.join(SIGNATURE);
    fetch_file(
        &package.signature_url,
        &signature,
        MOST_SIGNATURE,
        cancel,
        &|_| {},
    )
    .map_err(|e| match e {
        UpdateError::Download => UpdateError::Unsigned,
        other => other,
    })?;
    let sums = std::fs::read_to_string(&sums)
        .map_err(|e| UpdateError::Io("The checksums couldn't be read", e))?;
    let signature = std::fs::read_to_string(&signature)
        .map_err(|e| UpdateError::Io("The signature couldn't be read", e))?;
    // Before the installer is fetched: unsigned sums are not believed.
    verify_sums(&sums, &signature, UPDATE_KEY)?;
    let msi = folder.join(&package.name);
    fetch_file(&package.url, &msi, LARGEST, cancel, progress)?;
    let sum = check(&msi, &sums, &package.name)?;
    let helper = folder.join("adua-update.exe");
    std::env::current_exe()
        .and_then(|own| std::fs::copy(own, &helper))
        .map_err(|e| UpdateError::Io("The update couldn't be prepared", e))?;
    Ok(Ready {
        msi,
        sum,
        helper,
        scope,
    })
}

/// Starts the helper, which waits for this run to end.
pub fn start_helper(ready: &Ready) -> std::io::Result<()> {
    let own = std::env::current_exe()?;
    let mut cmd = Command::new(&ready.helper);
    cmd.arg(FINISH)
        .arg(std::process::id().to_string())
        .arg(ready.scope.word())
        .arg(&ready.msi)
        .arg(own)
        .arg(&ready.sum);
    if let Some(folder) = ready.helper.parent() {
        // Not the program's folder, which the installer is about to change.
        cmd.current_dir(folder);
    }
    cmd.spawn().map(|_| ())
}

/// What the installer is run with: a progress bar and no questions, but for Windows' own
/// permission question when the copy is everyone's.
fn installer_args(msi: &Path, scope: Scope) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec![
        "/i".into(),
        msi.into(),
        "/passive".into(),
        "/norestart".into(),
    ];
    if scope == Scope::Machine {
        // Without it the installer refuses to put a second copy beside everyone's.
        args.push("ALLUSERS=1".into());
    }
    args
}

/// The helper's whole run
/// (`--finish-update <process> <user|machine> <installer> <program> <installer's sum>`).
pub fn finish(args: &[OsString]) {
    let [process, scope, msi, program, sum] = args else {
        return;
    };
    let Some(process) = process.to_str().and_then(|p| p.parse::<u32>().ok()) else {
        return;
    };
    let scope = if scope == "machine" {
        Scope::Machine
    } else {
        Scope::User
    };
    // Adua is still there after a good while: leave everything as it is.
    if !windows::wait_for(process, Duration::from_secs(120)) {
        return;
    }
    let msi = Path::new(msi);
    let code = match sum.to_str().and_then(|sum| hold(msi, sum)) {
        Some(held) => {
            let status = Command::new(windows::msiexec())
                .args(installer_args(msi, scope))
                .status();
            drop(held);
            status.ok().and_then(|s| s.code()).unwrap_or(-1)
        }
        None => CHANGED,
    };
    let program = Path::new(program);
    let mut again = Command::new(program);
    again.arg(format!("{AFTER}{code}"));
    if let Some(folder) = program.parent() {
        again.current_dir(folder);
    }
    let _ = again.spawn();
}

/// Why an installer that ended with `code` didn't install, or `None` when it did.
pub fn failure(code: i32) -> Option<String> {
    match code {
        // 3010: installed, and Windows would like a restart.
        0 | 3010 => None,
        CHANGED => Some("the installer was no longer the file Adua had checked".into()),
        1602 => Some("it was cancelled".into()),
        1618 => Some("another installation was under way".into()),
        _ => Some(format!("the installer ended with error {code}")),
    }
}

pub use windows::{installed_scope, others_running};

#[cfg(windows)]
mod windows {
    use super::Scope;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::{Path, PathBuf};
    use std::time::Duration;
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_SUCCESS, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
        QueryFullProcessImageNameW, WaitForSingleObject,
    };

    pub fn msiexec() -> PathBuf {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        PathBuf::from(root).join("System32").join("msiexec.exe")
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    /// Where the installer says it put Adua, under `root`.
    fn install_dir(root: HKEY) -> Option<PathBuf> {
        let (key, name) = (wide(r"Software\Adua"), wide("InstallDir"));
        let mut text = vec![0u16; 1024];
        let mut bytes = 2048u32;
        // SAFETY: both names end in a zero, and `bytes` is the size of `text`.
        let result = unsafe {
            RegGetValueW(
                root,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                text.as_mut_ptr().cast(),
                &raw mut bytes,
            )
        };
        if result != ERROR_SUCCESS {
            return None;
        }
        let end = text.iter().position(|&c| c == 0)?;
        Some(PathBuf::from(OsString::from_wide(&text[..end])))
    }

    fn same_place(a: &Path, b: &Path) -> bool {
        matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
    }

    /// Who this copy was installed for, or `None` when the installer didn't put it here (a
    /// portable or a development copy).
    pub fn installed_scope() -> Option<Scope> {
        let exe = std::env::current_exe().ok()?;
        let folder = exe.parent()?;
        [
            (HKEY_CURRENT_USER, Scope::User),
            (HKEY_LOCAL_MACHINE, Scope::Machine),
        ]
        .into_iter()
        .find(|&(root, _)| install_dir(root).is_some_and(|dir| same_place(&dir, folder)))
        .map(|(_, scope)| scope)
    }

    /// The program file of a running process, where Windows will say.
    fn program_of(process: u32) -> Option<PathBuf> {
        // SAFETY: opening a process by number has no requirements; failure gives null.
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process) };
        if handle.is_null() {
            return None;
        }
        let mut text = vec![0u16; 4096];
        let mut length = 4096u32;
        // SAFETY: `handle` is open, and `length` is the size of `text`.
        let ok =
            unsafe { QueryFullProcessImageNameW(handle, 0, text.as_mut_ptr(), &raw mut length) };
        // SAFETY: `handle` was opened above and isn't used again.
        unsafe { CloseHandle(handle) };
        (ok != 0).then(|| PathBuf::from(OsString::from_wide(&text[..length as usize])))
    }

    /// Whether another Adua is running from the same program file.
    pub fn others_running() -> bool {
        let Ok(own) = std::env::current_exe() else {
            return false;
        };
        // SAFETY: a snapshot of the processes needs no arguments of ours.
        let list = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if list == INVALID_HANDLE_VALUE {
            return false;
        }
        // SAFETY: PROCESSENTRY32W is plain numbers, for which all zeros is a value.
        let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        entry.dwSize = u32::try_from(std::mem::size_of::<PROCESSENTRY32W>()).unwrap_or(0);
        // SAFETY: `list` is open and `entry` says its own size.
        let mut more = unsafe { Process32FirstW(list, &raw mut entry) };
        let mut found = false;
        while more != 0 && !found {
            let process = entry.th32ProcessID;
            found = process != std::process::id()
                && program_of(process).is_some_and(|p| same_place(&p, &own));
            // SAFETY: as for the first.
            more = unsafe { Process32NextW(list, &raw mut entry) };
        }
        // SAFETY: `list` was opened above and isn't used again.
        unsafe { CloseHandle(list) };
        found
    }

    /// Waits for a process to end. True once it has (or had already).
    pub fn wait_for(process: u32, at_most: Duration) -> bool {
        // SAFETY: opening a process by number has no requirements; failure gives null.
        let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, process) };
        if handle.is_null() {
            return true;
        }
        let millis = u32::try_from(at_most.as_millis()).unwrap_or(u32::MAX - 1);
        // SAFETY: `handle` is open with the right to wait on it.
        let ended = unsafe { WaitForSingleObject(handle, millis) } == WAIT_OBJECT_0;
        // SAFETY: `handle` was opened above and isn't used again.
        unsafe { CloseHandle(handle) };
        ended
    }
}

/// Only Windows has an installer.
#[cfg(not(windows))]
mod windows {
    use super::Scope;
    use std::path::PathBuf;
    use std::time::Duration;

    pub fn msiexec() -> PathBuf {
        "msiexec".into()
    }

    pub fn installed_scope() -> Option<Scope> {
        None
    }

    pub fn others_running() -> bool {
        false
    }

    pub fn wait_for(_process: u32, _at_most: Duration) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The SHA-256 of "abc".
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn the_sum_of_the_named_file_is_found() {
        let sums = format!(
            "{}  adua-1.0.0-windows-x64-portable.zip\n{}  adua-1.0.0-windows-x64.msi\n",
            "0".repeat(64),
            ABC.to_uppercase()
        );
        assert_eq!(
            expected_sum(&sums, "adua-1.0.0-windows-x64.msi").as_deref(),
            Some(ABC)
        );
        assert_eq!(expected_sum(&sums, "adua-2.0.0-windows-x64.msi"), None);
        assert_eq!(expected_sum("short  a.msi", "a.msi"), None);
    }

    #[test]
    fn only_a_file_that_matches_its_sum_passes() {
        let file = std::env::temp_dir().join(format!("adua-sum-{}", std::process::id()));
        std::fs::write(&file, b"abc").unwrap();
        let sums = format!("{ABC}  a.msi\n");
        assert!(check(&file, &sums, "a.msi").is_ok());
        assert!(matches!(
            check(&file, &sums, "b.msi"),
            Err(UpdateError::NotListed)
        ));
        std::fs::write(&file, b"abd").unwrap();
        assert!(matches!(
            check(&file, &sums, "a.msi"),
            Err(UpdateError::Mismatch)
        ));
        let _ = std::fs::remove_file(&file);
    }

    /// The test vector of the `minisign-verify` crate: a key, and its signature of the bytes `test`.
    const TEST_KEY: &str = "untrusted comment: minisign public key E7620F1842B4E81F\n\
RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
    const TEST_SIGNATURE: &str = "untrusted comment: signature from minisign secret key\n\
RUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\n\
trusted comment: timestamp:1556193335\tfile:test\n\
y/rUw2y8/hOUYjZU71eHp/Wo1KZ40fGy2VJEDl34XMJM+TX48Ss/17u3IvIfbVR1FkZZSNCisQbuQY+bHwhEBg==";

    #[test]
    fn the_installer_is_held_only_while_it_is_the_one_that_was_checked() {
        let file = std::env::temp_dir().join(format!("adua-held-{}.msi", std::process::id()));
        std::fs::write(&file, b"abc").unwrap();
        let held = hold(&file, ABC).expect("it is the file");
        // Others may read it, but not change it, move it or take it away.
        #[cfg(windows)]
        {
            assert_eq!(std::fs::read(&file).unwrap(), b"abc");
            assert!(std::fs::write(&file, b"abd").is_err());
            assert!(std::fs::rename(&file, file.with_extension("old")).is_err());
            assert!(std::fs::remove_file(&file).is_err());
        }
        drop(held);
        std::fs::write(&file, b"abd").unwrap();
        assert!(hold(&file, ABC).is_none(), "changed");
        std::fs::remove_file(&file).unwrap();
        assert!(hold(&file, ABC).is_none(), "gone");
        assert!(failure(CHANGED).unwrap().contains("checked"));
    }

    #[test]
    fn only_the_keys_own_signature_of_the_exact_sums_is_believed() {
        assert!(verify_sums("test", TEST_SIGNATURE, TEST_KEY).is_ok());
        let flipped = TEST_SIGNATURE.replace("y/rUw2y8", "y/rUw2y9");
        for (sums, signature, key, why) in [
            ("Test", TEST_SIGNATURE, TEST_KEY, "aren't signed"),
            ("test", flipped.as_str(), TEST_KEY, "aren't signed"),
            ("test", "nonsense", TEST_KEY, "couldn't be read"),
            ("test", TEST_SIGNATURE, "REPLACE_ME", "no valid key"),
        ] {
            let problem = verify_sums(sums, signature, key).unwrap_err().to_string();
            assert!(problem.contains(why), "{why}: {problem}");
        }
        // The key that ships is a key, once `tools/sign-release.ps1 -Init` has made it (this
        // signature isn't its, so only the signature is refused).
        if !UPDATE_KEY.contains("REPLACE_ME") {
            let shipped = verify_sums("test", TEST_SIGNATURE, UPDATE_KEY).unwrap_err();
            assert!(!matches!(shipped, UpdateError::NoKey), "{shipped}");
        }
    }

    #[test]
    fn only_adua_s_own_releases_are_downloaded_from() {
        let nowhere = std::env::temp_dir().join("adua-never-written");
        let no = AtomicBool::new(false);
        assert!(matches!(
            fetch_file("https://example.com/adua.msi", &nowhere, 1, &no, &|_| {}),
            Err(UpdateError::Elsewhere)
        ));
        assert!(!nowhere.exists());
    }

    #[test]
    fn the_installer_is_told_who_the_copy_is_for() {
        let args = |scope| installer_args(Path::new("a.msi"), scope);
        assert_eq!(args(Scope::User), ["/i", "a.msi", "/passive", "/norestart"]);
        assert_eq!(
            args(Scope::Machine).last(),
            Some(&OsString::from("ALLUSERS=1"))
        );
    }

    #[test]
    fn an_installer_s_ending_is_explained() {
        assert_eq!(failure(0), None);
        assert_eq!(failure(3010), None);
        assert_eq!(failure(1602).as_deref(), Some("it was cancelled"));
        assert!(failure(1603).unwrap().contains("1603"));
    }

    /// A test run isn't an installed copy.
    #[test]
    fn a_development_build_does_not_update_itself() {
        assert_eq!(installed_scope(), None);
    }
}
