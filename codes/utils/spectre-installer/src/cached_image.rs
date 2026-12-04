use serde::Deserialize;
use std::collections::HashMap;
use std::error::Error;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub fn check_sparse_image(path: &Path) -> Result<(), Box<dyn Error>> {
    crate::release::check_sparse_image(path)
}

#[derive(Deserialize)]
pub(crate) struct CachePlan {
    schema: u32,
    product: String,
    system: String,
    recipe: String,
    output: String,
    pub(crate) cache: String,
    roots: Vec<String>,
    #[cfg(feature = "bundled-nix")]
    #[serde(default)]
    pub(crate) boot_sha256: std::collections::BTreeMap<String, String>,
    #[cfg(feature = "bundled-nix")]
    #[serde(default)]
    pub(crate) local_firmware: bool,
}

fn store_path(value: &str) -> bool {
    let Some(name) = value.strip_prefix("/nix/store/") else {
        return false;
    };
    let Some((hash, suffix)) = name.split_once('-') else {
        return false;
    };
    hash.len() == 32
        && hash
            .bytes()
            .all(|c| b"0123456789abcdfghijklmnpqrsvwxyz".contains(&c))
        && !suffix.is_empty()
        && suffix
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"+._?=-".contains(&c))
}

enum NixRuntime {
    #[cfg(feature = "bundled-nix")]
    Embedded(tempfile::TempDir),
    #[cfg(not(feature = "bundled-nix"))]
    System,
}

impl NixRuntime {
    fn new(_store: &Path) -> io::Result<Self> {
        #[cfg(feature = "bundled-nix")]
        {
            use std::io::Write;
            use std::os::unix::fs::OpenOptionsExt;
            std::fs::create_dir_all(_store)?;
            let directory = tempfile::tempdir_in(_store)?;
            File::options()
                .write(true)
                .create_new(true)
                .mode(0o700)
                .open(directory.path().join("nix"))?
                .write_all(include_bytes!(env!("SPECTRE_BUNDLED_NIX")))?;
            Ok(Self::Embedded(directory))
        }
        #[cfg(not(feature = "bundled-nix"))]
        Ok(Self::System)
    }

    fn command(&self) -> Command {
        let mut command = match self {
            #[cfg(feature = "bundled-nix")]
            Self::Embedded(directory) => Command::new(directory.path().join("nix")),
            #[cfg(not(feature = "bundled-nix"))]
            Self::System => Command::new("nix"),
        };
        command.args(["--extra-experimental-features", "nix-command"]);
        command
    }
}

const ACT_COPY_PATH: u64 = 100;
const ACT_COPY_PATHS: u64 = 103;
const ACT_QUERY_PATH_INFO: u64 = 109;
const RES_PROGRESS: u64 = 105;
const RES_SET_EXPECTED: u64 = 106;

#[derive(Clone, Copy, PartialEq, Eq)]
enum NixPhase {
    Copy,
    Build,
}

struct NixProgressTracker {
    phase: NixPhase,
    copy_paths_id: Option<u64>,
    copy_path_bytes: HashMap<u64, u64>,
    completed_path_bytes: u64,
    expected_bytes: u64,
    done_paths: u64,
    expected_paths: u64,
    queried_paths: u64,
    build_events: u64,
    last_percent: u32,
    last_status: String,
    last_emit: Instant,
    last_log_bucket: u32,
    errors: Vec<String>,
}

impl NixProgressTracker {
    fn new(phase: NixPhase) -> Self {
        let initial_percent = match phase {
            NixPhase::Copy => 25,
            NixPhase::Build => 73,
        };
        Self {
            phase,
            copy_paths_id: None,
            copy_path_bytes: HashMap::new(),
            completed_path_bytes: 0,
            expected_bytes: 0,
            done_paths: 0,
            expected_paths: 0,
            queried_paths: 0,
            build_events: 0,
            last_percent: initial_percent,
            last_status: String::new(),
            last_emit: Instant::now() - Duration::from_secs(1),
            last_log_bucket: 0,
            errors: Vec::new(),
        }
    }

