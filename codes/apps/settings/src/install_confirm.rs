//! Native approval surface, kept separate from the requesting Android application.
//! Only explicit approval returns 10 for installation or 12 for removal.

use bhoo::window::{self, FrameAction, WindowOptions};
use bhoo::{Frame, Key, Rect, Role, SystemIcon};
use spectre_settings::{SystemState, text_style};

struct Request<'a> {
    caller: &'a str,
    package: &'a str,
    version: i64,
    previous: Option<i64>,
}

fn package_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 255
        && id.split('.').all(|part| {
            part.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_' || c == '$')
                && part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'$'))
        })
}

#[cfg(test)]
fn parse(args: &[String]) -> Option<Request<'_>> {
    parse_request(args, false)
}

fn parse_request(args: &[String], removal: bool) -> Option<Request<'_>> {
    let [caller, package, version, previous] = args else {
        return None;
    };
    let version = version.parse().ok()?;
    if removal != (previous == "remove") || (removal && package == caller) {
        return None;
    }
    let previous = if removal || previous == "new" {
        None
    } else {
        Some(previous.parse().ok()?)
    };
    if !package_id(caller)
        || !package_id(package)
        || version < 0
        || previous.is_some_and(|old| old < 0 || old > version)
    {
        return None;
    }
    Some(Request {
        caller,
        package,
        version,
        previous,
    })
}

fn lines<'a>(f: &Frame<'_>, s: &'a str, width: f32) -> Vec<&'a str> {
    // IDs have been restricted to ASCII. Always show the full identity,
    // including the suffix, even when it needs to wrap on a narrow phone.
    let mut rest = s;
    let mut result = Vec::new();
    while !rest.is_empty() {
        let (mut n, mut limit) = (1, rest.len());
        while n < limit {
            let mid = (n + limit).div_ceil(2);
            if f.text_width(&rest[..mid], text_style(15.0, 500, 0)) <= width {
                n = mid;
            } else {
                limit = mid - 1;
            }
        }
        result.push(&rest[..n]);
        rest = &rest[n..];
    }
    result
}

