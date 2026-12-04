//! Non-blocking client for `/run/spectre-fingerprint/control.sock` used by
//! SpectreOS Settings (`SettingsPage::Fingerprint`). Works across all devices
//! exposing the unified SpectreOS fingerprint socket (Pixel 4a, Poco F1, etc.)
//! and degrades cleanly on platforms without the socket (e.g. desktop / WASM).

#[derive(Clone, Debug, Default)]
pub struct FingerprintUiState {
    pub available: bool,
    pub ready: bool,
    pub enrolled_count: usize,
    pub busy: bool,
    pub busy_kind: Option<FpOpKind>,
    pub needs_pin: bool,
    pub pin_setup: bool,
    pub pin_entry: String,
    pub remaining: Option<usize>,
    pub title: String,
    pub message: String,
    pub last_ok: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FpOpKind {
    Refresh,
    Test,
    Enroll,
    Verify,
    Delete,
}

#[derive(Clone, Debug)]
pub enum FpUpdate {
    Progress {
        title: String,
        message: String,
        remaining: Option<usize>,
    },
    Done {
        kind: FpOpKind,
        ok: bool,
        ready: Option<bool>,
        enrolled_count: Option<usize>,
        needs_pin: bool,
        pin_setup: bool,
        title: String,
        message: String,
    },
}

pub struct FingerprintClient {
    pub state: FingerprintUiState,
    #[cfg(unix)]
    rx: Option<std::sync::mpsc::Receiver<FpUpdate>>,
}

impl Default for FingerprintClient {
    fn default() -> Self {
        Self {
            state: FingerprintUiState {
                title: "Checking fingerprint sensor…".into(),
                ..Default::default()
            },
            #[cfg(unix)]
            rx: None,
        }
    }
}

impl FingerprintClient {
    pub fn poll(&mut self) {
        #[cfg(unix)]
        {
            let mut finished = false;
            if let Some(rx) = &self.rx {
                while let Ok(ev) = rx.try_recv() {
                    match ev {
                        FpUpdate::Progress { title, message, remaining } => {
                            self.state.title = title;
                            self.state.message = message;
                            self.state.remaining = remaining;
                        }
                        FpUpdate::Done {
                            kind,
                            ok,
                            ready,
                            enrolled_count,
                            needs_pin,
                            pin_setup,
                            title,
                            message,
                        } => {
                            self.state.busy = false;
                            self.state.busy_kind = None;
                            self.state.remaining = None;
                            self.state.last_ok = Some(ok);
                            if let Some(r) = ready {
                                self.state.ready = r;
                                self.state.available = true;
                            }
                            if let Some(c) = enrolled_count {
                                self.state.enrolled_count = c;
                                self.state.available = true;
                            }
                            if kind == FpOpKind::Refresh && !ok && ready.is_none() && enrolled_count.is_none() {
                                self.state.available = false;
                                self.state.ready = false;
                            }
                            self.state.needs_pin = needs_pin;
                            if needs_pin {
                                self.state.pin_setup = pin_setup;
                            } else if ok && kind == FpOpKind::Enroll {
                                self.state.pin_entry.clear();
                                self.state.pin_setup = false;
                            }
                            self.state.title = title;
                            self.state.message = message;
                            finished = true;
                        }
                    }
                }
            }
            if finished {
                self.rx = None;
            }
        }
    }

    pub fn refresh(&mut self) {
        self.start_op(FpOpKind::Refresh, "status".into());
    }

    pub fn test_sensor(&mut self) {
        self.start_op(FpOpKind::Test, "test".into());
    }

    pub fn verify(&mut self) {
        self.start_op(FpOpKind::Verify, "verify".into());
    }

    pub fn delete_all(&mut self) {
        self.start_op(FpOpKind::Delete, "delete".into());
    }

    pub fn enroll(&mut self, pin: Option<&str>) {
        let cmd = match pin {
            Some(p) if !p.is_empty() => format!("enroll {p}"),
            _ => "enroll".into(),
        };
        self.start_op(FpOpKind::Enroll, cmd);
    }

    #[cfg(not(unix))]
    fn start_op(&mut self, _kind: FpOpKind, _cmd: String) {
        self.state.available = false;
        self.state.ready = false;
        self.state.busy = false;
        self.state.title = "Fingerprint unavailable".into();
        self.state.message = "No fingerprint hardware service on this platform.".into();
    }

    #[cfg(unix)]
    fn start_op(&mut self, kind: FpOpKind, cmd: String) {
        use std::io::{BufRead, BufReader, Write};
        use std::os::unix::net::UnixStream;
        use std::sync::mpsc;
        use std::time::Duration;

        if self.state.busy {
            return;
        }
        self.state.busy = true;
        self.state.busy_kind = Some(kind);
        self.state.remaining = None;
        if kind == FpOpKind::Enroll {
            self.state.needs_pin = false;
        }
        self.state.title = match kind {
            FpOpKind::Refresh => "Checking sensor…".into(),
            FpOpKind::Test => "Testing sensor…".into(),
            FpOpKind::Enroll => "Starting enrollment…".into(),
            FpOpKind::Verify => "Touch rear sensor…".into(),
            FpOpKind::Delete => "Deleting fingerprints…".into(),
        };
        self.state.message.clear();

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);

