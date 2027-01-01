//! `adua --mcp`: Adua as an MCP server, so that the person's own AI app can read their scores.
//! No window opens. The app starts the program, writes one JSON-RPC message a line to its input
//! and reads the replies from its output, which nothing else may be written to.
//!
//! Its tools read a score (`mcp/score.rs`) or save a changed copy of one (`mcp/write.rs`), each
//! only while Preferences allows it. It never calls any AI provider: the model is the caller's.
//!
//! Both forms of the protocol are spoken: the one of 2026-07-28, where every request says its
//! version itself, and the older one that begins with `initialize`.

mod notes;
mod score;
mod write;

use crate::surroundings::settings_dir;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The argument that starts the server.
pub const ARG: &str = "--mcp";

/// The protocol version whose requests each say what they are.
const MODERN: &str = "2026-07-28";
/// The versions that begin with `initialize`, newest first.
const LEGACY: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// What the AI app may tell its model about the server.
const INSTRUCTIONS: &str = "Reads music scores on this computer with Adua: Guitar Pro, MusicXML, \
MIDI and text tab files, and Adua's chord charts. Give each tool the full path of a file. Start with \
score_overview, then read_bars or analyse; read a chord chart with read_chart. set_chords, \
transpose, add_track and write_bars never change the file given: each saves a new .gp copy beside \
it.";

/// What a tool answers while Preferences doesn't allow reading.
const SWITCHED_OFF: &str = "Reading scores is switched off in Adua. Ask the person to open Adua \
and turn on Preferences > Other AI Apps > Let them read scores, then try again.";

/// What a tool that saves answers while Preferences doesn't allow that.
const NOT_SAVING: &str = "Adua may read scores but not save changed copies. Ask the person to open \
Adua and turn on Preferences > Other AI Apps > Let them make changed copies, then try again.";

/// What Preferences allows, each step including those before it.
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
enum Allowed {
    Nothing,
    Reading,
    Copies,
}

/// The file, in the settings folder, whose change tells running servers to end.
const STOP: &str = "mcp-stop";

/// Serves the app on the other end of standard input and output until it closes the input.
pub fn run() {
    if let Some(dir) = settings_dir() {
        end_when_asked(dir.join(STOP));
    }
    // An error here means the other end has gone, which ends the server either way.
    let _ = serve(std::io::stdin().lock(), std::io::stdout().lock(), &allowed);
}

/// Asks every running server to end, so that the installer can replace the program.
pub fn ask_to_stop() {
    let Some(dir) = settings_dir() else { return };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let _ = std::fs::create_dir_all(&dir);
    let _ = crate::safefile::write(&dir.join(STOP), now.to_string());
}

/// Whether the stop file has been written since it held `before`.
fn asked_since(before: Option<&[u8]>, file: &Path) -> bool {
    std::fs::read(file).is_ok_and(|now| Some(now.as_slice()) != before)
}

/// Watches the stop file on a thread and ends the program when it changes. Nothing is ever
/// written by the server, so there is nothing to finish first.
fn end_when_asked(file: PathBuf) {
    let before = std::fs::read(&file).ok();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(500));
            if asked_since(before.as_deref(), &file) {
                std::process::exit(0);
            }
        }
    });
}

/// What Preferences allows. Read from the file at each call, so that the switches work while the
/// AI app is running. The server never writes the preferences.
fn allowed() -> Allowed {
    let prefs = settings_dir()
        .and_then(|dir| std::fs::read(dir.join("preferences.json")).ok())
        .and_then(|data| serde_json::from_slice::<Value>(&data).ok())
        .unwrap_or_default();
    match (&prefs["mcp_on"], &prefs["mcp_write"]) {
        (Value::Bool(true), Value::Bool(true)) => Allowed::Copies,
        (Value::Bool(true), _) => Allowed::Reading,
        _ => Allowed::Nothing,
    }
}

/// Reads requests from `input`, one a line, and writes the replies to `output`.
fn serve(
    input: impl BufRead,
    mut output: impl Write,
    on: &dyn Fn() -> Allowed,
) -> std::io::Result<()> {
    let mut server = Server::default();
    for line in input.split(b'\n') {
        let line = line?;
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        if let Some(reply) = server.answer(&line, on) {
            serde_json::to_writer(&mut output, &reply)?;
            output.write_all(b"\n")?;
            output.flush()?;
        }
    }
    Ok(())
}