    fn feed_line(&mut self, line: &str, on_progress: &mut dyn FnMut(u32, &str, Option<&str>)) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return;
        }
        let Some(payload) = trimmed.strip_prefix("@nix ") else {
            self.record_error_line(trimmed);
            return;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(payload) else {
            return;
        };
        let action = value["action"].as_str().unwrap_or("");
        match action {
            "msg" => {
                if let Some(msg) = value["msg"].as_str() {
                    let level = value["level"].as_u64().unwrap_or(3);
                    if level <= 1 || msg.contains("error:") || msg.contains("Reason:") {
                        self.record_error_line(msg);
                    }
                }
            }
            "start" => {
                let kind = value["type"].as_u64().unwrap_or(0);
                let id = value["id"].as_u64().unwrap_or(0);
                match self.phase {
                    NixPhase::Copy => {
                        if kind == ACT_COPY_PATHS {
                            self.copy_paths_id = Some(id);
                            self.emit(
                                26,
                                "Copying signed SpectreOS packages from cache…",
                                Some("Starting Nix package download from cache.spectre.foo"),
                                true,
                                on_progress,
                            );
                        } else if kind == ACT_COPY_PATH {
                            self.copy_path_bytes.insert(id, 0);
                        } else if kind == ACT_QUERY_PATH_INFO {
                            self.queried_paths += 1;
                            if self.expected_paths == 0 {
                                let pct = 25 + (self.queried_paths / 600).min(2) as u32;
                                let msg = format!(
                                    "Checking SpectreOS package cache ({})…",
                                    self.queried_paths
                                );
                                let log = (self.queried_paths == 1
                                    || self.queried_paths.is_multiple_of(500))
                                .then_some(msg.as_str());
                                self.emit(pct, &msg, log, false, on_progress);
                            }
                        }
                    }
                    NixPhase::Build => {
                        self.build_events += 1;
                        let pct = (73 + (self.build_events / 4).min(6) as u32).min(79);
                        let text = value["text"]
                            .as_str()
                            .map(str::trim)
                            .filter(|s| !s.is_empty());
                        let log_owned = text.map(|t| format!("Nix build: {t}"));
                        self.emit(
                            pct,
                            "Building SpectreOS filesystem image…",
                            log_owned.as_deref(),
                            false,
                            on_progress,
                        );
                    }
                }
            }
            "result" => {
                let kind = value["type"].as_u64().unwrap_or(0);
                let id = value["id"].as_u64().unwrap_or(0);
                let Some(fields) = value["fields"].as_array() else {
                    return;
                };
                if self.phase == NixPhase::Copy {
                    if kind == RES_SET_EXPECTED
                        && self.copy_paths_id == Some(id)
                        && fields.first().and_then(|v| v.as_u64()) == Some(ACT_COPY_PATH)
                        && let Some(bytes) = fields.get(1).and_then(|v| v.as_u64())
                    {
                        self.expected_bytes = bytes;
                    } else if kind == RES_PROGRESS {
                        if self.copy_paths_id == Some(id) {
                            if let Some(done) = fields.first().and_then(|v| v.as_u64()) {
                                self.done_paths = done;
                            }
                            if let Some(expected) = fields.get(1).and_then(|v| v.as_u64()) {
                                self.expected_paths = expected;
                            }
                            self.emit_copy_progress(false, on_progress);
                        } else if let Some(slot) = self.copy_path_bytes.get_mut(&id)
                            && let Some(done) = fields.first().and_then(|v| v.as_u64())
                        {
                            *slot = done;
                            self.emit_copy_progress(false, on_progress);
                        }
                    }
                }
            }
            "stop" => {
                if self.phase == NixPhase::Copy
                    && let Some(id) = value["id"].as_u64()
                    && let Some(bytes) = self.copy_path_bytes.remove(&id)
                {
                    self.completed_path_bytes = self.completed_path_bytes.saturating_add(bytes);
                }
            }
            _ => {}
        }
    }

    fn emit_copy_progress(
        &mut self,
        force: bool,
        on_progress: &mut dyn FnMut(u32, &str, Option<&str>),
    ) {
        if self.expected_paths == 0 && self.expected_bytes == 0 {
            return;
        }
        let in_flight: u64 = self.copy_path_bytes.values().copied().sum();
        let done_bytes = self
            .completed_path_bytes
            .saturating_add(in_flight)
            .min(self.expected_bytes);
        let frac = if self.expected_bytes > 0 {
            (done_bytes as f64 / self.expected_bytes as f64).clamp(0.0, 1.0)
        } else {
            (self.done_paths as f64 / self.expected_paths.max(1) as f64).clamp(0.0, 1.0)
        };
        let pct = (27.0 + frac * 45.0).round().clamp(27.0, 72.0) as u32;
        let msg = if self.expected_bytes >= 1024 * 1024 {
            let done_mib = done_bytes as f64 / (1024.0 * 1024.0);
            let total_mib = self.expected_bytes as f64 / (1024.0 * 1024.0);
            format!(
                "Downloading SpectreOS packages ({}/{} · {:.0}/{:.0} MiB)…",
                self.done_paths.min(self.expected_paths),
                self.expected_paths,
                done_mib,
                total_mib,
            )
        } else {
            format!(
                "Downloading SpectreOS packages ({}/{})…",
                self.done_paths.min(self.expected_paths),
                self.expected_paths,
            )
        };
        let bucket = (frac * 10.0).floor() as u32;
        let log = if bucket > self.last_log_bucket
            || (self.last_log_bucket == 0 && self.expected_paths > 0)
        {
            self.last_log_bucket = bucket.max(1);
            Some(msg.as_str())
        } else {
            None
        };
        self.emit(pct, &msg, log, force, on_progress);
    }

    fn emit(
        &mut self,
        percent: u32,
        status: &str,
        log: Option<&str>,
        force: bool,
        on_progress: &mut dyn FnMut(u32, &str, Option<&str>),
    ) {
        let percent = percent.max(self.last_percent);
        let elapsed = self.last_emit.elapsed() >= Duration::from_millis(120);
        if force
            || log.is_some()
            || percent > self.last_percent
            || (elapsed && status != self.last_status)
        {
            self.last_percent = percent;
            self.last_status.clear();
            self.last_status.push_str(status);
            self.last_emit = Instant::now();
            on_progress(percent, status, log);
        }
    }

    fn record_error_line(&mut self, line: &str) {
        let cleaned = strip_ansi(line);
        let trimmed = cleaned.trim();
        if trimmed.is_empty() {
            return;
        }
        if self.errors.len() >= 24 {
            self.errors.remove(0);
        }
        self.errors.push(trimmed.to_owned());
    }

    fn best_error(&self) -> String {
        let detail = ["Reason:", "error:"].into_iter().find_map(|prefix| {
            self.errors.iter().rev().find_map(|line| {
                line.strip_prefix(prefix)
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
            })
        });
        detail
            .or_else(|| self.errors.last().map(String::as_str))
            .unwrap_or("See the Nix configuration and system logs")
            .chars()
            .take(360)
            .collect()
    }
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for next in chars.by_ref() {
                if ('@'..='~').contains(&next) {
                    break;
                }
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn run_nix_streaming(
    mut command: Command,
    stage: &str,
    phase: NixPhase,
    on_progress: &mut dyn FnMut(u32, &str, Option<&str>),
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut child = command
        .args(["--log-format", "internal-json", "-v", "--option", "log-lines", "8"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("{stage}: {error}"))?;

    let mut stdout_pipe = child.stdout.take().ok_or("Missing Nix stdout pipe")?;
    let stdout_thread = std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = stdout_pipe.read_to_end(&mut out);
        out
    });

    let stderr_pipe = child.stderr.take().ok_or("Missing Nix stderr pipe")?;
    let mut tracker = NixProgressTracker::new(phase);
    let mut reader = BufReader::new(stderr_pipe);
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            break;
        }
        tracker.feed_line(&line, on_progress);
    }

    let status = child.wait()?;
    let stdout = stdout_thread
        .join()
        .map_err(|_| format!("{stage}: stdout reader panicked"))?;
    if !status.success() {
        return Err(format!("{stage}: {} ({status})", tracker.best_error()).into());
    }
    Ok(stdout)
}