        let _ = std::thread::Builder::new()
            .name("settings-fp".into())
            .spawn(move || {
                const SOCK: &str = "/run/spectre-fingerprint/control.sock";
                let Ok(mut stream) = UnixStream::connect(SOCK) else {
                    let _ = tx.send(FpUpdate::Done {
                        kind,
                        ok: false,
                        ready: None,
                        enrolled_count: None,
                        needs_pin: false,
                        pin_setup: false,
                        title: "No fingerprint sensor detected".into(),
                        message: "Fingerprint hardware service is not running on this device.".into(),
                    });
                    return;
                };
                let timeout = match kind {
                    FpOpKind::Enroll | FpOpKind::Verify => Duration::from_secs(125),
                    _ => Duration::from_secs(8),
                };
                let _ = stream.set_read_timeout(Some(timeout));
                let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
                if writeln!(stream, "{cmd}").is_err() || stream.flush().is_err() {
                    let _ = tx.send(FpUpdate::Done {
                        kind,
                        ok: false,
                        ready: None,
                        enrolled_count: None,
                        needs_pin: false,
                        pin_setup: false,
                        title: "Sensor communication failed".into(),
                        message: "Could not send command to fingerprint service.".into(),
                    });
                    return;
                }
                let reader = BufReader::new(stream);
                for line in reader.lines() {
                    let Ok(line) = line else { break };
                    if json_str(&line, "event").as_deref() == Some("progress") {
                        let _ = tx.send(FpUpdate::Progress {
                            title: json_str(&line, "title").unwrap_or_else(|| "Touch rear sensor".into()),
                            message: json_str(&line, "message").unwrap_or_default(),
                            remaining: json_usize(&line, "remaining"),
                        });
                        continue;
                    }
                    let ok = json_bool(&line, "ok").unwrap_or(false);
                    let ready = json_bool(&line, "ready");
                    let mut enrolled_count = json_usize(&line, "enrolled_count");
                    let needs_pin = json_bool(&line, "needs_pin").unwrap_or(false);
                    let pin_setup = json_bool(&line, "pin_setup").unwrap_or(false);
                    let title = json_str(&line, "title")
                        .unwrap_or_else(|| if ok { "Sensor ready".into() } else { "Operation failed".into() });
                    let message = json_str(&line, "message").unwrap_or_default();

                    // Poco F1's `status` does not include `enrolled_count`; follow up with `list`.
                    if kind == FpOpKind::Refresh && ok && ready == Some(true) && enrolled_count.is_none() {
                        if let Ok(mut list_stream) = UnixStream::connect(SOCK) {
                            let _ = list_stream.set_read_timeout(Some(Duration::from_secs(12)));
                            let _ = list_stream.set_write_timeout(Some(Duration::from_secs(3)));
                            if writeln!(list_stream, "list").is_ok() && list_stream.flush().is_ok() {
                                let mut list_reader = BufReader::new(list_stream);
                                let mut list_line = String::new();
                                if list_reader.read_line(&mut list_line).is_ok() {
                                    if json_bool(&list_line, "ok") == Some(true) {
                                        enrolled_count = json_usize(&list_line, "enrolled_count");
                                    }
                                }
                            }
                        }
                    }

                    let _ = tx.send(FpUpdate::Done {
                        kind,
                        ok,
                        ready,
                        enrolled_count,
                        needs_pin,
                        pin_setup,
                        title,
                        message,
                    });
                    return;
                }
                let _ = tx.send(FpUpdate::Done {
                    kind,
                    ok: false,
                    ready: None,
                    enrolled_count: None,
                    needs_pin: false,
                    pin_setup: false,
                    title: "Sensor connection closed".into(),
                    message: "No final response received from fingerprint service.".into(),
                });
            });
    }
}

#[cfg(unix)]
fn json_str(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let idx = json.find(&needle)?;
    let rest = json[idx + needle.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut esc = false;
    for ch in rest.chars() {
        if esc {
            out.push(ch);
            esc = false;
        } else if ch == '\\' {
            esc = true;
        } else if ch == '"' {
            return Some(out);
        } else {
            out.push(ch);
        }
    }
    None
}

#[cfg(unix)]
fn json_bool(json: &str, key: &str) -> Option<bool> {
    let needle = format!("\"{key}\"");
    let idx = json.find(&needle)?;
    let rest = json[idx + needle.len()..].trim_start().strip_prefix(':')?.trim_start();
    if rest.starts_with("true") {
        Some(true)
    } else if rest.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

#[cfg(unix)]
fn json_usize(json: &str, key: &str) -> Option<usize> {
    let needle = format!("\"{key}\"");
    let idx = json.find(&needle)?;
    let rest = json[idx + needle.len()..].trim_start().strip_prefix(':')?.trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}
