//! A2A 0.3 over the user-private Unix socket. Never follow a card to a network host.
use super::*;
pub(super) const OFFLINE: &str = "Codex unavailable · tap to retry or choose OpenCode";
pub(super) const FAILED: &str = "Check recent chats before retrying Codex";
type ResultOf<T> = Result<T, &'static str>;

#[cfg(unix)]
fn call(path: &str, body: Option<Value>) -> ResultOf<Value> {
    use std::{
        io::Write,
        os::unix::fs::{FileTypeExt, MetadataExt},
        path::PathBuf,
        process::{Command, Stdio},
    };
    let uid = std::fs::metadata("/proc/self").map_err(|_| OFFLINE)?.uid();
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{uid}")));
    let sock = dir.join("wisp-codex.sock");
    let meta = sock.symlink_metadata().map_err(|_| OFFLINE)?;
    if !dir.is_absolute()
        || meta.uid() != uid
        || !meta.file_type().is_socket()
        || meta.mode() & 0o077 != 0
        || meta.uid() != dir.metadata().map_err(|_| OFFLINE)?.uid()
    {
        return Err(OFFLINE);
    }
    let mut cmd = Command::new("/run/current-system/sw/bin/curl");
    cmd.env_clear()
        .current_dir("/")
        .args([
            "-q",
            "--silent",
            "--fail",
            "--proto",
            "=http",
            "--unix-socket",
        ])
        .arg(sock)
        .args([
            "--max-time",
            if body.is_some() { "615" } else { "12" },
            "--max-filesize",
            "524288",
        ])
        .arg(format!("http://localhost/{path}"))
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .stdin(Stdio::null());
    if body.is_some() {
        cmd.args([
            "--header",
            "Content-Type: application/json",
            "--data-binary",
            "@-",
        ])
        .stdin(Stdio::piped());
    }
    let mut child = cmd.spawn().map_err(|_| OFFLINE)?;
    if let Some(data) = body {
        let _ = child
            .stdin
            .take()
            .unwrap()
            .write_all(data.to_string().as_bytes());
    }
    let output = child.wait_with_output().map_err(|_| OFFLINE)?;
    if !output.status.success() {
        return Err(OFFLINE);
    }
    serde_json::from_slice(&output.stdout).map_err(|_| OFFLINE)
}
#[cfg(not(unix))]
fn call(_: &str, _: Option<Value>) -> ResultOf<Value> {
    Err(OFFLINE)
}

fn valid_id(id: &str) -> bool {
    id.len() == 36 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}
fn clean(s: &str, n: usize) -> String {
    s.chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(n)
        .collect()
}
#[derive(Default)]
pub(super) struct Catalog {
    pub models: Vec<String>,
    pub chats: Vec<(String, String)>,
}
fn models(card: &Value) -> ResultOf<Vec<String>> {
    if card["name"] != "Codex"
        || card["protocolVersion"] != "0.3.0"
        || card["url"] != "http://localhost/a2a"
    {
        return Err(OFFLINE);
    }
    let names: Vec<_> = card["x-codex-models"]
        .as_array()
        .ok_or(OFFLINE)?
        .iter()
        .filter_map(Value::as_str)
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 80
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._:/-".contains(&b))
        })
        .take(64)
        .map(str::to_owned)
        .collect();
    if names.is_empty() {
        Err(OFFLINE)
    } else {
        Ok(names)
    }
}
pub(super) fn discover() -> ResultOf<Catalog> {
    let names = models(&call(".well-known/agent-card.json", None)?)?;
    let list = call("chats", None)?;
    let chats = list
        .as_array()
        .ok_or(OFFLINE)?
        .iter()
        .take(32)
        .filter_map(|row| {
            let id = row["id"].as_str().filter(|v| valid_id(v))?;
            let title = clean(row["title"].as_str()?, 24).replace('\n', " ");
            Some((id.into(), title))
        })
        .collect();
    Ok(Catalog {
        models: names,
        chats,
    })
}
pub(super) fn history(id: &str) -> ResultOf<Vec<(String, String)>> {
    if !valid_id(id) {
        return Err(OFFLINE);
    }
    let rows = call(&format!("chats/{id}"), None)?;
    rows.as_array()
        .ok_or(OFFLINE)?
        .iter()
        .take(8)
        .map(|row| {
            Ok((
                clean(row[0].as_str().ok_or(OFFLINE)?, 1024),
                clean(row[1].as_str().ok_or(OFFLINE)?, 4096),
            ))
        })
        .collect()
}
pub(super) fn send(
    model: &str,
    context: Option<&str>,
    text: &str,
) -> ResultOf<(String, Option<String>)> {
    let id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| OFFLINE)?
        .as_nanos()
        .to_string();
    let mut msg = json!({"kind":"message","messageId":id,"role":"user","parts":[{"kind":"text","text":text}]});
    if let Some(thread) = context {
        msg["contextId"] = json!(thread);
    }
    let body = json!({"jsonrpc":"2.0","id":id,"method":"message/send","params":{"message":msg,"metadata":{"model":model}}});
    let reply = call("a2a", Some(body)).map_err(|_| FAILED)?;
    let r = &reply["result"];
    let thread = r["contextId"]
        .as_str()
        .filter(|v| valid_id(v))
        .ok_or(FAILED)?;
    if reply["id"] != id
        || reply["jsonrpc"] != "2.0"
        || context.is_some_and(|c| c != thread)
        || r["kind"] != "message"
        || r["role"] != "agent"
        || r["parts"][0]["kind"] != "text"
    {
        return Err(FAILED);
    }
    let answer = clean(r["parts"][0]["text"].as_str().ok_or(FAILED)?, 4096);
    if answer.trim().is_empty() {
        return Err(FAILED);
    }
    Ok((answer, Some(thread.into())))
}

#[test]
fn discovery_rejects_redirects_and_unsafe_ids() {
    let mut card = json!({"name":"Codex","protocolVersion":"0.3.0","url":"http://localhost/a2a","x-codex-models":["model-one","model-two"]});
    assert_eq!(models(&card).unwrap(), ["model-one", "model-two"]);
    card["url"] = json!("https://example.org/a2a");
    assert!(models(&card).is_err());
    assert!(!valid_id("../agent-card.json"));
}

#[test]
#[ignore = "requires a signed-in local Codex daemon and private bridge"]
fn live_agent() {
    let catalog = discover().unwrap();
    let (_, thread) = send(
        &catalog.models[0],
        None,
        "Do not use tools. Reply only with Ready.",
    )
    .unwrap();
    let thread = thread.unwrap();
    assert!(
        discover()
            .unwrap()
            .chats
            .iter()
            .any(|(id, _)| id == &thread)
    );
    assert!(!history(&thread).unwrap().is_empty());
}