/// An error reply.
fn failed(id: Value, code: i32, message: &str, data: Option<Value>) -> Value {
    let mut error = json!({ "code": code, "message": message });
    if let Some(data) = data {
        error["data"] = data;
    }
    json!({ "jsonrpc": "2.0", "id": id, "error": error })
}

fn server_info() -> Value {
    json!({ "name": "adua", "title": "Adua", "version": env!("CARGO_PKG_VERSION") })
}

#[derive(Default)]
struct Server {
    /// An `initialize` has been answered, so requests need not say their version.
    legacy: bool,
}

impl Server {
    /// The reply to one line, or `None` when it wants none.
    fn answer(&mut self, line: &[u8], on: &dyn Fn() -> Allowed) -> Option<Value> {
        let Ok(message) = serde_json::from_slice::<Value>(line) else {
            return Some(failed(Value::Null, -32700, "Parse error", None));
        };
        if !message.is_object() {
            return Some(failed(Value::Null, -32600, "Invalid request", None));
        }
        // No method: a reply, though the server asks nothing. No id: a notification.
        let method = message.get("method")?.as_str()?;
        let id = message.get("id")?.clone();
        let params = &message["params"];
        let version = params["_meta"]["io.modelcontextprotocol/protocolVersion"].as_str();
        let modern = version.is_some();
        if let Some(version) = version {
            if version != MODERN {
                let mut supported = vec![MODERN];
                supported.extend(LEGACY);
                return Some(failed(
                    id,
                    -32022,
                    "Unsupported protocol version",
                    Some(json!({ "supported": supported, "requested": version })),
                ));
            }
            if !params["_meta"]["io.modelcontextprotocol/clientCapabilities"].is_object() {
                return Some(failed(id, -32602, "Missing client capabilities", None));
            }
        }
        let mut result = match method {
            "initialize" if !modern => {
                self.legacy = true;
                let asked = params["protocolVersion"].as_str().unwrap_or_default();
                let agreed = LEGACY
                    .into_iter()
                    .find(|v| *v == asked)
                    .unwrap_or(LEGACY[0]);
                json!({
                    "protocolVersion": agreed,
                    "capabilities": { "tools": {} },
                    "serverInfo": server_info(),
                    "instructions": INSTRUCTIONS,
                })
            }
            "ping" if !modern => json!({}),
            "server/discover" | "tools/list" | "tools/call" if !modern && !self.legacy => {
                return Some(failed(id, -32602, "Missing protocol version", None));
            }
            "server/discover" if modern => {
                let mut supported = vec![MODERN];
                supported.extend(LEGACY);
                json!({
                    "supportedVersions": supported,
                    "capabilities": { "tools": {} },
                    "instructions": INSTRUCTIONS,
                    "ttlMs": 3_600_000,
                    "cacheScope": "public",
                })
            }
            "tools/list" => {
                let mut tools = score::list();
                if let Some(tools) = tools.as_array_mut() {
                    tools.extend(write::list());
                }
                let mut result = json!({ "tools": tools });
                if modern {
                    result["ttlMs"] = json!(3_600_000);
                    result["cacheScope"] = json!("public");
                }
                result
            }
            "tools/call" => {
                let name = params["name"].as_str().unwrap_or_default();
                let needs = if score::has(name) {
                    Allowed::Reading
                } else if write::has(name) {
                    Allowed::Copies
                } else {
                    return Some(failed(id, -32602, &format!("Unknown tool: {name}"), None));
                };
                let allowed = on();
                let said = if allowed >= needs {
                    // A file that trips a reader mustn't end the server.
                    std::panic::catch_unwind(|| {
                        let arguments = &params["arguments"];
                        if needs == Allowed::Copies {
                            write::call(name, arguments)
                        } else {
                            score::call(name, arguments)
                        }
                    })
                    .unwrap_or_else(|_| Err("Adua couldn't work with that file.".into()))
                } else if allowed == Allowed::Nothing {
                    Err(SWITCHED_OFF.into())
                } else {
                    Err(NOT_SAVING.into())
                };
                let (text, is_error) = match said {
                    Ok(text) => (text, false),
                    Err(text) => (text, true),
                };
                json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
            }
            _ => return Some(failed(id, -32601, "Method not found", None)),
        };
        if modern {
            result["resultType"] = json!("complete");
            result["_meta"] = json!({ "io.modelcontextprotocol/serverInfo": server_info() });
        }
        Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A request as a 2026-07-28 client writes it.
    fn modern(method: &str, mut params: Value) -> String {
        params["_meta"] = json!({
            "io.modelcontextprotocol/protocolVersion": MODERN,
            "io.modelcontextprotocol/clientCapabilities": {},
        });
        json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string()
    }

    /// The replies to these lines.
    fn replies(lines: &[String], on: Allowed) -> Vec<Value> {
        let mut out = vec![];
        serve(lines.join("\n").as_bytes(), &mut out, &|| on).unwrap();
        String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    #[test]
    fn a_new_client_discovers_the_server_and_its_tools() {
        let got = replies(
            &[
                modern("server/discover", json!({})),
                modern("tools/list", json!({})),
            ],
            Allowed::Nothing,
        );
        assert_eq!(got[0]["result"]["supportedVersions"][0], MODERN);
        assert_eq!(got[0]["result"]["resultType"], "complete");
        let tools = got[1]["result"]["tools"].as_array().unwrap();
        let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(
            names,
            [
                "score_overview",
                "read_bars",
                "analyse",
                "read_chart",
                "set_chords",
                "transpose",
                "add_track",
                "write_bars"
            ]
        );
        let reads: Vec<bool> = tools
            .iter()
            .map(|t| t["annotations"]["readOnlyHint"] == true)
            .collect();
        assert_eq!(reads, [true, true, true, true, false, false, false, false]);
        assert_eq!(got[1]["result"]["cacheScope"], "public");
    }

    #[test]
    fn an_older_client_begins_with_initialize() {
        let got = replies(
            &[
                json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize",
                    "params": { "protocolVersion": "2025-06-18", "capabilities": {} } })
                .to_string(),
                json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string(),
                json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }).to_string(),
                json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" }).to_string(),
            ],
            Allowed::Nothing,
        );
        // The notification got no reply.
        assert_eq!(got.len(), 3);
        assert_eq!(got[0]["result"]["protocolVersion"], "2025-06-18");
        assert!(got[1]["result"]["tools"].is_array());
        assert!(got[1]["result"].get("resultType").is_none());
        assert_eq!(got[2]["result"], json!({}));
    }

    #[test]
    fn bad_requests_are_refused() {
        let old = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }).to_string();
        let wrong = modern("tools/list", json!({})).replace(MODERN, "1900-01-01");
        let got = replies(
            &[
                "not json".into(),
                old,
                wrong,
                modern("resources/list", json!({})),
                modern("tools/call", json!({ "name": "delete_everything" })),
            ],
            Allowed::Copies,
        );
        let codes: Vec<i64> = got
            .iter()
            .map(|r| r["error"]["code"].as_i64().unwrap())
            .collect();
        assert_eq!(codes, [-32700, -32602, -32022, -32601, -32602]);
    }

    #[test]
    fn nothing_is_read_while_the_switch_is_off() {
        let call = modern(
            "tools/call",
            json!({ "name": "score_overview", "arguments": { "path": "C:\\no.gp" } }),
        );
        let got = replies(&[call], Allowed::Nothing);
        assert_eq!(got[0]["result"]["isError"], true);
        assert_eq!(got[0]["result"]["content"][0]["text"], SWITCHED_OFF);
    }

    #[test]
    fn reading_alone_does_not_allow_saving() {
        let call = modern(
            "tools/call",
            json!({ "name": "transpose", "arguments": { "path": "C:\\no.gp", "semitones": 1 } }),
        );
        let got = replies(&[call], Allowed::Reading);
        assert_eq!(got[0]["result"]["isError"], true);
        assert_eq!(got[0]["result"]["content"][0]["text"], NOT_SAVING);
    }

    #[test]
    fn a_change_to_the_stop_file_is_noticed() {
        let file = std::env::temp_dir().join(format!("adua-mcp-stop-{}", std::process::id()));
        let _ = std::fs::remove_file(&file);
        assert!(!asked_since(None, &file));
        std::fs::write(&file, "1").unwrap();
        assert!(asked_since(None, &file));
        assert!(!asked_since(Some(b"1"), &file));
        assert!(asked_since(Some(b"0"), &file));
        let _ = std::fs::remove_file(&file);
    }
}
