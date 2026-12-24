use crate::{
    DrawCommand, Input, Key, KeyInput, MotionPreference, Rect, Ui,
    systems::liquid_glass::*,
};

fn viewport() -> Rect {
    Rect {
        x: 0.0,
        y: 0.0,
        width: 480.0,
        height: 640.0,
    }
}

fn run_frame(ui: &mut Ui, input: Input, build: impl FnOnce(&mut crate::Frame<'_>)) -> Vec<DrawCommand> {
    ui.frame(input, viewport(), 8.0, build).to_vec()
}

fn click_at(ui: &mut Ui, pos: [f32; 2], time: f64, mut build: impl FnMut(&mut crate::Frame<'_>)) {
    ui.frame(
        Input {
            pointer: Some(pos),
            pressed: true,
            time,
            ..Input::default()
        },
        viewport(),
        8.0,
        &mut build,
    );
    ui.frame(
        Input {
            pointer: Some(pos),
            released: true,
            time: time + 0.05,
            ..Input::default()
        },
        viewport(),
        8.0,
        &mut build,
    );
}

#[test]
fn button_action_tabs_badge_card_and_group_render_and_interact() {
    let mut ui = Ui::default();
    let mut clicked = false;
    let mut selected_tab = 0usize;
    let mut action_state = GlassActionState::Idle;
    let mut group_clicked = None;

    let tabs = [
        GlassTabOption::new("Overview"),
        GlassTabOption::new("Optics"),
        GlassTabOption::new("Motion"),
    ];
    let group_items = [
        GlassButtonGroupItem::Action {
            id: 50,
            label: "Bold",
            enabled: true,
            selected: false,
        },
        GlassButtonGroupItem::Separator,
        GlassButtonGroupItem::Text("14px"),
        GlassButtonGroupItem::Separator,
        GlassButtonGroupItem::Action {
            id: 51,
            label: "Italic",
            enabled: true,
            selected: true,
        },
    ];

    let mut btn_bounds = Rect::default();
    let mut tab_bounds = Rect::default();
    let mut group_bounds = Rect::default();
    let cmds = run_frame(&mut ui, Input { time: 0.0, ..Input::default() }, |f| {
        btn_bounds = f.glass_button(1, "Press").bounds;
        let _ = f.glass_action_button(2, action_state, GlassActionButtonOptions::default());
        tab_bounds = f
            .glass_tabs(3, &tabs, &mut selected_tab, GlassTabsOptions::default())
            .bounds;
        let _ = f.glass_badge(4, "Liquid", GlassBadgeOptions::default());
        let _ = f.glass_card(GlassCardOptions::default(), |inner, r| {
            let _ = inner.glass_button_at(5, r.inset(12.0), "Inside card", GlassButtonOptions::default());
        });
        let (gb, _) = f.glass_button_group(6, &group_items, GlassButtonGroupOptions::default());
        group_bounds = gb;
    });
    assert!(!cmds.is_empty());

    // Click GlassButton.
    click_at(
        &mut ui,
        [btn_bounds.x + 12.0, btn_bounds.y + 12.0],
        0.1,
        |f| {
            if f.glass_button(1, "Press").clicked {
                clicked = true;
            }
        },
    );
    assert!(clicked);

    // Click second tab in GlassTabs.
    click_at(
        &mut ui,
        [tab_bounds.x + tab_bounds.width * 0.5, tab_bounds.y + 16.0],
        0.2,
        |f| {
            let _ = f.glass_tabs_at(3, tab_bounds, &tabs, &mut selected_tab, GlassTabsOptions::default());
        },
    );
    assert_eq!(selected_tab, 1);

    // Click GlassActionButton and transition Idle -> Pending -> Done.
    let mut act_bounds = Rect::default();
    run_frame(&mut ui, Input { time: 0.3, ..Input::default() }, |f| {
        act_bounds = f
            .glass_action_button(2, action_state, GlassActionButtonOptions::default())
            .bounds;
    });
    click_at(
        &mut ui,
        [act_bounds.x + 20.0, act_bounds.y + 16.0],
        0.35,
        |f| {
            if f.glass_action_button_at(2, act_bounds, action_state, GlassActionButtonOptions::default())
                .clicked
            {
                action_state = GlassActionState::Pending;
            }
        },
    );
    assert_eq!(action_state, GlassActionState::Pending);
    action_state = GlassActionState::Done;
    let done_cmds = run_frame(&mut ui, Input { time: 0.6, ..Input::default() }, |f| {
        let _ = f.glass_action_button(2, action_state, GlassActionButtonOptions::default());
    });
    assert!(done_cmds.iter().any(|c| matches!(c, DrawCommand::Text { text, .. } if text.contains("Deployed"))));

    // Click first action in GlassButtonGroup.
    click_at(
        &mut ui,
        [group_bounds.x + 16.0, group_bounds.y + 16.0],
        0.7,
        |f| {
            let (_, c) = f.glass_button_group_at(6, group_bounds, &group_items, GlassButtonGroupOptions::default());
            if c.is_some() {
                group_clicked = c;
            }
        },
    );
    assert_eq!(group_clicked, Some(0));
}

#[test]
fn slide_to_confirm_commits_at_end_and_springs_back_early() {
    let mut ui = Ui::default();
    let mut slide = GlassSlideToConfirmState::default();
    let rect = Rect {
        x: 20.0,
        y: 20.0,
        width: 300.0,
        height: 54.0,
    };

    // Press at left, drag halfway, release -> returns to Idle.
    run_frame(
        &mut ui,
        Input {
            pointer: Some([40.0, 45.0]),
            pressed: true,
            time: 0.0,
            ..Input::default()
        },
        |f| {
            let _ = f.glass_slide_to_confirm_at(10, rect, &mut slide, GlassSlideToConfirmOptions::default());
        },
    );
    assert_eq!(slide.state, GlassSlideState::Dragging);
    run_frame(
        &mut ui,
        Input {
            pointer: Some([120.0, 45.0]),
            released: true,
            time: 0.1,
            ..Input::default()
        },
        |f| {
            let (_, confirmed) = f.glass_slide_to_confirm_at(10, rect, &mut slide, GlassSlideToConfirmOptions::default());
            assert!(!confirmed);
        },
    );
    assert_eq!(slide.state, GlassSlideState::Idle);

    // Drag to end -> commits to Pending.
    run_frame(
        &mut ui,
        Input {
            pointer: Some([40.0, 45.0]),
            pressed: true,
            time: 0.2,
            ..Input::default()
        },
        |f| {
            let _ = f.glass_slide_to_confirm_at(10, rect, &mut slide, GlassSlideToConfirmOptions::default());
        },
    );
    run_frame(
        &mut ui,
        Input {
            pointer: Some([310.0, 45.0]),
            time: 0.3,
            ..Input::default()
        },
        |f| {
            let _ = f.glass_slide_to_confirm_at(10, rect, &mut slide, GlassSlideToConfirmOptions::default());
        },
    );
    let mut confirmed = false;
    run_frame(
        &mut ui,
        Input {
            pointer: Some([310.0, 45.0]),
            released: true,
            time: 0.35,
            ..Input::default()
        },
        |f| {
            let (_, c) = f.glass_slide_to_confirm_at(10, rect, &mut slide, GlassSlideToConfirmOptions::default());
            confirmed = c;
        },
    );
    assert!(confirmed);
    assert_eq!(slide.state, GlassSlideState::Pending);
}

#[test]
fn popups_dropdown_popover_menu_select_and_dialog_work() {
    let mut ui = Ui::default();
    let mut dd_state = GlassPopupState::opened();
    let mut pop_state = GlassPopupState::opened();
    let mut menu_state = GlassPopupState::opened();
    let mut sel_state = GlassPopupState::opened();
    let mut selected = None;
    let mut dlg_state = GlassDialogState { open: true };

    let dd_items = [
        GlassDropdownItem::Action {
            id: 101,
            label: "Duplicate",
            destructive: false,
            disabled: false,
        },
        GlassDropdownItem::Separator,
        GlassDropdownItem::Action {
            id: 102,
            label: "Delete",
            destructive: true,
            disabled: false,
        },
    ];
    let menu_entries = [
        GlassMenuEntry::Label("View"),
        GlassMenuEntry::Checkbox {
            id: 201,
            label: "Grid",
            checked: true,
            disabled: false,
        },
        GlassMenuEntry::Radio {
            id: 202,
            label: "Dark",
            selected: true,
            disabled: false,
        },
        GlassMenuEntry::Separator,
        GlassMenuEntry::Item {
            id: 203,
            label: "Reload",
            shortcut: Some("Ctrl+R"),
            disabled: false,
        },
        GlassMenuEntry::SubTrigger {
            id: 204,
            label: "More",
            disabled: false,
        },
    ];
    let sel_opts = [
        GlassSelectOption::new(301, "Alpha"),
        GlassSelectOption::new(302, "Beta"),
    ];

    let cmds = run_frame(&mut ui, Input { time: 1.0, ..Input::default() }, |f| {
        let _ = f.glass_dropdown_menu(100, "Actions", &dd_items, &mut dd_state, GlassDropdownMenuOptions::default());
        let _ = f.glass_popover(110, "Info", &mut pop_state, GlassPopoverOptions { title: "Title", description: "Desc", ..Default::default() }, |_, _| {});
        let _ = f.glass_menu(120, "Menu", &menu_entries, &mut menu_state, GlassMenuOptions::default());
        let _ = f.glass_select(130, &sel_opts, &mut selected, &mut sel_state, GlassSelectOptions::default());
        assert!(f.glass_dialog(140, viewport(), &mut dlg_state, GlassDialogOptions { title: "Confirm", ..Default::default() }, |_, _| {}));
    });
    assert!(!cmds.is_empty());

    // Escape closes standard dialog.
    run_frame(
        &mut ui,
        Input {
            key: Some(KeyInput {
                key: Key::Escape,
                pressed: true,
                repeat: false,
                shift: false,
            }),
            time: 1.2,
            ..Input::default()
        },
        |f| {
            let _ = f.glass_dialog(140, viewport(), &mut dlg_state, GlassDialogOptions::default(), |_, _| {});
        },
    );
    assert!(!dlg_state.open);

    // Alert dialog blocks Escape dismissal.
    let mut alert_state = GlassDialogState { open: true };
    run_frame(
        &mut ui,
        Input {
            key: Some(KeyInput {
                key: Key::Escape,
                pressed: true,
                repeat: false,
                shift: false,
            }),
            time: 1.3,
            ..Input::default()
        },
        |f| {
            let _ = f.glass_dialog(
                141,
                viewport(),
                &mut alert_state,
                GlassDialogOptions {
                    kind: GlassDialogKind::Alert,
                    ..Default::default()
                },
                |_, _| {},
            );
        },
    );
    assert!(alert_state.open);
}

#[test]
fn accordion_toaster_date_reel_and_sweep_page_work() {
    let mut ui = Ui::default();
    let mut acc = GlassAccordionState::single(Some(0));
    let items = [
        GlassAccordionItem {
            id: 400,
            title: "First",
            content: "Details one",
            content_height: 50.0,
        },
        GlassAccordionItem {
            id: 401,
            title: "Second",
            content: "Details two",
            content_height: 50.0,
        },
    ];
    acc.open_next(items.len());
    assert!(acc.is_open(1) && !acc.is_open(0));
    acc.open_previous(items.len());
    assert!(acc.is_open(0));

    let mut toaster = GlassToasterState::default();
    toaster.push("Saved", Some("All changes synced".into()), GlassToastKind::Success, Some("Undo".into()), 0.0, Some(5.0));
    toaster.push("Notice", None, GlassToastKind::Info, None, 0.05, Some(5.0));

    let mut reel = GlassDateReelState::default();
    let mut sweep = SweepPageState::default();
    sweep.trigger(SweepFrom::Right, SweepPalette::SUNSET, 0.0);

    run_frame(&mut ui, Input { time: 0.1, ..Input::default() }, |f| {
        f.glass_accordion(&items, &mut acc, GlassAccordionOptions::default());
        let res = f.glass_toaster(viewport(), &mut toaster, GlassTempo::Default);
        assert!(res.page_lean > 0.0);
        let _ = f.glass_date_reel(410, &mut reel, GlassDateReelOptions { mode: GlassDateReelMode::DateTime, ..Default::default() });
        let phase = f.glass_sweep_page(viewport(), &mut sweep, GlassTempo::Default, |_, _| {}, |_, _| {});
        assert_eq!(phase, SweepPhase::Sweeping);
    });

    // Sweep completes after full Distortion Wave duration (3.93s).
    run_frame(&mut ui, Input { time: 5.0, ..Input::default() }, |f| {
        let phase = f.glass_sweep_page(viewport(), &mut sweep, GlassTempo::Default, |_, _| {}, |_, _| {});
        assert_eq!(phase, SweepPhase::Complete);
    });
}

#[test]
fn slider_switch_checkbox_search_and_input_work_and_respect_reduced_motion() {
    let mut ui = Ui::default();
    ui.motion_preference = MotionPreference::Reduced;
    let mut slider_val = 25.0f32;
    let mut sw = false;
    let mut cb = false;
    let mut search = GlassSearchState::default();
    let mut input = GlassInputState::default();
    input.value = "hello".into();
    input.set_error("Invalid email");

    let layers = [
        GlassSearchLayer { id: 510, label: "Docs", badge: "D" },
        GlassSearchLayer { id: 511, label: "Code", badge: "C" },
    ];
    let search_items = [
        GlassSearchItem { id: 520, title: "GlassButton", subtitle: "Press", layer_index: 0 },
        GlassSearchItem { id: 521, title: "GlassInput", subtitle: "Type", layer_index: 1 },
    ];

    let mut sw_rect = Rect::default();
    let mut cb_rect = Rect::default();
    run_frame(&mut ui, Input { time: 0.0, ..Input::default() }, |f| {
        let _ = f.glass_range_slider(500, "Volume", &mut slider_val, GlassRangeSliderOptions::default());
        sw_rect = f.glass_switch(501, "Glass mode", &mut sw, GlassSwitchOptions::default()).bounds;
        cb_rect = f.glass_checkbox(502, "Accept", &mut cb, GlassCheckboxOptions::default()).bounds;
        let _ = f.glass_search(503, &mut search, &layers, &search_items, GlassSearchOptions::default());
        let _ = f.glass_input(504, &mut input, GlassInputOptions::default());
    });
    assert!(!ui.motion.is_animating(), "reduced motion must settle immediately");

    // Toggle switch and checkbox.
    click_at(&mut ui, [sw_rect.x + 12.0, sw_rect.y + 12.0], 0.1, |f| {
        let _ = f.glass_switch_at(501, sw_rect, "Glass mode", &mut sw, GlassSwitchOptions::default());
    });
    assert!(sw);

    click_at(&mut ui, [cb_rect.x + 12.0, cb_rect.y + 12.0], 0.2, |f| {
        let _ = f.glass_checkbox_at(502, cb_rect, "Accept", &mut cb, GlassCheckboxOptions::default());
    });
    assert!(cb);

    // Search with query expands into matching results.
    search.query = "Button".into();
    let cmds = run_frame(&mut ui, Input { time: 0.3, ..Input::default() }, |f| {
        let _ = f.glass_search(503, &mut search, &layers, &search_items, GlassSearchOptions::default());
    });
    assert!(cmds.iter().any(|c| matches!(c, DrawCommand::Text { text, .. } if text.as_ref() == "GlassButton")));
}

#[test]
fn circle_checkbox_keeps_round_glass_after_click() {
    let mut ui = Ui::default();
    let mut checked = false;
    let bounds = Rect { x: 20.0, y: 20.0, width: 140.0, height: 34.0 };
    let options = GlassCheckboxOptions { circle: true, ..Default::default() };
    let mut draw = |f: &mut crate::Frame<'_>| {
        f.glass_checkbox_at(171, bounds, "Circle", &mut checked, options);
    };
    let idle = run_frame(&mut ui, Input::default(), &mut draw);
    click_at(&mut ui, [31.0, 37.0], 0.1, &mut draw);
    let selected = run_frame(&mut ui, Input { time: 1.0, ..Default::default() }, draw);
    assert!(checked);
    for commands in [idle, selected] {
        assert!(commands.iter().any(|cmd| matches!(cmd, DrawCommand::GlassLens(lens)
            if lens.bounds.width == lens.bounds.height && lens.corners == [lens.bounds.width * 0.5; 4])));
    }
}
