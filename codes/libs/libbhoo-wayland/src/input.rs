//! Unified `libbhoo::Input` queue, multi-touch pinch tracking, and Linux evdev key translation.

use bhoo::{Input, Key, KeyInput, PointerKind};
use std::collections::VecDeque;

/// Coalesces pointer/pinch motion while preserving press/release/cancel/key ordering for `bhoo::Ui`.
#[derive(Default)]
pub struct InputQueue {
    pub kind: PointerKind,
    pub active_touch: Option<i32>,
    pub pointer: Option<[f32; 2]>,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    touches: Vec<(i32, [f32; 2])>,
    pinch_prev_dist: Option<f32>,
    pinch_active: bool,
    events: VecDeque<Input>,
}

impl InputQueue {
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn touch_count(&self) -> u8 {
        self.touches.len().min(u8::MAX as usize) as u8
    }

    pub fn push_pointer(&mut self, pressed: bool, released: bool, cancelled: bool) {
        let event = Input {
            pointer: self.pointer,
            pointer_kind: self.kind,
            pressed,
            released,
            cancelled,
            touch_count: self.touch_count(),
            ..Input::default()
        };
        if !pressed
            && !released
            && !cancelled
            && self.events.back().is_some_and(|e| {
                !e.pressed
                    && !e.released
                    && !e.cancelled
                    && e.key.is_none()
                    && e.scroll == [0.0; 2]
                    && (e.pinch_scale - 1.0).abs() < 1e-4
                    && !e.blurred
            })
        {
            *self.events.back_mut().unwrap() = event;
        } else {
            self.events.push_back(event);
        }
    }

    pub fn push_pinch(&mut self, scale: f32, center: [f32; 2], touch_count: u8) {
        if !scale.is_finite() || scale <= 0.0 {
            return;
        }
        let clamped = scale.clamp(0.25, 4.0);
        if let Some(back) = self.events.back_mut()
            && !back.pressed
            && !back.released
            && !back.cancelled
            && back.key.is_none()
            && back.scroll == [0.0; 2]
            && !back.blurred
            && back.pinch_center.is_some()
        {
            back.pinch_scale = (back.pinch_scale * clamped).clamp(0.25, 4.0);
            back.pinch_center = Some(center);
            back.pointer = Some(center);
            back.touch_count = touch_count;
            return;
        }
        self.events.push_back(Input {
            pointer: Some(center),
            pointer_kind: self.kind,
            pinch_scale: clamped,
            pinch_center: Some(center),
            touch_count,
            ..Input::default()
        });
    }

    pub fn touch_down(&mut self, id: i32, pos: [f32; 2]) {
        self.kind = PointerKind::Touch;
        if let Some((_, existing)) = self.touches.iter_mut().find(|(tid, _)| *tid == id) {
            *existing = pos;
        } else {
            self.touches.push((id, pos));
        }

        if self.touches.len() == 1 {
            self.active_touch = Some(id);
            self.pinch_active = false;
            self.pinch_prev_dist = None;
            self.pointer = Some(pos);
            self.push_pointer(true, false, false);
        } else if self.touches.len() >= 2 {
            let (center, dist) = two_finger_geometry(self.touches[0].1, self.touches[1].1);
            if !self.pinch_active {
                // Cancel single-finger press so pinch never fires click handlers.
                self.push_pointer(false, false, true);
                self.pinch_active = true;
            }
            self.pinch_prev_dist = Some(dist);
            self.pointer = Some(center);
            self.push_pinch(1.0, center, self.touch_count());
        }
    }

    pub fn touch_motion(&mut self, id: i32, pos: [f32; 2]) {
        let Some((_, existing)) = self.touches.iter_mut().find(|(tid, _)| *tid == id) else {
            return;
        };
        *existing = pos;
        self.kind = PointerKind::Touch;

        if self.touches.len() >= 2 {
            let (center, dist) = two_finger_geometry(self.touches[0].1, self.touches[1].1);
            let ratio = match self.pinch_prev_dist {
                Some(prev) if prev > 2.0 && dist > 2.0 => (dist / prev).clamp(0.5, 2.0),
                _ => 1.0,
            };
            self.pinch_prev_dist = Some(dist);
            self.pointer = Some(center);
            self.push_pinch(ratio, center, self.touch_count());
        } else if !self.pinch_active && self.active_touch == Some(id) {
            self.pointer = Some(pos);
            self.push_pointer(false, false, false);
        }
    }

