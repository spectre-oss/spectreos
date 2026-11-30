use crate::{Detection, Installer};
use bhoo::{DrawCommand, Input, Rect, Ui};
use std::cell::RefCell;

#[path = "../../../../tools/bhoo-web-debug/src/packet.rs"]
mod packet;

#[derive(Default)]
struct Preview {
    installer: Installer,
    ui: Ui,
    commands: Vec<DrawCommand>,
    packet: Vec<u8>,
    content_bottom: f32,
}

thread_local! {
    static PREVIEW: RefCell<Preview> = RefCell::new(Preview::default());
}

#[unsafe(no_mangle)]
extern "C" fn draw(width: f32, height: f32, x: f32, y: f32, event: u32, time: f64) -> *const u8 {
    PREVIEW.with_borrow_mut(|preview| {
        let input = Input {
            pointer: x.is_finite().then_some([x, y]),
            pressed: event == 1,
            released: event == 2,
            cancelled: event == 3,
            time,
            ..Input::default()
        };
        let wide = width > 760.0;
        let installing = preview.installer.page == crate::Page::Install;
        let x = if installing {
            (width * 0.05).clamp(24.0, 82.0)
        } else if wide {
            ((width - 1000.0) / 2.0).max(42.0)
        } else {
            24.0
        };
        let y = if installing {
            if wide {
                (height * 0.15).clamp(62.0, 108.0)
            } else {
                62.0
            }
        } else if wide {
            ((height - 425.0) / 2.0).max(72.0)
        } else {
            72.0
        };
        let bounds = Rect {
            x,
            y,
            width: if installing && wide {
                width * 0.37 - x
            } else if wide {
                (width * 0.5).min(500.0)
            } else {
                (width - 48.0).max(0.0)
            },
            height: 4096.0,
        };
        let theme = &mut preview.ui.theme;
        theme.background = bhoo::Color(0, 0, 0, 0);
        theme.primary = bhoo::Color(235, 235, 235, 255);
        theme.on_primary = bhoo::Color(12, 12, 12, 255);
        theme.text = bhoo::Color(220, 220, 220, 255);
        preview.ui.frame_into(
            input,
            bounds,
            if height < 510.0 { 3.0 } else { 6.0 },
            &mut preview.commands,
            |frame| {
                preview.installer.draw(frame);
                preview.content_bottom = frame.available().y;
            },
        );
        packet::encode_packet(&preview.ui, &preview.commands, 0, &mut preview.packet);
        preview.packet.as_ptr()
    })
}

#[unsafe(no_mangle)]
extern "C" fn packet_len() -> usize {
    PREVIEW.with_borrow(|preview| preview.packet.len())
}

#[unsafe(no_mangle)]
extern "C" fn detection(value: u32) {
    PREVIEW.with_borrow_mut(|preview| {
        preview.installer.detection = match value {
            2 => Detection::NoDevice,
            3 => Detection::Multiple,
            4 => Detection::Unsupported,
            5 => Detection::Locked,
            6 => Detection::Ready,
            8 => Detection::Userspace,
            9 => Detection::DemoReady,
            _ => Detection::Unavailable,
        };
    });
}

#[unsafe(no_mangle)]
extern "C" fn page() -> u32 {
    PREVIEW.with_borrow(|preview| preview.installer.page as u32)
}

#[unsafe(no_mangle)]
extern "C" fn next_page() -> i32 {
    PREVIEW.with_borrow(|preview| {
        preview
            .installer
            .pending_page
            .map_or(-1, |page| page as i32)
    })
}

#[unsafe(no_mangle)]
extern "C" fn advance() {
    PREVIEW.with_borrow_mut(|preview| {
        if let Some(page) = preview.installer.pending_page.take() {
            preview.installer.page = page;
            preview.installer.detection = Detection::Waiting;
            preview.installer.progress = 0;
        }
    });
}

#[unsafe(no_mangle)]
extern "C" fn preview_mode() {
    PREVIEW.with_borrow_mut(|state| state.installer.preview = true);
}

#[unsafe(no_mangle)]
extern "C" fn install_progress(value: u32) {
    PREVIEW.with_borrow_mut(|state| state.installer.progress = value.min(100));
}

#[unsafe(no_mangle)]
extern "C" fn choose_phone(choice: u32) {
    PREVIEW.with_borrow_mut(|state| {
        if state.installer.page != crate::Page::Phone {
            return;
        }
        state.installer.pending_page = match choice {
            1 | 2 => {
                state.installer.poco = choice == 2;
                Some(crate::Page::Version)
            }
            _ => None,
        };
    });
}

#[unsafe(no_mangle)]
extern "C" fn selected_phone() -> u32 {
    PREVIEW.with_borrow(|state| if state.installer.poco { 2 } else { 1 })
}

#[unsafe(no_mangle)]
extern "C" fn content_bottom() -> f32 {
    PREVIEW.with_borrow(|state| state.content_bottom)
}

#[unsafe(no_mangle)]
extern "C" fn go_back() {
    use crate::Page;

    PREVIEW.with_borrow_mut(|state| {
        let installer = &mut state.installer;
        installer.pending_page = match installer.page {
            Page::Intro => None,
            Page::Phone => Some(Page::Intro),
            Page::Version => Some(Page::Phone),
            Page::Fastboot => Some(Page::Version),
            Page::Install => None,
        };
    });
}

#[unsafe(no_mangle)]
extern "C" fn restart_preview() {
    PREVIEW.with_borrow_mut(|state| {
        let installer = &mut state.installer;
        if installer.page == crate::Page::Install && installer.progress == 100 {
            installer.pending_page = Some(crate::Page::Intro);
        }
    });
}
