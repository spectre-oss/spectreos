use bhoo::window::{self, FrameAction, WindowOptions};
use spectre_polkit::{Decision, MOTION, Prompt};
use std::ffi::CString;
use std::io::{self, IsTerminal, Write};
use std::os::unix::ffi::OsStrExt;
use std::process::ExitCode;

unsafe extern "C" {
    fn spectre_polkit_run(executable: *const libc::c_char) -> libc::c_int;
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() == 1 && args[0] == "--agent" {
        let result = std::env::current_exe()
            .map_err(|error| error.to_string())
            .and_then(|path| {
                CString::new(path.as_os_str().as_bytes()).map_err(|error| error.to_string())
            });
        return match result {
            Ok(executable) => {
                ExitCode::from(unsafe { spectre_polkit_run(executable.as_ptr()) } as u8)
            }
            Err(error) => {
                eprintln!("Could not find authentication dialog: {error}");
                ExitCode::from(2)
            }
        };
    }

    let live = args.len() == 5 && args[0] == "--authenticate";
    let mut prompt = if live {
        if io::stdout().is_terminal()
            || unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) } != 0
            || unsafe { libc::getppid() } == 1
            || unsafe { libc::prctl(libc::PR_SET_DUMPABLE, 0) } != 0
        {
            return ExitCode::from(2);
        }
        Prompt::live(
            args[1].to_string_lossy().into(),
            args[2].to_string_lossy().into(),
            args[3].to_string_lossy().into(),
            args[4] == "retry",
        )
    } else if args.len() == 1 && args[0] == "--demo" {
        Prompt::default()
    } else {
        eprintln!("Usage: spectre-polkit --agent | --demo");
        return ExitCode::from(2);
    };

    let capture = if live {
        None
    } else {
        std::env::var_os("BHOO_POLKIT_CAPTURE").map(Into::into)
    };
    let capturing = capture.is_some();
    let mut decision = Decision::Pending;
    let result = window::run(
        WindowOptions {
            title: if live {
                "System authentication"
            } else {
                "Administrator authentication · Preview"
            }
            .into(),
            app_id: Some(
                if live {
                    "org.spectreos.Polkit"
                } else {
                    "org.spectreos.Polkit.Preview"
                }
                .into(),
            ),
            size: [400, 420],
            decorations: false,
            password_ime: live,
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
            eprintln!("Could not open authentication dialog: {err}");
            ExitCode::from(2)
        }
        Ok(()) if decision == Decision::Approved => {
            if live {
                let password = prompt.take_response();
                let mut output = io::stdout().lock();
                if output
                    .write_all(password.as_bytes())
                    .and_then(|()| output.flush())
                    .is_err()
                {
                    return ExitCode::from(2);
                }
            }
            ExitCode::SUCCESS
        }
        Ok(()) => ExitCode::from(1),
    }
}
