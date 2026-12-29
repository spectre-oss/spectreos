use super::*;
use bhoo::systems::metro::{self, Phone, drawer, rect};

const CENTER_ID: u64 = SHADE_ID + 50_000;

// Leave room for the compact controls, one notification and the handle.
// On very short displays the controls alone need the entire screen.
pub(super) fn peek(phone: Rect) -> Option<f32> {
    let height = phone.height * 360. / phone.width.max(1.);
    (height >= 320.).then(|| (272. / height).clamp(0.34, 0.65))
}

pub(super) fn release(phone: Rect, start: f32, value: f32, velocity: f32) -> f32 {
    let Some(stop) = peek(phone) else {
        return f32::from(drawer::Drawer::opens(
            start >= 1.,
            phone.height,
            (value - start) * phone.height,
            velocity / 1000.,
        ));
    };
    // A deliberate flick skips the intermediate stop in either direction.
    if velocity.abs() >= 700. {
        return f32::from(velocity > 0.);
    }
    let projected = value + velocity * 0.072 / phone.height.max(1.);
    if projected < stop * 0.5 {
        0.
    } else if projected < (1. + stop) * 0.5 {
        stop
    } else {
        1.
    }
}

impl<E: EmbeddedApps> LauncherDemo<E> {
    pub(super) fn render_metro_center(&mut self, f: &mut Frame<'_>, phone: Rect, now: f64) {
        let scale = (phone.width / 360.0).max(0.001);
        let height = phone.height / scale;
        let stage = self.shade_anim.value.clamp(0.0, 2.0);
        let compact = (2.0 - stage).min(1.0);
        let light = !self.sys.dark_theme;
        let mut panel = drawer::Drawer::new(height, stage.min(1.0), compact);
        if stage < 1.0 {
            if self.mode == ShellMode::Fullscreen(AppId::Settings)
                && self.shade_anim.from > 1.0
                && self.shade_anim.target == 0.0
            {
                panel = panel.returning_to_settings(height);
            } else if self.shade_anim.target == 0.0 && self.shade_anim.from >= 1.0 {
                panel = panel.departing(height, compact);
            } else if light {
                panel.light_pull();
                panel.dim = panel.light_dim(height);
            }
        }
        let screen = |r: Rect| {
            rect(
                phone.x + r.x * scale,
                phone.y + r.y * scale,
                r.width * scale,
                r.height * scale,
            )
        };
        let background = if light {
            Color(237, 237, 237, 255)
        } else {
            metro::BLACK
        };
        let ink = if light { metro::BLACK } else { metro::WHITE };
        let muted = if light {
            Color(75, 75, 75, 255)
        } else {
            metro::MUTED
        };
        let accent = if light {
            Color(30, 78, 186, 255)
        } else {
            metro::BLUE
        };
        let surface = rect(0., 0., 360., panel.bottom);
        let mut ui = Phone::<()>::new(accent);
        f.paint_rect(phone, 0., metro::BLACK.opacity(panel.dim));
        ui.commands.push(bhoo::DrawCommand::PushClip(surface));
        ui.fill(surface, background);
        let header = rect(0., 0., 360., drawer::HEADER);
        let settings = rect(8., 4., 116., 40.);
        ui.text(settings, "All settings", 13., ink, 0);
        ui.text(
            rect(135., 4., 215., 40.),
            &format!("{}   {}%", self.clock.hm(), self.sys.battery_level),
            15.,
            ink,
            2,
        );
        let mut launch_settings = false;
        let mut toggle = None;
        let mut expand = false;
        let mut clear = false;
        let parked = self.shade_stage == 1
            && stage < 1.
            && !matches!(self.gesture, ActiveGesture::ShadeScrub { .. })
            && (stage - self.shade_anim.target).abs() < 0.001;
        let interactive = (stage >= 0.999 || parked) && self.shade_stage > 0;
        if parked {
            let below = screen(rect(0., panel.bottom, 360., height - panel.bottom));
            let nav = if self.shade_covers_navigation() { 0. } else { self.nav_bar_height() };
            let backdrop = Rect {
                height: (below.height - nav).max(0.),
                ..below
            };
            if f.target(
                CENTER_ID + 23,
                backdrop,
                "Dismiss Action Center",
                true,
                Role::Button,
            )
            .clicked
            {
                self.settle_shade(0, now);
            }
        }
        let clip = panel.header_clip();
        let tile_clip = rect(
            clip.x,
            clip.y,
            clip.width,
            (clip.height - drawer::HANDLE).max(0.),
        );
        ui.commands.push(bhoo::DrawCommand::PushClip(tile_clip));
        // The last four cells form the compact row. Extra rows move out from under the header.
        for (index, kind) in self.qs_tiles.iter().copied().take(16).enumerate() {
            let bounds = panel.action((index + 12) % 16);
            let visible = bounds.intersect(tile_clip);
            if visible.height <= 0.0 {
                continue;
            }
            let (title, _, icon, active) = self.qs_tile_meta(kind);
            let available = match kind {
                QsTileKind::Wifi => self.sys.wifi_available,
                QsTileKind::Bluetooth => self.sys.bluetooth_available,
                QsTileKind::Flashlight => self.sys.flashlight_available,
                QsTileKind::BatterySaver => !self.sys.charging,
                QsTileKind::DeviceControls => false,
                _ => true,
            };
            let label = match kind {
                QsTileKind::Wifi => "Wi-Fi",
                QsTileKind::Dnd => "Quiet hours",
                QsTileKind::Airplane => "Airplane",
                QsTileKind::BatterySaver => "Saver",
                QsTileKind::ScreenRecord => "Record",
                QsTileKind::CameraAccess => "Camera",
                QsTileKind::MicAccess => "Microphone",
                _ => &title,
            };
            ui.quick_action_theme(bounds, label, icon, active && available, light, ());
            let hit = screen(visible);
            let response = f.target(
                CENTER_ID + index as u64,
                hit,
                &title,
                interactive && available,
                Role::ToggleButton,
            );
            if response.pressed {
                ui.fill(bounds, ink.opacity(0.15));
            }
            if response.clicked {
                toggle = Some(kind);
            }
            if matches!(kind, QsTileKind::Wifi | QsTileKind::Bluetooth) {
                self.last_radio_tiles[usize::from(kind == QsTileKind::Bluetooth)] =
                    Some(SurfaceLaunchOrigin {
                        bounds: hit,
                        radius: 0.,
                        color: if active { accent } else { background },
                        icon: Some(icon),
                    });
            }
        }
        ui.commands.push(bhoo::DrawCommand::PopClip);
        let row_y = panel.last_row + 63.;
        let expand_rect = rect(255., row_y, 97., 35.);
        let clear_rect = rect(8., row_y, 192., 35.);
        let expand_label = if self.shade_stage == 2 {
            "Collapse"
        } else {
            "Expand"
        };
        let dismissible = self
            .notifications
            .iter()
            .any(|n| !n.ongoing && !n.snoozed && !n.dismissing);
        if row_y >= header.height {
            ui.text(expand_rect, expand_label, 13., ink, 2);
            if dismissible {
                ui.text(clear_rect, "Clear all notifications", 13., ink, 0);
            }
        }
        if interactive {
            launch_settings = f
                .target(
                    CENTER_ID + 20,
                    screen(settings),
                    "All settings",
                    true,
                    Role::Button,
                )
                .clicked;
            expand = f
                .target(
                    CENTER_ID + 21,
                    screen(expand_rect),
                    expand_label,
                    true,
                    Role::Button,
                )
                .clicked;
            clear = dismissible
                && f.target(
                    CENTER_ID + 22,
                    screen(clear_rect),
                    "Clear all notifications",
                    true,
                    Role::Button,
                )
                .clicked;
        }
        let list_top = (row_y + 37.).max(header.height);
        let list = rect(
            0.,
            list_top,
            360.,
            (panel.bottom - drawer::HANDLE - list_top).max(0.),
        );
        let area = screen(list);
        self.last_notif_container = area;
        let row_height = 87.;
        let total: f32 = self
            .notifications
            .iter()
            .filter(|n| !n.snoozed)
            .map(|n| n.shade_slot_remaining() * row_height * scale)
            .sum();
        let limit = (total - area.height).max(0.);
        self.last_scroll_max[ScrollTarget::ShadeNotifs as usize] = limit;
        self.shade_scroll = self.shade_scroll.clamp(0., limit);
        if interactive {
            f.scroll_viewport(SHADE_ID + 100, area, &mut self.shade_scroll, limit);
        }
        let mut y = list_top - self.shade_scroll / scale;
        let mut activate = None;
        ui.commands.push(bhoo::DrawCommand::PushClip(list));
        for (index, item) in self
            .notifications
            .iter()
            .enumerate()
            .filter(|(_, n)| !n.snoozed)
        {
            let slot = row_height * item.shade_slot_remaining();
            let row = rect(self.notif_swipe_offset(index) / scale, y, 360., slot);
            y += slot;
            let hit = row.intersect(list);
            if hit.height <= 0. {
                continue;
            }
            ui.commands.push(bhoo::DrawCommand::PushClip(row));
            ui.text(
                rect(row.x + 12., row.y + 2., 245., 22.),
                &item.app,
                13.,
                accent,
                0,
            );
            ui.text(
                rect(row.x + 257., row.y + 2., 90., 22.),
                &item.time_label,
                12.,
                muted,
                2,
            );
            ui.text(
                rect(row.x + 12., row.y + 25., 336., 24.),
                &item.title,
                17.,
                ink,
                0,
            );
            ui.text(
                rect(row.x + 12., row.y + 49., 336., 25.),
                &item.body,
                14.,
                muted,
                0,
            );
            ui.fill(rect(row.x + 12., row.y + 84., 336., 1.), muted.opacity(0.3));
            ui.commands.push(bhoo::DrawCommand::PopClip);
            let bounds = screen(hit);
            self.last_notif_rects.push((item.id, item.ongoing, bounds));
            if f.target(
                CENTER_ID + 100 + u64::from(item.id),
                bounds,
                &item.title,
                interactive && !item.dismissing,
                Role::Button,
            )
            .clicked
            {
                activate = Some((item.id, bounds));
            }
        }
        if total == 0. {
            ui.text(
                rect(12., list_top + 14., 336., 28.),
                "No notifications",
                15.,
                muted,
                1,
            );
        }
        ui.commands.push(bhoo::DrawCommand::PopClip);
        ui.fill(rect(155., panel.bottom - 10., 50., 3.), muted);
        ui.commands.push(bhoo::DrawCommand::PopClip);
        f.push_transform([0., 0.], [phone.x, phone.y], [scale; 2], 0.);
        f.replay_paint(&ui.commands);
        f.pop_transform();
        if let Some(kind) = toggle {
            self.activate_quick_action(kind, now);
        }
        if expand {
            self.tap_shade_header(now);
        }
        if clear {
            self.clear_all_dismissible_notifications(now);
        }
        if launch_settings {
            self.open_app(AppId::Settings, now);
        }
        if let Some((id, bounds)) = activate {
            self.invoke_notification_action(id, "default", Some(bounds), now);
        }
    }
}