pub fn run(args: &[String], removal: bool) -> Result<i32, Box<dyn std::error::Error>> {
    let request = parse_request(args, removal).ok_or("Invalid package request")?;
    let update = request.previous.is_some();
    let action = if removal { "Uninstall" } else if update { "Update" } else { "Install" };
    let title = if removal {
        "Uninstall this app?"
    } else if update {
        "Update this app?"
    } else {
        "Install this app?"
    };
    let version = match request.previous {
        Some(old) => format!("Version code {} → {}", old, request.version),
        None if removal => format!("Version {} · App data will be kept", request.version),
        None => format!("Version code {}", request.version),
    };
    let colors = SystemState::default().palette();
    let mut approved = false;
    let mut shown = None;
    window::run(
        WindowOptions {
            title: format!("{action} Android app"),
            app_id: Some("org.spectreos.Installer".into()),
            size: [400, 640],
            decorations: false,
            ..WindowOptions::default()
        },
        |f| {
            if f.input()
                .key
                .is_some_and(|k| k.pressed && k.key == Key::Escape)
            {
                return FrameAction::Exit;
            }
            let now = f.time();
            let ready = *shown.get_or_insert(now) + 0.32;
            if now < ready {
                f.wake_at(ready);
            }
            let vp = f.viewport();
            let screen = Rect {
                x: 0.0,
                y: 0.0,
                width: vp.width,
                height: vp.height,
            };
            f.paint_rect(screen, 0.0, colors.settings_bg);
            let card_w = (vp.width - 24.0).clamp(160.0, 520.0);
            let x = (vp.width - card_w) * 0.5;
            let inner = card_w - 40.0;
            let target = lines(f, request.package, inner);
            let source = lines(f, request.caller, inner);
            let height = 276.0 + 21.0 * (source.len() + target.len()) as f32;
            if height > vp.height - 8.0 || vp.width < 260.0 {
                f.styled_text(
                    screen,
                    "Enlarge window to review",
                    colors.on_surface,
                    text_style(14.0, 500, 1),
                );
                let cancel = Rect {
                    x: 8.0,
                    y: vp.height - 64.0,
                    width: vp.width - 16.0,
                    height: 48.0,
                };
                f.paint_rect(cancel, 24.0, colors.primary_container);
                f.styled_text(
                    cancel,
                    "Cancel",
                    colors.on_primary_container,
                    text_style(15.0, 600, 1),
                );
                return if f.target(1, cancel, "Cancel", true, Role::Button).clicked {
                    FrameAction::Exit
                } else {
                    FrameAction::Wait
                };
            }
            let top = (vp.height - height) * 0.5;
            f.paint_rect(
                Rect {
                    x,
                    y: top,
                    width: card_w,
                    height,
                },
                28.0,
                colors.card_pure,
            );
            let line = |y, h| Rect {
                x: x + 20.0,
                y: top + y,
                width: inner,
                height: h,
            };
            let badge = Rect {
                x: vp.width * 0.5 - 21.0,
                y: top + 16.0,
                width: 42.0,
                height: 42.0,
            };
            f.paint_rect(badge, 21.0, colors.primary_container);
            f.paint_system_icon(
                badge.inset(9.0),
                SystemIcon::Security,
                colors.on_primary_container,
            );
            f.styled_text(
                line(64.0, 30.0),
                title,
                colors.on_surface,
                text_style(23.0, 600, 1),
            );
            let mut y = 110.0;
            for (name, value) in [("Android package", target), ("Requested by", source)] {
                f.styled_text(
                    line(y, 17.0),
                    name,
                    colors.on_surface_variant,
                    text_style(12.0, 500, 0),
                );
                y += 19.0;
                for row in value {
                    f.styled_text(
                        line(y, 21.0),
                        row,
                        colors.on_surface,
                        text_style(15.0, 500, 0),
                    );
                    y += 21.0;
                }
                if name == "Android package" {
                    f.styled_text(
                        line(y, 19.0),
                        &version,
                        colors.on_surface_variant,
                        text_style(12.0, 400, 0),
                    );
                    y += 19.0;
                }
                y += 10.0;
            }
            let half = (inner - 12.0) * 0.5;
            for (idx, label) in ["Cancel", action].into_iter().enumerate() {
                let bounds = Rect {
                    x: x + 20.0 + idx as f32 * (half + 12.0),
                    y: top + height - 68.0,
                    width: half,
                    height: 48.0,
                };
                let enabled = idx == 0 || now >= ready;
                let response = f.target(1 + idx as u64, bounds, label, enabled, Role::Button);
                let (bg, fg) = if idx == 0 {
                    (colors.surface_container, colors.on_surface)
                } else if enabled {
                    (colors.primary, colors.on_primary)
                } else {
                    (colors.surface_container, colors.on_surface_variant)
                };
                f.paint_rect(bounds, 24.0, bg);
                f.styled_text(bounds, label, fg, text_style(15.0, 600, 1));
                if enabled && response.clicked {
                    approved = idx == 1;
                    return FrameAction::Exit;
                }
            }
            FrameAction::Wait
        },
    )?;
    Ok(if !approved { 11 } else if removal { 12 } else { 10 })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_complete_verifiable_identities_are_accepted() {
        let args = |id: &str, v: &str, prev: &str| ["store.app", id, v, prev].map(str::to_owned);
        assert!(parse(&args("web.browser", "19", "new")).is_some());
        assert!(parse_request(&args("web.browser", "19", "remove"), true).is_some());
        assert!(parse_request(&args("web.browser", "19", "remove"), false).is_none());
        assert!(parse_request(&args("web.browser", "19", "new"), true).is_none());
        assert_eq!(
            parse(&args("web.browser", "20", "19")).unwrap().previous,
            Some(19)
        );
        assert!(parse(&args("web.browser", "18", "19")).is_none());
        for id in [
            "web..browser",
            "app\nname",
            "app\u{202e}name",
            "-option",
            "",
            &"a".repeat(256),
        ] {
            assert!(parse(&args(id, "1", "new")).is_none());
        }
    }
}
