//! Codex uses a persistent A2A context. OpenCode only receives its own chat turns.
mod a2a;
use super::*;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};

const MODEL: &str = "deepseek-v4.1-flash-free";
const LIMIT: &str = "OpenCode’s free limit was reached. Try again later.";
const UNAVAILABLE: &str = "OpenCode is unavailable. Try again later.";
const HISTORY: usize = 4;
type Reply = Result<String, &'static str>;

#[derive(Default)]
pub(super) struct Chat {
    turns: Vec<(String, String)>,
    pending: Option<(
        String,
        Receiver<Result<(String, Option<String>), &'static str>>,
    )>,
    catalog: a2a::Catalog,
    discovery: Option<Receiver<Result<a2a::Catalog, &'static str>>>,
    loading: Option<(
        String,
        Receiver<Result<Vec<(String, String)>, &'static str>>,
    )>,
    started: bool,
    model: Option<String>,
    context: Option<String>,
    free: bool,
    pub(super) picker: bool,
    pub(super) page: usize,
    error: Option<&'static str>,
    follow: bool,
    lines: Vec<(bool, String)>,
    width: f32,
}

fn request(turns: &[(String, String)], text: &str) -> Value {
    let mut messages = vec![json!({"role":"system","content":
        "You are Cortana, a friendly conversational assistant. Reply briefly in plain text in the user's language. You cannot access files, search, or take actions. Never claim you have done so."})];
    for (question, answer) in turns.iter().rev().take(HISTORY).rev() {
        messages.push(json!({"role":"user","content":question}));
        messages.push(json!({"role":"assistant","content":answer}));
    }
    messages.push(json!({"role":"user","content":text}));
    json!({"model":MODEL, "messages":messages, "tool_choice":"none","stream":false,"max_tokens":1024})
}

