use zeroize::{Zeroize, Zeroizing};

use bhoo::{Color, Frame, Key, MotionPreference, Rect, Role, TextStyle};

const TEXT: Color = Color(235, 238, 246, 255);
const MUTED: Color = Color(173, 184, 203, 255);
const ACCENT: Color = Color(165, 194, 255, 255);
const CARD: Color = Color(28, 33, 44, 255);
const OUTLINE: Color = Color(91, 104, 127, 255);
const PASSWORD_ID: u64 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Decision {
    #[default]
    Pending,
    Approved,
    Cancelled,
}

#[derive(Default)]
pub struct Prompt {
    password: Zeroizing<String>,
    live: Option<LivePrompt>,
    rejected: bool,
    initialized: bool,
}

struct LivePrompt {
    message: String,
    account: String,
    challenge: String,
}

impl Prompt {
    pub fn live(message: String, account: String, challenge: String, retry: bool) -> Self {
        Self {
            live: Some(LivePrompt {
                message,
                account,
                challenge,
            }),
            rejected: retry,
            ..Self::default()
        }
    }

    /// The caller forwards these bytes to polkit. Only polkit can approve the request.
    pub fn take_response(&mut self) -> Zeroizing<String> {
        std::mem::take(&mut self.password)
    }

    #[cfg(target_arch = "wasm32")]
    pub fn set_demo_password(&mut self, id: u64, value: &str) {
        if id == PASSWORD_ID {
            *self.password = value
                .chars()
                .filter(|ch| !ch.is_control())
                .take(24)
                .collect();
            self.rejected = false;
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn rejected(&self) -> bool {
        self.rejected
    }

    fn authenticate(&mut self) -> Decision {
        let approved = self.password.as_str() == "demo";
        self.password.zeroize();
        self.rejected = !approved;
        if approved {
            Decision::Approved
        } else {
            Decision::Pending
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn keyboard_text(&mut self, text: &str) {
        let remaining = 24usize.saturating_sub(self.password.chars().count());
        self.password
            .extend(text.chars().filter(|ch| !ch.is_control()).take(remaining));
        self.rejected = false;
    }

    #[cfg(target_arch = "wasm32")]
    pub fn keyboard_backspace(&mut self) {
        self.password.pop();
        self.rejected = false;
    }

    #[cfg(target_arch = "wasm32")]
    pub fn keyboard_submit(&mut self) -> Decision {
        if self.password.is_empty() {
            Decision::Pending
        } else {
            self.authenticate()
        }
    }

    pub fn show(&mut self, frame: &mut Frame<'_>) -> Decision {
        self.show_in(frame, frame.available())
    }

    pub fn show_in(&mut self, frame: &mut Frame<'_>, bounds: Rect) -> Decision {
        frame.clear(Color(15, 18, 25, 255));

        let width = (bounds.width - 32.0).clamp(0.0, 400.0);
        let x = bounds.x + (bounds.width - width) / 2.0;
        let y = bounds.y + ((bounds.height - 338.0) / 2.0).max(0.0);
        frame.paint_rect(rect(x, y, width, 338.0), 26.0, CARD);
        let left = x + 24.0;
        let content = (width - 48.0).max(0.0);

        let live = self.live.as_ref();
        let badge = if live.is_some() {
            "SYSTEM AUTHENTICATION"
        } else {
            "SIMULATED REQUEST"
        };
        let title = if live.is_some() {
            "Authentication required"
        } else {
            "Install system update"
        };
        let message = live.map_or("System Updater needs admin access.", |request| {
            request.message.as_str()
        });
        let account = live.map_or("spectre", |request| request.account.as_str());
        let field_label = live.map_or("Demo password", |request| {
            let challenge = request.challenge.trim().trim_end_matches(':');
            if challenge.is_empty() {
                "Password"
            } else {
                challenge
            }
        });
        label(
            frame,
            rect(left, y + 23.0, content, 19.0),
            badge,
            ACCENT,
            11.0,
            700,
        );
        label(
            frame,
            rect(left, y + 51.0, content, 36.0),
            title,
            TEXT,
            25.0,
            650,
        );
        label(
            frame,
            rect(left, y + 92.0, content, 22.0),
            message,
            MUTED,
            13.0,
            400,
        );

        frame.paint_rect(
            rect(left, y + 125.0, content, 48.0),
            13.0,
            Color(40, 48, 65, 255),
        );
        label(
            frame,
            rect(left + 14.0, y + 132.0, content - 28.0, 18.0),
            account,
            TEXT,
            14.0,
            650,
        );
        label(
            frame,
            rect(left + 14.0, y + 150.0, content - 28.0, 16.0),
            "Administrator account",
            MUTED,
            11.0,
            500,
        );

        let field = rect(left, y + 189.0, content, 49.0);
        let response = frame.target(PASSWORD_ID, field, field_label, true, Role::TextField);
        if !self.initialized || response.clicked {
            frame.request_focus(PASSWORD_ID);
            self.initialized = true;
        }

        let max_len = if live.is_some() { 512 } else { 24 };
        let mut submit = false;
        if let Some(key) = frame.input().key.filter(|key| key.pressed) {
            match key.key {
                Key::Escape => return Decision::Cancelled,
                Key::Enter if frame.focused_id() == Some(PASSWORD_ID) => submit = true,
                Key::Character('\u{8}') if frame.focused_id() == Some(PASSWORD_ID) => {
                    self.password.pop();
                    self.rejected = false;
                }
                Key::Space
                    if frame.focused_id() == Some(PASSWORD_ID) && self.password.len() < max_len =>
                {
                    self.password.push(' ');
                    self.rejected = false;
                }
                Key::Character(ch)
                    if frame.focused_id() == Some(PASSWORD_ID)
                        && !ch.is_control()
                        && self.password.len() + ch.len_utf8() <= max_len =>
                {
                    self.password.push(ch);
                    self.rejected = false;
                }
                _ => {}
            }
        }

        let error = Color(255, 166, 160, 255);
        let border = if self.rejected {
            error
        } else if frame.focused_id() == Some(PASSWORD_ID) {
            ACCENT
        } else {
            OUTLINE
        };
        frame.paint_rect(field, 12.0, border);
        frame.paint_rect(
            rect(left + 1.0, field.y + 1.0, (content - 2.0).max(0.0), 47.0),
            11.0,
            Color(18, 22, 32, 255),
        );
        let mask = "•".repeat(self.password.chars().count());
        let shown = if mask.is_empty() { field_label } else { &mask };
        label(
            frame,
            rect(left + 13.0, field.y, content - 26.0, 49.0),
            shown,
            TEXT,
            14.0,
            500,
        );
        let hint = if live.is_some() {
            if self.rejected {
                "Authentication failed. Try again."
            } else {
                "Enter the credentials for this account."
            }
        } else if self.rejected {
            "Incorrect demo password. Try demo."
        } else {
            "Use demo. Keep your real password private."
        };
        label(
            frame,
            rect(left + 1.0, y + 245.0, content - 2.0, 19.0),
            hint,
            if self.rejected { error } else { MUTED },
            12.0,
            500,
        );

        let cancel_width = content * 0.39;
        if button(
            frame,
            2,
            rect(left, y + 277.0, cancel_width, 44.0),
            "Cancel",
            Color(46, 54, 72, 255),
            TEXT,
            true,
        ) {
            return Decision::Cancelled;
        }
        let enabled = live.is_some() || !self.password.is_empty();
        let approved = button(
            frame,
            3,
            rect(
                left + cancel_width + 10.0,
                y + 277.0,
                content - cancel_width - 10.0,
                44.0,
            ),
            "Authenticate",
            ACCENT,
            Color(17, 33, 62, 255),
            enabled,
        );
        if enabled && (approved || submit) {
            if self.live.is_some() {
                return Decision::Approved;
            }
            let decision = self.authenticate();
            frame.wake_at(frame.time() + 0.01);
            frame.request_focus(PASSWORD_ID);
            return decision;
        }
        Decision::Pending
    }
}

pub const MOTION: MotionPreference = MotionPreference::Reduced;

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width: width.max(0.0),
        height,
    }
}

fn label(frame: &mut Frame<'_>, bounds: Rect, text: &str, color: Color, size: f32, weight: u16) {
    frame.styled_text(
        bounds,
        text,
        color,
        TextStyle {
            size,
            weight,
            ..TextStyle::default()
        },
    );
}

fn button(
    frame: &mut Frame<'_>,
    id: u64,
    bounds: Rect,
    text: &str,
    bg: Color,
    fg: Color,
    enabled: bool,
) -> bool {
    let response = frame.target(id, bounds, text, enabled, Role::Button);
    frame.paint_rect(
        bounds,
        22.0,
        if enabled { bg } else { Color(53, 62, 80, 255) },
    );
    frame.state_layer(response, 22.0, fg);
    frame.focus_ring(response);
    frame.styled_text(
        bounds,
        text,
        if enabled { fg } else { MUTED },
        TextStyle {
            align: 1,
            size: 14.0,
            weight: 650,
            ..TextStyle::default()
        },
    );
    response.clicked
}
