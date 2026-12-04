use bhoo::{
    Frame, TextStyle,
    systems::material::{ButtonVariant, Options},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum Detection {
    #[default]
    Waiting,
    Checking,
    NoDevice,
    Multiple,
    Unsupported,
    Locked,
    Ready,
    Unavailable,
    Userspace,
    DemoReady,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
#[repr(u32)]
enum Page {
    #[default]
    Intro,
    Phone,
    Version,
    Fastboot,
    Consent,
    Install,
}

#[derive(Default)]
pub struct Installer {
    pub detection: Detection,
    page: Page,
    pending_page: Option<Page>,
    preview: bool,
    poco: bool,
    progress: u32,
}

impl Installer {
    fn primary(frame: &mut Frame<'_>, id: u64, label: &str) -> bool {
        frame
            .button_with(
                id,
                label,
                Options {
                    variant: ButtonVariant::Filled,
                    ..Options::default()
                },
            )
            .clicked
    }

    fn phone_name(&self) -> &'static str {
        if self.poco {
            "Poco F1"
        } else {
            "Google Pixel 4a"
        }
    }

    pub fn draw(&mut self, frame: &mut Frame<'_>) {
        if self.page == Page::Phone {
            return;
        }
        let title = frame.available();
        let heading = match self.page {
            Page::Intro => "SpectreOS",
            Page::Phone => "Select your phone",
            Page::Version => "Select a version",
            Page::Fastboot => "Enter Fastboot Mode",
            Page::Consent => "Experimental software warning",
            Page::Install if self.progress == 100 => "Preview complete",
            Page::Install => "Installing SpectreOS",
        };
        frame.styled_text(
            bhoo::Rect {
                height: 54.0,
                ..title
            },
            heading,
            frame.theme().text,
            TextStyle {
                size: if title.width >= 400.0 { 45.0 } else { 29.0 },
                weight: 600,
                letter_spacing: -1.2,
                ..TextStyle::default()
            },
        );
        frame.label("");
        frame.label("");
        match self.page {
            Page::Intro => {
                frame.label("An independent Linux operating system for phones.");
                frame.label("Open software for the hardware you already own.");
                frame.label("");
                if Self::primary(frame, 2, "Continue") {
                    self.pending_page = Some(Page::Phone);
                }
            }
            Page::Phone => return,
            Page::Version => {
                frame.label(format!(
                    "Choose a SpectreOS version for {}.",
                    self.phone_name()
                ));
                frame
                    .label("This preview shows the installer flow with the current build version.");
                frame.label("");
                let version = include_str!("../assets/preview-version").trim();
                if Self::primary(frame, 5, &format!("SpectreOS {version} · Preview")) {
                    self.pending_page = Some(Page::Fastboot);
                }
            }
            Page::Fastboot => self.draw_fastboot(frame),
            Page::Consent => {
                frame.label("Experimental software. Proceed at your own responsibility.");
            }
            Page::Install => {
                self.draw_install(frame);
                return;
            }
        }
    }

    fn draw_fastboot(&mut self, frame: &mut Frame<'_>) {
        frame.label(format!("1. Power off your {}.", self.phone_name()));
        frame.label("2. Hold Volume Down and Power together until Fastboot appears.");
        frame.label("3. Connect a USB data cable to this computer.");
        frame.label("");
        frame.label(self.fastboot_status());
        if self.preview {
            frame.with_enabled(self.detection == Detection::DemoReady, |frame| {
                if Self::primary(frame, 6, "Simulate installation") {
                    self.pending_page = Some(Page::Install);
                }
            });
        }
    }

    fn fastboot_status(&self) -> &'static str {
        match self.detection {
            Detection::Waiting => "Waiting for the selected phone…",
            Detection::DemoReady => "Simulated result: unlocked phone detected.",
            Detection::Checking => "Checking the USB connection…",
            Detection::NoDevice => {
                "Waiting for the selected phone. Check the cable and bootloader screen."
            }
            Detection::Multiple => "Disconnect the other fastboot devices and check again.",
            Detection::Unsupported => "The connected phone does not match your selection.",
            Detection::Locked => "Bootloader Fastboot detected. The bootloader is locked.",
            Detection::Ready => "Unlocked phone detected in bootloader fastboot.",
            Detection::Unavailable => {
                "USB Fastboot unavailable. Check the cable and USB permissions."
            }
            Detection::Userspace => {
                "The phone is in fastbootd. Return to bootloader Fastboot Mode."
            }
        }
    }

    fn draw_install(&mut self, frame: &mut Frame<'_>) {
        frame.label("Offline walkthrough. No device or files are changed.");
        frame.label("");
        frame.label(format!("Progress · {}%", self.progress));
        frame.progress(
            7,
            "Simulated install progress",
            Some(self.progress as f32 / 100.0),
        );
    }
}

#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(all(feature = "native-wayland", target_os = "linux"))]
pub mod native;

#[cfg(all(feature = "native-wayland", target_os = "linux"))]
mod release;

#[cfg(all(target_os = "linux", feature = "native-wayland"))]
pub mod cached_image;

#[cfg(all(target_os = "linux", feature = "native-wayland"))]
pub mod sunfish_image;
#[cfg(all(feature = "native-wayland", not(target_arch = "wasm32")))]
pub mod sunfish_firmware;
#[cfg(all(feature = "native-wayland", not(target_arch = "wasm32")))]
pub mod sunfish_uboot;
