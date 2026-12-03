//! CPU frame benchmark for the Wisp shell with a MotionLayout overlay.
use std::{hint::black_box, time::Instant};

use bhoo::{Input, Rect, Ui};
use wisp::{NoopEmbeddedApps, WispShell};

#[path = "../../bhoo-web/android-motion/android_motion_layout.rs"]
mod android_motion_layout;

fn measure(with_motion: bool) {
    let viewport = Rect {
        x: 0.0,
        y: 0.0,
        width: 411.0,
        height: 846.0,
    };
    let panel = Rect {
        x: 16.0,
        y: 140.0,
        width: 379.0,
        height: 220.0,
    };
    let mut ui = Ui::default();
    let mut shell = WispShell::<NoopEmbeddedApps>::default();
    shell.set_capture_preset("drawer");
    let mut body = String::new();
    let mut motion = bhoo::android_xml::LayoutState::default();
    android_motion_layout::install_motion_scenes(&mut motion);
    motion.set_motion_auto_transition_enabled("motion", false);
    let mut samples = Vec::with_capacity(1_200);

    for index in 0_i32..1_320 {
        let input = Input {
            time: 1.0 + f64::from(index) / 60.0,
            ..Input::default()
        };
        let start = Instant::now();
        if with_motion {
            let frame = index % 120;
            let progress = (60 - (frame - 60).abs()) as f32 / 60.0;
            motion.set_motion_progress("motion", progress);
        }
        let commands = ui.frame(input, viewport, 0.0, |frame| {
            shell.show(frame, viewport.width, viewport.height, input, &mut body);
            if with_motion {
                android_motion_layout::LAYOUT.render(frame, panel, &mut motion);
            }
        });
        let elapsed = start.elapsed();
        black_box(commands);
        if index >= 120 {
            samples.push(elapsed.as_secs_f64() * 1_000.0);
        }
    }

    samples.sort_unstable_by(f64::total_cmp);
    let label = if with_motion {
        "shell + MotionLayout"
    } else {
        "shell"
    };
    println!(
        "{label}: p50 {:.3} ms, p95 {:.3} ms, p99 {:.3} ms",
        samples[599], samples[1_139], samples[1_187]
    );
}

fn main() {
    measure(false);
    measure(true);
}
