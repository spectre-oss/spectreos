//! Private transport for the Poco viewfinder. The camera helper owns the
//! sensor, calibration and still encoding. Only Wisp owns a window.
use crate::text_style;
use bhoo::{Color, Frame, Image, ImageFit, Rect, Role};
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

const MAX_SIDE: u32 = 1280;

struct Preview {
    image: Image,
    status: u32,
}

fn read_preview(mut stream: impl Read) -> io::Result<Preview> {
    let bad = || io::Error::from(io::ErrorKind::InvalidData);
    let mut header = [0; 16];
    stream.read_exact(&mut header)?;
    let value = |i| u32::from_le_bytes(header[i..i + 4].try_into().unwrap());
    let (w, h, status) = (value(4), value(8), value(12));
    if &header[..4] != b"SCM1"
        || !(1..=MAX_SIDE).contains(&w)
        || !(1..=MAX_SIDE).contains(&h)
        || status > 3
    {
        return Err(bad());
    }
    let mut pixels = vec![0; (w * h * 4) as usize];
    stream.read_exact(&mut pixels)?;
    let image = Image::rgba(w, h, pixels).ok_or_else(bad)?;
    Ok(Preview { image, status })
}

struct Session {
    socket: UnixStream,
    frames: mpsc::Receiver<Preview>,
    shutter: Arc<AtomicBool>,
}

impl Drop for Session {
    fn drop(&mut self) {
        self.shutter.store(false, Ordering::Release);
        let _ = self.socket.shutdown(Shutdown::Both);
    }
}

fn reap(mut child: Child) {
    // The camera must release its pipeline before the next open. Allow a
    // pending encoded photo to finish without blocking the compositor.
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if let Ok(Some(_)) = child.try_wait() {
            return;
        }
        thread::sleep(Duration::from_millis(40));
    }
    let _ = child.kill();
    let _ = child.wait();
}

impl Session {
    fn start(helper: PathBuf) -> io::Result<Self> {
        let (socket, peer) = UnixStream::pair()?;
        socket.set_read_timeout(Some(Duration::from_secs(20)))?;
        let mut io = socket.try_clone()?;
        let (tx, frames) = mpsc::sync_channel(1);
        let shutter = Arc::new(AtomicBool::new(false));
        let capture = Arc::clone(&shutter);
        thread::Builder::new()
            .name("wisp-viewfinder".into())
            .spawn(move || {
                let Ok(child) = Command::new(helper)
                    .stdin(Stdio::from(OwnedFd::from(peer)))
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                else {
                    return;
                };
                loop {
                    // Capture needs a fresh, explicit tap. A preview request
                    // can never take or save a photograph.
                    if capture.swap(false, Ordering::AcqRel) && io.write_all(b"S").is_err() {
                        break;
                    }
                    if io.write_all(b"P").is_err() {
                        break;
                    }
                    let Ok(preview) = read_preview(&mut io) else {
                        break;
                    };
                    if tx.send(preview).is_err() {
                        break;
                    }
                }
                let _ = io.shutdown(Shutdown::Both);
                drop(tx);
                reap(child);
            })?;
        Ok(Self {
            socket,
            frames,
            shutter,
        })
    }
}

#[derive(Default)]
pub(crate) struct Viewfinder {
    helper: Option<PathBuf>,
    session: Option<Session>,
    latest: Option<Image>,
    pending: bool,
    failure: bool,
    notice: Option<(&'static str, f64)>,
}

impl Viewfinder {
    pub fn configure(&mut self) {
        let helper = std::env::var_os("WISP_CAMERA_HELPER")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/run/current-system/sw/bin/spectre-wisp-camera"));
        // Accept only installed helpers, never search writable directories or PATH.
        self.helper = helper.canonicalize().ok().filter(|p| {
            p.starts_with("/nix/store")
                && p.is_file()
                && p.ends_with(Path::new("bin/spectre-wisp-camera"))
        });
    }

    pub fn available(&self) -> bool {
        self.helper.is_some()
    }

    pub fn open(&mut self) {
        if self.session.is_some() {
            return;
        }
        let Some(path) = self.helper.clone() else {
            return;
        };
        self.stop();
        match Session::start(path) {
            Ok(session) => self.session = Some(session),
            Err(_) => self.failure = true,
        }
    }

    pub fn stop(&mut self) {
        self.session = None;
        self.latest = None;
        self.pending = false;
        self.notice = None;
        self.failure = false;
    }

    pub fn visible(&mut self, foreground: bool) {
        if !foreground && self.session.is_some() {
            self.stop();
        }
    }

