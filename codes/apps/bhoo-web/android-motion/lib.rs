mod android_motion_layout;
mod motion_demo;
#[path = "../src/packet.rs"]
mod packet;

use bhoo::{DrawCommand, Input, MotionPreference, PointerKind, Rect, Theme, Ui};
use std::cell::RefCell;

#[derive(Default)]
struct Preview {
    ui: Ui,
    motion: motion_demo::MotionDemo,
    commands: Vec<DrawCommand>,
    packet: Vec<u8>,
}

thread_local! { static PREVIEW: RefCell<Preview> = RefCell::new(Preview::default()); }

#[unsafe(no_mangle)]
pub extern "C" fn bhoo_reset() {
    PREVIEW.with_borrow_mut(|preview| *preview = Preview::default());
}

#[unsafe(no_mangle)]
pub extern "C" fn bhoo_motion_seek(progress: f32) {
    PREVIEW.with_borrow_mut(|preview| preview.motion.seek(progress));
}

#[unsafe(no_mangle)]
pub extern "C" fn bhoo_motion_play(toward_end: u32) {
    PREVIEW.with_borrow_mut(|preview| preview.motion.play(toward_end != 0));
}

#[unsafe(no_mangle)]
pub extern "C" fn bhoo_motion_set_auto(enabled: bool) {
    PREVIEW.with_borrow_mut(|preview| {
        preview
            .motion
            .state
            .set_motion_auto_transition_enabled("motion", enabled);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn bhoo_motion_play_edge(return_edge: bool) {
    PREVIEW.with_borrow_mut(|preview| {
        let state = &mut preview.motion.state;
        let edge = if return_edge { "return" } else { "expand" };
        if state.select_motion_transition("motion", edge) {
            state.play_motion("motion", true);
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn bhoo_motion_select_gesture(gesture: u32) {
    PREVIEW.with_borrow_mut(|preview| {
        let state = &mut preview.motion.state;
        let transition = match gesture {
            1 => "rotate",
            2 => "nested_scroll",
            _ => "spring",
        };
        if state.select_motion_transition("motion", transition) {
            state.set_motion_progress("motion", 0.0);
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn bhoo_motion_settle() {
    PREVIEW.with_borrow_mut(|preview| {
        preview
            .motion
            .state
            .transition_motion_to_state("motion", "settled");
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn bhoo_motion_trigger_count(direction: usize) -> u32 {
    PREVIEW.with_borrow(|preview| {
        preview
            .motion
            .trigger_counts
            .get(direction)
            .copied()
            .unwrap_or(0)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn bhoo_motion_progress() -> f32 {
    PREVIEW.with_borrow(|preview| preview.motion.state.motion_progress("motion"))
}

#[unsafe(no_mangle)]
pub extern "C" fn bhoo_frame(
    width: f32,
    height: f32,
    time: f64,
    x: f32,
    y: f32,
    flags: u32,
    reduced: bool,
    scroll_x: f32,
    scroll_y: f32,
) -> u32 {
    PREVIEW.with_borrow_mut(|preview| {
        let Preview {
            ui,
            motion,
            commands,
            packet,
        } = preview;
        ui.theme = Theme::light();
        ui.motion_preference = if reduced {
            MotionPreference::Reduced
        } else {
            MotionPreference::Full
        };
        let input = Input {
            time,
            pointer: (x.is_finite() && y.is_finite()).then_some([x, y]),
            pointer_kind: if flags & 128 != 0 {
                PointerKind::Touch
            } else {
                PointerKind::Mouse
            },
            pressed: flags & 1 != 0,
            released: flags & 2 != 0,
            cancelled: flags & 4 != 0,
            scroll: [scroll_x, scroll_y],
            ..Input::default()
        };
        let bounds = Rect {
            x: 0.0,
            y: 0.0,
            width,
            height,
        };
        ui.frame_into(input, bounds, 0.0, commands, |frame| {
            motion.show(frame, width, height)
        });
        packet::encode(ui, commands, packet, 0);
        packet.as_ptr() as u32
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn bhoo_packet_len() -> u32 {
    PREVIEW.with_borrow(|preview| preview.packet.len() as u32)
}
