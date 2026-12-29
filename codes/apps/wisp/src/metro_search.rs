//! Metro system search shares the launcher's installed-app results and IME.
use super::*;
use bhoo::systems::metro::{self, Phone, finder, keyboard, rect, split_view};

mod chat;

// Compress only the entrance. The focused ring keeps its original cadence.
fn cortana_age(elapsed_ms: f64) -> f32 {
    const DURATION_SCALE: f32 = 0.75;
    let entrance_ms = finder::DURATION * DURATION_SCALE;
    let elapsed = elapsed_ms as f32;
    if elapsed < entrance_ms {
        elapsed / DURATION_SCALE
    } else {
        finder::DURATION + (elapsed - entrance_ms)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Toggle,
    Apps,
    Cortana,
    New,
    More,
    Free,
    Model(usize),
    Recent(usize),
}

pub(super) struct Search {
    chatting: bool,
    pane: split_view::Pane,
    other_draft: String,
    chat: chat::Chat,
    opened: f64,
    query_started: Option<f64>,
    from_list: bool,
}

impl<E: EmbeddedApps> LauncherDemo<E> {
    pub(super) fn chat_active(&self) -> bool {
        self.metro_search.as_ref().is_some_and(|s| s.chatting)
    }

    pub(super) fn chat_waiting(&self) -> bool {
        self.metro_search
            .as_ref()
            .is_some_and(|s| s.chatting && s.chat.busy())
    }

    pub(super) fn send_chat(&mut self) {
        if let Some(search) = self.metro_search.as_mut()
            && search.chatting
        {
            search.chat.send(&mut self.drawer_search);
            self.ime_cursor = self.drawer_search.chars().count();
        }
    }

    pub(super) fn begin_search(&mut self, f: &mut Frame<'_>, now: f64, from_list: bool) {
        self.drawer_open = true;
        self.drawer_anim.snap(1.);
        self.drawer_scroll = 0.;
        self.drawer_search.clear();
        self.metro_search = Some(Search {
            chatting: !from_list,
            pane: split_view::Pane::default(),
            other_draft: String::new(),
            chat: chat::Chat::default(),
            opened: now,
            query_started: None,
            from_list,
        });
        if from_list {
            self.open_ime_for(ID_DRAWER_SEARCH);
            f.request_focus(ID_DRAWER_SEARCH);
        }
        f.continuous(f.viewport());
    }

    pub(super) fn end_search(&mut self, now: f64) -> bool {
        let Some(search) = self.metro_search.take() else {
            return false;
        };
        if self.ime_target == Some(ID_DRAWER_SEARCH) {
            self.dismiss_ime(now);
        }
        self.drawer_search.clear();
        self.drawer_scroll = 0.;
        search.from_list
    }

    pub(super) fn close_finder_menu(&mut self, now: f64) -> bool {
        let scale = self.sys.anim_scale() as f64;
        let Some(search) = self.metro_search.as_mut().filter(|s| s.pane.open) else {
            return false;
        };
        search
            .pane
            .set(false, now * 1000. / scale.max(0.01), scale <= 0.01);
        true
    }

    pub(super) fn render_metro_drawer(
        &mut self,
        f: &mut Frame<'_>,
        phone: Rect,
        status: f32,
        nav: f32,
        pointer: Option<[f32; 2]>,
        now: f64,
    ) {
        let open = self.metro_search.as_ref().is_some_and(|s| s.pane.open);
        f.without_pointer_input(open, |f| {
            self.render_app_drawer(f, phone, status, nav, pointer.filter(|_| !open), now);
        });
        let Some(search) = self.metro_search.as_mut() else {
            return;
        };
        let scale = self.sys.anim_scale() as f64;
        let reduced = f.reduced_motion() || scale <= 0.01;
        let ms = 1000. / scale.max(0.01);
        let clock = now * ms;
        if reduced {
            search.pane.finish();
        }
        let top = phone.y + status;
        let bottom = phone.y + phone.height
            - if self.native_compositor {
                self.osk_inset.max(nav)
            } else {
                nav + 236. * self.ime_anim.value
            };
        let height = (bottom - top - 50.).max(0.);
        let pane = search.pane.frame(clock, height);
        let visible = pane.clip.width > 0.;
        let clip = rect(
            phone.x,
            top,
            if visible {
                pane.clip.width.min(phone.width)
            } else {
                phone.width
            },
            height,
        );
        let (bg, ink) = if self.sys.dark_theme {
            (metro::BLACK, metro::WHITE)
        } else {
            (metro::WHITE, metro::BLACK)
        };
        let age = cortana_age((now - search.opened) * ms);
        let entering = search.chatting
            && self.ime_target.is_none()
            && !reduced
            && !visible
            && age < finder::DURATION;
        if entering || search.pane.active(clock) {
            f.continuous(phone);
        }
        let mut ui = Phone::new(metro::BLUE);
        let pose = finder::command_pose(
            if entering {
                age
            } else {
                finder::STATUS_EXIT_MS
            },
            true,
        );
        ui.finder_hamburger(pose, ink, Action::Toggle);
        let mut origin = [phone.x, top];
        if visible {
            f.paint_rect(clip, 0., bg);
            f.paint_rect(clip, 0., ink.opacity(0.10));
            origin = [phone.x + pane.x, top + pane.y];
            if !search.chat.picker {
                ui.pane_item(
                    60.,
                    "Apps",
                    metro::Symbol::Icon(SysIcon::AppsGrid),
                    ink,
                    !search.chatting,
                    Action::Apps,
                );
                ui.pane_item(
                    108.,
                    "Cortana",
                    metro::Symbol::Icon(SysIcon::Search),
                    ink,
                    search.chatting,
                    Action::Cortana,
                );
            }
            if search.chatting {
                search.chat.menu(&mut ui, ink, height);
            }
        }
        let alpha = if visible { pane.alpha } else { 1. };
        if alpha > 0. {
            f.within(clip, |f| {
                for target in &ui.targets {
                    let r = target.bounds;
                    let hit =
                        rect(origin[0] + r.x, origin[1] + r.y, r.width, r.height).intersect(clip);
                    if hit.width <= 0. || hit.height <= 0. {
                        continue;
                    }
                    let id = match target.action {
                        Action::Toggle => 309,
                        Action::Apps => 306,
                        Action::Cortana => 307,
                        Action::New => 313,
                        Action::More => 314,
                        Action::Free => 315,
                        Action::Model(i) => 320 + i as u64,
                        Action::Recent(i) => 400 + i as u64,
                    };
                    let response =
                        f.target(LAUNCHER_ID + id, hit, &target.label, true, Role::Button);
                    if response.pressed {
                        f.paint_rect(hit, 0., ink.opacity(0.18));
                    }
                    if response.clicked {
                        let action = target.action;
                        if action == Action::More {
                            search.chat.page += 1;
                            f.continuous(phone);
                            continue;
                        }
                        if !open && action == Action::Toggle {
                            search.chat.picker = false;
                            search.chat.page = 0;
                            if search.chatting {
                                search.chat.refresh();
                            }
                        }
                        search
                            .pane
                            .set(!open && action == Action::Toggle, clock, reduced);
                        search.chat.choose(action);
                        if matches!(action, Action::Apps | Action::Cortana)
                            && (action == Action::Cortana) != search.chatting
                        {
                            search.chatting = action == Action::Cortana;
                            search.opened = now;
                            std::mem::swap(&mut self.drawer_search, &mut search.other_draft);
                            self.drawer_scroll = 0.;
                            self.ime_cursor = self.drawer_search.chars().count();
                            search.query_started = None;
                        }
                        f.continuous(phone);
                    }
                }
                if alpha < 1. {
                    f.push_layer(clip, alpha);
                }
                f.push_transform([0., 0.], origin, [1., 1.], 0.);
                f.replay_paint(&ui.commands);
                f.pop_transform();
                if alpha < 1. {
                    f.pop_layer();
                }
            });
        }
        if open {
            let outside = rect(phone.x + clip.width, top, phone.width - clip.width, height);
            let footer = rect(phone.x, top + height, phone.width, 50.);
            if f.target(
                LAUNCHER_ID + 310,
                outside,
                "Dismiss menu",
                true,
                Role::Button,
            )
            .clicked
                || f.target(
                    LAUNCHER_ID + 311,
                    footer,
                    "Dismiss menu",
                    true,
                    Role::Button,
                )
                .clicked
            {
                search.pane.set(false, clock, reduced);
                f.continuous(phone);
            }
        }
    }

    // Return the visible area for app rows once the prompt has moved away.
    pub(super) fn render_finder(
        &mut self,
        f: &mut Frame<'_>,
        phone: Rect,
        status: f32,
        nav: f32,
        pointer: Option<[f32; 2]>,
        now: f64,
    ) -> Option<Rect> {
        let focused = self.ime_target == Some(ID_DRAWER_SEARCH);
        let reserve = if self.native_compositor {
            self.osk_inset.max(nav)
        } else {
            nav + 236. * self.ime_anim.value
        };
        let top = phone.y + status;
        let bottom = (phone.y + phone.height - reserve).max(top + 52.);
        let field = rect(phone.x + 10., bottom - 50., phone.width - 20., 44.);
        let area = rect(
            field.x,
            top + 48.,
            field.width,
            (field.y - top - 52.).max(0.),
        );
        let bg = if self.sys.dark_theme {
            metro::BLACK
        } else {
            metro::WHITE
        };
        let ink = if self.sys.dark_theme {
            metro::WHITE
        } else {
            metro::BLACK
        };
        f.paint_rect(phone, 0., bg);
        let scale = self.sys.anim_scale() as f64;
        let reduced = f.reduced_motion() || scale <= 0.01;
        let elapsed = |start: f64| (now - start) * 1000. / scale.max(0.01);
        let search = self.metro_search.as_mut()?;
        let chatting = search.chatting;
        if chatting {
            let waiting = search.chat.busy();
            let pick_model = search.chat.show(
                f,
                area,
                ink,
                now,
                if reduced {
                    f32::INFINITY
                } else {
                    cortana_age(elapsed(search.opened))
                },
                focused,
                &mut self.drawer_search,
                &mut self.drawer_scroll,
                &mut self.last_scroll_max[0],
            );
            if pick_model {
                search
                    .pane
                    .set(true, now * 1000. / scale.max(0.01), reduced);
            }
            if waiting && !search.chat.busy() {
                self.ime_cursor = self.drawer_search.chars().count();
            }
        }
        let top = area.y;
        let age = elapsed(search.opened);
        let empty = self.drawer_search.trim().is_empty();
        if empty {
            search.query_started = None;
        }
        let query_ms = if empty {
            0.
        } else if reduced {
            finder::QueryFrame::DURATION
        } else {
            elapsed(*search.query_started.get_or_insert(now))
        };
        let query = finder::QueryFrame::at(query_ms, area.height);
        if !chatting && !reduced && !empty && query_ms < finder::QueryFrame::DURATION {
            f.continuous(area);
        }
        if !chatting && query.prompt_height > 0. {
            let mut ui = Phone::<()>::new(metro::BLUE);
            let mut pulse = finder::Pulse::focused(if reduced {
                finder::FOCUS_MS
            } else {
                age as f32
            });
            pulse.y += top;
            ui.search_pulse(phone.x + phone.width / 2., pulse, bg);
            f.within(
                Rect {
                    height: query.prompt_height,
                    ..area
                },
                |f| {
                    f.replay_paint(&ui.commands);
                    f.styled_text(
                        rect(area.x, top + 92., area.width, 44.),
                        "How can I help?",
                        ink,
                        text_style(28., 300, 1),
                    );
                    f.styled_text(
                        rect(area.x, top + 144., area.width, 28.),
                        "Search your apps",
                        ink.opacity(0.75),
                        text_style(17., 400, 1),
                    );
                },
            );
            if !reduced {
                // libbhoo samples the idle halo at 15 Hz.
                f.wake_at(
                    now + if age < finder::FOCUS_MS as f64 {
                        1. / 30.
                    } else {
                        1. / 15.
                    },
                );
            }
        }

        f.paint_rect(field, 0., if focused { metro::BLUE } else { ink });
        f.paint_rect(field.inset(2.), 0., metro::WHITE);
        let has_text = !self.drawer_search.is_empty();
        let action_width = if chatting {
            48.
        } else if has_text {
            44.
        } else {
            0.
        };
        let hit = Rect {
            width: field.width - action_width,
            ..field
        };
        let mut lens = Phone::<()>::new(metro::BLUE);
        lens.finder_lens([field.x + 22., field.y + 20.], 6., metro::BLACK);
        f.replay_paint(&lens.commands);
        let left = 40.;
        let edit = rect(hit.x + left, hit.y, hit.width - left - 6., hit.height);
        let hint = if chatting {
            "Message Cortana"
        } else {
            "Search apps"
        };
        let response = f.target(ID_DRAWER_SEARCH, hit, hint, true, Role::TextField);
        let style = text_style(18., 400, 0);
        let prefix: String = self.drawer_search.chars().take(self.ime_cursor).collect();
        let width = f.text_width(&prefix, style);
        let shift = (width - edit.width + 3.).max(0.);
        if response.clicked
            && let Some(pt) = pointer
        {
            self.ime_cursor = cursor_index_for_x(
                f,
                &self.drawer_search,
                style,
                (pt[0] - edit.x + shift).max(0.),
            );
        }
        let (lit, wake) = keyboard::search_focus_caret(age);
        f.within(edit, |f| {
            let text = if has_text { &self.drawer_search } else { hint };
            let line = Rect {
                x: edit.x - shift,
                width: f.text_width(text, style).max(edit.width) + 2.,
                ..edit
            };
            f.styled_text(
                line,
                text,
                metro::BLACK.opacity(if has_text { 1. } else { 0.55 }),
                style,
            );
            if focused && (lit || reduced) {
                f.paint_rect(
                    rect(edit.x + width - shift, edit.y + 9., 2., 26.),
                    0.,
                    metro::BLACK,
                );
            }
        });
        if focused && !reduced {
            f.wake_at(now + wake * scale / 1000.);
        }
        if chatting {
            let send = rect(hit.x + hit.width, field.y, action_width, 44.);
            let enabled = !empty && !search.chat.busy();
            f.paint_rect(
                send,
                0.,
                if enabled {
                    metro::BLUE
                } else {
                    Color(88, 88, 88, 255)
                },
            );
            paint_sys_icon(f, send.inset(13.), SysIcon::ChevronRight, metro::WHITE);
            if f.target(LAUNCHER_ID + 308, send, "Send", enabled, Role::Button)
                .clicked
            {
                self.send_chat();
                f.continuous(phone);
            }
            return None;
        }
        if has_text {
            let clear = rect(hit.x + hit.width, field.y, 44., 44.);
            paint_sys_icon(f, clear.inset(12.), SysIcon::Close, metro::BLACK);
            if f.target(LAUNCHER_ID + 301, clear, "Clear search", true, Role::Button)
                .clicked
            {
                self.set_edit_text(ID_DRAWER_SEARCH, "");
                self.open_ime_for(ID_DRAWER_SEARCH);
                f.request_focus(ID_DRAWER_SEARCH);
                return None;
            }
        }
        (!empty && query.results).then_some(area)
    }
}