/// Exercise cache restoration and the NixOS image recipe with an operator-trusted local plan.
pub fn build_for_test(
    manifest: &Path,
    store: &str,
    key: &str,
    cache_override: Option<&str>,
) -> Result<PathBuf, Box<dyn Error>> {
    let mut bytes = Vec::new();
    File::open(manifest)?.take(65_537).read_to_end(&mut bytes)?;
    if bytes.len() > 65_536 {
        return Err("Cache plan is too large".into());
    }
    let plan: CachePlan = serde_json::from_slice(&bytes)?;
    restore_and_build_with_progress(&plan, store, key, cache_override, &mut |_, _, _| {})
}

pub(crate) fn restore_and_build_with_progress(
    plan: &CachePlan,
    store: &str,
    key: &str,
    cache_override: Option<&str>,
    on_progress: &mut dyn FnMut(u32, &str, Option<&str>),
) -> Result<PathBuf, Box<dyn Error>> {
    if !Path::new(store).is_absolute() || store == "/" || store.contains('?') {
        return Err("Specify an absolute directory for the private Nix store".into());
    }
    if plan.schema != 1
        || plan.product != "sunfish"
        || !store_path(&plan.output)
        || !plan.recipe.ends_with(".drv")
        || plan.roots.is_empty()
        || plan.roots.len() > 128
        || !plan.roots.iter().all(|path| store_path(path))
        || !plan.roots.contains(&plan.recipe)
        || !plan.roots.contains(&plan.system)
        || plan.roots.contains(&plan.output)
    {
        return Err("Invalid Sunfish cache plan".into());
    }
    let cache = cache_override.unwrap_or(&plan.cache);
    if !key.contains(':') || key.chars().any(char::is_whitespace) {
        return Err("Cache testing requires its trusted Nix public key".into());
    }
    if !cache.starts_with("https://") && !cache.starts_with("file:///") {
        return Err("Expected an HTTPS or local file Nix cache".into());
    }
    let mut copy = vec![
        "copy",
        "--from",
        cache,
        "--to",
        store,
        "--option",
        "trusted-public-keys",
        key,
        "--option",
        "require-sigs",
        "true",
        "--option",
        "connect-timeout",
        "15",
        "--option",
        "stalled-download-timeout",
        "60",
        "--option",
        "download-attempts",
        "5",
        "--option",
        "http-connections",
        "16",
    ];
    copy.extend(plan.roots.iter().map(String::as_str));
    let runtime = NixRuntime::new(Path::new(store))?;
    let copy_staging = tempfile::tempdir_in(store)?;
    on_progress(
        25,
        "Connecting to SpectreOS package cache…",
        Some(&format!(
            "Restoring {} signed root path(s) from {cache}",
            plan.roots.len()
        )),
    );
    let mut last_err = None;
    for attempt in 1..=3u32 {
        let mut restore = runtime.command();
        restore.env("TMPDIR", copy_staging.path()).args(&copy);
        match run_nix_streaming(
            restore,
            "Could not restore the signed Sunfish cache",
            NixPhase::Copy,
            on_progress,
        ) {
            Ok(_) => {
                last_err = None;
                break;
            }
            Err(err) if attempt < 3 => {
                let retry_msg = format!("Package download interrupted, retrying ({attempt}/3)…");
                on_progress(25, &retry_msg, Some(&retry_msg));
                std::thread::sleep(Duration::from_secs(u64::from(attempt) * 2));
                last_err = Some(err);
            }
            Err(err) => {
                last_err = Some(err);
                break;
            }
        }
    }
    if let Some(err) = last_err {
        return Err(err);
    }

    on_progress(
        73,
        "Building SpectreOS filesystem image…",
        Some("All signed packages restored; building ext4 rootfs image offline…"),
    );
    let installable = format!("{}^out", plan.recipe);
    let staging = tempfile::tempdir_in(store)?;
    let mut build = runtime.command();
    build.env("TMPDIR", staging.path()).args([
        "build",
        "--store",
        store,
        "--offline",
        "--no-link",
        "--print-out-paths",
        "--option",
        "builders",
        "",
        "--option",
        "build-users-group",
        "",
        "--option",
        "substituters",
        "",
        "--option",
        "allow-import-from-derivation",
        "false",
        &installable,
    ]);
    let built = run_nix_streaming(
        build,
        "Could not build the Sunfish filesystem offline",
        NixPhase::Build,
        on_progress,
    )?;
    if std::str::from_utf8(&built)?.trim() != plan.output {
        return Err("The offline image build did not return the planned output".into());
    }
    on_progress(80, "Filesystem image built", Some("Offline ext4 rootfs image built and verified"));
    Ok(Path::new(store).join(plan.output.trim_start_matches('/')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nix_progress_tracker_parses_copy_paths_and_errors() {
        let mut tracker = NixProgressTracker::new(NixPhase::Copy);
        let mut updates: Vec<(u32, String)> = Vec::new();
        let mut record = |pct: u32, msg: &str, _log: Option<&str>| {
            updates.push((pct, msg.to_owned()))
        };

        tracker.feed_line(
            r#"@nix {"action":"start","id":10,"level":3,"parent":0,"text":"copying 4 paths","type":103}"#,
            &mut record,
        );
        tracker.feed_line(
            r#"@nix {"action":"result","fields":[100,104857600],"id":10,"type":106}"#,
            &mut record,
        );
        tracker.feed_line(
            r#"@nix {"action":"start","id":11,"level":3,"parent":0,"text":"copying path","type":100}"#,
            &mut record,
        );
        tracker.feed_line(
            r#"@nix {"action":"result","fields":[52428800,52428800,0,0],"id":11,"type":105}"#,
            &mut record,
        );
        tracker.feed_line(r#"@nix {"action":"stop","id":11}"#, &mut record);
        tracker.feed_line(
            r#"@nix {"action":"result","fields":[2,4,0,0],"id":10,"type":105}"#,
            &mut record,
        );
        tracker.feed_line(
            r#"@nix {"action":"msg","level":0,"msg":"\u001b[31;1merror:\u001b[0m unable to download"}"#,
            &mut record,
        );

        assert!(updates.iter().any(|(p, m)| *p >= 48 && *p <= 52 && m.contains("50/100 MiB")));
        assert_eq!(tracker.best_error(), "unable to download");
    }
}