    pub fn touch_up(&mut self, id: i32) {
        self.touches.retain(|(tid, _)| *tid != id);
        if self.touches.is_empty() {
            let was_pinch = self.pinch_active;
            self.active_touch = None;
            self.pinch_active = false;
            self.pinch_prev_dist = None;
            if !was_pinch {
                self.push_pointer(false, true, false);
            } else {
                // Emit a neutral zero-touch snapshot so crop controllers detect pinch release.
                self.events.push_back(Input {
                    pointer: self.pointer,
                    pointer_kind: PointerKind::Touch,
                    touch_count: 0,
                    ..Input::default()
                });
            }
            self.pointer = None;
        } else if self.touches.len() == 1 {
            let (rem_id, rem_pos) = self.touches[0];
            self.active_touch = Some(rem_id);
            self.pinch_prev_dist = None;
            self.pointer = Some(rem_pos);
            // Keep `pinch_active = true` until all fingers lift so releasing one finger
            // never triggers a phantom click.
        } else {
            let (center, dist) = two_finger_geometry(self.touches[0].1, self.touches[1].1);
            self.pinch_prev_dist = Some(dist);
            self.pointer = Some(center);
        }
    }

    pub fn push_scroll(&mut self, dx: f32, dy: f32) {
        self.events.push_back(Input {
            pointer: self.pointer,
            pointer_kind: self.kind,
            scroll: [dx, dy],
            touch_count: self.touch_count(),
            ..Input::default()
        });
    }

    pub fn push_key(&mut self, key: Key, pressed: bool, repeat: bool) {
        self.events.push_back(Input {
            pointer: self.pointer,
            pointer_kind: self.kind,
            key: Some(KeyInput {
                key,
                pressed,
                repeat,
                shift: self.shift,
            }),
            touch_count: self.touch_count(),
            ..Input::default()
        });
    }

    /// Queue committed UTF-8 text (e.g. from `zwp_text_input_v3` / `spectre-keyboard`).
    pub fn push_committed_text(&mut self, text: &str) {
        for ch in text.chars() {
            if ch == '\n' || ch == '\r' {
                self.push_key(Key::Enter, true, false);
                self.push_key(Key::Enter, false, false);
            } else if ch == '\t' {
                self.push_key(Key::Tab, true, false);
                self.push_key(Key::Tab, false, false);
            } else if !ch.is_control() {
                self.push_key(Key::Character(ch), true, false);
                self.push_key(Key::Character(ch), false, false);
            }
        }
    }

    pub fn cancel(&mut self, blurred: bool) {
        self.active_touch = None;
        self.touches.clear();
        self.pinch_prev_dist = None;
        self.pinch_active = false;
        self.events.clear();
        self.pointer = None;
        self.events.push_back(Input {
            cancelled: true,
            blurred,
            ..Input::default()
        });
    }

    pub fn next(&mut self, time: f64) -> Input {
        let mut input = self.events.pop_front().unwrap_or(Input {
            pointer: self.pointer,
            pointer_kind: self.kind,
            touch_count: self.touch_count(),
            ..Input::default()
        });
        input.time = time;
        input
    }
}

fn two_finger_geometry(a: [f32; 2], b: [f32; 2]) -> ([f32; 2], f32) {
    let center = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
    let dist = ((b[0] - a[0]).hypot(b[1] - a[1])).max(0.0);
    (center, dist)
}

