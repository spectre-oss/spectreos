use bhoo::{DrawCommand, Frame, Rect};
use spectre_keyboard::{
    InputPurpose, KeyboardEngine, KeyboardOutput, SpecialKey, layout::LayoutId,
};
use spectre_polkit::{Decision, Prompt};

const ENTRANCE_SECONDS: f64 = 0.24;

pub struct PasswordKeyboard {
    engine: KeyboardEngine,
    pressed: bool,
    hidden: bool,
    opening_at: Option<f64>,
}

impl Default for PasswordKeyboard {
    fn default() -> Self {
        let mut engine = KeyboardEngine::new(LayoutId::Us);
        engine.set_input_context(None, InputPurpose::Password);
        Self {
            engine,
            pressed: false,
            hidden: false,
            opening_at: None,
        }
    }
}

impl PasswordKeyboard {
    pub fn show(
        &mut self,
        frame: &mut Frame<'_>,
        bounds: Rect,
        prompt: &mut Prompt,
        commands: &mut Vec<DrawCommand>,
    ) -> Decision {
        if self.hidden {
            let decision = prompt.show(frame);
            if frame.take_text_input_request().is_some() {
                self.hidden = false;
                self.opening_at = None;
                frame.wake_at(frame.time() + 0.01);
            }
            return decision;
        }
        let height = self
            .engine
            .desired_height_for_viewport(bounds.width, bounds.height);
        let height = height.min((bounds.height - 338.0).max(0.0));
        if height < 120.0 {
            return prompt.show(frame);
        }
        let now = frame.time();
        let start = *self.opening_at.get_or_insert(now);
        let progress = if frame.reduced_motion() {
            self.opening_at = Some(now - ENTRANCE_SECONDS);
            1.0
        } else {
            ((now - start) / ENTRANCE_SECONDS).clamp(0.0, 1.0) as f32
        };
        if progress < 1.0 {
            frame.wake_at(now + 1.0 / 60.0);
        }
        let visible_height = height * (1.0 - (1.0 - progress).powi(3));
        let keyboard = Rect {
            y: bounds.y + bounds.height - visible_height,
            height,
            ..bounds
        };
        let input = frame.input();
        let mut events = self.engine.tick(now, keyboard.width, height);
        if input.cancelled || input.blurred {
            self.pressed = false;
            self.engine.cancel_press();
        } else if let Some([x, y]) = input.pointer {
            let x = x - keyboard.x;
            let y = y - keyboard.y;
            if input.pressed && y >= 0.0 && y < visible_height {
                self.pressed = true;
                events.extend(self.engine.pointer_down(x, y, keyboard.width, height, now));
            } else if self.pressed && input.released {
                self.pressed = false;
                events.extend(self.engine.pointer_up(x, y, keyboard.width, height, now));
            } else if self.pressed {
                events.extend(self.engine.pointer_move(x, y, keyboard.width, height, now));
            }
        }

        for event in events {
            match event {
                KeyboardOutput::CommitText { text, .. } => prompt.keyboard_text(&text),
                KeyboardOutput::SpecialKey {
                    key: SpecialKey::Backspace,
                    ..
                } => prompt.keyboard_backspace(),
                KeyboardOutput::SpecialKey {
                    key: SpecialKey::Enter,
                    ..
                } => {
                    let decision = prompt.keyboard_submit();
                    if decision != Decision::Pending {
                        return decision;
                    }
                }
                KeyboardOutput::HideRequested => {
                    self.hidden = true;
                    return prompt.show(frame);
                }
                KeyboardOutput::SpecialKey {
                    key: SpecialKey::Escape,
                    ..
                } => {
                    return Decision::Cancelled;
                }
                _ => {}
            }
        }
        if let Some(deadline) = self.engine.next_timer_deadline() {
            frame.wake_at(deadline);
        }
        self.engine.render(keyboard, commands);
        prompt.show_in(
            frame,
            Rect {
                height: bounds.height - visible_height,
                ..bounds
            },
        )
    }
}
