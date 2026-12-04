use bhoo::window::{self, FrameAction, WindowOptions};
use spectre_polkit::{Decision, MOTION, Prompt};
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let Some(mode) = args.next() else {
        eprintln!("Usage: spectre-polkit --demo");
        return ExitCode::from(2);
    };
    if mode != "--demo" || args.next().is_some() {
        eprintln!("Usage: spectre-polkit --demo");
        return ExitCode::from(2);
    }

    let capture = std::env::var_os("BHOO_POLKIT_CAPTURE").map(Into::into);
    let capturing = capture.is_some();
    let mut decision = Decision::Pending;
    let mut prompt = Prompt::default();
    let result = window::run(
        WindowOptions {
            title: "Administrator authentication · Preview".into(),
            app_id: Some("org.spectreos.Polkit".into()),
            size: [400, 420],
            decorations: false,
            capture,
            motion: MOTION,
            ..WindowOptions::default()
        },
        |frame| {
            decision = prompt.show(frame);
            if capturing || decision != Decision::Pending {
                FrameAction::Exit
            } else {
                FrameAction::Wait
            }
        },
    );
    match result {
        Err(err) => {
            eprintln!("Could not open authentication preview: {err}");
            ExitCode::from(2)
        }
        Ok(()) if decision == Decision::Approved => ExitCode::SUCCESS,
        Ok(()) => ExitCode::from(1),
    }
}