/// Map a Linux evdev keycode (`wl_keyboard::Event::Key::key`) to a `bhoo::Key`.
///
/// Handles standard navigation, editing, and US-QWERTY ASCII characters so apps work
/// without requiring an external `libxkbcommon` dependency.
pub fn evdev_to_bhoo_key(evdev: u32, shift: bool, shortcut_modifier: bool) -> Option<Key> {
    let special = match evdev {
        1 => Some(Key::Escape),
        15 => Some(Key::Tab),
        28 | 96 => Some(Key::Enter),
        57 => Some(Key::Space),
        102 => Some(Key::Home),
        103 => Some(Key::Up),
        104 => Some(Key::PageUp),
        105 => Some(Key::Left),
        106 => Some(Key::Right),
        107 => Some(Key::End),
        108 => Some(Key::Down),
        109 => Some(Key::PageDown),
        127 => Some(Key::Menu),
        68 if shift => Some(Key::Menu), // Shift+F10
        _ => None,
    };
    if special.is_some() {
        return special;
    }
    if shortcut_modifier {
        return None;
    }
    let ch = match (evdev, shift) {
        (2, false) => '1',
        (2, true) => '!',
        (3, false) => '2',
        (3, true) => '@',
        (4, false) => '3',
        (4, true) => '#',
        (5, false) => '4',
        (5, true) => '$',
        (6, false) => '5',
        (6, true) => '%',
        (7, false) => '6',
        (7, true) => '^',
        (8, false) => '7',
        (8, true) => '&',
        (9, false) => '8',
        (9, true) => '*',
        (10, false) => '9',
        (10, true) => '(',
        (11, false) => '0',
        (11, true) => ')',
        (12, false) => '-',
        (12, true) => '_',
        (13, false) => '=',
        (13, true) => '+',
        (16, s) => if s { 'Q' } else { 'q' },
        (17, s) => if s { 'W' } else { 'w' },
        (18, s) => if s { 'E' } else { 'e' },
        (19, s) => if s { 'R' } else { 'r' },
        (20, s) => if s { 'T' } else { 't' },
        (21, s) => if s { 'Y' } else { 'y' },
        (22, s) => if s { 'U' } else { 'u' },
        (23, s) => if s { 'I' } else { 'i' },
        (24, s) => if s { 'O' } else { 'o' },
        (25, s) => if s { 'P' } else { 'p' },
        (26, false) => '[',
        (26, true) => '{',
        (27, false) => ']',
        (27, true) => '}',
        (30, s) => if s { 'A' } else { 'a' },
        (31, s) => if s { 'S' } else { 's' },
        (32, s) => if s { 'D' } else { 'd' },
        (33, s) => if s { 'F' } else { 'f' },
        (34, s) => if s { 'G' } else { 'g' },
        (35, s) => if s { 'H' } else { 'h' },
        (36, s) => if s { 'J' } else { 'j' },
        (37, s) => if s { 'K' } else { 'k' },
        (38, s) => if s { 'L' } else { 'l' },
        (39, false) => ';',
        (39, true) => ':',
        (40, false) => '\'',
        (40, true) => '"',
        (41, false) => '`',
        (41, true) => '~',
        (43, false) => '\\',
        (43, true) => '|',
        (44, s) => if s { 'Z' } else { 'z' },
        (45, s) => if s { 'X' } else { 'x' },
        (46, s) => if s { 'C' } else { 'c' },
        (47, s) => if s { 'V' } else { 'v' },
        (48, s) => if s { 'B' } else { 'b' },
        (49, s) => if s { 'N' } else { 'n' },
        (50, s) => if s { 'M' } else { 'm' },
        (51, false) => ',',
        (51, true) => '<',
        (52, false) => '.',
        (52, true) => '>',
        (53, false) => '/',
        (53, true) => '?',
        _ => return None,
    };
    Some(Key::Character(ch))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coalesces_pointer_motion_without_dropping_clicks() {
        let mut q = InputQueue {
            pointer: Some([10.0, 20.0]),
            ..Default::default()
        };
        q.push_pointer(true, false, false);
        for x in 11..50 {
            q.pointer = Some([x as f32, 20.0]);
            q.push_pointer(false, false, false);
        }
        q.push_pointer(false, true, false);

        let a = q.next(0.1);
        let b = q.next(0.2);
        let c = q.next(0.3);
        assert!(a.pressed);
        assert!(!b.pressed && !b.released && b.pointer == Some([49.0, 20.0]));
        assert!(c.released);
        assert!(q.is_empty());
    }

    #[test]
    fn multi_touch_pinch_computes_scale_centroid_and_cancels_single_tap() {
        let mut q = InputQueue::default();
        q.touch_down(0, [100.0, 200.0]);
        q.touch_down(1, [200.0, 200.0]); // distance = 100, center = (150, 200)
        q.touch_motion(0, [50.0, 200.0]);
        q.touch_motion(1, [250.0, 200.0]); // distance = 200 -> 2.0x zoom

        let e0 = q.next(0.01);
        assert!(e0.pressed);
        let e1 = q.next(0.02);
        assert!(e1.cancelled, "second touch cancels single-finger click");
        let e2 = q.next(0.03);
        assert_eq!(e2.touch_count, 2);
        assert_eq!(e2.pinch_center, Some([150.0, 200.0]));
        assert!(
            (e2.pinch_scale - 2.0).abs() < 0.02,
            "expected ~2.0x coalesced pinch scale, got {}",
            e2.pinch_scale
        );

        q.touch_up(0);
        q.touch_up(1);
        let end = q.next(0.04);
        assert!(!end.released, "releasing pinch must not emit click release");
        assert_eq!(end.touch_count, 0);
    }

    #[test]
    fn committed_text_produces_character_and_enter_keys() {
        let mut q = InputQueue::default();
        q.push_committed_text("Hi\n");
        let keys: Vec<_> = std::iter::from_fn(|| (!q.is_empty()).then(|| q.next(0.0).key.unwrap()))
            .filter(|k| k.pressed)
            .map(|k| k.key)
            .collect();
        assert_eq!(
            keys,
            vec![Key::Character('H'), Key::Character('i'), Key::Enter]
        );
    }

    #[test]
    fn maps_evdev_navigation_and_ascii_keys() {
        assert_eq!(evdev_to_bhoo_key(1, false, false), Some(Key::Escape));
        assert_eq!(evdev_to_bhoo_key(105, false, false), Some(Key::Left));
        assert_eq!(evdev_to_bhoo_key(30, false, false), Some(Key::Character('a')));
        assert_eq!(evdev_to_bhoo_key(30, true, false), Some(Key::Character('A')));
        assert_eq!(evdev_to_bhoo_key(30, false, true), None);
    }
}