    fn poll(&mut self, now: f64) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        for _ in 0..2 {
            match session.frames.try_recv() {
                Ok(frame) => {
                    self.latest = Some(frame.image);
                    match frame.status {
                        1 | 2 => {
                            self.pending = false;
                            let text = if frame.status == 1 {
                                "Saved to Pictures"
                            } else {
                                "Couldn’t save photo"
                            };
                            self.notice = Some((text, now + 2.5));
                        }
                        3 => self.pending = true,
                        _ => {}
                    }
                }
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.stop();
                    self.failure = true;
                    return;
                }
            }
        }
    }

    pub fn draw(&mut self, f: &mut Frame<'_>, b: Rect, id: u64, allowed: bool, active: bool) {
        let now = f.time();
        let dark = Color(13, 16, 20, 255);
        let white = Color(250, 250, 250, 255);
        f.paint_rect(b, 0.0, dark);
        if !allowed || !active {
            self.stop();
            if !allowed {
                f.styled_text(b, "Camera access is off", white, text_style(16.0, 500, 1));
            }
            return;
        }
        self.poll(now);
        let top = Rect {
            x: b.x,
            y: b.y,
            width: b.width,
            height: 52.0,
        };
        f.styled_text(top, "Camera", white, text_style(19.0, 600, 1));
        if self.session.is_none() {
            let message = if self.failure {
                "Camera unavailable"
            } else {
                "Preview paused"
            };
            f.styled_text(
                Rect {
                    y: b.y + b.height * 0.42,
                    ..top
                },
                message,
                white,
                text_style(16.0, 500, 1),
            );
            let button = Rect {
                x: b.x + (b.width - 196.0) * 0.5,
                y: b.y + b.height * 0.54,
                width: 196.0,
                height: 52.0,
            };
            let open = f.target(id + 11, button, "Open viewfinder", true, Role::Button);
            f.paint_rect(button, 26.0, white);
            f.state_layer(open, 26.0, dark);
            f.styled_text(button, "Open viewfinder", dark, text_style(15.0, 600, 1));
            if open.clicked {
                self.open();
                f.wake_at(now + 0.01);
            }
            return;
        }
        let indicator = Rect {
            x: top.x + top.width - 25.0,
            y: top.y + 20.0,
            width: 11.0,
            height: 11.0,
        };
        f.paint_rect(indicator, 5.5, Color(106, 226, 137, 255));
        let area = Rect {
            x: b.x,
            y: b.y + 52.0,
            width: b.width,
            height: (b.height - 188.0).max(0.0),
        };
        if let Some(frame) = &self.latest {
            f.paint_image(area, frame, ImageFit::Contain, 0.0);
        } else {
            f.styled_text(
                area,
                "Opening rear camera…",
                white,
                text_style(15.0, 500, 1),
            );
        }
        let button = Rect {
            x: b.x + (b.width - 76.0) * 0.5,
            y: b.y + b.height - 92.0,
            width: 76.0,
            height: 76.0,
        };
        let enabled = self.latest.is_some() && !self.pending;
        let shutter = f.target(id + 12, button, "Take photo", enabled, Role::Button);
        let ink = if enabled {
            white
        } else {
            Color(115, 120, 128, 255)
        };
        f.paint_rect(button, 38.0, ink);
        for (inset, color) in [(3.0, dark), (7.0, ink)] {
            let inner = Rect {
                x: button.x + inset,
                y: button.y + inset,
                width: 76.0 - 2.0 * inset,
                height: 76.0 - 2.0 * inset,
            };
            f.paint_rect(inner, inner.width * 0.5, color);
        }
        f.state_layer(shutter, 38.0, dark);
        if shutter.clicked
            && enabled
            && let Some(s) = self.session.as_ref()
        {
            self.pending = true;
            self.notice = None;
            s.shutter.store(true, Ordering::Release);
        }
        let status = if self.pending {
            "Saving…"
        } else if let Some((text, until)) = self.notice
            && now < until
        {
            text
        } else {
            "Photo"
        };
        f.styled_text(
            Rect {
                y: button.y - 42.0,
                height: 38.0,
                ..top
            },
            status,
            white,
            text_style(14.0, 500, 1),
        );
        f.wake_at(now + 1.0 / 45.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_or_incomplete_previews_before_rendering() {
        let mut wire = b"SCM1".to_vec();
        for n in [2u32, 1, 1] {
            wire.extend(n.to_le_bytes());
        }
        wire.extend([1, 2, 3, 255, 4, 5, 6, 255]);
        let frame = read_preview(wire.as_slice()).unwrap();
        assert_eq!(
            (frame.image.width(), frame.image.height(), frame.status),
            (2, 1, 1)
        );
        assert!(read_preview(&wire[..23]).is_err());
        for (slot, value) in [(0, 0u32), (4, 0), (8, u32::MAX), (12, 4)] {
            let mut invalid = wire.clone();
            invalid[slot..slot + 4].copy_from_slice(&value.to_le_bytes());
            assert!(read_preview(invalid.as_slice()).is_err());
        }
    }

    #[test]
    fn leaving_the_camera_releases_socket_and_discards_pixels() {
        let (socket, mut peer) = UnixStream::pair().unwrap();
        let shutter = Arc::new(AtomicBool::new(true));
        let mut camera = Viewfinder {
            session: Some(Session {
                socket,
                frames: mpsc::channel().1,
                shutter: Arc::clone(&shutter),
            }),
            latest: Image::rgba(1, 1, vec![255; 4]),
            pending: true,
            ..Viewfinder::default()
        };
        camera.visible(false);
        assert!(camera.session.is_none() && camera.latest.is_none() && !camera.pending);
        assert!(!shutter.load(Ordering::Acquire));
        assert_eq!(peer.read(&mut [0]).unwrap(), 0);
    }
}
