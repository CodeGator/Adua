//! The repository's helper commands, run as `cargo xtask <command>`.

mod icons;
mod version;

use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage:
  cargo xtask version             print the version
  cargo xtask version set <v>     change it, in Cargo.toml and Cargo.lock
  cargo xtask icons               render the app icon's PNG and ICO files";

fn main() -> ExitCode {
    let root = repository();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["version"] => version::get(root).map(|v| println!("{v}")),
        ["version", "set", new] => version::set(root, new, version::update_lock),
        ["icons"] => icons::generate(&root.join("assets/app-icon")),
        _ => Err(USAGE.into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// The workspace's root folder: the one above xtask.
fn repository() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask is inside the repository")
}