fn response(bytes: &[u8]) -> Reply {
    let body: Value = serde_json::from_slice(bytes).map_err(|_| UNAVAILABLE)?;
    if body["error"]["type"] == "FreeUsageLimitError" {
        return Err(LIMIT);
    }
    let message = &body["choices"][0]["message"];
    if !body["error"].is_null()
        || !message["tool_calls"].is_null()
        || !message["function_call"].is_null()
        || message["role"] != "assistant"
    {
        return Err(UNAVAILABLE);
    }
    let text = message["content"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(UNAVAILABLE)?;
    Ok(text
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(4096)
        .collect())
}

#[cfg(not(target_arch = "wasm32"))]
fn complete(body: Value) -> Reply {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    // No shell or interpolation. Disable curlrc, proxies and redirects. Send the
    // JSON body on stdin so messages don't appear in the process list.
    let mut child = Command::new("/run/current-system/sw/bin/curl")
        .env_clear()
        .current_dir("/")
        .args([
            "-q",
            "--silent",
            "--proto",
            "=https",
            "--connect-timeout",
            "8",
            "--max-time",
            "40",
            "--max-filesize",
            "131072",
            "--cacert",
            "/etc/ssl/certs/ca-certificates.crt",
            "--header",
            "Content-Type: application/json",
            "--data-binary",
            "@-",
            "https://opencode.ai/inference/openai/v1/chat/completions",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| UNAVAILABLE)?;
    let sent = child
        .stdin
        .take()
        .unwrap()
        .write_all(body.to_string().as_bytes());
    let output = child.wait_with_output().map_err(|_| UNAVAILABLE)?;
    if sent.is_err() || !output.status.success() {
        return Err(UNAVAILABLE);
    }
    response(&output.stdout)
}

#[cfg(target_arch = "wasm32")]
fn complete(_: Value) -> Reply {
    Err(UNAVAILABLE)
}

impl Chat {
    pub(super) fn refresh(&mut self) {
        if self.discovery.is_some() {
            return;
        }
        self.started = true;
        if cfg!(test) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        if std::thread::Builder::new()
            .name("codex-discovery".into())
            .spawn(move || {
                let _ = tx.send(a2a::discover());
            })
            .is_ok()
        {
            self.discovery = Some(rx);
        }
    }

    pub(super) fn update(&mut self, f: &mut Frame<'_>, now: f64) {
        if !self.started {
            self.refresh();
        }
        if let Some(rx) = &self.discovery {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => f.wake_at(now + 0.12),
                result => {
                    self.discovery = None;
                    if let Ok(Ok(catalog)) = result {
                        if self.model.is_none() {
                            self.model = catalog.models.first().cloned();
                        }
                        self.catalog = catalog;
                        if self.error == Some(a2a::OFFLINE) {
                            self.error = None;
                        }
                    } else if !self.free {
                        self.error = Some(a2a::OFFLINE);
                    }
                }
            }
        }
        if let Some((id, rx)) = &self.loading {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => f.wake_at(now + 0.12),
                result => {
                    if let Ok(Ok(turns)) = result {
                        self.context = Some(id.clone());
                        self.turns = turns;
                        self.free = false;
                        self.error = None;
                        self.follow = true;
                    } else {
                        self.error = Some("Could not load chat");
                    }
                    self.loading = None;
                }
            }
        }
    }

    fn reset(&mut self) {
        self.context = None;
        self.turns.clear();
        self.follow = true;
        self.error = None;
    }

    pub(super) fn menu(&mut self, ui: &mut Phone<Action>, ink: Color, height: f32) {
        let mut y = 60.;
        let mut rows = Vec::new();
        if self.picker {
            rows.push(("OpenCode · Free".to_string(), self.free, Action::Free));
            for (i, name) in self.catalog.models.iter().enumerate() {
                rows.push((
                    name.clone(),
                    !self.free && self.model.as_ref() == Some(name),
                    Action::Model(i),
                ));
            }
        } else {
            y = 156.;
            ui.pane_item(
                y,
                "+ New chat",
                metro::Symbol::None,
                ink,
                false,
                Action::New,
            );
            y += 48.;
            ui.text(
                rect(20., y, 220., 32.),
                "RECENT CODEX CHATS",
                13.,
                ink.opacity(0.7),
                0,
            );
            y += 32.;
            for (i, (id, title)) in self.catalog.chats.iter().enumerate() {
                rows.push((
                    title.clone(),
                    self.context.as_ref() == Some(id),
                    Action::Recent(i),
                ));
            }
        }
        if rows.is_empty() {
            ui.text(
                rect(20., y, 220., 36.),
                if self.discovery.is_some() {
                    "Connecting…"
                } else {
                    "No recent chats"
                },
                15.,
                ink,
                0,
            );
            return;
        }
        let count = (((height - y) / 48.) as usize).saturating_sub(1).max(1);
        let pages = rows.len().div_ceil(count);
        self.page %= pages;
        for (label, selected, action) in rows.into_iter().skip(self.page * count).take(count) {
            ui.pane_item(y, &label, metro::Symbol::None, ink, selected, action);
            y += 48.;
        }
        if pages > 1 {
            ui.pane_item(
                y,
                &format!("More  ·  {} / {}", self.page + 1, pages),
                metro::Symbol::None,
                ink,
                false,
                Action::More,
            );
        }
    }

    pub(super) fn choose(&mut self, action: Action) {
        if self.busy() {
            return;
        }
        match action {
            Action::Free => {
                if !self.free {
                    self.reset();
                }
                self.free = true;
            }
            Action::Model(i) => {
                if self.free {
                    self.reset();
                }
                self.free = false;
                self.model = self.catalog.models.get(i).cloned();
                self.error = None;
            }
            Action::New => self.reset(),
            Action::Recent(i) => {
                let Some((id, _)) = self.catalog.chats.get(i) else {
                    return;
                };
                let id = id.clone();
                let target = id.clone();
                let (tx, rx) = mpsc::channel();
                if std::thread::Builder::new()
                    .name("codex-history".into())
                    .spawn(move || {
                        let _ = tx.send(a2a::history(&target));
                    })
                    .is_ok()
                {
                    self.loading = Some((id, rx));
                }
            }
            _ => {}
        }
    }

    pub(super) fn busy(&self) -> bool {
        self.pending.is_some() || self.loading.is_some()
    }

    pub(super) fn send(&mut self, draft: &mut String) {
        let prompt = draft.trim();
        if self.busy() || prompt.is_empty() {
            return;
        }
        if prompt.chars().count() > 1024 {
            self.error = Some("Please shorten your message to 1,024 characters.");
            return;
        }
        let model = if self.free {
            None
        } else if let Some(name) = &self.model {
            Some(name.clone())
        } else {
            self.error = Some(a2a::OFFLINE);
            self.refresh();
            return;
        };
        let context = self.context.clone();
        let body = if self.free {
            request(&self.turns, prompt)
        } else {
            Value::String(prompt.into())
        };
        // Closing and reopening Finder cannot start unbounded parallel requests.
        static ACTIVE: AtomicBool = AtomicBool::new(false);
        if ACTIVE.swap(true, Ordering::AcqRel) {
            self.error = Some("Another message is still sending. Try again shortly.");
            return;
        }

        let (tx, rx) = mpsc::channel();
        if std::thread::Builder::new()
            .name("cortana-chat".into())
            .spawn(move || {
                let result = match model {
                    Some(name) => a2a::send(&name, context.as_deref(), body.as_str().unwrap()),
                    None => complete(body).map(|a| (a, None)),
                };
                ACTIVE.store(false, Ordering::Release);
                let _ = tx.send(result);
            })
            .is_err()
        {
            ACTIVE.store(false, Ordering::Release);
            self.error = Some(UNAVAILABLE);
            return;
        }
        self.pending = Some((std::mem::take(draft), rx));
        self.error = None;
        self.follow = true;
    }

    fn poll(&mut self, draft: &mut String) {
        let Some((_, rx)) = &self.pending else { return };
        let reply = match rx.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(UNAVAILABLE),
            Ok(result) => result,
        };
        let (question, _) = self.pending.take().unwrap();
        match reply {
            Ok((answer, context)) => {
                self.context = context;
                self.turns.push((question, answer));
                if self.turns.len() > if self.free { HISTORY } else { 12 } {
                    self.turns.remove(0);
                }
            }
            Err(error) => {
                *draft = question;
                self.error = Some(error);
            }
        }
        self.follow = true;
    }

    pub(super) fn show(
        &mut self,
        f: &mut Frame<'_>,
        area: Rect,
        ink: Color,
        now: f64,
        age: f32,
        focused: bool,
        draft: &mut String,
        scroll: &mut f32,
        max_scroll: &mut f32,
    ) -> bool {
        self.update(f, now);
        self.poll(draft);
        let footer = rect(area.x, area.y + area.height - 46., area.width, 46.);
        let view = Rect {
            height: (area.height - 48.).max(0.),
            ..area
        };
        let style = text_style(17., 400, 0);
        if self.follow || self.width != view.width {
            self.width = view.width;
            self.lines.clear();
            let mut add = |mine: bool, text: &str| {
                let width = view.width - 28.;
                for para in text.split('\n') {
                    let mut line = String::new();
                    let mut used = 0.;
                    for word in para.split_inclusive(char::is_whitespace) {
                        if !line.is_empty() && used + f.text_width(word, style) > width {
                            self.lines.push((mine, std::mem::take(&mut line)));
                            used = 0.;
                        }
                        for ch in word.chars() {
                            let w = f.text_width(ch.encode_utf8(&mut [0; 4]), style);
                            if !line.is_empty() && used + w > width {
                                self.lines.push((mine, std::mem::take(&mut line)));
                                used = 0.;
                            }
                            line.push(ch);
                            used += w;
                        }
                    }
                    self.lines.push((mine, line));
                }
            };
            for (q, a) in &self.turns {
                add(true, q);
                add(false, a);
            }
            if let Some((q, _)) = &self.pending {
                add(true, q);
            }
        }
        *max_scroll = (self.lines.len() as f32 * 26. - view.height).max(0.);
        if std::mem::take(&mut self.follow) {
            *scroll = *max_scroll;
        }
        *scroll = scroll.clamp(0., *max_scroll);
        f.scroll_viewport(LAUNCHER_ID + 305, view, scroll, *max_scroll);
        if self.lines.is_empty() {
            let mut ui = Phone::<()>::new(metro::BLUE);
            let entrance = finder::Entrance::pulse_at(age.min(finder::DURATION));
            let mut pulse = if age < finder::DURATION {
                finder::Pulse::at(age)
            } else {
                finder::Pulse::focused(if focused && age.is_finite() {
                    age - finder::DURATION
                } else {
                    finder::FOCUS_MS
                })
            };
            pulse.y += view.y;
            ui.search_pulse(
                view.x + view.width / 2.,
                pulse,
                if ink == metro::WHITE {
                    metro::BLACK
                } else {
                    metro::WHITE
                },
            );
            f.within(view, |f| {
                f.replay_paint(&ui.commands);
                f.styled_text(
                    rect(view.x, view.y + entrance.heading_y, view.width, 48.),
                    "How can I help?",
                    ink.opacity(entrance.opacity),
                    text_style(30., 300, 1),
                );
            });
            if age < finder::DURATION || (focused && age.is_finite()) {
                f.wake_at(now + 1. / 30.);
            }
        } else {
            f.within(view, |f| {
                for (i, (mine, line)) in
                    self.lines.iter().enumerate().skip((*scroll / 26.) as usize)
                {
                    let y = view.y + i as f32 * 26. - *scroll;
                    if y >= view.y + view.height {
                        break;
                    }
                    let row = rect(view.x + 4., y, view.width - 8., 26.);
                    if *mine {
                        f.paint_rect(row, 0., metro::BLUE.opacity(0.21));
                    }
                    f.styled_text(rect(row.x + 9., y, row.width - 18., 26.), line, ink, style);
                }
            });
        }
        if self.busy() {
            f.wake_at(now + 0.12);
        }
        let label = if self.free {
            "OpenCode · Free · Text only".to_owned()
        } else if let Some(name) = &self.model {
            format!("Codex · {name} · Agent")
        } else if self.discovery.is_some() {
            "Connecting to Codex…".to_owned()
        } else {
            "Select model".to_owned()
        };
        let status = self.error.unwrap_or(if self.loading.is_some() {
            "Loading chat…"
        } else if self.busy() {
            if self.free {
                "Waiting for OpenCode…"
            } else {
                "Codex working…"
            }
        } else if self.free {
            "Send only nonprivate text"
        } else {
            "Full access · Tap to change model"
        });
        let button = f.target(
            LAUNCHER_ID + 312,
            footer,
            "Select model",
            !self.busy(),
            Role::Button,
        );
        if button.pressed {
            f.paint_rect(footer, 0., ink.opacity(0.12));
        }
        f.styled_text(
            rect(footer.x, footer.y, footer.width, 24.),
            &label,
            ink,
            text_style(15., 400, 1),
        );
        f.styled_text(
            rect(footer.x, footer.y + 24., footer.width, 21.),
            status,
            ink.opacity(0.8),
            text_style(12., 400, 1),
        );
        if button.clicked {
            self.page = 0;
            self.picker = true;
            self.refresh();
            f.continuous(area);
        }
        button.clicked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changing_providers_drops_context_but_changing_codex_models_keeps_it() {
        let mut chat = Chat::default();
        chat.catalog.models = vec!["one".into(), "two".into()];
        chat.context = Some("private".into());
        chat.turns.push(("question".into(), "reply".into()));
        chat.choose(Action::Model(1));
        assert_eq!(chat.model.as_deref(), Some("two"));
        assert_eq!(chat.context.as_deref(), Some("private"));
        chat.choose(Action::Free);
        assert!(chat.free && chat.context.is_none() && chat.turns.is_empty());
        chat.choose(Action::Model(0));
        assert!(!chat.free && chat.context.is_none());
    }
    #[test]
    fn only_chat_turns_are_sent_without_tools() {
        let turns = vec![("hello".into(), "Hi!".into()); 6];
        let body = request(&turns, "@/tmp/example ; /search");
        assert_eq!(body["messages"].as_array().unwrap().len(), 10);
        assert_eq!(body["messages"][9]["content"], "@/tmp/example ; /search");
        assert!(body["model"].as_str().unwrap().ends_with("-free"));
        assert_eq!(body["tool_choice"], "none");
        assert!(body.get("tools").is_none());
        assert_eq!(body.as_object().unwrap().len(), 5);
    }

    #[test]
    fn accepts_plain_text_and_rejects_actions_and_bad_responses() {
        let reply =
            |msg: Value| response(json!({"choices":[{"message":msg}]}).to_string().as_bytes());
        assert_eq!(
            reply(json!({"role":"assistant","content":" Hello! "})),
            Ok("Hello!".into())
        );
        for field in ["tool_calls", "function_call"] {
            let mut msg = json!({"role":"assistant","content":"execute"});
            msg[field] = json!([{"name":"search"}]);
            assert_eq!(reply(msg), Err(UNAVAILABLE));
        }
        assert_eq!(response(b"bad"), Err(UNAVAILABLE));
        assert_eq!(
            response(br#"{"error":{"type":"FreeUsageLimitError"}}"#),
            Err(LIMIT)
        );
    }

    #[test]
    fn a_failed_send_restores_the_draft_and_success_adds_context() {
        let mut chat = Chat::default();
        let mut draft = String::new();
        for answer in [Err(LIMIT), Ok("Hello!".into())] {
            let (tx, rx) = mpsc::channel();
            chat.pending = Some(("Hi".into(), rx));
            tx.send(answer.clone().map(|a: String| (a, None))).unwrap();
            chat.poll(&mut draft);
            if answer.is_err() {
                assert_eq!(draft, "Hi");
                assert!(chat.turns.is_empty());
                draft.clear();
            }
        }
        assert_eq!(
            chat.turns,
            vec![(String::from("Hi"), String::from("Hello!"))]
        );
        assert!(!chat.busy());
    }
}
