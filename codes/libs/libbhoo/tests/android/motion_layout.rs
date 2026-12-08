mod fixture {
    include!("../../../../apps/bhoo-web/android-motion/android_motion_layout.rs");

    pub fn first_transition() -> MotionTransition {
        MOTION_TRANSITIONS[0]
    }

    pub fn transition(name: &str) -> MotionTransition {
        *MOTION_TRANSITIONS.iter().find(|edge| edge.id == name).unwrap()
    }

    pub fn transitions() -> &'static [MotionTransition] { MOTION_TRANSITIONS }
}

mod pattern_fixture {
    include!("fixtures/motion_pattern.rs");
}
mod position_pattern_fixture {
    include!("fixtures/motion_position_pattern.rs");
}
mod nested_fixture {
    include!("fixtures/motion_nested.rs");
}
mod nested_view_fixture {
    include!("fixtures/motion_nested_view.rs");
}
mod nested_collision_fixture {
    include!("fixtures/motion_nested_collision.rs");
}
mod stateful_trigger_fixture {
    include!("fixtures/motion_stateful_trigger.rs");
}
mod view_trigger_fixture {
    include!("fixtures/motion_view_trigger.rs");
}

use bhoo::{DrawCommand, Input, MotionPreference, Rect, Ui, android_xml::LayoutState};

// Tests of temporary timeline mechanics can opt out of the fixture's
// authored child easing; its behavior is covered separately below.
fn clear_fixture_start_easing(state: &mut LayoutState) {
    let name = state.motion_current_state("motion").unwrap();
    let mut set = state.clone_motion_constraint_set("motion", name).unwrap();
    assert!(set.set_motion_easing("moving", None));
    assert!(state.update_motion_constraint_set("motion", name, set));
}

#[test]
fn nested_motionlayout_owns_swipe_inside_parent_motionlayout() {
    check_nested_motionlayout_swipe_arbitration(false);
}

#[test]
fn wrapped_motionlayout_owns_swipe_inside_parent_motionlayout() {
    check_nested_motionlayout_swipe_arbitration(true);
}

fn check_nested_motionlayout_swipe_arbitration(wrapped: bool) {
    use bhoo::android_xml::{MotionEasing, Size};
    let mut child = fixture::LAYOUT.clone();
    child.width = Size::Dp(200.0);
    child.height = Size::Dp(150.0);
    let mut parent_edge = fixture::first_transition();
    let make_parent = |root: &bhoo::android_xml::Node| {
        let mut parent = root.clone();
        parent.id = "parent_motion";
        let mut nested = child.clone();
        nested.relative_rules = &[];
        let nested = if wrapped {
            let mut wrapper = nested.clone();
            wrapper.kind = bhoo::android_xml::Kind::Frame;
            wrapper.id = "wrapper";
            wrapper.children = Box::leak(vec![nested].into_boxed_slice());
            wrapper
        } else { nested };
        parent.children = Box::leak(vec![nested].into_boxed_slice());
        Box::leak(Box::new(parent)) as &'static bhoo::android_xml::Node
    };
    parent_edge.start = make_parent(parent_edge.start);
    parent_edge.scene.end = make_parent(parent_edge.scene.end);
    parent_edge.scene.easing = MotionEasing::Linear;
    parent_edge.scene.stagger = 0.0;
    parent_edge.scene.quantizers = &[];
    parent_edge.scene.property_tracks = &[];
    parent_edge.scene.key_triggers = &[];
    parent_edge.scene.position_tracks = &[];
    parent_edge.scene.relative_targets = &[];
    parent_edge.scene.pivot_targets = &[];
    parent_edge.scene.path_rotations = &[];
    let mut state = LayoutState::default();
    state.install_motion_transitions("parent_motion", Box::leak(Box::new([parent_edge])));
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("parent_motion", false);
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_view_transition_enabled("motion", "pattern_resize", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, x, pressed) in [(1.0, 40.0, true), (1.1, 120.0, false)] {
        ui.frame(Input { pointer: Some([x, 100.0]), pointer_kind: bhoo::PointerKind::Touch, pressed, time, ..Input::default() },
            bounds, 0.0, |frame| { parent_edge.start.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.motion_progress("parent_motion"), 0.0);
    assert!(state.motion_progress("motion") > 0.1, "child progress {}", state.motion_progress("motion"));
    ui.frame(Input { time: 1.2, cancelled: true, ..Input::default() }, bounds, 0.0,
        |frame| { parent_edge.start.render(frame, bounds, &mut state); });
    state.set_motion_progress("parent_motion", 0.0);
    state.set_motion_progress("motion", 0.0);
    for (time, x, pressed) in [(2.0, 230.0, true), (2.1, 310.0, false)] {
        ui.frame(Input { pointer: Some([x, 100.0]), pointer_kind: bhoo::PointerKind::Touch, pressed, time, ..Input::default() },
            bounds, 0.0, |frame| { parent_edge.start.render(frame, bounds, &mut state); });
    }
    assert!(state.motion_progress("parent_motion") > 0.1);
    assert_eq!(state.motion_progress("motion"), 0.0);
    ui.frame(Input { time: 2.2, cancelled: true, ..Input::default() }, bounds, 0.0,
        |frame| { parent_edge.start.render(frame, bounds, &mut state); });
    state.set_motion_progress("parent_motion", 0.0);
    assert!(state.set_motion_interaction_enabled("motion", false));
    for (time, x, pressed) in [(3.0, 40.0, true), (3.1, 120.0, false)] {
        ui.frame(Input { pointer: Some([x, 100.0]), pointer_kind: bhoo::PointerKind::Touch, pressed, time, ..Input::default() },
            bounds, 0.0, |frame| { parent_edge.start.render(frame, bounds, &mut state); });
    }
    assert!(state.motion_progress("parent_motion") > 0.1);
    assert_eq!(state.motion_progress("motion"), 0.0);
    ui.frame(Input { time: 3.2, cancelled: true, ..Input::default() }, bounds, 0.0,
        |frame| { parent_edge.start.render(frame, bounds, &mut state); });
    state.set_motion_progress("parent_motion", 0.0);
    assert!(state.set_motion_interaction_enabled("motion", true));
    let mut child_edge = fixture::first_transition();
    child_edge.scene.swipe.as_mut().unwrap().region = Some("marker");
    state.install_motion_transitions("motion", Box::leak(Box::new([child_edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    for (time, x, pressed) in [(4.0, 40.0, true), (4.1, 120.0, false)] {
        ui.frame(Input { pointer: Some([x, 100.0]), pointer_kind: bhoo::PointerKind::Touch, pressed, time, ..Input::default() },
            bounds, 0.0, |frame| { parent_edge.start.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.motion_progress("parent_motion"), 0.0, "child still consumes touches outside its swipe region");
    assert_eq!(state.motion_progress("motion"), 0.0);
    ui.frame(Input { time: 4.2, cancelled: true, ..Input::default() }, bounds, 0.0,
        |frame| { parent_edge.start.render(frame, bounds, &mut state); });
    let mut no_swipe = fixture::first_transition();
    no_swipe.id = "without_swipe";
    no_swipe.scene.swipe = None;
    let mut alternate = fixture::first_transition();
    alternate.id = "with_swipe";
    state.install_motion_transitions("motion", Box::leak(Box::new([no_swipe, alternate])));
    state.set_motion_auto_transition_enabled("motion", false);
    for (time, x, pressed) in [(5.0, 40.0, true), (5.1, 120.0, false)] {
        ui.frame(Input { pointer: Some([x, 100.0]), pointer_kind: bhoo::PointerKind::Touch, pressed, time, ..Input::default() },
            bounds, 0.0, |frame| { parent_edge.start.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.motion_progress("parent_motion"), 0.0);
    assert!(state.motion_progress("motion") > 0.1, "alternate swipe progress {}", state.motion_progress("motion"));
    ui.frame(Input { time: 5.2, cancelled: true, ..Input::default() }, bounds, 0.0,
        |frame| { parent_edge.start.render(frame, bounds, &mut state); });
    state.install_motion_transitions("motion", Box::leak(Box::new([fixture::first_transition()])));
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.set_motion_intercept_touch_return_swipe("motion", 0, true));
    for (time, x, pressed) in [(6.0, 40.0, true), (6.1, 120.0, false)] {
        ui.frame(Input { pointer: Some([x, 100.0]), pointer_kind: bhoo::PointerKind::Touch, pressed, time, ..Input::default() },
            bounds, 0.0, |frame| { parent_edge.start.render(frame, bounds, &mut state); });
    }
    assert!(state.motion_progress("parent_motion") > 0.1);
    assert_eq!(state.motion_progress("motion"), 0.0);
}

#[test]
fn nested_motionlayout_intercept_flag_declines_touch_in_ordinary_container() {
    let mut state = LayoutState::default();
    nested_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_view_transition_enabled("motion", "pattern_resize", false);
    assert!(state.set_motion_intercept_touch_return_swipe("motion", 0, true));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, x, pressed, released) in [(1.0, 40.0, true, false), (1.1, 172.0, false, false), (1.2, 172.0, false, true)] {
        ui.frame(Input { pointer: Some([x, 100.0]), pointer_kind: bhoo::PointerKind::Touch, pressed, released, time, ..Input::default() },
            bounds, 0.0, |frame| { nested_fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.motion_progress("motion"), 0.0);
    assert!(state.set_motion_intercept_touch_return_swipe("motion", 0, false));
    for (time, x, pressed) in [(2.0, 40.0, true), (2.1, 172.0, false)] {
        ui.frame(Input { pointer: Some([x, 100.0]), pointer_kind: bhoo::PointerKind::Touch, pressed, time, ..Input::default() },
            bounds, 0.0, |frame| { nested_fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert!((state.motion_progress("motion") - 0.6).abs() < 0.001);
}

#[test]
fn imported_nested_motionlayout_swipe_respects_rotated_ancestor() {
    use bhoo::android_xml::{RelativeRule, RULE_VIEW_TRANSFORM};
    let mut outer = nested_fixture::LAYOUT.clone();
    outer.id = "outer";
    outer.relative_rules = &[RelativeRule { kind: RULE_VIEW_TRANSFORM, anchor: "0,0,1,1,30,center,center" }];
    let outer = Box::leak(Box::new(outer));
    let mut state = LayoutState::default();
    nested_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "nested_scroll"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    // The local point (280,165) rotated 30 degrees around (174,110).
    ui.frame(Input { pointer: Some([238.2987, 210.6314]), scroll: [0.0, 55.0], time: 1.0, ..Input::default() }, bounds, 0.0,
        |frame| { outer.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion") - 0.25).abs() < 0.001, "wheel progress {}", state.motion_progress("motion"));
    state = LayoutState::default();
    nested_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_view_transition_enabled("motion", "pattern_resize", false);
    ui = Ui::default();
    // Local points (40,100) and (172,100), rotated around (174,110).
    for (time, point, pressed) in [(2.0, [62.9526, 34.3397], true), (2.1, [177.2679, 100.3397], false)] {
        ui.frame(Input { pointer: Some(point), pointer_kind: bhoo::PointerKind::Touch, pressed, time, ..Input::default() },
            bounds, 0.0, |frame| { outer.render(frame, bounds, &mut state); });
    }
    assert!((state.motion_progress("motion") - 0.6).abs() < 0.001, "drag progress {}", state.motion_progress("motion"));
}

#[test]
fn imported_nested_motionlayout_swipe_respects_scaled_ancestor() {
    let mut outer = nested_fixture::LAYOUT.clone();
    outer.id = "outer";
    let outer = Box::leak(Box::new(outer));
    let mut state = LayoutState::default();
    nested_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "nested_scroll"));
    state.view_scale.insert("outer".to_owned(), [0.5, 0.5]);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { pointer: Some([237.0, 145.0]), scroll: [0.0, 55.0], time: 1.0, ..Input::default() }, bounds, 0.0,
        |frame| { outer.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion") - 0.25).abs() < 0.001, "wheel progress {}", state.motion_progress("motion"));
    assert!(state.select_motion_transition("motion", "expand"));
    state.set_motion_progress("motion", 0.0);
    for (time, x, pressed) in [(2.0, 107.0, true), (2.1, 173.0, false)] {
        ui.frame(Input { pointer: Some([x, 105.0]), pointer_kind: bhoo::PointerKind::Touch, pressed, time, ..Input::default() },
            bounds, 0.0, |frame| { outer.render(frame, bounds, &mut state); });
    }
    assert!((state.motion_progress("motion") - 0.6).abs() < 0.001, "drag progress {}", state.motion_progress("motion"));
}

#[test]
fn imported_nested_motionlayout_swipe_respects_translated_ancestor() {
    let mut outer = nested_fixture::LAYOUT.clone();
    outer.id = "outer";
    let outer = Box::leak(Box::new(outer));
    let mut state = LayoutState::default();
    nested_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "nested_scroll"));
    state.view_translation.insert("outer".to_owned(), [-60.0, 0.0]);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { pointer: Some([220.0, 180.0]), scroll: [0.0, 55.0], time: 1.0, ..Input::default() }, bounds, 0.0,
        |frame| { outer.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion") - 0.25).abs() < 0.001, "progress {}", state.motion_progress("motion"));
    assert!(state.select_motion_transition("motion", "expand"));
    state.set_motion_progress("motion", 0.0);
    for (time, x, pressed) in [(2.0, 40.0, true), (2.1, 172.0, false)] {
        ui.frame(Input { pointer: Some([x, 100.0]), pointer_kind: bhoo::PointerKind::Touch, pressed, time, ..Input::default() },
            bounds, 0.0, |frame| { outer.render(frame, bounds, &mut state); });
    }
    assert!((state.motion_progress("motion") - 0.6).abs() < 0.001, "drag progress {}", state.motion_progress("motion"));
}

#[test]
fn imported_nested_motionlayout_scroll_handoff() {
    let mut state = LayoutState::default();
    nested_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "nested_scroll"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut render = |time, y, pressed, released| {
        ui.frame(Input { pointer: Some([300.0,y]), pointer_kind: bhoo::PointerKind::Touch, time, pressed, released,
            ..Input::default() }, bounds, 0.0, |frame| { nested_fixture::LAYOUT.render(frame, bounds, &mut state); });
        (state.motion_progress("motion"), state.offsets.get("nested").copied().unwrap_or(0.0))
    };
    assert_eq!(render(1.0, 180.0, true, false), (0.0, 0.0));
    assert_eq!(render(1.1, 155.0, false, false), (0.0, 17.0));
    let (progress, offset) = render(1.3, 235.0, false, false);
    assert!((progress - 63.0 / 220.0).abs() < 0.001 && offset == 0.0, "handoff {progress} {offset}");
    let (progress, offset) = render(1.5, 155.0, false, false);
    assert_eq!(progress, 0.0);
    assert!((offset - 17.0).abs() < 0.001, "return {offset}");
    render(1.7, 235.0, false, false);
    render(1.85, 235.0, false, true);
    assert_eq!(render(4.0, 235.0, false, false).0, 1.0);
    drop(render);
    state.set_motion_progress("motion", 0.0);
    state.offsets.insert("nested".to_owned(), 0.0);
    ui.frame(Input { pointer: Some([300.0, 180.0]), scroll: [0.0, 55.0], time: 4.5, ..Input::default() }, bounds, 0.0,
        |frame| { nested_fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion") - 0.25).abs() < 0.001);
}

#[test]
fn imported_nested_motionlayout_swipe_claims_and_settles() {
    let mut state = LayoutState::default();
    nested_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time, x, pressed, released| {
        ui.frame(Input { time, pointer: Some([x, 100.0]), pressed, released, ..Input::default() }, bounds, 0.0,
            |frame| { nested_fixture::LAYOUT.render(frame, bounds, state); });
        state.motion_progress("motion")
    };
    assert_eq!(render(&mut ui, &mut state, 1.0, 40.0, true, false), 0.0);
    assert_eq!(render(&mut ui, &mut state, 1.1, 45.0, false, false), 0.0);
    assert!((render(&mut ui, &mut state, 1.2, 172.0, false, false) - 0.6).abs() < 0.001);
    render(&mut ui, &mut state, 1.4, 172.0, false, true);
    assert!((render(&mut ui, &mut state, 2.7, 172.0, false, false) - 1.0).abs() < 0.001);
}

#[test]
fn imported_nested_motionlayout_on_click_starts_transition() {
    let mut state = LayoutState::default();
    nested_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0,
        |frame| { nested_fixture::LAYOUT.render(frame, bounds, &mut state); });
    let button = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
    let pointer = Some([button.x + button.width * 0.5, button.y + button.height * 0.5]);
    for (time, pressed, released) in [(1.1, true, false), (1.2, false, true)] {
        ui.frame(Input { time, pointer, pressed, released, ..Input::default() }, bounds, 0.0,
            |frame| { nested_fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.motion_target_progress("motion"), Some(1.0));
    assert!(ui.next_wakeup().is_some());
    ui.frame(Input { time: 1.2, ..Input::default() }, bounds, 0.0,
        |frame| { nested_fixture::LAYOUT.render(frame, bounds, &mut state); });
    ui.frame(Input { time: 1.55, ..Input::default() }, bounds, 0.0,
        |frame| { nested_fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion") - 0.5).abs() < 0.001);
}

#[test]
fn imported_nested_motionlayout_runs_automatic_transition() {
    let mut state = LayoutState::default();
    nested_fixture::install_motion_scenes(&mut state);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0,
        |frame| { nested_fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!(ui.next_wakeup().is_some());
    ui.frame(Input { time: 1.35, ..Input::default() }, bounds, 0.0,
        |frame| { nested_fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion") - 0.5).abs() < 0.001);
    ui.frame(Input { time: 1.7, ..Input::default() }, bounds, 0.0,
        |frame| { nested_fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion") - 1.0).abs() < 0.001);
    let mut reduced_state = LayoutState::default();
    nested_fixture::install_motion_scenes(&mut reduced_state);
    let mut reduced_ui = Ui::default();
    reduced_ui.motion_preference = MotionPreference::Reduced;
    reduced_ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0,
        |frame| { nested_fixture::LAYOUT.render(frame, bounds, &mut reduced_state); });
    assert!((reduced_state.motion_progress("motion") - 1.0).abs() < 0.001);
}

#[test]
fn imported_nested_motionlayout_animates_its_children() {
    let mut state = LayoutState::default();
    nested_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut widths = Vec::new();
    for progress in [0.0, 1.0] {
        state.set_motion_progress("motion", progress);
        ui.frame(Input::default(), bounds, 0.0, |frame| { nested_fixture::LAYOUT.render(frame, bounds, &mut state); });
        widths.push(ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width);
    }
    assert!(widths[1] > widths[0], "widths {widths:?}");
}

#[test]
fn root_independent_view_transition_reverses_when_pointer_leaves() {
    let mut state = LayoutState::default();
    nested_view_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition("motion", "root_nudge"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 300.0, height: 200.0 };
    for (time, point, expected) in [(1.0, [10.0, 10.0], 0.0), (1.4, [10.0, 10.0], 8.0),
        (1.5, [350.0, 210.0], 8.0), (1.7, [350.0, 210.0], 4.0), (1.9, [350.0, 210.0], 0.0)] {
        let commands = ui.frame(Input { time, pointer: Some(point), pointer_kind: bhoo::PointerKind::Touch, ..Input::default() }, bounds, 0.0,
            |frame| { nested_view_fixture::LAYOUT.render(frame, bounds, &mut state); });
        if expected > 0.0 {
            assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
                if (translate[1] - expected).abs() < 0.01)), "time {time}: {commands:?}");
        } else {
            assert!(!commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
                if translate[1].abs() > 0.01)), "time {time}: {commands:?}");
        }
    }
}

#[test]
fn offset_root_independent_view_transition_uses_host_coordinates_for_pointer_exit() {
    let mut state = LayoutState::default();
    nested_view_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition("motion", "root_nudge"));
    let mut ui = Ui::default();
    let viewport = Rect { x: 25.0, y: 15.0, width: 500.0, height: 350.0 };
    let bounds = Rect { x: 125.0, y: 55.0, width: 300.0, height: 200.0 };
    for (time, point, expected) in [(1.0, [135.0, 65.0], 0.0), (1.4, [140.0, 75.0], 8.0),
        (1.5, [80.0, 80.0], 8.0), (1.7, [80.0, 80.0], 4.0)] {
        let commands = ui.frame(Input { time, pointer: Some(point), pointer_kind: bhoo::PointerKind::Touch, ..Input::default() }, viewport, 0.0,
            |frame| { nested_view_fixture::LAYOUT.render(frame, bounds, &mut state); });
        if expected > 0.0 {
            assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
                if (translate[1] - expected).abs() < 0.01)), "time {time}: {commands:?}");
        }
    }
}

#[test]
fn scaled_offset_root_view_transition_uses_view_local_transform_for_hit_rect() {
    let mut state = LayoutState::default();
    nested_view_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.view_scale.insert("motion".into(), [0.5, 0.5]);
    assert!(state.run_motion_view_transition("motion", "root_nudge"));
    let mut ui = Ui::default();
    let viewport = Rect { x: 25.0, y: 15.0, width: 500.0, height: 350.0 };
    let bounds = Rect { x: 125.0, y: 55.0, width: 300.0, height: 200.0 };
    for (time, point, expected) in [(1.0, [250.0, 155.0], 0.0), (1.4, [255.0, 155.0], 8.0),
        (1.5, [160.0, 155.0], 8.0), (1.7, [160.0, 155.0], 4.0)] {
        let commands = ui.frame(Input { time, pointer: Some(point), pointer_kind: bhoo::PointerKind::Touch, ..Input::default() }, viewport, 0.0,
            |frame| { nested_view_fixture::LAYOUT.render(frame, bounds, &mut state); });
        if expected > 0.0 {
            assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
                if (translate[1] - expected).abs() < 0.01)), "time {time}: {commands:?}");
        }
    }
}

#[test]
fn root_view_transition_pointer_exit_uses_android_integer_hit_rect() {
    let mut state = LayoutState::default();
    nested_view_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.view_translation.insert("motion".into(), [0.6, 0.0]);
    assert!(state.run_motion_view_transition("motion", "root_nudge"));
    let mut ui = Ui::default();
    let viewport = Rect { x: 0.0, y: 0.0, width: 400.0, height: 300.0 };
    let bounds = Rect { x: 0.0, y: 0.0, width: 300.0, height: 200.0 };
    for (time, point, expected) in [(1.0, [100.0, 100.0], 0.0), (1.4, [110.0, 100.0], 8.0),
        (1.5, [300.4, 100.0], 8.0), (1.7, [300.4, 100.0], 4.0)] {
        let commands = ui.frame(Input { time, pointer: Some(point), pointer_kind: bhoo::PointerKind::Touch, ..Input::default() }, viewport, 0.0,
            |frame| { nested_view_fixture::LAYOUT.render(frame, bounds, &mut state); });
        if expected > 0.0 {
            assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
                if (translate[1] - expected).abs() < 0.01)), "time {time}: {commands:?}");
        }
    }
}

#[test]
fn rotated_offset_root_view_transition_uses_view_local_transform_for_hit_rect() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition};
    let transition = MotionViewTransition { id: "rotated", target: "motion", targets: &["motion"],
        if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
        easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
        all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[], custom_tracks: &[],
        keys: &[
            MotionPropertyTrack { target: "", property: MotionProperty::Rotation, linear: true, keys: &[(0.0, 90.0), (1.0, 90.0)] },
            MotionPropertyTrack { target: "", property: MotionProperty::TranslationY, linear: true, keys: &[(0.0, 0.0), (1.0, 20.0)] },
        ], path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
    let mut state = LayoutState::default();
    nested_view_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    assert!(state.run_motion_view_transition("motion", "rotated"));
    let mut ui = Ui::default();
    let viewport = Rect { x: 25.0, y: 15.0, width: 500.0, height: 350.0 };
    let bounds = Rect { x: 125.0, y: 55.0, width: 300.0, height: 200.0 };
    for (time, point, expected) in [(1.0, [270.0, 155.0], 0.0), (1.4, [275.0, 155.0], 8.0),
        (1.5, [140.0, 155.0], 8.0), (1.7, [140.0, 155.0], 4.0)] {
        let commands = ui.frame(Input { time, pointer: Some(point), pointer_kind: bhoo::PointerKind::Touch, ..Input::default() }, viewport, 0.0,
            |frame| { nested_view_fixture::LAYOUT.render(frame, bounds, &mut state); });
        if expected > 0.0 {
            assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
                if (translate[1] - expected).abs() < 0.01)), "time {time}: {commands:?}");
        }
    }
}

#[test]
fn nested_independent_view_transition_reverses_when_pointer_leaves() {
    let mut state = LayoutState::default();
    nested_view_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition("motion", "nudge"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 300.0, height: 200.0 };
    for (time, point, expected) in [(1.0, [10.0, 10.0], 0.0), (1.4, [10.0, 10.0], 16.0),
        (1.5, [250.0, 150.0], 16.0), (1.7, [250.0, 150.0], 8.0), (1.9, [250.0, 150.0], 0.0)] {
        let commands = ui.frame(Input { time, pointer: Some(point), pointer_kind: bhoo::PointerKind::Touch, ..Input::default() }, bounds, 0.0,
            |frame| { nested_view_fixture::LAYOUT.render(frame, bounds, &mut state); });
        if expected > 0.0 {
            assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
                if (translate[0] - expected).abs() < 0.01)), "time {time}: {commands:?}");
        } else {
            assert!(!commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
                if translate[0].abs() > 0.01)), "time {time}: {commands:?}");
        }
    }
}

#[test]
fn imported_key_trigger_animates_its_nested_view_transition_target() {
    let mut state = LayoutState::default();
    nested_view_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 300.0, height: 200.0 };
    for (time, progress, nudged) in [(1.0, 0.25, false), (1.1, 0.75, false), (1.2, 0.75, false), (1.7, 0.75, true)] {
        state.set_motion_progress("motion", progress);
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { nested_view_fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert_eq!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
            if (translate[0] - 20.0).abs() < 0.01)), nudged, "time {time}");
        assert_eq!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
            if (translate[1] - 10.0).abs() < 0.01)), nudged, "root at {time}");
    }
    let events = state.take_motion_trigger_events();
    assert!(events.iter().any(|event| event.positive && event.trigger.receiver == "nested_target"));
    assert!(events.iter().any(|event| event.positive && event.trigger.receiver == "motion"));
}

#[test]
fn root_view_transition_time_cycles_and_progress_cycle_precedence() {
    use bhoo::android_xml::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionPathArc, MotionProperty, MotionViewTransition, MotionWave};
    let timed = &[
        MotionCycleTrack { target: "", property: MotionProperty::TranslationX, wave: MotionWave::Sin, linear: false,
            keys: &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::DimensionDp(10.0), period: 1.0, offset: 0.0, phase: 0.0 }] },
        MotionCycleTrack { target: "", property: MotionProperty::Custom("Alpha"), wave: MotionWave::Sin, linear: false,
            keys: &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(0.25), period: 1.0, offset: 0.5, phase: 0.0 }] },
        MotionCycleTrack { target: "", property: MotionProperty::Custom("Progress"), wave: MotionWave::Sin, linear: false,
            keys: &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(0.25), period: 1.0, offset: 0.5, phase: 0.0 }] },
    ];
    let progress = &[MotionCycleTrack { target: "", property: MotionProperty::TranslationX, wave: MotionWave::Sin, linear: false,
        keys: &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::DimensionDp(0.0), period: 1.0, offset: 7.0, phase: 0.0 }] }];
    for override_time_cycle in [false, true] {
        let transition = MotionViewTransition { id: "root_time", target: "motion", targets: &["motion"],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 2.0, up_duration: None, touch: None, independent: true,
            all_states: false, disabled: false, position_tracks: &[], cycles: if override_time_cycle { progress } else { &[] }, time_cycles: timed,
            keys: &[], custom_tracks: &[], path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let mut state = LayoutState::default();
        fixture::install_motion_scenes(&mut state);
        state.set_motion_auto_transition_enabled("motion", false);
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
        assert!(state.run_motion_view_transition_on_children("motion", "root_time", &["motion"]));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let commands = ui.frame(Input { time: 1.25, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let expected = if override_time_cycle { 7.0 } else { 10.0 };
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
            if (translate[0] - expected).abs() < 0.01)), "override {override_time_cycle}: {commands:?}");
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushLayer { alpha, .. }
            if (*alpha - 0.75).abs() < 0.01)), "override {override_time_cycle}: {commands:?}");
        assert!((state.motion_progress("motion") - 0.75).abs() < 0.01, "override {override_time_cycle}: {}", state.motion_progress("motion"));
    }
}

#[test]
fn independent_view_transition_can_animate_the_motionlayout_root() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionPathArc, MotionPositionKey, MotionPositionMode, MotionPositionTrack, MotionProperty, MotionPropertyTrack, MotionViewTransition, MotionWave};
    let transition = MotionViewTransition { id: "root_nudge", target: "motion", targets: &["motion"],
        if_tag_set: None, if_tag_not_set: None, sets_tag: Some("root_done"), clears_tag: None, shared_value: None,
        easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
        all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[],
        keys: &[MotionPropertyTrack { target: "", property: MotionProperty::TranslationX, linear: true, keys: &[(0.0, 0.0), (0.5, 30.0), (1.0, 0.0)] }],
        custom_tracks: &[MotionCustomTrack { target: "", name: "Alpha", linear: true, start: None, end: None,
            keys: &[(0.0, MotionCustomValue::Float(1.0)), (0.5, MotionCustomValue::Float(0.5)), (1.0, MotionCustomValue::Float(1.0))] }],
        path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    assert!(state.run_motion_view_transition_on_children("motion", "root_nudge", &["motion"]));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, active) in [(1.0, false), (1.5, true), (2.0, false)] {
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert_eq!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
            if (translate[0] - 30.0).abs() < 0.01)), active, "time {time}");
        assert_eq!(commands.iter().any(|command| matches!(command, DrawCommand::PushLayer { alpha, .. }
            if (*alpha - 0.5).abs() < 0.01)), active, "time {time}");
    }
    assert!(state.motion_view_has_tag("motion", "motion", "root_done"));
    let root_bounds = Rect { x: 20.0, y: 10.0, width: 200.0, height: 100.0 };
    ui.frame(Input { time: 3.0, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, root_bounds, &mut state); });
    let before = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
    let mut position = transition;
    position.id = "root_waypoint";
    position.keys = &[];
    position.custom_tracks = &[];
    position.position_tracks = &[MotionPositionTrack { target: "", start_easing: None, linear: true,
        keys: &[MotionPositionKey { time: 0.5, mode: MotionPositionMode::Parent, arc: MotionPathArc::Unspecified,
            easing: None, x: Some(0.5), y: Some(0.5), width: None, height: None }] }];
    state.install_motion_view_transitions("motion", Box::leak(Box::new([position])));
    assert!(state.run_motion_view_transition_on_children("motion", "root_waypoint", &["motion"]));
    for (time, dx, dy) in [(3.1, 0.0, 0.0), (3.6, -20.0, -10.0), (4.1, 0.0, 0.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, root_bounds, &mut state); });
        let current = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
        assert!((current.x - before.x - dx).abs() < 0.01 && (current.y - before.y - dy).abs() < 0.01, "time {time}: {current:?} baseline {before:?}");
    }
    let shifted_viewport = Rect { x: 100.0, y: 80.0, ..bounds };
    let shifted_root = Rect { x: 120.0, y: 90.0, ..root_bounds };
    ui.frame(Input { time: 4.2, ..Input::default() }, shifted_viewport, 0.0,
        |frame| { fixture::LAYOUT.render(frame, shifted_root, &mut state); });
    let before = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
    assert!(state.run_motion_view_transition_on_children("motion", "root_waypoint", &["motion"]));
    for (time, dx, dy) in [(4.3, 0.0, 0.0), (4.8, -20.0, -10.0)] {
        ui.frame(Input { time, ..Input::default() }, shifted_viewport, 0.0,
            |frame| { fixture::LAYOUT.render(frame, shifted_root, &mut state); });
        let current = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
        assert!((current.x - before.x - dx).abs() < 0.01 && (current.y - before.y - dy).abs() < 0.01,
            "shifted viewport at {time}: {current:?} baseline {before:?}");
    }
    let mut progress = transition;
    progress.id = "root_progress";
    progress.custom_tracks = &[];
    progress.keys = &[MotionPropertyTrack { target: "", property: MotionProperty::Progress, linear: true, keys: &[(0.0, 0.0), (1.0, 1.0)] }];
    state.install_motion_view_transitions("motion", Box::leak(Box::new([progress])));
    assert!(state.run_motion_view_transition_on_children("motion", "root_progress", &["motion"]));
    for (time, expected) in [(5.0, 0.0), (5.5, 0.5), (6.0, 1.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, root_bounds, &mut state); });
        assert!((state.motion_progress("motion") - expected).abs() < 0.001, "time {time}: {}", state.motion_progress("motion"));
        if time < 6.0 { assert_eq!(state.motion_animated_view_progress("motion", "motion"), Some(expected)); }
    }
    let mut custom = progress;
    custom.keys = &[];
    custom.custom_tracks = &[MotionCustomTrack { target: "", name: "Progress", linear: true, start: None, end: None,
        keys: &[(0.0, MotionCustomValue::Float(0.2)), (1.0, MotionCustomValue::Float(0.8))] }];
    state.install_motion_view_transitions("motion", Box::leak(Box::new([custom])));
    assert!(state.run_motion_view_transition_on_children("motion", "root_progress", &["motion"]));
    for (time, expected) in [(7.0, 0.2), (7.5, 0.5)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, root_bounds, &mut state); });
        assert!((state.motion_progress("motion") - expected).abs() < 0.001);
    }
    let mut cycle = progress;
    cycle.keys = &[];
    cycle.cycles = &[MotionCycleTrack { target: "", property: MotionProperty::Progress, wave: MotionWave::Sin, linear: true,
        keys: &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 0.3, phase: 0.0 }] }];
    state.install_motion_view_transitions("motion", Box::leak(Box::new([cycle])));
    assert!(state.run_motion_view_transition_on_children("motion", "root_progress", &["motion"]));
    ui.frame(Input { time: 8.0, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, root_bounds, &mut state); });
    assert!((state.motion_progress("motion") - 0.3).abs() < 0.001);
}

#[cfg(feature = "gles")]
#[test]
fn root_view_transition_applies_custom_camera_before_drawing() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionEasing, MotionPathArc,
        MotionProperty, MotionPropertyTrack, MotionViewTransition};
    let transition=MotionViewTransition {id:"root_camera",target:"motion",targets:&["motion"],
        if_tag_set:None,if_tag_not_set:None,sets_tag:None,clears_tag:None,shared_value:None,
        easing:MotionEasing::Linear,duration:1.0,up_duration:None,touch:None,independent:true,
        all_states:false,disabled:false,position_tracks:&[],cycles:&[],time_cycles:&[],
        keys:&[MotionPropertyTrack {target:"",property:MotionProperty::RotationY,linear:true,keys:&[(0.0,60.0),(1.0,60.0)]}],
        custom_tracks:&[MotionCustomTrack {target:"",name:"cameraDistance",linear:true,start:None,end:None,
            keys:&[(0.0,MotionCustomValue::Float(1280.0)),(1.0,MotionCustomValue::Float(2560.0))]}],
        path_arc:MotionPathArc::Unspecified,margins:[None;6],width:None,height:None,alpha:None,visibility:None};
    let mut state=LayoutState::default();fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion",false);
    state.install_motion_view_transitions("motion",Box::leak(Box::new([transition])));
    assert!(state.run_motion_view_transition_on_children("motion","root_camera",&["motion"]));
    let bounds=Rect{x:0.0,y:0.0,width:348.0,height:220.0};let mut ui=Ui::default();
    for time in [1.0,1.5] {
        let commands=ui.frame(Input{time,..Input::default()},bounds,0.0,
            |frame| {fixture::LAYOUT.render(frame,bounds,&mut state);});
        if time==1.5 {
            assert!((state.view_camera_distance("motion")-1920.0).abs()<0.01);
            assert!(commands.iter().any(|c| matches!(c,DrawCommand::PushProjective {matrix}
                if (matrix[2][0]-60.0_f32.to_radians().sin()/864.0).abs()<0.00001)),"{commands:?}");
        }
    }
    ui.frame(Input{time:2.0,..Input::default()},bounds,0.0,
        |frame| {fixture::LAYOUT.render(frame,bounds,&mut state);});
    assert!(state.set_view_camera_distance("motion",3000.0));
    let other=MotionViewTransition {id:"root_other",custom_tracks:&[],..transition};
    state.install_motion_view_transitions("motion",Box::leak(Box::new([other])));
    assert!(state.run_motion_view_transition_on_children("motion","root_other",&["motion"]));
    ui.frame(Input{time:3.0,..Input::default()},bounds,0.0,
        |frame| {fixture::LAYOUT.render(frame,bounds,&mut state);});
    assert!((state.view_camera_distance("motion")-3000.0).abs()<0.01);
}

#[test]
fn custom_view_setter_methods_apply_on_direct_and_nested_targets() {
    use bhoo::android_xml::{Kind, MotionCustomTrack, MotionCustomValue, MotionEasing, MotionPathArc, MotionViewTransition, Node};
    for nested in [false, true] {
        let mut edge = fixture::first_transition();
        edge.scene.cycles = &[]; edge.scene.time_cycles = &[]; edge.scene.property_tracks = &[];
        edge.scene.path_rotations = &[]; edge.scene.pivot_targets = &[];
        let wrap = |root: &'static Node| {
            let mut children = root.children.to_vec();
            let slot = children.iter().position(|node| node.id == "moving").unwrap();
            let mut child = children[slot]; child.relative_rules = &[];
            let mut wrapper = child; wrapper.id = "wrapper"; wrapper.kind = Kind::Frame;
            wrapper.children = Box::leak(vec![child].into_boxed_slice());
            children[slot] = wrapper;
            Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*root })) as &'static Node
        };
        if nested { edge.start = wrap(edge.start); edge.scene.end = wrap(edge.scene.end); }
        let target = if nested { "" } else { "moving" };
        let values = [
            ("setAlpha", MotionCustomValue::Float(0.5)),
            ("setRotation", MotionCustomValue::Float(30.0)),
            ("setScaleX", MotionCustomValue::Float(1.5)),
            ("setScaleY", MotionCustomValue::Float(0.75)),
            ("setTranslationX", MotionCustomValue::Float(25.0)),
            ("setTranslationY", MotionCustomValue::Float(14.0)),
            ("setPivotX", MotionCustomValue::Float(10.0)),
            ("setPivotY", MotionCustomValue::Float(20.0)),
            ("setBackgroundColor", MotionCustomValue::Color([255, 0, 0, 255])),
            ("setTextColor", MotionCustomValue::Color([0, 255, 0, 255])),
        ];
        let tracks: &'static [MotionCustomTrack] = Box::leak(values.into_iter().map(|(name, value)| {
            MotionCustomTrack { target, name, start: None, end: None, linear: true,
                keys: Box::leak(Box::new([(0.0, value), (1.0, value)])) }
        }).collect::<Vec<_>>().into_boxed_slice());
        if !nested { edge.scene.custom_tracks = tracks; }
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        if nested {
            let transition = MotionViewTransition { id: "setter_methods", target: "moving", targets: &["moving"],
                if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
                easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None,
                independent: true, all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[],
                keys: &[], custom_tracks: tracks, path_arc: MotionPathArc::Unspecified, margins: [None; 6],
                width: None, height: None, alpha: None, visibility: None };
            state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
            assert!(state.run_motion_view_transition("motion", "setter_methods"));
        }
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let commands = ui.frame(Input { time: 0.0, ..Input::default() }, bounds, 0.0,
            |f| { edge.start.render(f, bounds, &mut state); });
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { origin, translate, scale, rotation_rad, .. }
            if (translate[0] - 25.0).abs() < 0.01 && (translate[1] - 14.0).abs() < 0.01
                && (scale[0] - 1.5).abs() < 0.01 && (scale[1] - 0.75).abs() < 0.01
                && (origin[0] - if nested { 42.0 } else { 26.0 }).abs() < 0.01
                && (origin[1] - if nested { 44.0 } else { 32.0 }).abs() < 0.01
                && (rotation_rad.to_degrees() - 30.0).abs() < 0.01)), "nested {nested}: {commands:?}");
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushLayer { alpha, .. } if (*alpha - 0.5).abs() < 0.01)), "nested {nested}");
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::RoundedRect { color, .. } if *color == bhoo::Color(255, 0, 0, 255))), "nested {nested}");
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::Text { text, color, .. } if &**text == "Tap me" && *color == bhoo::Color(0, 255, 0, 255))), "nested {nested}");
    }
}

#[test]
fn anonymous_upper_sibling_blocks_nested_depth_animated_child() {
    use bhoo::android_xml::{Kind, MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition, Node, RelativeRule, Size, RULE_VIEW_TRANSFORM};
    for (kind, horizontal, rtl) in [(Kind::Frame, false, false), (Kind::Relative, false, false),
        (Kind::ConstraintLayout, false, false), (Kind::Linear, true, false), (Kind::Linear, true, true),
        (Kind::Linear, false, false), (Kind::RadioGroup, true, false), (Kind::RadioGroup, false, false),
        (Kind::TableRow, true, false)] { for warm in [false, true] { for transformed in [false, true] { for parent_shift in [false, true] {
        let linear = matches!(kind, Kind::Linear | Kind::RadioGroup | Kind::TableRow);
        let vertical = linear && !horizontal;
        let mut edge = fixture::first_transition(); edge.scene.swipe = None;
        let wrap = |root: &'static Node| {
            let mut children = root.children.to_vec();
            let slot = children.iter().position(|node| node.id == "moving").unwrap();
            let mut moving = children[slot]; moving.relative_rules = &[]; moving.margin = [0.0; 4]; moving.margin_relative = [None; 2];
            let transform = if vertical { "0,20,1,1,0,center,center" }
                else if rtl { "-30,0,1,1,0,center,center" } else { "40,0,1,1,0,center,center" };
            let rules: &'static [RelativeRule] = if transformed { Box::leak(Box::new([RelativeRule { kind: RULE_VIEW_TRANSFORM, anchor: transform }])) } else { &[] };
            let other = Node { id: "", text: "Anonymous", relative_rules: rules, ..moving };
            let mut wrapper = moving; wrapper.id = "wrapper"; wrapper.kind = kind;
            wrapper.width = Size::Dp(300.0); wrapper.height = Size::Dp(150.0); wrapper.horizontal = horizontal;
            wrapper.layout_direction = if rtl { 2 } else { 1 };
            if parent_shift { wrapper.relative_rules = &[RelativeRule { kind: RULE_VIEW_TRANSFORM, anchor: "10,15,1,1,0,center,center" }]; }
            wrapper.clickable = false; wrapper.clip_children_disabled = true; wrapper.clip_to_padding_disabled = true;
            wrapper.children = Box::leak(vec![moving, other].into_boxed_slice());
            children[slot] = wrapper;
            Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()),
                clip_children_disabled: true, clip_to_padding_disabled: true, ..*root })) as &'static Node
        };
        edge.start = wrap(edge.start); edge.scene.end = wrap(edge.scene.end);
        let distance = if vertical { 30.0 } else if rtl { -60.0 } else { 60.0 };
        let values = Box::leak(Box::new([(0.0, distance), (1.0, distance)]));
        let tracks = Box::leak(Box::new([
            MotionPropertyTrack { target: "", property: if vertical { MotionProperty::TranslationY } else { MotionProperty::TranslationX }, linear: true, keys: values },
            MotionPropertyTrack { target: "", property: MotionProperty::TranslationZ, linear: true, keys: &[(0.0, -5.0), (1.0, -5.0)] },
        ]));
        let transition = MotionViewTransition { id: "anonymous_hit", target: "moving", targets: &["moving"],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 10.0, up_duration: None, touch: None,
            independent: true, all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[],
            keys: tracks, custom_tracks: &[], path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_interaction_enabled("motion", false);
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
        assert!(state.run_motion_view_transition("motion", "anonymous_hit"));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        if warm { ui.frame(Input { time: 0.0, ..Input::default() }, bounds, 0.0, |f| { edge.start.render(f, bounds, &mut state); }); }
        let points = if vertical { [[20.0, 35.0], [20.0, if transformed { 75.0 } else { 60.0 }]] }
            else if rtl { [[220.0, 20.0], [if transformed { 130.0 } else { 150.0 }, 20.0]] }
            else if linear { [[70.0, 20.0], [if transformed { 160.0 } else { 130.0 }, 20.0]] }
            else { [[if transformed { 170.0 } else { 150.0 }, 20.0], [80.0, 20.0]] };
        for (index, (mut point, expected)) in [(points[0], "moving"), (points[1], "")].into_iter().enumerate() {
            if parent_shift { point[0] += 10.0; point[1] += 15.0; }
            if index > 0 {
                assert!(state.run_motion_view_transition("motion", "anonymous_hit"));
                ui.frame(Input { time: 1.2, ..Input::default() }, bounds, 0.0, |f| { edge.start.render(f, bounds, &mut state); });
            }
            let mut action = None;
            for (time, pressed, released) in [(1.0 + index as f64, true, false),
                (1.05 + index as f64, false, false), (1.1 + index as f64, false, true)] {
                ui.frame(Input { time, pointer: Some(point), pressed, released, ..Input::default() }, bounds, 0.0,
                    |f| { action = edge.start.render(f, bounds, &mut state); });
            }
            assert_eq!(action, Some(expected), "point {point:?}, horizontal {horizontal}, rtl {rtl}, warm {warm}, transformed {transformed}, parent_shift {parent_shift}");
        }
    } } } }
}

#[test]
fn nested_depth_hit_testing_tracks_independent_position_keyframes() {
    use bhoo::android_xml::{Kind, MotionEasing, MotionPathArc, MotionPositionKey, MotionPositionMode, MotionPositionTrack, MotionProperty, MotionPropertyTrack, MotionViewTransition, Node, Size};
    for kind in [Kind::Frame, Kind::Relative, Kind::ConstraintLayout, Kind::Linear] {
        let mut edge = fixture::first_transition(); edge.scene.swipe = None;
        let wrap = |root: &'static Node| {
            let mut children = root.children.to_vec();
            let slot = children.iter().position(|node| node.id == "moving").unwrap();
            let mut moving = children[slot]; moving.relative_rules = &[]; moving.margin = [0.0; 4]; moving.margin_relative = [None; 2];
            let other = Node { id: "other_nested", text: "Other", ..moving };
            let mut wrapper = moving; wrapper.id = "wrapper"; wrapper.kind = kind;
            wrapper.width = Size::Dp(300.0); wrapper.height = Size::Dp(150.0); wrapper.clickable = false;
            if matches!(kind, Kind::Linear) { wrapper.horizontal = true; wrapper.layout_direction = 1; }
            wrapper.clip_children_disabled = true; wrapper.clip_to_padding_disabled = true;
            wrapper.children = Box::leak(vec![other, moving].into_boxed_slice());
            children[slot] = wrapper;
            Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()),
                clip_children_disabled: true, clip_to_padding_disabled: true, ..*root })) as &'static Node
        };
        edge.start = wrap(edge.start); edge.scene.end = wrap(edge.scene.end);
        let transition = MotionViewTransition { id: "position_hit", target: "moving", targets: &["moving"],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 2.0, up_duration: None, touch: None,
            independent: true, all_states: false, disabled: false,
            position_tracks: &[MotionPositionTrack { target: "", start_easing: None, linear: true,
                keys: &[MotionPositionKey { time: 0.5, mode: MotionPositionMode::Parent, arc: MotionPathArc::Unspecified,
                    easing: None, x: Some(56.0 / 232.0), y: Some(0.0), width: None, height: None }] }],
            cycles: &[], time_cycles: &[], keys: &[MotionPropertyTrack { target: "", property: MotionProperty::TranslationZ,
                linear: true, keys: &[(0.0, 5.0), (1.0, 5.0)] }], custom_tracks: &[],
            path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_interaction_enabled("motion", false);
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
        assert!(state.run_motion_view_transition("motion", "position_hit"));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        ui.frame(Input { time: 0.0, ..Input::default() }, bounds, 0.0, |f| { edge.start.render(f, bounds, &mut state); });
        for (index, (point, expected)) in [([10.0, 20.0], "other_nested"), ([100.0, 20.0], "moving")].into_iter().enumerate() {
            let start = if index == 0 { 1.0 } else { 2.2 };
            if index > 0 {
                assert!(state.run_motion_view_transition("motion", "position_hit"));
                ui.frame(Input { time: 1.2, ..Input::default() }, bounds, 0.0, |f| { edge.start.render(f, bounds, &mut state); });
            }
            let mut action = None;
            for (time, pressed, released) in [(start, true, false), (start + 0.05, false, false), (start + 0.1, false, true)] {
                ui.frame(Input { time, pointer: Some(point), pressed, released, ..Input::default() }, bounds, 0.0,
                    |f| { action = edge.start.render(f, bounds, &mut state); });
            }
            assert_eq!(action, Some(expected), "point {point:?}");
        }
    }
}

#[test]
fn nested_depth_order_hit_testing_uses_transformed_sibling_bounds() {
    use bhoo::android_xml::{Kind, MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition, Node, Size, Visibility};
    for (kind, horizontal, rtl) in [(Kind::Frame, false, false), (Kind::Relative, false, false),
        (Kind::ConstraintLayout, false, false), (Kind::Linear, true, false), (Kind::Linear, true, true),
        (Kind::Linear, false, false), (Kind::RadioGroup, true, false), (Kind::RadioGroup, false, false),
        (Kind::TableRow, true, false)] { for warm in [false, true] {
        let linear = matches!(kind, Kind::Linear | Kind::RadioGroup | Kind::TableRow);
        let vertical = linear && !horizontal;
        let mut edge = fixture::first_transition(); edge.scene.swipe = None;
        let wrap = |root: &'static Node| {
            let mut children = root.children.to_vec();
            let slot = children.iter().position(|node| node.id == "moving").unwrap();
            let mut moving = children[slot]; moving.relative_rules = &[]; moving.margin = [0.0; 4]; moving.margin_relative = [None; 2];
            let other = Node { id: "other_nested", text: "Other", ..moving };
            let mut wrapper = moving; wrapper.id = "wrapper"; wrapper.kind = kind;
            wrapper.width = Size::Dp(300.0); wrapper.height = Size::Dp(150.0); wrapper.clickable = false;
            if linear { wrapper.horizontal = horizontal; wrapper.layout_direction = if rtl { 2 } else { 1 }; }
            wrapper.clip_children_disabled = true; wrapper.clip_to_padding_disabled = true;
            wrapper.children = Box::leak(vec![other, moving].into_boxed_slice());
            children[slot] = wrapper;
            Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()),
                clip_children_disabled: true, clip_to_padding_disabled: true, ..*root })) as &'static Node
        };
        edge.start = wrap(edge.start); edge.scene.end = wrap(edge.scene.end);
        let x = if vertical { -30.0 } else if linear && !rtl { -60.0 } else { 60.0 };
        let xy = Box::leak(Box::new([(0.0, x), (1.0, x)]));
        let tracks = Box::leak(Box::new([
            MotionPropertyTrack { target: "", property: if vertical { MotionProperty::TranslationY } else { MotionProperty::TranslationX }, linear: true, keys: xy },
            MotionPropertyTrack { target: "", property: if vertical { MotionProperty::ScaleY } else { MotionProperty::ScaleX }, linear: true, keys: &[(0.0, 0.5), (1.0, 0.5)] },
            MotionPropertyTrack { target: "", property: MotionProperty::TranslationZ, linear: true, keys: &[(0.0, 5.0), (1.0, 5.0)] },
        ]));
        let transition = MotionViewTransition { id: "nested_hit", target: "moving", targets: &["moving"],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 10.0, up_duration: None, touch: None,
            independent: true, all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[],
            keys: tracks, custom_tracks: &[], path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_interaction_enabled("motion", false);
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
        assert!(state.run_motion_view_transition("motion", "nested_hit"));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let lower = if warm {
            ui.frame(Input { time: 0.0, ..Input::default() }, bounds, 0.0,
                |f| { edge.start.render(f, bounds, &mut state); });
            ui.semantics().iter().find(|node| &*node.label == "Other").unwrap().bounds
        } else { Rect { x: if rtl { 184.0 } else { 0.0 }, y: 0.0, width: 116.0, height: 52.0 } };
        let points = if vertical { [[lower.x + 20.0, lower.y + 5.0], [lower.x + 20.0, lower.y + 40.0]] }
            else if rtl { [[lower.x + 100.0, lower.y + 20.0], [lower.x + 10.0, lower.y + 20.0]] }
            else { [[lower.x + 10.0, lower.y + 20.0], [lower.x + 100.0, lower.y + 20.0]] };
        for (index, (point, expected)) in [(points[0], "other_nested"), (points[1], "moving")].into_iter().enumerate() {
            if index > 0 {
                assert!(state.run_motion_view_transition("motion", "nested_hit"));
                ui.frame(Input { time: 1.2, ..Input::default() }, bounds, 0.0,
                    |f| { edge.start.render(f, bounds, &mut state); });
            }
            let mut action = None;
            for (time, pressed, released) in [(1.0 + index as f64, true, false),
                (1.05 + index as f64, false, false), (1.1 + index as f64, false, true)] {
                ui.frame(Input { time, pointer: Some(point), pressed, released, ..Input::default() }, bounds, 0.0,
                    |f| { action = edge.start.render(f, bounds, &mut state); });
            }
            assert_eq!(action, Some(expected), "point {point:?}, horizontal {horizontal}, rtl {rtl}, warm {warm}");
        }
        state.visibility.insert("moving".into(), Visibility::Invisible);
        let mut action = None;
        for (time, pressed, released) in [(3.0, true, false), (3.05, false, false), (3.1, false, true)] {
            ui.frame(Input { time, pointer: Some(points[1]), pressed, released, ..Input::default() }, bounds, 0.0,
                |f| { action = edge.start.render(f, bounds, &mut state); });
        }
        assert_eq!(action, Some("other_nested"), "an invisible upper sibling must not block input");
    } }
}

#[test]
fn nested_independent_depth_changes_sibling_draw_order_without_relayout() {
    use bhoo::android_xml::{Kind, MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition, Node, Size};
    for (kind, horizontal, rtl) in [(Kind::Frame, false, false), (Kind::Relative, false, false),
        (Kind::ConstraintLayout, false, false), (Kind::Linear, false, false),
        (Kind::Linear, true, false), (Kind::Linear, true, true), (Kind::RadioGroup, false, false),
        (Kind::RadioGroup, true, false), (Kind::TableRow, true, false)] { for negative in [false, true] {
    let mut edge = fixture::first_transition();
    let wrap = |root: &'static Node| {
        let mut children = root.children.to_vec();
        let slot = children.iter().position(|node| node.id == "moving").unwrap();
        let mut moving = children[slot]; moving.relative_rules = &[];
        if matches!(kind, Kind::Linear | Kind::RadioGroup | Kind::TableRow) { moving.margin = [4.0, 2.0, 4.0, 2.0]; moving.margin_relative = [None, None]; }
        let other = Node { id: "other_nested", text: "Other", ..moving };
        let mut wrapper = moving; wrapper.id = "wrapper"; wrapper.kind = kind;
        if matches!(kind, Kind::Linear | Kind::RadioGroup | Kind::TableRow) {
            wrapper.width = Size::Dp(320.0); wrapper.height = Size::Dp(160.0);
            wrapper.horizontal = horizontal; wrapper.layout_direction = if rtl { 2 } else { 1 };
            wrapper.divider_color = Some(bhoo::Color(90, 90, 90, 255));
            wrapper.divider_thickness = 3.0; wrapper.divider_flags = 7;
        }
        wrapper.children = if negative { Box::leak(vec![other, moving].into_boxed_slice()) }
            else { Box::leak(vec![moving, other].into_boxed_slice()) };
        children[slot] = wrapper;
        Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*root })) as &'static Node
    };
    edge.start = wrap(edge.start); edge.scene.end = wrap(edge.scene.end);
    let mid = if negative { -12.0 } else { 12.0 };
    let values = Box::leak(Box::new([(0.0, 0.0), (0.5, mid), (1.0, 0.0)]));
    let mut tracks = vec![MotionPropertyTrack { target: "", property: MotionProperty::TranslationZ, linear: true, keys: values }];
    if matches!(kind, Kind::Linear | Kind::RadioGroup | Kind::TableRow) {
        let translation = Box::leak(Box::new([(0.0, 0.0), (0.5, if rtl { -20.0 } else { 20.0 }), (1.0, 0.0)]));
        tracks.push(MotionPropertyTrack { target: "", property: if horizontal { MotionProperty::TranslationX } else { MotionProperty::TranslationY },
            linear: true, keys: translation });
    }
    let keys = Box::leak(tracks.into_boxed_slice());
    let transition = MotionViewTransition { id: "nested_order", target: "moving", targets: &["moving"],
        if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
        easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None,
        independent: true, all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[],
        keys, custom_tracks: &[],
        path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    assert!(state.run_motion_view_transition("motion", "nested_order"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut initial_bounds = None;
    for (time, moving_last) in [(1.0, negative), (1.5, !negative), (2.0, negative)] {
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |f| { edge.start.render(f, bounds, &mut state); });
        let moving = commands.iter().position(|c| matches!(c, DrawCommand::Text { text, .. } if text.as_ref() == "Tap me")).unwrap();
        let other = commands.iter().position(|c| matches!(c, DrawCommand::Text { text, .. } if text.as_ref() == "Other")).unwrap();
        assert_eq!(moving > other, moving_last, "time {time}");
        if matches!(kind, Kind::Linear | Kind::RadioGroup | Kind::TableRow) && time < 2.0 {
            let dividers: Vec<_> = commands.iter().enumerate().filter_map(|(i, command)| match command {
                DrawCommand::RoundedRect { color, .. } if *color == bhoo::Color(90, 90, 90, 255) => Some(i),
                _ => None,
            }).collect();
            assert_eq!(dividers.len(), 3);
            assert!(dividers.into_iter().all(|i| i < moving.min(other)), "divider overlaid a child at {time}");
            if time == 1.5 {
                assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
                    if (translate[if horizontal { 0 } else { 1 }] - if rtl { -20.0 } else { 20.0 }).abs() < 0.01)));
            }
        }
        let moving_bounds = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
        let other_bounds = ui.semantics().iter().find(|node| &*node.label == "Other").unwrap().bounds;
        if let Some(first) = initial_bounds { assert_eq!((moving_bounds, other_bounds), first); }
        else { initial_bounds = Some((moving_bounds, other_bounds)); }
    }
    } }
}

#[test]
fn independent_custom_keys_do_not_inherit_previous_custom_endpoints() {
    use bhoo::android_xml::{Kind, MotionCustomTrack, MotionCustomValue, MotionEasing, MotionPathArc, MotionViewTransition, Node};
    for mode in 0..3 {
        let mut edge = fixture::first_transition(); edge.scene.time_cycles = &[]; edge.scene.cycles = &[];
        if mode == 1 {
            let wrap = |root: &'static Node| {
                let mut children = root.children.to_vec();
                let slot = children.iter().position(|node| node.id == "moving").unwrap();
                let mut nested = children[slot]; nested.relative_rules = &[];
                let mut wrapper = children[slot]; wrapper.id = "wrapper"; wrapper.kind = Kind::Frame;
                wrapper.children = Box::leak(vec![nested].into_boxed_slice()); children[slot] = wrapper;
                Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*root })) as &'static Node
            };
            edge.start = wrap(edge.start); edge.scene.end = wrap(edge.scene.end);
        }
        let target = if mode == 2 { "motion" } else { "moving" };
        let first = MotionViewTransition { id: "custom_first", target, targets: &[],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
            all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[],
            custom_tracks: &[MotionCustomTrack { target: "", name: "customAmount", start: None, end: None, linear: true,
                keys: &[(0.0, MotionCustomValue::Float(2.0)), (1.0, MotionCustomValue::Float(2.0))] }],
            path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let second = MotionViewTransition { id: "custom_second", custom_tracks: &[MotionCustomTrack {
            target: "", name: "customAmount", start: None, end: None, linear: true, keys: &[(0.5, MotionCustomValue::Float(8.0))] }], ..first };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.install_motion_view_transitions("motion", Box::leak(Box::new([first, second])));
        assert!(state.run_motion_view_transition_on_children("motion", "custom_first", &[target]));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for (time, value) in [(1.0, 2.0), (2.0, 2.0), (3.0, 8.0), (3.2, 8.0), (3.5, 8.0), (4.0, 8.0)] {
            if time == 3.0 { assert!(state.run_motion_view_transition_on_children("motion", "custom_second", &[target])); }
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { edge.start.render(f, bounds, &mut state); });
            assert_eq!(state.motion_custom_value("motion", target, "customAmount"), Some(MotionCustomValue::Float(value)), "mode {mode}, time {time}");
        }
    }
}

#[test]
fn chained_root_depth_retains_physical_value_after_density_change() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition};
    let mut edge = fixture::first_transition(); edge.scene.time_cycles = &[]; edge.scene.cycles = &[];
    let first = MotionViewTransition { id: "density_depth_first", target: "motion", targets: &[],
        if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
        easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
        all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[], custom_tracks: &[],
        keys: &[MotionPropertyTrack { target: "", property: MotionProperty::Elevation, linear: true, keys: &[(1.0, 2.0)] }],
        path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
    let second = MotionViewTransition { id: "density_depth_second", keys: &[MotionPropertyTrack {
        target: "", property: MotionProperty::Alpha, linear: true, keys: &[(1.0, 0.9)] }], ..first };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([first, second])));
    assert!(state.run_motion_view_transition_on_children("motion", "density_depth_first", &["motion"]));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for time in [1.0, 2.0, 3.0] {
        if time == 3.0 { assert!(state.run_motion_view_transition_on_children("motion", "density_depth_second", &["motion"])); }
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { edge.start.render(f, bounds, &mut state); });
    }
    state.density = 2.0;
    let commands = ui.frame(Input { time: 3.5, ..Input::default() }, bounds, 0.0, |f| { edge.start.render(f, bounds, &mut state); });
    let blur = commands.iter().filter_map(|command| match command {
        DrawCommand::Shadow { bounds: shadow, blur, .. } if shadow.width == bounds.width && shadow.height == bounds.height => Some(*blur),
        _ => None,
    }).fold(0.0_f32, f32::max);
    assert_eq!(blur, 6.0);
}

#[test]
fn chained_root_independent_transition_captures_combined_depth() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition};
    for changed in [MotionProperty::Elevation, MotionProperty::TranslationZ, MotionProperty::Alpha] { for first_finishes in [false, true] {
        let mut edge = fixture::first_transition(); edge.scene.time_cycles = &[]; edge.scene.cycles = &[];
        let first = MotionViewTransition { id: "root_depth_first", target: "motion", targets: &[],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
            all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[], custom_tracks: &[],
            keys: &[MotionPropertyTrack { target: "", property: MotionProperty::Elevation, linear: true, keys: &[(1.0, 8.0)] },
                    MotionPropertyTrack { target: "", property: MotionProperty::TranslationZ, linear: true, keys: &[(1.0, 4.0)] }],
            path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let second = MotionViewTransition { id: "root_depth_second", keys: Box::leak(Box::new([MotionPropertyTrack {
            target: "", property: changed, linear: true, keys: &[(1.0, 0.0)] }])), ..first };
        let remaining = if changed == MotionProperty::Elevation { MotionProperty::TranslationZ } else { MotionProperty::Elevation };
        let third = MotionViewTransition { id: "root_depth_third", keys: Box::leak(Box::new([MotionPropertyTrack {
            target: "", property: remaining, linear: true, keys: &[(1.0, 0.0)] }])), ..first };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.install_motion_view_transitions("motion", Box::leak(Box::new([first, second, third])));
        assert!(state.run_motion_view_transition_on_children("motion", "root_depth_first", &["motion"]));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let mut blur = Vec::new();
        for time in [1.0, if first_finishes { 2.0 } else { 1.5 }, 3.0, 4.0, 5.0, 6.0] {
            if time == 3.0 { assert!(state.run_motion_view_transition_on_children("motion", "root_depth_second", &["motion"])); }
            if time == 5.0 && changed != MotionProperty::Alpha { assert!(state.run_motion_view_transition_on_children("motion", "root_depth_third", &["motion"])); }
            let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { edge.start.render(f, bounds, &mut state); });
            blur.push(commands.iter().filter_map(|command| match command {
                DrawCommand::Shadow { bounds: shadow, blur, .. } if shadow.width == bounds.width && shadow.height == bounds.height => Some(*blur),
                _ => None,
            }).fold(0.0_f32, f32::max));
        }
        assert!(blur[1] > blur[0] && blur[2] == blur[1], "depth {blur:?}");
        if changed == MotionProperty::Alpha { assert_eq!(blur[5], blur[1], "depth {blur:?}"); }
        else { assert!(blur[3] > 0.0 && blur[5] == 0.0, "depth {blur:?}"); }
    } }
}

#[test]
fn chained_direct_independent_transition_captures_pivot() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition};
    for keep_pivot in [false, true] {
        let mut edge = fixture::first_transition(); edge.scene.time_cycles = &[]; edge.scene.cycles = &[]; edge.scene.pivot_targets = &[];
        let first = MotionViewTransition { id: "pivot_first", target: "marker", targets: &["marker"],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
            all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[], custom_tracks: &[],
            keys: &[MotionPropertyTrack { target: "", property: MotionProperty::PivotX, linear: true, keys: &[(1.0, 8.0)] },
                MotionPropertyTrack { target: "", property: MotionProperty::Rotation, linear: true, keys: &[(0.0, 30.0), (1.0, 30.0)] }],
            path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let keys = if keep_pivot { &[MotionPropertyTrack { target: "", property: MotionProperty::Alpha, linear: true, keys: &[(1.0, 0.5)] }][..] }
            else { &[MotionPropertyTrack { target: "", property: MotionProperty::PivotX, linear: true, keys: &[(1.0, 40.0)] }][..] };
        let second = MotionViewTransition { id: "pivot_second", keys, ..first };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.install_motion_view_transitions("motion", Box::leak(Box::new([first, second])));
        assert!(state.run_motion_view_transition("motion", "pivot_first"));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for (time, pivot) in [(1.0, 13.0), (2.0, 8.0), (3.0, 8.0), (3.5, if keep_pivot { 8.0 } else { 24.0 }), (4.0, if keep_pivot { 8.0 } else { 40.0 })] {
            if time == 3.0 { assert!(state.run_motion_view_transition("motion", "pivot_second")); }
            let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
            assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { origin, .. }
                if (origin[0] - (52.0 + pivot)).abs() < 0.02)), "time {time}, pivot {pivot}");
        }
    }
}

#[test]
fn chained_nested_independent_transition_captures_depth_components() {
    use bhoo::android_xml::{Kind, MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition, Node};
    for property in [MotionProperty::Elevation, MotionProperty::TranslationZ] { for keep_depth in [false, true] {
        let mut edge = fixture::first_transition(); edge.scene.time_cycles = &[]; edge.scene.cycles = &[];
        let wrap = |root: &'static Node| {
            let mut children = root.children.to_vec();
            let slot = children.iter().position(|node| node.id == "moving").unwrap();
            let mut nested = children[slot]; nested.relative_rules = &[];
            let mut wrapper = children[slot]; wrapper.id = "wrapper"; wrapper.kind = Kind::Frame;
            wrapper.children = Box::leak(vec![nested].into_boxed_slice()); children[slot] = wrapper;
            Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*root })) as &'static Node
        };
        edge.start = wrap(edge.start); edge.scene.end = wrap(edge.scene.end);
        let first = MotionViewTransition { id: "depth_first", target: "moving", targets: &["moving"],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
            all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[], custom_tracks: &[],
            keys: Box::leak(Box::new([MotionPropertyTrack { target: "", property, linear: true, keys: &[(1.0, 12.0)] }])),
            path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let second_property = if keep_depth { MotionProperty::Alpha } else { property };
        let second = MotionViewTransition { id: "depth_second", keys: Box::leak(Box::new([MotionPropertyTrack {
            target: "", property: second_property, linear: true, keys: if keep_depth { &[(1.0, 0.5)] } else { &[(1.0, 0.0)] } }])), ..first };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.install_motion_view_transitions("motion", Box::leak(Box::new([first, second])));
        assert!(state.run_motion_view_transition("motion", "depth_first"));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let mut blur = Vec::new();
        for time in [1.0, 2.0, 3.0, 3.5, 4.0] {
            if time == 3.0 { assert!(state.run_motion_view_transition("motion", "depth_second")); }
            let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { edge.start.render(f, bounds, &mut state); });
            blur.push(commands.iter().filter_map(|command| match command { DrawCommand::Shadow { blur, .. } => Some(*blur), _ => None }).fold(0.0_f32, f32::max));
        }
        assert!(blur[1] > blur[0] && blur[2] == blur[1], "depth {blur:?}");
        if keep_depth { assert_eq!(blur[4], blur[1], "depth {blur:?}"); }
        else { assert!(blur[4] < blur[1], "depth {blur:?}"); }
    } }
}

#[test]
fn nested_independent_view_transition_animates_elevation_and_translation_z() {
    use bhoo::android_xml::{Kind, MotionCustomTrack, MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition, MotionWave, Node};
    for property in [MotionProperty::Elevation, MotionProperty::TranslationZ] { for mode in 0..5 {
        let mut edge = fixture::first_transition();
        let wrap = |root: &'static Node| {
            let mut children = root.children.to_vec();
            let slot = children.iter().position(|node| node.id == "moving").unwrap();
            let mut nested = children[slot]; nested.relative_rules = &[];
            let mut wrapper = children[slot]; wrapper.id = "wrapper"; wrapper.kind = Kind::Frame;
            wrapper.children = Box::leak(vec![nested].into_boxed_slice());
            children[slot] = wrapper;
            Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*root })) as &'static Node
        };
        edge.start = wrap(edge.start); edge.scene.end = wrap(edge.scene.end);
        let keys: &'static [MotionPropertyTrack] = if mode == 0 { Box::leak(Box::new([MotionPropertyTrack { target: "", property, linear: true,
            keys: &[(0.0, 0.0), (0.5, 12.0), (1.0, 0.0)] }])) } else { &[] };
        let cycle: &'static [MotionCycleTrack] = if mode == 1 || mode == 2 { Box::leak(Box::new([MotionCycleTrack {
            target: "", property, wave: MotionWave::Sin, linear: true,
            keys: if mode == 1 { &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 12.0, phase: 0.0 }] }
                else { &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(12.0), period: 0.5, offset: 0.0, phase: 0.0 }] },
        }])) } else { &[] };
        let custom_tracks: &'static [MotionCustomTrack] = if mode >= 3 { Box::leak(Box::new([MotionCustomTrack {
            target: "", name: match (mode, property) {
                (4, MotionProperty::Elevation) => "setElevation", (4, _) => "setTranslationZ",
                (_, MotionProperty::Elevation) => "Elevation", _ => "TranslationZ",
            },
            linear: true, start: None, end: None, keys: &[(0.0, MotionCustomValue::Float(0.0)),
                (0.5, MotionCustomValue::Float(12.0)), (1.0, MotionCustomValue::Float(0.0))] }])) } else { &[] };
        let transition = MotionViewTransition { id: "nested_depth", target: "moving", targets: &["moving"],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None,
            independent: true, all_states: false, disabled: false, position_tracks: &[],
            cycles: if mode == 1 { cycle } else { &[] }, time_cycles: if mode == 2 { cycle } else { &[] },
            keys, custom_tracks, path_arc: MotionPathArc::Unspecified, margins: [None; 6],
            width: None, height: None, alpha: None, visibility: None };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
        assert!(state.run_motion_view_transition("motion", "nested_depth"));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let mut maxima = Vec::new();
        for time in [1.0, 1.5, 2.0] {
            let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |f| { edge.start.render(f, bounds, &mut state); });
            maxima.push(commands.iter().filter_map(|command| match command {
                DrawCommand::Shadow { blur, .. } => Some(*blur), _ => None,
            }).fold(0.0_f32, f32::max));
        }
        if mode == 1 {
            assert!(maxima[0] > 0.0 && maxima[0] == maxima[1] && maxima[1] == maxima[2], "mode {mode}: {maxima:?}");
        } else {
            assert!(maxima[1] > maxima[0] && maxima[1] > maxima[2], "mode {mode}: {maxima:?}");
        }
    } }
}

#[test]
fn explicit_independent_view_transition_samples_nested_custom_target() {
    use bhoo::android_xml::{Kind, MotionCustomTrack, MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionPathArc, MotionPositionKey, MotionPositionMode, MotionPositionTrack, MotionProperty, MotionPropertyTrack, MotionViewTransition, MotionWave, Node};
    let mut edge = fixture::first_transition();
    let wrap = |root: &'static Node| {
        let mut children = root.children.to_vec();
        let slot = children.iter().position(|node| node.id == "moving").unwrap();
        let mut nested = children[slot];
        nested.relative_rules = &[];
        let mut wrapper = children[slot];
        wrapper.id = "wrapper";
        wrapper.kind = Kind::Frame;
        wrapper.clip_children_disabled = true;
        wrapper.clip_to_padding_disabled = true;
        wrapper.children = Box::leak(vec![nested].into_boxed_slice());
        children[slot] = wrapper;
        Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), clip_children_disabled: true, clip_to_padding_disabled: true, ..*root })) as &'static Node
    };
    edge.start = wrap(edge.start);
    edge.scene.end = wrap(edge.scene.end);
    let transition = MotionViewTransition {
        id: "nested_custom", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
        sets_tag: Some("finished"), clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
        duration: 1.0, up_duration: None, touch: None, independent: true, all_states: false, disabled: false,
        position_tracks: &[MotionPositionTrack { target: "", start_easing: None, linear: true, keys: &[MotionPositionKey { time: 0.5,
            mode: MotionPositionMode::Parent, arc: MotionPathArc::Unspecified, easing: None, x: Some(0.5), y: Some(0.5), width: None, height: None }] }],
        cycles: &[MotionCycleTrack { target: "", property: MotionProperty::TranslationY, wave: MotionWave::Sin, linear: true,
            keys: &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(12.0), period: 1.0, offset: 0.0, phase: 0.25 }] },
            MotionCycleTrack { target: "", property: MotionProperty::Custom("TranslationX"), wave: MotionWave::Sin, linear: true,
            keys: &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 25.0, phase: 0.0 }] }],
        time_cycles: &[MotionCycleTrack { target: "", property: MotionProperty::ScaleY, wave: MotionWave::Sin, linear: true,
            keys: &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(0.25), period: 0.5, offset: 1.0, phase: 0.0 }] }], keys: &[
            MotionPropertyTrack { target: "", property: MotionProperty::TranslationX, linear: true, keys: &[(0.0, 0.0), (0.5, 40.0), (1.0, 0.0)] },
            MotionPropertyTrack { target: "", property: MotionProperty::Rotation, linear: true, keys: &[(0.5, 30.0)] },
            MotionPropertyTrack { target: "", property: MotionProperty::ScaleX, linear: true, keys: &[(0.5, 1.5)] },
        ],
        custom_tracks: &[MotionCustomTrack { target: "", name: "nestedValue", linear: true, start: None, end: None,
            keys: &[(0.0, MotionCustomValue::Float(2.0)), (1.0, MotionCustomValue::Float(10.0))] },
            MotionCustomTrack { target: "", name: "Alpha", linear: true, start: None, end: None,
            keys: &[(0.0, MotionCustomValue::Float(0.5)), (1.0, MotionCustomValue::Float(0.5))] },
            MotionCustomTrack { target: "", name: "backgroundColor", linear: true, start: None, end: None,
            keys: &[(0.0, MotionCustomValue::Color([255, 0, 0, 255])), (1.0, MotionCustomValue::Color([255, 0, 0, 255]))] },
            MotionCustomTrack { target: "", name: "textColor", linear: true, start: None, end: None,
            keys: &[(0.0, MotionCustomValue::Color([0, 255, 0, 255])), (1.0, MotionCustomValue::Color([0, 255, 0, 255]))] }],
        path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: None, height: None, alpha: None, visibility: None,
    };
    let mut state = LayoutState::default();
    state.attach_motion_shared_values(&bhoo::android_xml::MotionSharedValues::default());
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut shared_nested = transition;
    shared_nested.shared_value = Some(("nested_signal", 1, true));
    state.install_motion_view_transitions("motion", Box::leak(Box::new([shared_nested])));
    assert_eq!(state.set_motion_shared_value("nested_signal", 1), 0);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    assert!(state.run_motion_view_transition("motion", "nested_custom"));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut ui = Ui::default();
    for time in [1.0, 1.5] {
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { edge.start.render(frame, bounds, &mut state); });
        if time == 1.5 {
            assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, scale, rotation_rad, .. }
                if (translate[0] - 25.0).abs() < 0.01 && (translate[1] - 12.0).abs() < 0.01
                    && (scale[0] - 1.5).abs() < 0.01 && (scale[1] - 1.25).abs() < 0.01 && (rotation_rad.to_degrees() - 30.0).abs() < 0.01)));
            assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushLayer { alpha, .. } if (*alpha - 0.5).abs() < 0.01)));
            assert!(commands.iter().any(|command| matches!(command, DrawCommand::RoundedRect { color, .. } if *color == bhoo::Color(255, 0, 0, 255))));
            assert!(commands.iter().any(|command| matches!(command, DrawCommand::Text { text, color, .. } if &**text == "Tap me" && *color == bhoo::Color(0, 255, 0, 255))));
        }
    }
    assert_eq!(state.motion_custom_value("motion", "moving", "nestedValue"), Some(MotionCustomValue::Float(6.0)));
    let button = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
    assert_eq!((button.x, button.y), (132.0, 96.0));
    assert!(button.width > 0.0 && button.height > 0.0, "unclipped animated child: {button:?}");
    ui.frame(Input { time: 2.0, ..Input::default() }, bounds, 0.0,
        |frame| { edge.start.render(frame, bounds, &mut state); });
    assert!(state.motion_view_has_tag("motion", "moving", "finished"));
    let mut path = transition;
    path.id = "nested_path_rotate";
    path.cycles = &[];
    path.time_cycles = &[];
    path.custom_tracks = &[];
    path.keys = &[MotionPropertyTrack { target: "", property: MotionProperty::PathRotate, linear: true, keys: &[(0.0, 30.0), (1.0, 30.0)] }];
    state.install_motion_view_transitions("motion", Box::leak(Box::new([path])));
    assert!(state.run_motion_view_transition_on_children("motion", "nested_path_rotate", &["moving"]));
    for (time, angle) in [(3.0, None), (3.25, Some(30.0 + 84.0_f32.atan2(116.0).to_degrees())),
        (3.75, Some(210.0 + 84.0_f32.atan2(116.0).to_degrees()))] {
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { edge.start.render(frame, bounds, &mut state); });
        if let Some(angle) = angle {
            assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { rotation_rad, .. }
                if (rotation_rad.sin() - angle.to_radians().sin()).abs() < 0.006 && (rotation_rad.cos() - angle.to_radians().cos()).abs() < 0.006)), "angle {angle}: {commands:?}");
        }
    }
    let mut competing = path;
    competing.id = "nested_rotation_cycle";
    competing.cycles = &[MotionCycleTrack { target: "", property: MotionProperty::Rotation, wave: MotionWave::Sin, linear: true,
        keys: &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 90.0, phase: 0.0 }] }];
    state.install_motion_view_transitions("motion", Box::leak(Box::new([competing])));
    assert!(state.run_motion_view_transition_on_children("motion", "nested_rotation_cycle", &["moving"]));
    for time in [4.0, 4.25] {
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { edge.start.render(frame, bounds, &mut state); });
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { rotation_rad, .. }
            if (rotation_rad.to_degrees() - 90.0).abs() < 0.01)), "rotation cycle should take precedence: {commands:?}");
    }
    ui.frame(Input { time: 5.0, ..Input::default() }, bounds, 0.0,
        |frame| { edge.start.render(frame, bounds, &mut state); });
    state.view_translation.insert("moving".to_owned(), [20.0, 0.0]);
    ui.frame(Input { time: 6.0, ..Input::default() }, bounds, 0.0,
        |frame| { edge.start.render(frame, bounds, &mut state); });
    let before = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
    let mut translated = path;
    translated.id = "nested_translated_path";
    translated.keys = &[];
    state.install_motion_view_transitions("motion", Box::leak(Box::new([translated])));
    assert!(state.run_motion_view_transition_on_children("motion", "nested_translated_path", &["moving"]));
    ui.frame(Input { time: 6.1, ..Input::default() }, bounds, 0.0,
        |frame| { edge.start.render(frame, bounds, &mut state); });
    let after = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
    assert!((after - before - 20.0).abs() < 0.001, "captured translated position {before} -> {after}");
}

#[cfg(feature = "gles")]
#[test]
fn nested_view_transition_animates_custom_camera_distance() {
    use bhoo::android_xml::{Kind, MotionCustomTrack, MotionCustomValue, MotionEasing, MotionPathArc,
        MotionViewTransition, Node};
    let mut edge=fixture::first_transition();
    let wrap=|root: &'static Node| {
        let mut children=root.children.to_vec();
        let slot=children.iter().position(|node| node.id=="moving").unwrap();
        let mut nested=children[slot];nested.relative_rules=&[];
        let mut wrapper=children[slot];wrapper.id="wrapper";wrapper.kind=Kind::Frame;
        wrapper.children=Box::leak(vec![nested].into_boxed_slice());children[slot]=wrapper;
        Box::leak(Box::new(Node { children:Box::leak(children.into_boxed_slice()),..*root })) as &'static Node
    };
    edge.start=wrap(edge.start);edge.scene.end=wrap(edge.scene.end);
    let transition=MotionViewTransition { id:"nested_camera",target:"moving",targets:&["moving"],
        if_tag_set:None,if_tag_not_set:None,sets_tag:None,clears_tag:None,shared_value:None,
        easing:MotionEasing::Linear,duration:1.0,up_duration:None,touch:None,independent:true,
        all_states:false,disabled:false,position_tracks:&[],cycles:&[],time_cycles:&[],
        keys:&[],
        custom_tracks:&[MotionCustomTrack {target:"",name:"cameraDistance",linear:true,start:None,end:None,
            keys:&[(0.0,MotionCustomValue::Float(1280.0)),(1.0,MotionCustomValue::Float(2560.0))]},
            MotionCustomTrack {target:"",name:"setRotationY",linear:true,start:None,end:None,
            keys:&[(0.0,MotionCustomValue::Float(60.0)),(1.0,MotionCustomValue::Float(60.0))]}],
        path_arc:MotionPathArc::Unspecified,margins:[None;6],width:None,height:None,alpha:None,visibility:None };
    let mut state=LayoutState::default();state.install_motion_transitions("motion",Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion",false);
    state.install_motion_view_transitions("motion",Box::leak(Box::new([transition])));
    assert!(state.run_motion_view_transition("motion","nested_camera"));
    let bounds=Rect{x:0.0,y:0.0,width:348.0,height:220.0};let mut ui=Ui::default();
    for time in [1.0,1.5] {
        let commands=ui.frame(Input{time,..Input::default()},bounds,0.0,
            |frame| {edge.start.render(frame,bounds,&mut state);});
        if time==1.5 {
            assert!((state.view_camera_distance("moving")-1920.0).abs()<0.01);
            assert!(commands.iter().any(|c| matches!(c,DrawCommand::PushProjective {matrix}
                if (matrix[2][0]-60.0_f32.to_radians().sin()/864.0).abs()<0.00001)),"{commands:?}");
        }
    }
}

#[test]
fn zero_frequency_custom_time_cycle_schedules_frames_for_nonzero_amplitude() {
    use bhoo::android_xml::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionProperty, MotionWave};
    const KEYS: &[MotionCycleKey] = &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(4.0),
        period: 0.0, offset: 2.0, phase: 0.0 }];
    for custom in [false, true] {
        let mut edge = fixture::first_transition();
        edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0; edge.scene.cycles = &[];
        let property = if custom { MotionProperty::Custom("cycle_value") } else { MotionProperty::TranslationX };
        edge.scene.time_cycles = Box::leak(Box::new([MotionCycleTrack { target: "moving", property, wave: MotionWave::Sin, linear: false, keys: KEYS }]));
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", 0.5);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for time in [1.0, 1.1] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
            if custom { assert_eq!(state.motion_custom_value("motion", "moving", "cycle_value"), Some(MotionCustomValue::Float(2.0))); }
            assert_eq!(ui.next_wakeup().is_some(), custom, "custom {custom}, time {time}");
        }
        ui.motion_preference = MotionPreference::Reduced;
        ui.frame(Input { time: 1.2, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(ui.next_wakeup().is_none());
    }
}

#[test]
fn cycle_and_time_cycle_extrapolate_outside_their_key_range() {
    use bhoo::android_xml::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionProperty, MotionWave};
    const KEYS: &[MotionCycleKey] = &[
        MotionCycleKey { progress: 0.25, amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 3.0, phase: 0.0 },
        MotionCycleKey { progress: 0.75, amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 5.0, phase: 0.0 },
    ];
    let mut edge = fixture::first_transition();
    edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0;
    edge.scene.cycles = &[MotionCycleTrack { target: "moving", property: MotionProperty::Custom("cycle_offset"), wave: MotionWave::Sin, linear: true, keys: KEYS }];
    edge.scene.time_cycles = &[MotionCycleTrack { target: "moving", property: MotionProperty::Custom("time_offset"), wave: MotionWave::Sin, linear: true, keys: KEYS }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, progress, expected) in [(1.0, 0.0, 2.0), (1.1, 0.5, 4.0), (1.2, 1.0, 6.0)] {
        state.set_motion_progress("motion", progress);
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert_eq!(state.motion_custom_value("motion", "moving", "cycle_offset"), Some(MotionCustomValue::Float(expected)));
        assert_eq!(state.motion_custom_value("motion", "moving", "time_offset"), Some(MotionCustomValue::Float(expected)));
    }
}

#[test]
fn independent_view_transition_with_unset_duration_runs_backwards() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionEasing, MotionPathArc, MotionViewTransition};
    for target in ["moving", "motion", "nested_target"] {
    for linear in [false, true] {
    let transition = MotionViewTransition {
        id: "unset_duration", target: "moving", targets: &["moving"],
        if_tag_set: None, if_tag_not_set: None, sets_tag: Some("completed"), clears_tag: None,
        shared_value: None, easing: if linear { MotionEasing::Linear } else { MotionEasing::EaseInOut }, duration: -0.001, up_duration: None,
        touch: None, independent: true, all_states: false, disabled: false,
        position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[],
        custom_tracks: &[MotionCustomTrack { target: "", name: "value", linear: true, start: None, end: None,
            keys: &[(0.0, MotionCustomValue::Float(2.0)), (1.0, MotionCustomValue::Float(10.0))] }],
        path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: None, height: None, alpha: None, visibility: None,
    };
    let mut state = LayoutState::default();
    if target == "nested_target" { nested_view_fixture::install_motion_scenes(&mut state); }
    else { fixture::install_motion_scenes(&mut state); }
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    assert!(state.run_motion_view_transition_on_children("motion", "unset_duration", &[target]));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let expected = if linear { [2.0, -2.0, -6.0] } else { [2.0, 6.0, 10.0] };
    for (time, expected) in [1.0, 1.0005, 1.001].into_iter().zip(expected) {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { if target == "nested_target" { nested_view_fixture::LAYOUT.render(frame, bounds, &mut state); }
                else { fixture::LAYOUT.render(frame, bounds, &mut state); } });
        let Some(MotionCustomValue::Float(value)) = state.motion_custom_value("motion", target, "value") else { panic!("missing custom value for {target}") };
        assert!((value - expected).abs() < 0.01, "target {target}, time {time}: {value}");
        assert!(ui.next_wakeup().is_some());
        assert!(!state.motion_view_has_tag("motion", target, "completed"));
    }
    }
    }
}

#[test]
fn independent_view_transition_with_negative_up_duration_keeps_reversing() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionEasing, MotionPathArc, MotionViewTouch, MotionViewTransition};
    let transition = MotionViewTransition {
        id: "negative_up", target: "moving", targets: &["moving"],
        if_tag_set: None, if_tag_not_set: None, sets_tag: Some("completed"), clears_tag: None,
        shared_value: None, easing: MotionEasing::EaseInOut, duration: 1.0, up_duration: Some(-0.5),
        touch: Some(MotionViewTouch::DownUp), independent: true, all_states: false, disabled: false,
        position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[],
        custom_tracks: &[MotionCustomTrack { target: "", name: "value", linear: true, start: None, end: None,
            keys: &[(0.0, MotionCustomValue::Float(2.0)), (1.0, MotionCustomValue::Float(10.0))] }],
        path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: None, height: None, alpha: None, visibility: None,
    };
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    assert!(state.run_motion_view_transition_on_children("motion", "negative_up", &["moving"]));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, released, expected) in [(1.0, false, 2.0), (1.5, false, 6.0), (1.5, true, 6.0), (2.0, false, 6.0), (2.25, false, 2.0)] {
        ui.frame(Input { time, released, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let Some(MotionCustomValue::Float(value)) = state.motion_custom_value("motion", "moving", "value") else { panic!("missing custom value") };
        assert!((value - expected).abs() < 0.01, "time {time}: {value}");
        assert!(ui.next_wakeup().is_some());
        assert!(!state.motion_view_has_tag("motion", "moving", "completed"));
    }
}

#[test]
fn explicit_independent_view_transition_uses_first_eligible_supplied_view() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionEasing, MotionPathArc, MotionViewTransition};
    let transition = MotionViewTransition {
        id: "choose", target: "moving", targets: &["moving", "marker"],
        if_tag_set: Some("ready"), if_tag_not_set: None, sets_tag: None, clears_tag: None,
        shared_value: None, easing: MotionEasing::Linear, duration: 1.0, up_duration: None,
        touch: None, independent: true, all_states: false, disabled: false,
        position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[],
        custom_tracks: &[MotionCustomTrack { target: "", name: "chosen", linear: true, start: None, end: None,
            keys: &[(0.0, MotionCustomValue::Float(2.0)), (1.0, MotionCustomValue::Float(10.0))] }],
        path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: None, height: None, alpha: None, visibility: None,
    };
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    state.set_motion_view_tag("motion", "marker", "ready", true);
    state.set_motion_view_tag("motion", "moving", "ready", true);
    assert!(state.run_motion_view_transition_on_children("motion", "choose", &["unknown", "marker", "moving"]));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for time in [1.0, 1.5] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.motion_custom_value("motion", "marker", "chosen"), Some(MotionCustomValue::Float(6.0)));
    assert_eq!(state.motion_custom_value("motion", "moving", "chosen"), None);
}

#[test]
fn independent_view_transition_path_rotation_tracks_its_own_path() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionPositionKey, MotionPositionMode, MotionPositionTrack, MotionProperty, MotionPropertyTrack, MotionViewTransition};
    let transition = MotionViewTransition {
        id: "path_rotate", target: "moving", targets: &["moving"],
        if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None,
        shared_value: None, easing: MotionEasing::Linear, duration: 1.0, up_duration: None,
        touch: None, independent: true, all_states: false, disabled: false,
        position_tracks: &[MotionPositionTrack { target: "", start_easing: None, linear: true,
            keys: &[MotionPositionKey { time: 0.5, mode: MotionPositionMode::Parent, arc: MotionPathArc::Unspecified,
                easing: None, x: Some(0.5), y: Some(12.0 / 168.0), width: None, height: None }] }],
        cycles: &[], time_cycles: &[], custom_tracks: &[],
        keys: &[MotionPropertyTrack { target: "", property: MotionProperty::PathRotate, linear: true, keys: &[(0.0, 30.0), (1.0, 30.0)] }],
        path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: None, height: None, alpha: None, visibility: None,
    };
    let mut state = LayoutState::default();
    let mut edge = fixture::first_transition();
    edge.scene.pivot_targets = &[];
    edge.scene.path_rotations = &[];
    edge.scene.property_tracks = &[];
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    assert!(state.run_motion_view_transition("motion", "path_rotate"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, angle) in [(1.0, None), (1.25, Some(30.0_f32)), (1.75, Some(210.0_f32))] {
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
        if let Some(angle) = angle {
            assert!(commands.iter().any(|command| matches!(command,
                DrawCommand::PushTransform { rotation_rad, .. } if (rotation_rad.sin() - angle.to_radians().sin()).abs() < 0.002 && (rotation_rad.cos() - angle.to_radians().cos()).abs() < 0.002)), "time {time}: {commands:?}");
        }
    }
}

#[test]
fn independent_path_rotation_overrides_scene_rotation() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing,
        MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition, MotionWave};
    for mode in 0..3 {
        let mut edge = fixture::first_transition();
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.pivot_targets = &[];
        edge.scene.path_rotations = &[];
        edge.scene.property_tracks = &[];
        edge.scene.custom_tracks = if mode == 0 { &[MotionCustomTrack { target: "moving", name: "rotation", linear: true,
            start: Some(MotionCustomValue::Float(20.0)), end: Some(MotionCustomValue::Float(20.0)), keys: &[] }] } else { &[] };
        let cycle = MotionCycleTrack { target: "moving", property: if mode == 1 { MotionProperty::Rotation }
            else { MotionProperty::Custom("rotation") }, wave: MotionWave::Sin, linear: true,
            keys: &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 80.0, phase: 0.0 }] };
        edge.scene.cycles = if mode > 0 { Box::leak(Box::new([cycle])) } else { &[] };
        edge.scene.time_cycles = &[];
        let transition = MotionViewTransition { id: "path", target: "moving", targets: &["moving"],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
            all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[],
            keys: &[MotionPropertyTrack { target: "moving", property: MotionProperty::PathRotate,
                linear: true, keys: &[(0.0, 60.0), (1.0, 60.0)] }], custom_tracks: &[],
            path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", 0.5);
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
        assert!(state.run_motion_view_transition("motion", "path"));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let commands = ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { rotation_rad, .. }
            if (*rotation_rad - 60.0_f32.to_radians()).abs() < 0.001)), "mode {mode}");
    }
}

#[test]
fn rotation_cycles_override_scene_path_rotation() {
    use bhoo::android_xml::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionPathArc,
        MotionProperty, MotionPropertyTrack, MotionViewTransition, MotionWave};
    for mode in 0..6 {
        let cycle = MotionCycleTrack { target: "moving", property: if mode % 2 == 0 { MotionProperty::Rotation }
            else { MotionProperty::Custom("Rotation") }, wave: MotionWave::Sin, linear: true,
            keys: &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 80.0, phase: 0.0 }] };
        let cycle = Box::leak(Box::new([cycle]));
        let mut edge = fixture::first_transition();
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.path_rotations = &[];
        edge.scene.property_tracks = &[MotionPropertyTrack { target: "moving", property: MotionProperty::PathRotate,
            linear: true, keys: &[(0.0, 15.0), (1.0, 15.0)] }];
        edge.scene.cycles = if mode < 2 { cycle } else { &[] };
        edge.scene.time_cycles = &[];
        let transition = MotionViewTransition { id: "rotation", target: "moving", targets: &["moving"],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
            all_states: false, disabled: false, position_tracks: &[],
            cycles: if (2..4).contains(&mode) { cycle } else { &[] },
            time_cycles: if mode >= 4 { cycle } else { &[] }, keys: &[], custom_tracks: &[],
            path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", 0.5);
        if mode >= 2 {
            state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
            assert!(state.run_motion_view_transition("motion", "rotation"));
        }
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let commands = ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
        let button = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { origin, rotation_rad, .. }
            if origin[0] >= button.bounds.x && origin[0] <= button.bounds.x + button.bounds.width
                && (*rotation_rad - 80.0_f32.to_radians()).abs() < 0.001)), "mode {mode}");
    }
}

#[test]
fn independent_view_transition_animates_pivot_keys() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition};
    let transition = MotionViewTransition {
        id: "pivot", target: "moving", targets: &["moving"],
        if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None,
        shared_value: None, easing: MotionEasing::Linear, duration: 1.0, up_duration: None,
        touch: None, independent: true, all_states: false, disabled: false,
        position_tracks: &[], cycles: &[], time_cycles: &[], custom_tracks: &[],
        keys: &[
            MotionPropertyTrack { target: "", property: MotionProperty::PivotX, linear: true, keys: &[(0.5, 10.0)] },
            MotionPropertyTrack { target: "", property: MotionProperty::PivotY, linear: true, keys: &[(0.5, 20.0)] },
            MotionPropertyTrack { target: "", property: MotionProperty::Rotation, linear: true, keys: &[(0.5, 30.0)] },
        ],
        path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: None, height: None, alpha: None, visibility: None,
    };
    let mut state = LayoutState::default();
    let mut edge = fixture::first_transition();
    edge.scene.pivot_targets = &[];
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    assert!(state.run_motion_view_transition("motion", "pivot"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for time in [1.0, 1.5] {
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
        if time == 1.5 {
            let button = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
            assert!(commands.iter().any(|command| matches!(command,
                DrawCommand::PushTransform { origin, rotation_rad, .. }
                if (origin[0] - button.bounds.x - 10.0).abs() < 0.001
                    && (origin[1] - button.bounds.y - 20.0).abs() < 0.001
                    && (*rotation_rad - 30.0_f32.to_radians()).abs() < 0.001)), "button {:?}, commands {:?}", button.bounds, commands);
        }
    }
}

#[test]
fn independent_view_transition_animates_custom_and_cycle_pivots() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing,
        MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition, MotionWave};
    for mode in 0..5 {
        let cycle = MotionCycleTrack { target: "moving", property: if mode == 1 || mode == 3 {
            MotionProperty::PivotX } else { MotionProperty::Custom("PivotX") }, wave: MotionWave::Sin, linear: true,
            keys: &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 20.0, phase: 0.0 }] };
        let cycle = Box::leak(Box::new([cycle]));
        let transition = MotionViewTransition { id: "pivot", target: "moving", targets: &["moving"],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
            all_states: false, disabled: false, position_tracks: &[],
            cycles: if mode == 1 || mode == 2 { cycle } else { &[] },
            time_cycles: if mode == 3 || mode == 4 { cycle } else { &[] },
            keys: &[MotionPropertyTrack { target: "moving", property: MotionProperty::Rotation, linear: true,
                keys: &[(0.0, 30.0), (1.0, 30.0)] }],
            custom_tracks: if mode == 0 { &[MotionCustomTrack { target: "moving", name: "PivotX", start: None, end: None,
                linear: true, keys: &[(0.0, MotionCustomValue::Float(20.0)), (1.0, MotionCustomValue::Float(20.0))] }] } else { &[] },
            path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let mut edge = fixture::first_transition();
        edge.scene.pivot_targets = &[];
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
        assert!(state.run_motion_view_transition("motion", "pivot"));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for time in [1.0, 1.5] {
            let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| {
                fixture::LAYOUT.render(frame, bounds, &mut state);
            });
            let button = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
            assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { origin, .. }
                if (origin[0] - button.bounds.x - 20.0).abs() < 0.001)), "mode {mode}, time {time}");
        }
    }
}

#[test]
fn independent_time_cycle_alone_applies_translation() {
    use bhoo::android_xml::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionPathArc, MotionProperty, MotionViewTransition, MotionWave};
    for target in ["", "marker"] {
        let mut ui = Ui::default();
        let mut state = LayoutState::default();
        fixture::install_motion_scenes(&mut state);
        state.set_motion_auto_transition_enabled("motion", false);
        let transition = MotionViewTransition {
            id: "time_only", target: "marker", targets: &["marker"],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None,
            shared_value: None, easing: MotionEasing::Linear, duration: 2.0, up_duration: None,
            touch: None, independent: true, all_states: false, disabled: false,
            position_tracks: &[], cycles: &[], custom_tracks: &[], keys: &[],
            time_cycles: Box::leak(Box::new([MotionCycleTrack { target, property: MotionProperty::TranslationY,
                wave: MotionWave::Sin, linear: true, keys: &[MotionCycleKey {
                    progress: 0.5, amplitude: MotionCustomValue::Float(8.0), period: 1.0, offset: 0.0, phase: 0.0,
                }] }])),
            path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: None, height: None, alpha: None, visibility: None,
        };
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
        assert!(state.run_motion_view_transition("motion", "time_only"));
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for (time, expected) in [(1.0, 0.0), (1.25, 8.0)] {
            let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| {
                fixture::LAYOUT.render(frame, bounds, &mut state);
            });
            if expected != 0.0 {
                assert!(commands.iter().any(|command| matches!(command,
                    DrawCommand::PushTransform { translate, .. } if (translate[1] - expected).abs() < 0.001)));
            }
        }
    }
}

#[test]
fn motion_elevation_key_changes_the_child_shadow() {
    use bhoo::android_xml::{MotionProperty, MotionPropertyTrack};

    for property in [MotionProperty::Elevation, MotionProperty::TranslationZ] {
    let mut edge = fixture::first_transition();
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.property_tracks = Box::leak(Box::new([MotionPropertyTrack {
        target: "marker",
        property,
        linear: true,
        keys: &[(0.5, 6.0)],
    }]));
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (progress, expected) in [(0.0, false), (0.5, true), (1.0, false)] {
        state.set_motion_progress("motion", progress);
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
        let has_marker_shadow = commands.iter().any(|command| matches!(command,
            DrawCommand::Shadow { bounds, .. } if bounds.width == 26.0 && bounds.height == 23.0));
        assert_eq!(has_marker_shadow, expected, "marker shadow at {progress}");
    }
    }
}

#[test]
fn motion_elevation_changes_sibling_drawing_order() {
    use bhoo::android_xml::{MotionProperty, MotionPropertyTrack};
    let mut edge = fixture::first_transition();
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.property_tracks = &[
        MotionPropertyTrack { target: "moving", property: MotionProperty::TranslationZ, linear: true, keys: &[(0.5, 6.0)] },
        MotionPropertyTrack { target: "marker", property: MotionProperty::TranslationZ, linear: true, keys: &[(1.0, -6.0)] },
    ];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut ui = Ui::default();
    for (progress, moving_last) in [(0.0, false), (0.5, true), (1.0, true)] {
        state.set_motion_progress("motion", progress);
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
        let button = commands.iter().position(|command| matches!(command,
            DrawCommand::Text { text, .. } if text.as_ref() == "Tap me")).unwrap();
        let marker = commands.iter().position(|command| matches!(command,
            DrawCommand::RoundedRect { color, .. } if *color == bhoo::Color(224, 135, 52, 255))).unwrap();
        assert_eq!(button > marker, moving_last);
    }
}

#[test]
fn material_button_default_elevation_affects_motion_drawing_order() {
    use bhoo::android_xml::AndroidTheme;
    let mut edge = fixture::first_transition();
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.property_tracks = &[];
    let mut state = LayoutState::default();
    state.theme_style = AndroidTheme::MaterialLight;
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut ui = Ui::default();
    let commands = ui.frame(Input::default(), bounds, 0.0, |frame| {
        fixture::LAYOUT.render(frame, bounds, &mut state);
    });
    let button = commands.iter().position(|command| matches!(command,
        DrawCommand::Text { text, .. } if text.as_ref().eq_ignore_ascii_case("Tap me"))).unwrap();
    let marker = commands.iter().position(|command| matches!(command,
        DrawCommand::RoundedRect { color, .. } if *color == bhoo::Color(224, 135, 52, 255))).unwrap();
    assert!(button > marker);
}

#[test]
fn motion_depth_routes_click_to_the_top_child() {
    use bhoo::android_xml::{MotionProperty, MotionPropertyTrack};
    let mut edge = fixture::first_transition();
    let mut children = edge.start.children.to_vec();
    let moving = children.iter().find(|child| child.id == "moving").unwrap().clone();
    let marker = children.iter_mut().find(|child| child.id == "marker").unwrap();
    marker.width = moving.width;
    marker.height = moving.height;
    marker.margin = moving.margin;
    marker.margin_relative = moving.margin_relative;
    marker.relative_rules = moving.relative_rules;
    marker.clickable = true;
    let children = Box::leak(children.into_boxed_slice());
    let mut start = *edge.start;
    start.children = children;
    edge.start = Box::leak(Box::new(start));
    let mut end = *edge.scene.end;
    end.children = children;
    edge.scene.end = Box::leak(Box::new(end));
    edge.scene.position_tracks = &[];
    edge.scene.path_arc = bhoo::android_xml::MotionPathArc::None;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.property_tracks = &[MotionPropertyTrack {
        target: "moving", property: MotionProperty::TranslationZ, linear: true, keys: &[(0.5, 6.0)],
    }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut ui = Ui::default();
    for (progress, translation, scale, expected) in [(0.0, 0.0, 1.0, "marker"), (0.5, 0.0, 1.0, "moving"), (0.0, 150.0, 1.0, "moving"), (0.0, 0.0, 0.0, "moving"), (0.0, 0.0, -1.0, "marker")] {
        state.view_scale.insert("marker".into(), [scale, scale]);
        state.view_translation.insert("marker".into(), [translation, 0.0]);
        state.set_motion_progress("motion", progress);
        let mut action = None;
        for (time, pressed, released) in [(1.0, true, false), (1.1, false, true)] {
            ui.frame(Input { time, pointer: Some([48.0, 36.0]), pressed, released, ..Input::default() }, bounds, 0.0, |frame| {
                action = fixture::LAYOUT.render(frame, bounds, &mut state);
            });
        }
        assert_eq!(action, Some(expected), "progress {progress}");
    }
}

#[test]
fn negative_translation_z_key_reduces_elevation_shadow() {
    use bhoo::android_xml::{MotionProperty, MotionPropertyTrack};
    let mut edge = fixture::first_transition();
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.property_tracks = &[
        MotionPropertyTrack { target: "marker", property: MotionProperty::Elevation, linear: true, keys: &[(0.0, 4.0), (1.0, 4.0)] },
        MotionPropertyTrack { target: "marker", property: MotionProperty::TranslationZ, linear: true, keys: &[(0.5, -4.0)] },
    ];
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (progress, expected) in [(0.0, true), (0.5, false), (1.0, true)] {
        state.set_motion_progress("motion", progress);
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
        let shadow = commands.iter().any(|command| matches!(command,
            DrawCommand::Shadow { bounds, .. } if bounds.width == 26.0 && bounds.height == 23.0));
        assert_eq!(shadow, expected, "marker shadow at {progress}");
    }
}

#[test]
fn swipe_preserves_velocity_history_for_an_independent_overlay() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition("motion", "nudge"));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 0.8, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    for (time, x, pressed) in [(1.0, 40.0, true), (1.2, 62.0, false), (1.25, 62.0, false)] {
        ui.frame(
            Input { time, pointer: Some([x, 100.0]), pressed, ..Input::default() },
            bounds,
            0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); },
        );
    }
    assert!((state.motion_progress("motion") - 0.1).abs() < 0.001);
    let [x, _] = state.motion_view_post_layout_velocity("motion", "marker", [0.0; 2], false).unwrap();
    assert!(x < -1.0, "reversing overlay velocity was {x}");
}

#[test]
fn rotational_release_projects_angular_velocity_toward_end() {
    use bhoo::android_xml::MotionSwipeDirection;
    let mut edge = fixture::first_transition();
    let mut swipe = edge.scene.swipe.unwrap();
    swipe.direction = MotionSwipeDirection::Clockwise;
    edge.scene.swipe = Some(swipe);
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, angle, pressed, released) in [(1.0, 0.0_f32, true, false), (2.0, 144.0, false, false), (2.05, 144.9, false, true)] {
        let (sin, cos) = angle.to_radians().sin_cos();
        ui.frame(Input { time, pointer: Some([174.0 + 80.0 * cos, 110.0 + 80.0 * sin]), pressed, released, ..Input::default() }, bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
    }
    assert!((state.motion_progress("motion") - 0.4).abs() < 0.001);
    assert_eq!(state.motion_target_progress("motion"), Some(1.0));
}

#[test]
fn rotational_release_velocity_uses_the_short_arc_across_the_left_axis() {
    use bhoo::android_xml::MotionSwipeDirection;

    let mut edge = fixture::first_transition();
    let mut swipe = edge.scene.swipe.unwrap();
    swipe.direction = MotionSwipeDirection::Clockwise;
    edge.scene.swipe = Some(swipe);
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, angle, pressed, released) in [
        (1.0, 63.0_f32, true, false), (2.0, 171.0, false, false), (2.05, 191.0, false, true),
    ] {
        let (sin, cos) = angle.to_radians().sin_cos();
        ui.frame(
            Input {
                time, pointer: Some([174.0 + 80.0 * cos, 110.0 + 80.0 * sin]),
                pressed, released, ..Input::default()
            },
            bounds,
            0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); },
        );
    }
    assert!((state.motion_progress("motion") - 0.3).abs() < 0.001);
    assert_eq!(state.motion_target_progress("motion"), Some(1.0));
}

#[test]
fn directional_release_holds_when_projection_lands_exactly_on_the_endpoint() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 256.0 };
    for (time, x, pressed, released) in [
        (1.0, 40.0, true, false), (2.0, 104.0, false, false), (2.0625, 140.0, false, true),
    ] {
        ui.frame(
            Input { time, pointer: Some([x, 100.0]), pressed, released, ..Input::default() },
            bounds,
            0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); },
        );
    }
    assert_eq!(state.motion_progress("motion"), 0.25);
    assert_eq!(state.motion_target_progress("motion"), Some(0.25));
}

#[test]
fn directional_swipe_release_uses_final_pointer_velocity_without_seeking() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, x, pressed, released) in [
        (1.0, 40.0, true, false), (2.0, 106.0, false, false), (2.05, 126.0, false, true),
    ] {
        ui.frame(
            Input { time, pointer: Some([x, 100.0]), pressed, released, ..Input::default() },
            bounds,
            0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); },
        );
    }
    assert!((state.motion_progress("motion") - 0.3).abs() < 0.001);
    assert_eq!(state.motion_target_progress("motion"), Some(1.0));
}

#[test]
fn directional_swipe_anchor_uses_local_easing_without_quantizing_the_derivative() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionPositionTrack, MotionQuantizer, MotionSwipeRelease, MotionSwipeSide};

    let mut edge = fixture::first_transition();
    let mut swipe = edge.scene.swipe.unwrap();
    swipe.anchor = Some("moving");
    swipe.side = MotionSwipeSide::Left;
    swipe.release = MotionSwipeRelease::Decelerate;
    edge.scene.swipe = Some(swipe);
    edge.scene.easing = MotionEasing::EaseIn;
    edge.scene.path_arc = MotionPathArc::None;
    edge.scene.stagger = 0.5;
    edge.scene.position_tracks = &[MotionPositionTrack {
        target: "moving",
        start_easing: Some(MotionEasing::EaseIn),
        linear: true,
        keys: &[],
    }];
    edge.scene.quantizers = &[MotionQuantizer {
        target: "moving",
        steps: 4,
        phase: 0.0,
        easing: None,
    }];

    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.25);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, x, pressed) in [(1.0, 40.0, true), (1.1, 73.0, false)] {
        ui.frame(
            Input { time, pointer: Some([x, 36.0]), pressed, ..Input::default() },
            bounds,
            0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); },
        );
    }
    // A 132 px layout span has a 66 px/progress slope at raw position 0.25
    // under the local quadratic ease-in. A 33 px drag therefore adds 0.5.
    let progress = state.motion_progress("motion");
    assert!((progress - 0.75).abs() < 0.001, "progress was {progress}");
    ui.frame(
        Input { time: 1.15, pointer: Some([75.0, 36.0]), released: true, ..Input::default() },
        bounds,
        0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); },
    );
    let velocity = 40.0_f32 / 198.0;
    let stop = 0.75 + velocity.powi(2) / (2.0 * swipe.max_acceleration);
    assert_eq!(state.motion_target_progress("motion"), Some(1.0));
    ui.frame(Input { time: 2.0, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion") - stop).abs() < 0.001);
    assert!(ui.next_wakeup().is_some());
}

#[test]
fn abstract_click_at_its_destination_shadows_concrete_listener() {
    use bhoo::android_xml::{MotionClick, MotionClickAction, Node};
    let mut edge = fixture::first_transition();
    edge.start = Box::leak(Box::new(Node { clickable: true, ..*edge.start }));
    edge.scene.on_click = &[MotionClick { target: "motion", action: MotionClickAction::JumpToEnd }];
    let edges = Box::leak(Box::new([edge]));
    for (abstract_click, expected) in [(false, 1.0), (true, 0.0)] {
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", edges);
        if abstract_click { state.install_motion_abstract_click("motion", "motion", edge.start_state); }
        state.set_motion_auto_transition_enabled("motion", false);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for (time, pressed, released) in [(1.0, false, false), (1.1, true, false), (1.2, false, true)] {
            ui.frame(Input { time, pointer: Some([5.0, 5.0]), pressed, released, ..Input::default() },
                bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        }
        assert_eq!(state.motion_progress("motion"), expected);
    }
}

#[test]
fn inserted_state_abstract_click_uses_each_listeners_own_template() {
    let mut edges = fixture::transitions().to_vec();
    let template = *edges.iter().find(|edge| edge.end_state == "settled" && edge.scene.duration == 0.9).unwrap();
    let first = edges.len();
    edges.push(bhoo::android_xml::MotionTransition { scene: bhoo::android_xml::MotionScene { duration: 0.2, ..template.scene }, ..template });
    let second = edges.len();
    edges.push(bhoo::android_xml::MotionTransition { scene: bhoo::android_xml::MotionScene { duration: 0.8, ..template.scene }, ..template });
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(edges.into_boxed_slice()));
    state.install_motion_abstract_click("motion", "nested", "settled");
    assert!(state.install_motion_abstract_click_template("motion", "nested", first));
    state.install_motion_abstract_click("motion", "moving", "settled");
    assert!(state.install_motion_abstract_click_template("motion", "moving", second));
    state.set_motion_auto_transition_enabled("motion", false);
    let set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(state.insert_motion_constraint_set("motion", "runtime", "compact", set));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, point, expected) in [(1.0, [300.0, 180.0], 0.2), (3.0, [32.0, 36.0], 0.8), (5.0, [300.0, 180.0], 0.2)] {
        assert!(state.set_motion_state("motion", "runtime"));
        for (t, pressed, released) in [(time, false, false), (time+0.1, true, false), (time+0.2, false, true)] {
            ui.frame(Input { time: t, pointer: Some(point), pressed, released, ..Input::default() },
                bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        }
        assert_eq!(state.motion_transition_duration("motion"), Some(expected));
    }
}

#[test]
fn abstract_transition_click_starts_from_inserted_constraint_set() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    let template = fixture::transitions().iter().position(|edge| edge.end_state == "settled" && edge.scene.duration == 0.9).unwrap();
    assert!(state.install_motion_transition_template("motion", Some("settled"), template));
    state.set_motion_auto_transition_enabled("motion", false);
    let set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(state.insert_motion_constraint_set("motion", "runtime", "compact", set));
    assert!(state.set_motion_state("motion", "runtime"));
    assert_eq!(state.motion_current_state("motion"), Some("runtime"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, pressed, released) in [(1.0, false, false), (1.1, true, false), (1.2, false, true)] {
        ui.frame(Input { time, pointer: Some([300.0, 180.0]), pressed, released, ..Input::default() },
            bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.motion_target_progress("motion"), Some(1.0));
    assert_eq!(state.motion_transition_duration("motion"), Some(0.9), "state {:?} progress {:?} active {:?}", state.motion_current_state("motion"), state.motion_progress("motion"), state.active_motion_transition("motion"));
    for time in [1.3, 2.4] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.motion_current_state("motion"), Some("settled"));
}

#[test]
fn abstract_transition_root_click_retargets_during_motion() {
    use bhoo::android_xml::Node;
    let edges: Vec<_> = fixture::transitions().iter().copied().map(|mut edge| {
        edge.start = Box::leak(Box::new(Node { clickable: true, ..*edge.start }));
        edge
    }).collect();
    let mut ui = Ui::default(); let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(edges.into_boxed_slice()));
    state.install_motion_abstract_click("motion", "motion", "settled");
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.5);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, pressed, released) in [(1.0,false,false),(1.1,true,false),(1.2,false,true)] {
        ui.frame(Input { time, pointer: Some([5.0,5.0]), pressed, released, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.active_motion_transition("motion"), Some(""));
    for time in [1.3, 2.4] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.motion_current_state("motion"), Some("settled"));
}

#[test]
fn abstract_transition_click_retargets_from_in_flight_state() {
    let mut ui = Ui::default(); let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.5);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, pressed, released) in [(1.0,false,false),(1.1,true,false),(1.2,false,true)] {
        ui.frame(Input { time, pointer: Some([300.0,180.0]), pressed, released, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.active_motion_transition("motion"), Some(""));
    assert_eq!(state.motion_current_state("motion"), None);
    for time in [1.3, 2.4] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.motion_current_state("motion"), Some("settled"));
}

#[test]
fn destination_template_click_plays_its_generated_edge() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, pressed, released) in [
        (1.0, true, false), (1.1, false, true), (1.2, false, false), (1.65, false, false),
    ] {
        ui.frame(
            Input { time, pressed, released, pointer: Some([300.0, 180.0]), ..Input::default() },
            bounds,
            0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); },
        );
    }
    assert_eq!(state.active_motion_transition("motion"), Some(""));
    assert_eq!(state.motion_transition_duration("motion"), Some(0.9));
    assert!((state.motion_progress("motion") - 0.5).abs() < 0.001);
    ui.frame(Input { time: 2.2, ..Input::default() }, bounds, 0.0, |frame| {
        fixture::LAYOUT.render(frame, bounds, &mut state);
    });
    assert_eq!(state.motion_current_state("motion"), Some("settled"));
}

#[test]
fn click_selects_an_incident_transition_with_an_eligible_listener() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "spring"));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, pressed, released) in [(1.0, true, false), (1.1, false, true)] {
        ui.frame(
            Input { time, pressed, released, pointer: Some([48.0, 36.0]), ..Input::default() },
            bounds,
            0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); },
        );
    }
    assert_ne!(state.active_motion_transition("motion"), Some("spring"));
    assert_eq!(state.motion_target_progress("motion"), Some(1.0));
}

#[test]
fn motion_can_play_to_an_interior_progress_and_hold() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.animate_motion_progress("motion", 0.4));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 0.0), (1.14, 0.2), (1.35, 0.4), (2.0, 0.4)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
        assert!((state.motion_progress("motion") - expected).abs() < 0.001);
        assert_eq!(state.motion_target_progress("motion"), Some(0.4));
    }
}

#[test]
fn programmatic_touch_stop_retains_spring_engine_clock() {
    use bhoo::android_xml::{MotionSpringConfig, MotionSwipeRelease};
    let mut edge = fixture::first_transition();
    edge.scene.swipe.as_mut().unwrap().spring = Some(MotionSpringConfig { mass: 1.0, stiffness: 100.0,
        damping: 5.0, threshold: 0.001, bounce_start: false, bounce_end: true });
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.6);
    assert!(state.spring_motion_to("motion", 1.0, 0.0, 0.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for time in [0.016, 0.033, 0.083] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    let before = state.motion_progress("motion");
    assert!((before - 0.713787436).abs() < 0.0002);
    assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Stop, 1.0, 0.0, 0.083));
    ui.frame(Input { time: 0.099, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion") - before).abs() < 0.0001);
    ui.frame(Input { time: 0.115, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion") - 0.754321039).abs() < 0.0002);
}

#[test]
fn touch_stop_preserves_spring_destination_when_goal_changes() {
    use bhoo::android_xml::{MotionSpringConfig, MotionSwipeRelease};
    let mut edge = fixture::first_transition();
    edge.scene.swipe.as_mut().unwrap().spring = Some(MotionSpringConfig { mass: 1.0, stiffness: 100.0,
        damping: 5.0, threshold: 0.001, bounce_start: false, bounce_end: true });
    edge.scene.time_cycles = &[]; edge.scene.cycles = &[];
    let edges = Box::leak(Box::new([edge]));
    let mut states = [LayoutState::default(), LayoutState::default()];
    let mut uis = [Ui::default(), Ui::default()];
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (state, ui) in states.iter_mut().zip(uis.iter_mut()) {
        state.install_motion_transitions("motion", edges);
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", 0.6);
        assert!(state.spring_motion_to("motion", 1.0, 0.0, 0.0));
        for time in [0.016, 0.033, 0.083] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |f| { fixture::LAYOUT.render(f, bounds, state); });
        }
    }
    assert!(states[0].touch_animate_motion_to("motion", MotionSwipeRelease::Stop, 1.0, 0.0, 0.083));
    assert!(states[1].touch_animate_motion_to("motion", MotionSwipeRelease::Stop, 0.8, 0.0, 0.083));
    for time in [0.099, 0.115, 0.15] {
        for (state, ui) in states.iter_mut().zip(uis.iter_mut()) {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |f| { fixture::LAYOUT.render(f, bounds, state); });
        }
        assert!((states[0].motion_progress("motion") - states[1].motion_progress("motion")).abs() < 0.00001);
        assert_eq!(states[1].motion_target_progress("motion"), Some(0.8));
    }
    assert!(states[1].motion_progress("motion") > 0.8);
    for step in 1..=800 {
        let time = 0.15 + f64::from(step) * 0.016;
        for (state, ui) in states.iter_mut().zip(uis.iter_mut()) {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |f| { fixture::LAYOUT.render(f, bounds, state); });
        }
    }
    assert!((states[1].motion_progress("motion") - 1.0).abs() < 0.00001);
    assert_eq!(states[1].motion_target_progress("motion"), Some(0.8));
    assert!(uis[1].next_wakeup().is_some());
}

#[test]
fn programmatic_touch_stop_restarts_retained_deceleration() {
    use bhoo::android_xml::MotionSwipeRelease;
    let mut edge = fixture::first_transition();
    let swipe = edge.scene.swipe.as_mut().unwrap();
    swipe.spring = None;
    swipe.max_acceleration = 1.0;
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.5);
    assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Decelerate, 1.0, -0.2, 0.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 0.1, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    let before = state.motion_progress("motion");
    assert!((before - 0.485).abs() < 0.0001);
    assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Stop, 1.0, 0.0, 0.1));
    ui.frame(Input { time: 0.2, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion") - before).abs() < 0.0001);
    assert_eq!(state.motion_target_progress("motion"), Some(1.0));
}

#[test]
fn programmatic_touch_stop_restarts_retained_completion_interpolator() {
    use bhoo::android_xml::MotionSwipeRelease;
    let mut edge = fixture::first_transition();
    let swipe = edge.scene.swipe.as_mut().unwrap();
    swipe.spring = None;
    swipe.max_acceleration = 1.0;
    swipe.max_velocity = 2.0;
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.5);
    assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Auto, 1.0, -0.2, 0.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 0.2, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    let before = state.motion_progress("motion");
    assert!((before - 0.48).abs() < 0.0001);
    assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Stop, 1.0, 0.0, 0.2));
    ui.frame(Input { time: 0.4, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion") - before).abs() < 0.0001);
}

#[test]
fn touch_stop_retains_completion_endpoint_with_uncrossed_reported_goal() {
    use bhoo::android_xml::MotionSwipeRelease;
    for (start,end,goal,velocity) in [(0.2,0.7,1.0,0.2),(0.8,0.3,0.0,-0.2),
        (0.2,0.7,0.0,0.2),(0.8,0.3,1.0,-0.2)] {
        let mut edge=fixture::first_transition();let swipe=edge.scene.swipe.as_mut().unwrap();
        swipe.spring=None;swipe.max_acceleration=1.0;swipe.max_velocity=2.0;
        edge.scene.time_cycles=&[];edge.scene.cycles=&[];
        let mut state=LayoutState::default();state.install_motion_transitions("motion",Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion",false);state.set_motion_progress("motion",start);
        assert!(state.touch_animate_motion_to("motion",MotionSwipeRelease::Auto,end,velocity,0.0));
        let bounds=Rect{x:0.0,y:0.0,width:348.0,height:220.0};let mut ui=Ui::default();
        ui.frame(Input{time:0.1,..Input::default()},bounds,0.0,|f| {fixture::LAYOUT.render(f,bounds,&mut state);});
        assert!(state.touch_animate_motion_to("motion",MotionSwipeRelease::Stop,goal,0.0,0.1));
        ui.frame(Input{time:0.1,..Input::default()},bounds,0.0,|f| {fixture::LAYOUT.render(f,bounds,&mut state);});
        assert!((state.motion_progress("motion")-start).abs()<0.0001);
        ui.frame(Input{time:10.0,..Input::default()},bounds,0.0,|f| {fixture::LAYOUT.render(f,bounds,&mut state);});
        assert!((state.motion_progress("motion")-end).abs()<0.0001);
        assert_eq!(state.motion_target_progress("motion"),Some(goal));
        assert!(ui.next_wakeup().is_some());
        state.set_motion_progress("motion",end);
        ui.frame(Input{time:11.0,..Input::default()},bounds,0.0,|f| {fixture::LAYOUT.render(f,bounds,&mut state);});
        assert!(ui.next_wakeup().is_none());
    }
}

#[test]
fn retained_completion_and_spring_hold_when_sample_lands_exactly_on_new_goal() {
    use bhoo::android_xml::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionProperty, MotionSpringConfig, MotionSwipeRelease, MotionWave};
    const KEYS: &[MotionCycleKey] = &[MotionCycleKey { progress: 0.5,
        amplitude: MotionCustomValue::Float(1.0), period: 1.0, offset: 0.0, phase: 0.0 }];
    for cycle in [false, true] { for spring in [false, true] {
        let mut edge = fixture::first_transition();
        let swipe = edge.scene.swipe.as_mut().unwrap();
        swipe.spring = spring.then_some(MotionSpringConfig { mass: 1.0, stiffness: 100.0, damping: 5.0,
            threshold: 0.001, bounce_start: false, bounce_end: false });
        swipe.max_acceleration = 1.0; swipe.max_velocity = 2.0;
        edge.scene.cycles = &[];
        edge.scene.time_cycles = if cycle { &[MotionCycleTrack { target: "moving", property: MotionProperty::TranslationX,
            wave: MotionWave::Sin, linear: true, keys: KEYS }] } else { &[] };
        let edges = Box::leak(Box::new([edge]));
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let prepare = || {
            let mut state = LayoutState::default();
            state.install_motion_transitions("motion", edges);
            state.set_motion_auto_transition_enabled("motion", false);
            state.set_motion_progress("motion", 0.2);
            assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Auto, 0.9, 0.2, 0.0));
            state
        };
        let mut reference = prepare();
        let mut reference_ui = Ui::default();
        reference_ui.frame(Input { time: 0.083, ..Input::default() }, bounds, 0.0,
            |f| { fixture::LAYOUT.render(f, bounds, &mut reference); });
        let goal = reference.motion_progress("motion");
        assert!(goal > 0.2 && goal < 0.9);
        let mut state = prepare();
        assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Stop, goal, 0.0, 0.0));
        let mut ui = Ui::default();
        for time in [0.083, 0.6, 1.0] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
            assert_eq!(state.motion_progress("motion"), goal);
            assert_eq!(state.motion_target_progress("motion"), Some(goal));
            assert_eq!(ui.next_wakeup().is_some(), cycle);
        }
    } }
}

#[test]
fn early_stoplogic_report_clamps_display_but_keeps_sampled_progress() {
    use bhoo::android_xml::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionProperty, MotionSwipeRelease, MotionWave};
    const KEYS: &[MotionCycleKey] = &[MotionCycleKey { progress: 0.5,
        amplitude: MotionCustomValue::Float(1.0), period: 1.0, offset: 0.0, phase: 0.0 }];
    for cycle in [false, true] {
    let mut edge = fixture::first_transition();
    edge.scene.cycles = &[];
    edge.scene.time_cycles = if cycle { &[MotionCycleTrack { target: "moving", property: MotionProperty::TranslationX,
        wave: MotionWave::Sin, linear: true, keys: KEYS }] } else { &[] };
    let swipe = edge.scene.swipe.as_mut().unwrap();
    swipe.spring = None; swipe.max_acceleration = 1.0; swipe.max_velocity = 0.3;
    let edges = Box::leak(Box::new([edge]));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut expected = LayoutState::default();
    expected.install_motion_transitions("motion", edges);
    expected.set_motion_auto_transition_enabled("motion", false);
    expected.set_motion_progress("motion", 0.7);
    let mut expected_ui = Ui::default();
    expected_ui.frame(Input { time: 0.6, ..Input::default() }, bounds, 0.0,
        |f| { fixture::LAYOUT.render(f, bounds, &mut expected); });
    let expected_bounds = expected_ui.semantics().iter().find(|n| &*n.label == "Tap me").unwrap().bounds;
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", edges);
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.8);
    assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Auto, 0.2, -0.2, 0.0));
    assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Stop, 0.7, 0.0, 0.0));
    let mut ui = Ui::default();
    for time in [0.6, 0.7] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
        let expected_progress = if cycle && time > 0.6 { 0.595 } else { 0.625 };
        assert!((state.motion_progress("motion") - expected_progress).abs() < 0.00001);
        assert_eq!(state.motion_target_progress("motion"), Some(0.7));
        let actual = ui.semantics().iter().find(|n| &*n.label == "Tap me").unwrap().bounds;
        if time == 0.6 || !cycle {
            assert!((actual.x - expected_bounds.x).abs() < 0.01 && (actual.y - expected_bounds.y).abs() < 0.01,
                "{actual:?} != {expected_bounds:?}");
        } else { assert_ne!(actual, expected_bounds); }
        assert_eq!(ui.next_wakeup().is_some(), cycle);
    }
    }
}

#[test]
fn touch_stop_crossed_completion_uses_unstopped_androidx_profile_position() {
    use bhoo::android_xml::MotionSwipeRelease;
    for (start, end, goal, velocity) in [(0.1, 0.95, 0.75, 0.2), (0.95, 0.1, 0.75, -0.2)] {
        let mut edge = fixture::first_transition();
        let swipe = edge.scene.swipe.as_mut().unwrap();
        swipe.spring = None; swipe.max_acceleration = 1.0; swipe.max_velocity = 2.0;
        edge.scene.time_cycles = &[]; edge.scene.cycles = &[];
        let edges = Box::leak(Box::new([edge]));
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let mut expected = LayoutState::default();
        expected.install_motion_transitions("motion", edges);
        expected.set_motion_auto_transition_enabled("motion", false);
        expected.set_motion_progress("motion", end);
        let mut expected_ui = Ui::default();
        expected_ui.frame(Input { time: 10.0, ..Input::default() }, bounds, 0.0,
            |f| { fixture::LAYOUT.render(f, bounds, &mut expected); });
        let expected_bounds = expected_ui.semantics().iter().find(|n| &*n.label == "Tap me").unwrap().bounds;
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", edges);
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", start);
        assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Auto, end, velocity, 0.0));
        let mut ui = Ui::default();
        ui.frame(Input { time: 0.1, ..Input::default() }, bounds, 0.0,
            |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
        assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Stop, goal, 0.0, 0.1));
        for time in [10.0, 11.0] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
            assert!((state.motion_progress("motion") - end).abs() < 0.0001);
            assert_eq!(state.motion_target_progress("motion"), Some(goal));
            let actual = ui.semantics().iter().find(|n| &*n.label == "Tap me").unwrap().bounds;
            assert!((actual.x - expected_bounds.x).abs() < 0.01, "{actual:?} != {expected_bounds:?}");
            assert!(ui.next_wakeup().is_some());
        }
        state.set_motion_progress("motion", goal);
        ui.frame(Input { time: 12.0, ..Input::default() }, bounds, 0.0,
            |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
        let actual = ui.semantics().iter().find(|n| &*n.label == "Tap me").unwrap().bounds;
        assert!((actual.x - expected_bounds.x).abs() > 0.01 || (actual.y - expected_bounds.y).abs() > 0.01
            || (actual.width - expected_bounds.width).abs() > 0.01 || (actual.height - expected_bounds.height).abs() > 0.01,
            "{actual:?} == {expected_bounds:?}");
    }
}

#[test]
fn deceleration_crossing_goal_keeps_sampled_progress_and_renders_goal() {
    use bhoo::android_xml::MotionSwipeRelease;
    for (start, velocity, sample_time) in [(0.4, 1.0, 0.5), (0.95, -1.0, 0.3)] {
        for restart in [false, true] {
            let mut edge = fixture::first_transition();
            let swipe = edge.scene.swipe.as_mut().unwrap();
            swipe.spring = None; swipe.max_acceleration = 1.0;
            edge.scene.time_cycles = &[]; edge.scene.cycles = &[];
            let edges = Box::leak(Box::new([edge]));
            let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
            let mut expected = LayoutState::default();
            expected.install_motion_transitions("motion", edges);
            expected.set_motion_auto_transition_enabled("motion", false);
            expected.set_motion_progress("motion", 0.75);
            let mut expected_ui = Ui::default();
            expected_ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0,
                |f| { fixture::LAYOUT.render(f, bounds, &mut expected); });
            let expected_bounds = expected_ui.semantics().iter().find(|n| &*n.label == "Tap me").unwrap().bounds;
            let mut state = LayoutState::default();
            state.install_motion_transitions("motion", edges);
            state.set_motion_auto_transition_enabled("motion", false);
            state.set_motion_progress("motion", start);
            assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Decelerate, 0.75, velocity, 0.0));
            let mut ui = Ui::default();
            if restart {
                ui.frame(Input { time: 0.05, ..Input::default() }, bounds, 0.0,
                    |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
                assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Stop, 0.75, 0.0, 0.05));
            }
            let time = sample_time + if restart { 0.05 } else { 0.0 };
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
            let elapsed = sample_time as f32;
            let raw = start + velocity * elapsed - 0.5 * velocity.signum() * elapsed * elapsed;
            assert!((state.motion_progress("motion") - raw).abs() < 0.0001);
            assert_eq!(state.motion_target_progress("motion"), Some(0.75));
            let actual = ui.semantics().iter().find(|n| &*n.label == "Tap me").unwrap().bounds;
            assert!((actual.x - expected_bounds.x).abs() < 0.01 && (actual.y - expected_bounds.y).abs() < 0.01,
                "{actual:?} != {expected_bounds:?}");
            assert!(ui.next_wakeup().is_none());
            ui.frame(Input { time: time + 1.0, ..Input::default() }, bounds, 0.0,
                |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
            assert!((state.motion_progress("motion") - raw).abs() < 0.0001);
            assert!(ui.next_wakeup().is_none());
        }
    }
}

#[test]
fn deceleration_endpoint_clamping_follows_sampled_velocity() {
    use bhoo::android_xml::MotionSwipeRelease;
    for (start, velocity, goal, expected_first, expected_last) in [
        (1.2, -0.2, 0.0, 1.185, 1.18), (-0.2, 0.2, 1.0, -0.185, -0.18),
    ] {
        let mut edge = fixture::first_transition();
        edge.scene.cycles = &[]; edge.scene.time_cycles = &[];
        let swipe = edge.scene.swipe.as_mut().unwrap();
        swipe.spring = None; swipe.max_acceleration = 1.0;
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", start);
        assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Decelerate, goal, velocity, 0.0));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for (time, expected) in [(0.1, expected_first), (0.3, expected_last)] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
            assert!((state.motion_progress("motion") - expected).abs() < 0.00001);
            assert_eq!(state.motion_target_progress("motion"), Some(goal));
        }
    }
    for (time, expected) in [(0.5, 1.0), (2.0, 1.4)] {
        let mut edge = fixture::first_transition();
        edge.scene.cycles = &[]; edge.scene.time_cycles = &[];
        let swipe = edge.scene.swipe.as_mut().unwrap();
        swipe.spring = None; swipe.max_acceleration = 1.0;
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", 0.9);
        assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Decelerate, 1.0, 1.0, 0.0));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
        assert!((state.motion_progress("motion") - expected).abs() < 0.00001,
            "time {time}: {}", state.motion_progress("motion"));
    }
}

#[test]
fn deceleration_reevaluates_after_boundary_when_goal_is_unmet() {
    use bhoo::android_xml::MotionSwipeRelease;
    for (start, velocity, goal, boundary, late) in [(0.9, 1.0, 2.0, 1.0, 1.4), (0.1, -1.0, -1.0, 0.0, -0.4)] {
        let mut edge = fixture::first_transition();
        edge.scene.cycles = &[]; edge.scene.time_cycles = &[];
        let swipe = edge.scene.swipe.as_mut().unwrap();
        swipe.spring = None; swipe.max_acceleration = 1.0;
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", start);
        assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Decelerate, goal, velocity, 0.0));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for (time, expected) in [(0.5, boundary), (2.0, late), (3.0, late)] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
            assert!((state.motion_progress("motion") - expected).abs() < 0.00001,
                "time {time}: {}", state.motion_progress("motion"));
            assert_eq!(state.motion_target_progress("motion"), Some(goal));
            assert!(ui.next_wakeup().is_some());
        }
        state.set_motion_progress("motion", boundary);
        ui.frame(Input { time: 4.0, ..Input::default() }, bounds, 0.0,
            |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
        assert!(ui.next_wakeup().is_none());
    }
}

#[test]
fn deceleration_stopped_short_of_goal_keeps_androidx_frame_schedule() {
    use bhoo::android_xml::MotionSwipeRelease;
    for (start, velocity, goal) in [(0.2, 0.2, 0.9), (0.8, -0.2, 0.1)] {
        let mut edge = fixture::first_transition();
        let swipe = edge.scene.swipe.as_mut().unwrap();
        swipe.spring = None; swipe.max_acceleration = 1.0;
        edge.scene.time_cycles = &[]; edge.scene.cycles = &[];
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", start);
        assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Decelerate, goal, velocity, 0.0));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let stop = start + velocity * velocity.abs() / 2.0;
        for time in [1.0, 2.0] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
            assert!((state.motion_progress("motion") - stop).abs() < 0.0001);
            assert_eq!(state.motion_target_progress("motion"), Some(goal));
            assert!(ui.next_wakeup().is_some());
        }
        state.set_motion_progress("motion", stop);
        ui.frame(Input { time: 3.0, ..Input::default() }, bounds, 0.0,
            |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
        assert!(ui.next_wakeup().is_none());
    }
}

#[test]
fn time_cycle_resumes_deceleration_evaluation_after_goal_crossing() {
    use bhoo::android_xml::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionProperty, MotionSwipeRelease, MotionWave};
    const KEYS: &[MotionCycleKey] = &[MotionCycleKey { progress: 0.5,
        amplitude: MotionCustomValue::Float(1.0), period: 1.0, offset: 0.0, phase: 0.0 }];
    for (start, velocity, first, second) in [(0.4, 1.0, 0.5, 0.7), (0.95, -1.0, 0.3, 0.4)] {
        let mut edge = fixture::first_transition();
        let swipe = edge.scene.swipe.as_mut().unwrap();
        swipe.spring = None; swipe.max_acceleration = 1.0;
        edge.scene.cycles = &[];
        edge.scene.time_cycles = &[MotionCycleTrack { target: "moving", property: MotionProperty::TranslationX,
            wave: MotionWave::Sin, linear: true, keys: KEYS }];
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", start);
        assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Decelerate, 0.75, velocity, 0.0));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let mut first_bounds = None;
        for time in [first, second] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
            let elapsed = time as f32;
            let expected = start + velocity * elapsed - 0.5 * velocity.signum() * elapsed * elapsed;
            assert!((state.motion_progress("motion") - expected).abs() < 0.0001);
            assert!(ui.next_wakeup().is_some());
            let actual = ui.semantics().iter().find(|n| &*n.label == "Tap me").unwrap().bounds;
            if let Some(first) = first_bounds {
                assert_ne!(actual, first, "time cycle should allow the next position to render");
            } else { first_bounds = Some(actual); }
        }
    }
}

#[test]
fn programmatic_touch_stop_without_interpolator_uses_timed_goal() {
    use bhoo::android_xml::MotionSwipeRelease;
    let mut edge = fixture::first_transition();
    edge.scene.swipe = None;
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.5);
    assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Stop, 1.0, -5.0, 10.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 10.14, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion") - 0.7).abs() < 0.001);
    assert_eq!(state.motion_target_progress("motion"), Some(1.0));
}

#[test]
fn completion_preserves_rounded_endpoint_and_keeps_androidx_timeline_active() {
    use bhoo::android_xml::MotionSwipeRelease;
    let mut edge = fixture::first_transition();
    edge.scene.cycles = &[]; edge.scene.time_cycles = &[];
    let swipe = edge.scene.swipe.as_mut().unwrap();
    swipe.spring = None; swipe.max_acceleration = 1.0; swipe.max_velocity = 2.0;
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let goal = 0.11320596188306808_f32;
    state.set_motion_progress("motion", 0.9009004831314087);
    assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Auto, goal, -0.2, 0.0));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut ui = Ui::default();
    for time in [2.0, 10.0] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
        assert_eq!(state.motion_progress("motion"), 0.11320596933364868_f32);
        assert_eq!(state.motion_target_progress("motion"), Some(goal));
        assert!(ui.next_wakeup().is_some());
    }
    state.set_motion_progress("motion", goal);
    ui.frame(Input { time: 11.0, ..Input::default() }, bounds, 0.0,
        |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
    assert!(ui.next_wakeup().is_none());
}

#[test]
fn completion_with_initial_velocity_above_limit_preserves_androidx_overshoot() {
    use bhoo::android_xml::MotionSwipeRelease;
    let mut edge = fixture::first_transition();
    edge.scene.duration = 0.1;
    edge.scene.cycles = &[]; edge.scene.time_cycles = &[];
    let swipe = edge.scene.swipe.as_mut().unwrap();
    swipe.spring = None; swipe.max_acceleration = 1.0; swipe.max_velocity = 0.5;
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.0);
    assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Auto, 0.7, 1.1, 0.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(0.0, -0.180000007), (0.1, -0.129999995), (0.5, 0.069999993)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
        assert!((state.motion_progress("motion") - expected).abs() < 0.00001,
            "time {time}: {}", state.motion_progress("motion"));
    }
}

#[test]
fn release_interpolator_velocity_matches_androidx_engines() {
    use bhoo::android_xml::{MotionSpringConfig, MotionSwipeRelease};
    for (mode, spring) in [(MotionSwipeRelease::Decelerate, false),
        (MotionSwipeRelease::Auto, false), (MotionSwipeRelease::Auto, true)] {
        let mut edge = fixture::first_transition();
        let swipe = edge.scene.swipe.as_mut().unwrap();
        swipe.max_acceleration = 1.0; swipe.max_velocity = 2.0;
        swipe.spring = spring.then_some(MotionSpringConfig { mass: 1.0, stiffness: 100.0, damping: 5.0,
            threshold: 0.001, bounce_start: false, bounce_end: false });
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", 0.5);
        assert!(state.touch_animate_motion_to("motion", mode, 1.0, -0.2, 0.0));
        assert_eq!(state.motion_release_interpolator_velocity("motion"), None);
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let mut ui = Ui::default();
        ui.frame(Input { time: 0.1, ..Input::default() }, bounds, 0.0,
            |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
        let expected = if spring { 0.0 } else { -0.1 };
        let actual = state.motion_release_interpolator_velocity("motion").unwrap();
        assert!((actual - expected).abs() < 0.00001, "spring {spring}: {actual}");
        state.set_motion_progress("motion", 0.5);
        assert_eq!(state.motion_release_interpolator_velocity("motion"), None);
    }
    assert_eq!(LayoutState::default().motion_release_interpolator_velocity("missing"), None);
}

#[test]
fn programmatic_touch_completion_honors_target_mode_and_velocity() {
    use bhoo::android_xml::MotionSwipeRelease;
    for (mode, velocity, target, expected_goal, expected_at_point_two) in [
        (MotionSwipeRelease::Auto, -0.2, 1.0, 1.0, 0.48),
        (MotionSwipeRelease::End, -0.2, 0.0, 1.0, 0.48),
        (MotionSwipeRelease::NeverToStart, -0.2, 0.0, 1.0, 0.48),
        (MotionSwipeRelease::Decelerate, -0.2, 1.0, 1.0, 0.48),
        (MotionSwipeRelease::DecelerateAndComplete, 2.0, 1.0, 1.0, 0.88),
    ] {
        let mut edge = fixture::first_transition();
        let swipe = edge.scene.swipe.as_mut().unwrap();
        swipe.spring = None;
        swipe.max_acceleration = 1.0;
        swipe.max_velocity = 2.0;
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", 0.5);
        assert!(state.touch_animate_motion_to("motion", mode, target, velocity, 0.0));
        assert!((state.motion_target_progress("motion").unwrap() - expected_goal).abs() < 0.0001);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        ui.frame(Input { time: 0.2, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!((state.motion_progress("motion") - expected_at_point_two).abs() < 0.0002,
            "velocity {velocity}: {}", state.motion_progress("motion"));
        assert!((state.motion_target_progress("motion").unwrap() - expected_goal).abs() < 0.0001);
        state.set_motion_progress("motion", 0.25);
        assert_eq!(state.motion_target_progress("motion"), Some(0.25));
    }
}

#[test]
fn touch_completion_uses_runtime_spring_override() {
    use bhoo::android_xml::{MotionSpringConfig, MotionSwipeRelease};
    let config = MotionSpringConfig { mass: 1.0, stiffness: 100.0, damping: 5.0, threshold: 0.001,
        bounce_start: false, bounce_end: true };
    let mut edge = fixture::first_transition();
    edge.scene.swipe.as_mut().unwrap().spring = Some(MotionSpringConfig { stiffness: 25.0, ..config });
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.set_motion_spring_config("motion", 0, config));
    state.set_motion_progress("motion", 0.6);
    assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Auto, 1.0, 0.0, 0.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(0.016, 0.604975164), (0.033, 0.620444298), (0.083, 0.713787436)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!((state.motion_progress("motion") - expected).abs() < 0.0002, "time {time}: {}", state.motion_progress("motion"));
    }
}

#[test]
fn programmatic_motion_spring_uses_configured_androidx_engine() {
    use bhoo::android_xml::MotionSpringConfig;
    let config = MotionSpringConfig {
        mass: 1.0, stiffness: 100.0, damping: 5.0, threshold: 0.001,
        bounce_start: false, bounce_end: true,
    };
    for (velocity, continuous) in [(-10.0, false), (10.0, false), (-10.0, true), (10.0, true)] {
        let mut edge = fixture::first_transition();
        edge.scene.swipe.as_mut().unwrap().spring = (!continuous).then_some(config);
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        if continuous { assert!(state.set_motion_spring_config("motion", 0, config)); }
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", 0.6);
        assert!(!state.spring_motion_to("missing", 1.0, velocity, 0.0));
        assert!(!state.spring_motion_to("motion", 1.0, f32::NAN, 0.0));
        assert!(state.spring_motion_to("motion", 1.0, velocity, 0.0));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for (time, expected) in [(0.016, 0.604975164), (0.033, 0.620444298), (0.083, 0.713787436), (0.166, 0.938869715)] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
            assert!((state.motion_progress("motion") - expected).abs() < 0.0002, "velocity {velocity}, time {time}: {}", state.motion_progress("motion"));
            assert_eq!(state.motion_target_progress("motion"), Some(1.0));
        }
    }
}

#[test]
fn motion_can_animate_to_out_of_range_progress() {
    for (target, halfway) in [(-0.25, -0.125), (1.5, 0.75)] {
        let mut ui = Ui::default();
        let mut state = LayoutState::default();
        fixture::install_motion_scenes(&mut state);
        state.set_motion_auto_transition_enabled("motion", false);
        assert!(state.animate_motion_progress("motion", target));
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let duration = state.motion_transition_duration("motion").unwrap();
        for (time, expected) in [(1.0, 0.0), (1.0 + duration * f64::from(target.abs()) * 0.5, halfway),
            (1.0 + duration * f64::from(target.abs()) + 0.01, target)] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| {
                fixture::LAYOUT.render(frame, bounds, &mut state);
            });
            assert!((state.motion_progress("motion") - expected).abs() < 0.001, "target {target}, time {time}");
            assert_eq!(state.motion_target_progress("motion"), Some(target));
        }
    }
}

#[test]
fn setting_motion_state_seeks_to_a_known_endpoint_without_playback() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    assert!(state.set_motion_state("motion", "expanded"));
    assert_eq!(state.motion_current_state("motion"), Some("expanded"));
    assert_eq!(state.motion_target_progress("motion"), Some(1.0));
    assert!(state.set_motion_state("motion", "responsive"));
    assert_eq!(state.motion_current_state("motion"), Some("responsive"));
    assert!(!state.set_motion_state("motion", "missing"));
    assert_eq!(state.motion_current_state("motion"), Some("responsive"));
}

#[test]
fn scrubs_and_reverses_an_imported_motion_scene() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert_eq!(state.motion_start_state("motion"), Some("compact"));
    assert_eq!(state.motion_end_state("motion"), Some("expanded"));
    assert_eq!(state.motion_start_state("missing"), None);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        let commands = ui.frame(
            Input {
                time,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, state);
            },
        );
        let button = ui
            .semantics()
            .iter()
            .find(|node| &*node.label == "Tap me")
            .unwrap();
        (button.bounds, commands)
    };
    let (start, _) = render(&mut ui, &mut state, 1.0);
    assert!(!ui.semantics().iter().any(|node| &*node.label == "Expanded"));
    state.set_motion_progress("motion", 0.25);
    let (delayed_button, commands) = render(&mut ui, &mut state, 1.05);
    assert_eq!(delayed_button, start);
    assert!(ui.semantics().iter().any(|node| &*node.label == "Expanded"));
    let caption_bounds = ui
        .semantics()
        .iter()
        .find(|node| &*node.label == "Expanded")
        .unwrap()
        .bounds;
    assert!(commands.iter().any(|command| matches!(command,
        DrawCommand::PushTransform { origin, .. }
        if (origin[0] - caption_bounds.x - 12.0).abs() < 0.001
            && (origin[1] - caption_bounds.y - 8.0).abs() < 0.001)));
    state.set_motion_progress("motion", 0.75);
    let (midpoint, keyed_commands) = render(&mut ui, &mut state, 1.1);
    assert!(keyed_commands.iter().any(|command| matches!(command,
        DrawCommand::PushTransform { origin, rotation_rad, .. }
        if (origin[0] - 65.0).abs() < 0.001
            && (origin[1] - 120.5).abs() < 0.001
            && (*rotation_rad - 12.0_f32.to_radians()).abs() < 0.003)));
    for (progress, time, x, y, angle) in [
        (0.625, 1.12, 16.56466, 28.29649, 16.32267_f32),
        (0.875, 1.14, 66.75920, 86.39567, -11.95874_f32),
    ] {
        state.set_motion_progress("motion", progress);
        let (position, commands) = render(&mut ui, &mut state, time);
        assert!((position.x - x).abs() < 0.02 && (position.y - y).abs() < 0.02, "{position:?}");
        assert!(commands.iter().any(|command| matches!(command,
            DrawCommand::PushTransform { rotation_rad, .. }
            if (rotation_rad.to_degrees() - angle).abs() < 0.5)));
    }
    state.set_motion_progress("motion", 1.0);
    let (end, _) = render(&mut ui, &mut state, 1.2);

    assert_eq!(
        [start.x, start.y, start.width, start.height],
        [16.0, 12.0, 116.0, 52.0]
    );
    assert_eq!(
        [end.x, end.y, end.width, end.height],
        [148.0, 98.0, 184.0, 72.0]
    );
    assert!((midpoint.x - 39.0).abs() < 0.02, "{midpoint:?}");
    assert!((midpoint.y - 86.0).abs() < 0.02, "{midpoint:?}");
    assert!((midpoint.width - 150.0).abs() < 0.001 && (midpoint.height - 62.0).abs() < 0.001);
    assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushLayer { alpha, .. } if (*alpha - 0.9).abs() < 0.001)));

    assert!(commands.iter().any(|command| matches!(command,
        DrawCommand::PushTransform { translate, scale, rotation_rad, .. }
        if *translate == [8.0, 10.0] && *scale == [0.65, 0.75]
        && (*rotation_rad - 25.0_f32.to_radians()).abs() < 0.0001)));
    state.play_motion("motion", false);
    render(&mut ui, &mut state, 2.0);
    render(&mut ui, &mut state, 2.175);
    assert!((state.motion_progress("motion") - 0.75).abs() < 0.001);
    state.play_motion("motion", true);
    assert_eq!(render(&mut ui, &mut state, 2.4).0, midpoint);
    ui.motion_preference = MotionPreference::Reduced;
    assert_eq!(render(&mut ui, &mut state, 2.5).0, end);
}

#[test]
fn transition_playback_begins_on_first_draw() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    state.play_motion("motion", true);
    ui.frame(Input { time: 10.0, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert_eq!(state.motion_progress("motion"), 0.0);
    ui.frame(Input { time: 10.35, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion") - 0.5).abs() < 0.0001);
}

#[test]
fn motion_click_can_target_a_nested_scroll_child() {
    use bhoo::android_xml::{MotionClick, MotionClickAction};
    let mut edge = fixture::first_transition();
    edge.scene.swipe = None;
    edge.scene.on_click = &[MotionClick { target: "first_row", action: MotionClickAction::JumpToEnd }];
    let mut root = *edge.start;
    let mut children = root.children.to_vec();
    let scroll = children.iter_mut().find(|child| child.id == "nested").unwrap();
    let mut content = scroll.children.to_vec();
    let mut rows = content[0].children.to_vec();
    rows.iter_mut().find(|child| child.id == "first_row").unwrap().clickable = true;
    content[0].children = Box::leak(rows.into_boxed_slice());
    scroll.children = Box::leak(content.into_boxed_slice());
    root.children = Box::leak(children.into_boxed_slice());
    edge.start = Box::leak(Box::new(root));
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, pressed, released) in [(1.0, true, false), (1.01, false, true)] {
        ui.frame(Input { time, pointer: Some([295.0, 165.0]), pressed, released, ..Input::default() }, bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
    }
    assert_eq!(state.motion_progress("motion"), 1.0);
}

#[test]
fn automatic_transition_does_not_attach_initial_click_listener() {
    use bhoo::android_xml::{MotionAutoTransition, MotionClick, MotionClickAction};
    let mut edge = fixture::first_transition();
    edge.scene.duration = 2.0;
    edge.scene.auto_transition = MotionAutoTransition::AnimateToEnd;
    edge.scene.swipe = None;
    edge.scene.on_click = &[MotionClick { target: "moving", action: MotionClickAction::JumpToEnd }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, pressed, released) in [(1.0, false, false), (1.01, true, false), (1.02, false, true)] {
        ui.frame(Input { time, pointer: Some([32.0, 36.0]), pressed, released, ..Input::default() },
            bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    let progress = state.motion_progress("motion");
    assert!(progress > 0.0 && progress < 0.1, "automatic transition jumped to {progress}");
}

#[cfg(feature = "gles")]
#[test]
fn motion_click_uses_projected_child_hit_region() {
    use bhoo::android_xml::{MotionClick, MotionClickAction, MotionProperty};
    let mut edge = fixture::first_transition();
    edge.scene.swipe = None;
    edge.scene.on_click = &[MotionClick { target: "moving", action: MotionClickAction::JumpToEnd }];
    edge.scene.property_tracks = &[];
    edge.scene.cycles = &[];
    edge.scene.time_cycles = &[];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    for name in [edge.start_state, edge.end_state] {
        let mut set = state.clone_motion_constraint_set("motion", name).unwrap();
        assert!(set.set_view_property("moving", MotionProperty::RotationY, 60.0));
        assert!(state.update_motion_constraint_set("motion", name, set));
    }
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut ui = Ui::default();
    for (x, expected) in [(20.0, 0.0), (74.0, 1.0)] {
        for (time, pressed, released) in [(1.0, true, false), (1.01, false, true)] {
            ui.frame(Input { time, pointer: Some([x, 38.0]), pressed, released, ..Input::default() },
                bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        }
        assert_eq!(state.motion_progress("motion"), expected, "pointer x={x}");
    }
}

#[test]
fn automatic_transition_retains_previous_click_listener_during_motion() {
    use bhoo::android_xml::{MotionAutoTransition, MotionClick, MotionClickAction, Node};
    let mut edge = fixture::first_transition();
    edge.start = Box::leak(Box::new(Node { clickable: true, ..*edge.start }));
    edge.scene.duration = 2.0;
    edge.scene.auto_transition = MotionAutoTransition::AnimateToStart;
    edge.scene.swipe = None;
    edge.scene.on_click = &[MotionClick { target: "motion", action: MotionClickAction::JumpToEnd }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, pressed, released) in [(1.0, false, false), (1.01, true, false), (1.02, false, true), (1.03, false, false)] {
        ui.frame(Input { time, pointer: Some([5.0, 5.0]), pressed, released, ..Input::default() },
            bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    let point = [5.0, 5.0];
    for (time, pressed, released) in [(1.04, true, false), (1.05, false, true)] {
        ui.frame(Input { time, pointer: Some(point), pressed, released, ..Input::default() },
            bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.motion_progress("motion"), 1.0);
}

#[test]
fn automatic_transition_to_another_edge_retains_prior_click_listener() {
    use bhoo::android_xml::{MotionAutoTransition, MotionClick, MotionClickAction, Node};
    for at_start in [true, false] {
    let mut first = fixture::first_transition();
    first.start = Box::leak(Box::new(Node { clickable: true, ..*first.start }));
    first.scene.auto_transition = MotionAutoTransition::None; first.scene.swipe = None;
    first.scene.on_click = &[MotionClick { target: "motion", action: MotionClickAction::JumpToEnd }];
    let mut second = first;
    second.id = "auto_next"; second.start_state = first.end_state; second.end_state = "third";
    second.start = Box::leak(Box::new(Node { clickable: true, ..*first.scene.end })); second.scene.end = first.start;
    second.scene.auto_transition = MotionAutoTransition::AnimateToEnd;
    second.scene.on_click = &[]; second.scene.duration = 2.0;
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([first, second])));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    state.set_motion_progress("motion", 1.0);
    ui.frame(Input { time: 1.1, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    let time = if at_start { 1.1 } else { 1.4 };
    if !at_start {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    let before = state.motion_progress("motion");
    for (pressed, released) in [(true, false), (false, true)] {
        ui.frame(Input { time, pointer: Some([5.0, 5.0]), pressed, released, ..Input::default() },
            bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    if at_start { assert_eq!(state.motion_progress("motion"), 1.0); }
    else { assert!((state.motion_progress("motion") - before).abs() < 0.001); }
    }
}

#[test]
fn automatic_jump_chain_defers_click_listeners_until_final_state() {
    use bhoo::android_xml::{MotionAutoTransition, MotionClick, MotionClickAction, Node};
    let mut first = fixture::first_transition();
    first.start = Box::leak(Box::new(Node { clickable: true, ..*first.start }));
    first.scene.auto_transition = MotionAutoTransition::JumpToEnd;
    first.scene.swipe = None; first.scene.on_click = &[];
    let mut second = first;
    second.id = "auto_next"; second.start_state = first.end_state; second.end_state = "third";
    second.start = Box::leak(Box::new(Node { clickable: true, ..*first.scene.end })); second.scene.end = first.start;
    second.scene.auto_transition = MotionAutoTransition::AnimateToEnd; second.scene.duration = 2.0;
    second.scene.on_click = &[MotionClick { target: "motion", action: MotionClickAction::JumpToEnd },
        MotionClick { target: "motion", action: MotionClickAction::JumpToStart }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([first, second])));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, pressed, released) in [(1.0, false, false), (1.1, false, false), (1.11, true, false), (1.12, false, true)] {
        ui.frame(Input { time, pointer: Some([5.0, 5.0]), pressed, released, ..Input::default() },
            bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert!(state.motion_progress("motion") < 0.1, "intermediate click interrupted automatic chain");
    for (time, pressed, released) in [(3.5, false, false), (3.51, false, false), (3.52, true, false), (3.53, false, true)] {
        ui.frame(Input { time, pointer: Some([5.0, 5.0]), pressed, released, ..Input::default() },
            bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.motion_progress("motion"), 0.0);
}

#[test]
fn disabled_transition_still_accepts_its_onclick_listener() {
    use bhoo::android_xml::{MotionClick, MotionClickAction};
    let mut edge = fixture::first_transition();
    edge.scene.on_click = &[MotionClick { target: "moving", action: MotionClickAction::JumpToEnd }];
    for authored_disabled in [true, false] {
        edge.disabled = authored_disabled;
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        if !authored_disabled { assert!(state.set_motion_transition_enabled("motion", edge.id, false)); }
        assert_eq!(state.motion_transition_enabled("motion", edge.id), Some(false));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for (time, pressed, released) in [(1.0, true, false), (1.01, false, true)] {
            ui.frame(Input { time, pointer: Some([32.0, 36.0]), pressed, released, ..Input::default() },
                bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        }
        assert_eq!(state.motion_progress("motion"), 1.0);
    }
}

#[test]
fn duplicate_click_targets_keep_the_last_endpoint_listener_during_motion() {
    use bhoo::android_xml::{MotionClick, MotionClickAction};
    let mut edge = fixture::first_transition();
    edge.scene.on_click = &[
        MotionClick { target: "moving", action: MotionClickAction::AnimateToEnd },
        MotionClick { target: "moving", action: MotionClickAction::AnimateToStart },
    ];
    edge.scene.swipe = None;
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (endpoint, time, forward) in [(0.0, 1.0, true), (1.0, 3.0, false)] {
        state.set_motion_progress("motion", endpoint);
        state.set_motion_progress("motion", 0.5);
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
        let point = [rect.x + rect.width * 0.5, rect.y + rect.height * 0.5];
        for (t, pressed, released) in [(time + 0.01, true, false), (time + 0.02, false, true), (time + 0.12, false, false), (time + 0.22, false, false)] {
            ui.frame(Input { time: t, pointer: Some(point), pressed, released, ..Input::default() },
                bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        }
        let progress = state.motion_progress("motion");
        assert!(if forward { progress > 0.5 } else { progress < 0.5 }, "forward {forward}: {progress}");
    }
}

#[test]
fn duplicate_click_targets_choose_last_eligible_listener_at_each_endpoint() {
    use bhoo::android_xml::{MotionClick, MotionClickAction};
    let mut edge = fixture::first_transition();
    edge.scene.on_click = &[
        MotionClick { target: "moving", action: MotionClickAction::AnimateToEnd },
        MotionClick { target: "moving", action: MotionClickAction::JumpToEnd },
        MotionClick { target: "moving", action: MotionClickAction::JumpToStart },
    ];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let click = |ui: &mut Ui, state: &mut LayoutState, time, point| {
        for (t, pressed, released) in [(time, true, false), (time + 0.01, false, true)] {
            ui.frame(Input { time: t, pointer: Some(point), pressed, released, ..Input::default() },
                bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        }
    };
    click(&mut ui, &mut state, 1.0, [32.0, 36.0]);
    assert_eq!(state.motion_progress("motion"), 1.0);
    click(&mut ui, &mut state, 2.0, [245.0, 125.0]);
    assert_eq!(state.motion_progress("motion"), 0.0);
}

#[test]
fn xml_on_click_toggles_and_jumps_without_host_dispatch() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    let render = |ui: &mut Ui, state: &mut LayoutState, time, pointer, pressed, released| {
        ui.frame(
            Input {
                time,
                pointer,
                pressed,
                released,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, state);
            },
        );
    };
    let click = |ui: &mut Ui, state: &mut LayoutState, time, point| {
        render(ui, state, time, Some(point), true, false);
        render(ui, state, time + 0.01, Some(point), false, true);
    };

    click(&mut ui, &mut state, 1.0, [32.0, 36.0]);
    render(&mut ui, &mut state, 1.02, None, false, false);
    render(&mut ui, &mut state, 1.72, None, false, false);
    assert_eq!(state.motion_progress("motion"), 1.0);

    click(&mut ui, &mut state, 1.8, [245.0, 125.0]);
    render(&mut ui, &mut state, 1.82, None, false, false);
    render(&mut ui, &mut state, 2.17, None, false, false);
    assert!((state.motion_progress("motion") - 0.5).abs() < 0.0001);

    state.set_motion_progress("motion", 1.0);
    click(&mut ui, &mut state, 2.2, [295.0, 173.0]);
    assert_eq!(state.motion_progress("motion"), 0.0);
}

#[test]
fn xml_auto_transition_starts_on_mount_and_honors_reduced_motion() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(
            Input {
                time,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, state);
            },
        );
    };
    render(&mut ui, &mut state, 1.0);
    assert_eq!(state.motion_progress("motion"), 0.0);
    assert!(ui.next_wakeup().is_some());
    render(&mut ui, &mut state, 1.35);
    assert!((state.motion_progress("motion") - 0.5).abs() < 0.001);
    render(&mut ui, &mut state, 1.8);
    assert_eq!(state.motion_progress("motion"), 1.0);
    state.set_motion_progress("motion", 0.0);
    ui.motion_preference = MotionPreference::Reduced;
    render(&mut ui, &mut state, 2.0);
    assert_eq!(state.motion_progress("motion"), 1.0);
}

#[test]
fn abstract_transition_edges_share_trigger_crossing_history() {
    let first = fixture::first_transition();
    let mut second = first;
    second.id = "other_template_instance";
    let edges = Box::leak(Box::new([first, second]));
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", edges);
    state.install_motion_trigger_edge_group("motion", 0, 0);
    state.install_motion_trigger_edge_group("motion", 1, 0);
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState| {
        ui.frame(Input::default(), bounds, 0.0, |f| { fixture::LAYOUT.render(f, bounds, state); });
    };
    state.set_motion_progress("motion", 0.4);
    render(&mut ui, &mut state);
    assert!(state.take_motion_trigger_events().iter().any(|e| e.trigger.id == "caption_midpoint" && e.positive));
    assert!(state.select_motion_transition("motion", "other_template_instance"));
    render(&mut ui, &mut state);
    assert!(state.take_motion_trigger_events().iter().any(|e| e.trigger.id == "caption_midpoint" && e.negative));
    state.install_motion_transitions("motion", edges);
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.4);
    render(&mut ui, &mut state);
    state.take_motion_trigger_events();
    assert!(state.select_motion_transition("motion", "other_template_instance"));
    render(&mut ui, &mut state);
    assert!(!state.take_motion_trigger_events().iter().any(|e| e.trigger.id == "caption_midpoint" && e.negative));
}

#[test]
fn trigger_crossing_history_survives_edge_switch_and_resets_on_reinstall() {
    let first = fixture::first_transition();
    let mut second = first;
    second.id = "other";
    second.scene.key_triggers = &[];
    let edges = Box::leak(Box::new([first, second]));
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", edges);
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState| {
        ui.frame(Input::default(), bounds, 0.0, |f| { fixture::LAYOUT.render(f, bounds, state); });
    };
    state.set_motion_progress("motion", 0.2);
    render(&mut ui, &mut state);
    state.take_motion_trigger_events();
    state.set_motion_progress("motion", 0.4);
    render(&mut ui, &mut state);
    assert!(state.take_motion_trigger_events().iter().any(|e| e.trigger.id == "caption_midpoint" && e.positive));
    assert!(state.select_motion_transition("motion", "other"));
    render(&mut ui, &mut state);
    state.take_motion_trigger_events();
    assert!(state.select_motion_transition("motion", first.id));
    render(&mut ui, &mut state);
    assert!(state.take_motion_trigger_events().iter().any(|e| e.trigger.id == "caption_midpoint" && e.negative));
    state.install_motion_transitions("motion", edges);
    state.set_motion_auto_transition_enabled("motion", false);
    render(&mut ui, &mut state);
    assert!(!state.take_motion_trigger_events().iter().any(|e| e.trigger.id == "caption_midpoint"));
}

#[test]
fn xml_trigger_reports_direction_and_rearms_after_slack() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    let mut seek = |progress| {
        state.set_motion_progress("motion", progress);
        ui.frame(Input::default(), bounds, 0.0, |f| {
            fixture::LAYOUT.render(f, bounds, &mut state);
        });
        state
            .take_motion_trigger_events()
            .into_iter()
            .filter(|event| event.trigger.id == "caption_midpoint")
            .collect::<std::collections::VecDeque<_>>()
    };
    assert!(seek(0.2).is_empty());
    let forward = seek(0.27).pop_front().unwrap();
    assert!(forward.cross && forward.positive && !forward.negative);
    assert_eq!(forward.trigger.id, "caption_midpoint");
    assert_eq!(forward.trigger.receiver, "caption");
    assert_eq!(forward.trigger.on_positive, "captionForward");
    assert_eq!(
        forward.custom_callbacks().collect::<Vec<_>>(),
        vec![("captionPulse", bhoo::android_xml::MotionCustomValue::Float(2.5))],
    );
    assert!(seek(0.27).is_empty());
    let backward = seek(0.24).pop_front().unwrap();
    assert!(!backward.cross && !backward.positive && backward.negative);
    assert!(seek(0.27).is_empty());
    assert!(seek(0.4).is_empty());
    assert!(seek(0.2).pop_front().unwrap().negative);
}

#[test]
fn template_trigger_history_follows_source_identity_when_matches_change() {
    let mut first_edge = fixture::first_transition();
    let mut moving = *first_edge.scene.key_triggers.iter().find(|t| t.id == "caption_midpoint").unwrap();
    moving.target = "moving"; moving.receiver = "moving";
    let mut caption = moving; caption.target = "caption"; caption.receiver = "caption";
    first_edge.scene.key_triggers = Box::leak(Box::new([moving, caption]));
    first_edge.scene.stagger = 0.0;
    let mut next = first_edge;
    next.id = "another_copy";
    next.scene.key_triggers = Box::leak(Box::new([caption]));
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([first_edge, next])));
    state.install_motion_trigger_edge_group("motion", 0, 0);
    state.install_motion_trigger_edge_group("motion", 1, 0);
    state.install_motion_trigger_key_group("motion", 0, 0, 1, 0);
    for (edge, index) in [(0, 0), (0, 1), (1, 0)] {
        state.install_motion_trigger_key_identity("motion", edge, 0, index, 0);
    }
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState| {
        ui.frame(Input::default(), bounds, 0.0, |f| { fixture::LAYOUT.render(f, bounds, state); });
    };
    state.set_motion_progress("motion", 1.0);
    render(&mut ui, &mut state);
    assert!(state.take_motion_trigger_events().iter().any(|e| e.positive && e.trigger.target == "moving"));
    assert!(state.select_motion_transition("motion", "another_copy"));
    render(&mut ui, &mut state);
    assert!(state.take_motion_trigger_events().is_empty());
    state.set_motion_progress("motion", 0.0);
    render(&mut ui, &mut state);
    assert!(state.take_motion_trigger_events().iter().any(|e| e.negative && e.trigger.target == "caption"));
}

#[test]
fn responsive_pattern_trigger_keeps_history_when_first_match_disappears() {
    use bhoo::android_xml::{MotionResponsivePair, MotionStateVariant};
    let mut edge = fixture::first_transition();
    let mut moving = *edge.scene.key_triggers.iter().find(|t| t.id == "caption_midpoint").unwrap();
    moving.target = "moving"; moving.receiver = "moving";
    let mut caption = moving; caption.target = "caption"; caption.receiver = "caption";
    edge.scene.key_triggers = Box::leak(Box::new([moving, caption]));
    edge.scene.stagger = 0.0;
    let mut alternate = edge.scene;
    alternate.key_triggers = Box::leak(Box::new([caption]));
    edge.start_variants = &[MotionStateVariant { limits: [Some(400.0), None, None, None] }];
    edge.end_variants = &[];
    edge.responsive_pairs = Box::leak(Box::new([MotionResponsivePair { start: edge.start, scene: alternate }]));
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.install_motion_trigger_key_group("motion", 0, 0, 1, 0);
    for (pair, index) in [(0, 0), (0, 1), (1, 0)] {
        state.install_motion_trigger_key_identity("motion", 0, pair, index, 0);
    }
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let render = |ui: &mut Ui, state: &mut LayoutState, width| {
        let bounds = Rect { x: 0.0, y: 0.0, width, height: 220.0 };
        ui.frame(Input::default(), bounds, 0.0, |f| { fixture::LAYOUT.render(f, bounds, state); });
    };
    state.set_motion_progress("motion", 1.0);
    render(&mut ui, &mut state, 348.0);
    assert!(state.take_motion_trigger_events().iter().any(|e| e.positive && e.trigger.target == "moving"));
    render(&mut ui, &mut state, 500.0);
    assert!(state.take_motion_trigger_events().is_empty());
    state.set_motion_progress("motion", 0.0);
    render(&mut ui, &mut state, 500.0);
    assert!(state.take_motion_trigger_events().iter().any(|e| e.negative && e.trigger.target == "caption"));
    render(&mut ui, &mut state, 348.0);
    assert!(state.take_motion_trigger_events().is_empty());
    state.set_motion_progress("motion", 1.0);
    render(&mut ui, &mut state, 348.0);
    assert!(state.take_motion_trigger_events().iter().any(|e| e.positive && e.trigger.target == "moving"));
}

#[test]
fn responsive_trigger_history_follows_source_key_when_indices_change() {
    use bhoo::android_xml::{MotionResponsivePair, MotionStateVariant};
    let mut edge = fixture::first_transition();
    let mut first = *edge.scene.key_triggers.iter().find(|t| t.id == "caption_midpoint").unwrap();
    first.target = "moving"; first.receiver = "moving"; first.id = "first";
    let mut second = first; second.id = "second";
    edge.scene.key_triggers = Box::leak(Box::new([first, second]));
    let mut alternate = edge.scene;
    alternate.key_triggers = Box::leak(Box::new([second, first]));
    edge.start_variants = &[MotionStateVariant { limits: [Some(400.0), None, None, None] }];
    edge.end_variants = &[];
    edge.responsive_pairs = Box::leak(Box::new([MotionResponsivePair { start: edge.start, scene: alternate }]));
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    for (pair, index, identity) in [(0, 0, 0), (0, 1, 1), (1, 0, 1), (1, 1, 0)] {
        state.install_motion_trigger_key_identity("motion", 0, pair, index, identity);
    }
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let render = |ui: &mut Ui, state: &mut LayoutState, width| {
        let bounds = Rect { x: 0.0, y: 0.0, width, height: 220.0 };
        ui.frame(Input::default(), bounds, 0.0, |f| { fixture::LAYOUT.render(f, bounds, state); });
    };
    state.set_motion_progress("motion", 1.0);
    render(&mut ui, &mut state, 348.0);
    assert_eq!(state.take_motion_trigger_events().iter().filter(|e| e.positive).count(), 2);
    render(&mut ui, &mut state, 500.0);
    assert!(state.take_motion_trigger_events().is_empty());
    state.set_motion_progress("motion", 0.0);
    render(&mut ui, &mut state, 500.0);
    assert_eq!(state.take_motion_trigger_events().iter().filter(|e| e.negative).count(), 2);
}

#[test]
fn trigger_order_prioritizes_ids_within_each_key_frame_set() {
    let mut edge = fixture::first_transition();
    let mut key = *edge.scene.key_triggers.iter().find(|t| t.id == "caption_midpoint").unwrap();
    key.target = "moving";
    key.receiver = "moving";
    let mut pattern_first = key; pattern_first.id = "pattern_first";
    let mut direct_first = key; direct_first.id = "direct_first";
    let mut pattern_second = key; pattern_second.id = "pattern_second";
    let mut direct_second = key; direct_second.id = "direct_second";
    edge.scene.key_triggers = Box::leak(Box::new([pattern_first, direct_first, pattern_second, direct_second]));
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    for (index, keyset, pattern) in [(0, 0, true), (1, 0, false), (2, 1, true), (3, 1, false)] {
        state.install_motion_trigger_key_order("motion", 0, 0, index, keyset, pattern);
    }
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 1.0);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input::default(), bounds, 0.0, |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
    let ids: Vec<_> = state.take_motion_trigger_events().into_iter().filter(|e| e.positive).map(|e| e.trigger.id).collect();
    assert_eq!(ids, ["direct_first", "pattern_first", "direct_second", "pattern_second"]);
}

#[test]
fn imported_duplicate_native_keys_match_androidx_spline() {
    let mut state = LayoutState::default();
    pattern_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.5);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let commands = ui.frame(Input::default(), bounds, 0.0, |f| { pattern_fixture::LAYOUT.render(f, bounds, &mut state); });
    assert!(commands.iter().any(|command| matches!(command,
        DrawCommand::PushLayer { alpha, .. } if (*alpha - 0.8).abs() < 0.001)));
}

#[test]
fn imported_duplicate_progress_cycle_matches_androidx_nonfinite_samples() {
    use bhoo::android_xml::MotionCustomValue;
    let mut state = LayoutState::default();
    pattern_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for progress in [0.25, 0.5, 0.75] {
        state.set_motion_progress("motion", progress);
        ui.frame(Input::default(), bounds, 0.0, |f| { pattern_fixture::LAYOUT.render(f, bounds, &mut state); });
        assert!(matches!(state.motion_custom_value("motion", "moving", "duplicateWave"),
            Some(MotionCustomValue::Float(value)) if value.is_nan()), "progress {progress}");
        match state.motion_custom_value("motion", "moving", "partialWave") {
            Some(MotionCustomValue::Float(value)) if progress == 0.25 => assert!(value.is_nan()),
            Some(MotionCustomValue::Float(value)) => assert!(value.abs() < 0.0001, "progress {progress}: {value}"),
            value => panic!("missing partialWave at {progress}: {value:?}"),
        }
    }
}

#[test]
fn imported_cycle_wave_shape_follows_controller_key_order() {
    let mut state = LayoutState::default();
    pattern_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.0);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let commands = ui.frame(Input::default(), bounds, 0.0, |f| { pattern_fixture::LAYOUT.render(f, bounds, &mut state); });
    assert!(commands.iter().any(|command| matches!(command,
        DrawCommand::PushTransform { rotation_rad, .. } if (rotation_rad.to_degrees() - 10.0).abs() < 0.01)), "{commands:?}");
}

#[test]
fn imported_view_transition_uses_string_keys_and_ignores_id_keys() {
    use bhoo::android_xml::MotionCustomValue;
    let mut state = LayoutState::default();
    pattern_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition("motion", "overlap"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |f| { pattern_fixture::LAYOUT.render(f, bounds, &mut state); });
    let commands = ui.frame(Input { time: 1.5, ..Input::default() }, bounds, 0.0, |f| { pattern_fixture::LAYOUT.render(f, bounds, &mut state); });
    assert!(commands.iter().any(|command| matches!(command,
        DrawCommand::PushTransform { rotation_rad, translate, .. }
            if (rotation_rad.to_degrees() - 60.0).abs() < 0.01 && translate[1].abs() < 0.01)), "{commands:?}");
    assert_eq!(state.motion_custom_value("motion", "moving", "vtGlow"), Some(MotionCustomValue::Float(8.0)));
}

#[test]
fn imported_view_transition_duplicate_time_cycles_follow_androidx_storage() {
    use bhoo::android_xml::MotionCustomValue;
    let mut state = LayoutState::default();
    pattern_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition("motion", "overlap"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let commands = ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |f| {
        pattern_fixture::LAYOUT.render(f, bounds, &mut state);
    });
    assert!(commands.iter().any(|command| matches!(command,
        DrawCommand::PushTransform { translate, .. } if (translate[0] - 3.0).abs() < 0.001)), "{commands:?}");
    assert!(matches!(state.motion_custom_value("motion", "moving", "vtPulse"),
        Some(MotionCustomValue::Float(value)) if (value - 8.0).abs() < 0.001));
    assert!(matches!(state.motion_custom_value("motion", "moving", "vtDuplicate"),
        Some(MotionCustomValue::Float(value)) if value.is_nan()));
}

#[test]
fn imported_duplicate_native_time_cycle_matches_androidx_sort() {
    let mut state = LayoutState::default();
    pattern_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.5);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let commands = ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |f| {
        pattern_fixture::LAYOUT.render(f, bounds, &mut state);
    });
    assert!(commands.iter().any(|command| matches!(command,
        DrawCommand::PushTransform { translate, .. } if (translate[0] - 2.0).abs() < 0.001)), "{commands:?}");
}

#[test]
fn imported_time_cycle_ignores_its_own_curve_fit() {
    let mut state = LayoutState::default();
    pattern_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.25);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let commands = ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |f| {
        pattern_fixture::LAYOUT.render(f, bounds, &mut state);
    });
    assert!(commands.iter().any(|command| matches!(command,
        DrawCommand::PushTransform { translate, .. } if (translate[1] - 6.25).abs() < 0.001)), "{commands:?}");
}

#[test]
fn imported_duplicate_custom_time_cycles_use_last_point_and_highest_wave() {
    use bhoo::android_xml::MotionCustomValue;
    let mut state = LayoutState::default();
    pattern_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.5);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 8.0), (1.25, 0.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { pattern_fixture::LAYOUT.render(f, bounds, &mut state); });
        assert!(matches!(state.motion_custom_value("motion", "moving", "pulse"),
            Some(MotionCustomValue::Float(value)) if (value - expected).abs() < 0.001), "time {time}");
    }
}

#[test]
fn imported_duplicate_custom_keys_use_the_last_controller_value() {
    use bhoo::android_xml::MotionCustomValue;
    let mut state = LayoutState::default();
    pattern_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.5);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input::default(), bounds, 0.0, |f| { pattern_fixture::LAYOUT.render(f, bounds, &mut state); });
    assert_eq!(state.motion_custom_value("motion", "moving", "glow"), Some(MotionCustomValue::Float(8.0)));
}

#[test]
fn imported_trigger_custom_attribute_seeds_matching_attribute_spline() {
    use bhoo::android_xml::MotionCustomValue;
    let mut state = LayoutState::default();
    pattern_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.25);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input::default(), bounds, 0.0, |f| { pattern_fixture::LAYOUT.render(f, bounds, &mut state); });
    assert_eq!(state.motion_custom_value("motion", "moving", "glow"), Some(MotionCustomValue::Float(20.0)));
    state.set_motion_progress("motion", 0.4);
    ui.frame(Input::default(), bounds, 0.0, |f| { pattern_fixture::LAYOUT.render(f, bounds, &mut state); });
    let Some(MotionCustomValue::Float(glow)) = state.motion_custom_value("motion", "moving", "glow") else { panic!("missing glow") };
    assert!((glow - 12.8).abs() < 0.001, "KeyPosition custom value must not seed the spline: {glow}");
}

#[test]
fn imported_pattern_trigger_matches_new_tag_after_rebuild() {
    let mut state = LayoutState::default();
    pattern_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.set_motion_constraint_tag("motion", "moving", Some("selected")));
    assert!(state.rebuild_motion_trigger_targets("motion"));
    state.set_motion_progress("motion", 1.0);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input::default(), bounds, 0.0, |f| { pattern_fixture::LAYOUT.render(f, bounds, &mut state); });
    let events = state.take_motion_trigger_events();
    assert!(events.iter().any(|e| e.trigger.id == "dynamic_pattern" && e.trigger.target == "moving" && e.positive));
    assert_eq!(events.iter().filter(|e| e.trigger.id == "dynamic_pattern").count(), 1);
}

#[test]
fn pattern_trigger_rematches_tags_when_switching_transition() {
    let mut first = fixture::first_transition();
    let mut moving = *first.scene.key_triggers.iter().find(|t| t.id == "caption_midpoint").unwrap();
    moving.target = "moving"; moving.receiver = "moving";
    let mut caption = moving; caption.target = "caption"; caption.receiver = "caption";
    first.scene.key_triggers = Box::leak(Box::new([moving, caption]));
    first.scene.stagger = 0.0;
    let mut second = first;
    second.id = "another_copy";
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([first, second])));
    for edge in 0..2 {
        state.install_motion_trigger_edge_group("motion", edge, 0);
        state.install_motion_trigger_key_group("motion", edge, 0, 1, 0);
        for index in 0..2 {
            state.install_motion_trigger_key_identity("motion", edge, 0, index, 0);
            assert!(state.install_motion_trigger_key_pattern("motion", edge, 0, index, "selected", false));
        }
    }
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_constraint_tag("motion", "caption", Some("selected"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState| {
        ui.frame(Input::default(), bounds, 0.0, |f| { fixture::LAYOUT.render(f, bounds, state); });
    };
    state.set_motion_progress("motion", 1.0);
    render(&mut ui, &mut state);
    assert!(state.take_motion_trigger_events().iter().any(|e| e.positive && e.trigger.target == "caption"));
    state.set_motion_constraint_tag("motion", "caption", None);
    state.set_motion_constraint_tag("motion", "moving", Some("selected"));
    assert!(state.select_motion_transition("motion", "another_copy"));
    render(&mut ui, &mut state);
    assert!(state.take_motion_trigger_events().is_empty());
    state.set_motion_progress("motion", 0.0);
    render(&mut ui, &mut state);
    assert!(state.take_motion_trigger_events().iter().any(|e| e.negative && e.trigger.target == "moving"));
}

#[test]
fn pattern_trigger_rematches_tags_when_controllers_rebuild() {
    let mut edge = fixture::first_transition();
    let mut moving = *edge.scene.key_triggers.iter().find(|t| t.id == "caption_midpoint").unwrap();
    moving.target = "moving"; moving.receiver = "moving";
    let mut caption = moving; caption.target = "caption"; caption.receiver = "caption";
    edge.scene.key_triggers = Box::leak(Box::new([moving, caption]));
    edge.scene.stagger = 0.0;
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.install_motion_trigger_key_group("motion", 0, 0, 1, 0);
    assert!(state.install_motion_trigger_key_pattern("motion", 0, 0, 0, "selected", false));
    assert!(state.install_motion_trigger_key_pattern("motion", 0, 0, 1, "selected", false));
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_constraint_tag("motion", "caption", Some("selected"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut seek = |state: &mut LayoutState, progress| {
        state.set_motion_progress("motion", progress);
        ui.frame(Input::default(), bounds, 0.0, |f| { fixture::LAYOUT.render(f, bounds, state); });
        state.take_motion_trigger_events()
    };
    assert!(seek(&mut state, 1.0).iter().any(|e| e.positive && e.trigger.target == "caption"));
    seek(&mut state, 0.0);
    state.set_motion_constraint_tag("motion", "caption", None);
    state.set_motion_constraint_tag("motion", "moving", Some("selected"));
    assert!(seek(&mut state, 1.0).iter().any(|e| e.positive && e.trigger.target == "caption"));
    seek(&mut state, 0.0);
    assert!(state.rebuild_motion_trigger_targets("motion"));
    assert!(seek(&mut state, 1.0).iter().any(|e| e.positive && e.trigger.target == "moving"));
}

#[test]
fn pattern_trigger_shares_crossing_state_between_matched_children() {
    let mut edge = fixture::first_transition();
    let mut moving = *edge.scene.key_triggers.iter().find(|t| t.id == "caption_midpoint").unwrap();
    moving.target = "moving";
    moving.receiver = "moving";
    let mut caption = moving;
    caption.target = "caption";
    caption.receiver = "caption";
    edge.scene.key_triggers = Box::leak(Box::new([moving, caption]));
    edge.scene.stagger = 0.0;
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.install_motion_trigger_key_group("motion", 0, 0, 1, 0);
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (progress, positive) in [(1.0, true), (0.0, false)] {
        state.set_motion_progress("motion", progress);
        ui.frame(Input::default(), bounds, 0.0, |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
        let fired: Vec<_> = state.take_motion_trigger_events().into_iter().filter(|e| e.trigger.id == "caption_midpoint").collect();
        assert_eq!(fired.len(), 1, "{fired:?}");
        assert_eq!(fired[0].trigger.target, "moving");
        assert_eq!(fired[0].positive, positive);
        assert_eq!(fired[0].negative, !positive);
    }
}

#[test]
fn simultaneous_trigger_callbacks_follow_child_order() {
    let mut edge = fixture::first_transition();
    let caption = *edge.scene.key_triggers.iter().find(|t| t.id == "caption_midpoint").unwrap();
    let mut moving = caption;
    moving.target = "moving";
    moving.receiver = "moving";
    moving.id = "moving_cross";
    edge.scene.key_triggers = Box::leak(Box::new([caption, moving]));
    edge.scene.stagger = 0.0;
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    state.set_motion_progress("motion", 1.0);
    ui.frame(Input::default(), bounds, 0.0, |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
    let ids: Vec<_> = state.take_motion_trigger_events().into_iter().filter(|e| e.positive).map(|e| e.trigger.id).collect();
    assert_eq!(ids, ["moving_cross", "caption_midpoint"]);
}

#[test]
fn collision_trigger_root_uses_nested_parent_coordinates() {
    for post_layout in [false, true] {
        let mut edge = fixture::first_transition();
        let mut trigger = *edge.scene.key_triggers.iter().find(|t| t.id == "marker_collision").unwrap();
        trigger.collision = Some("motion");
        trigger.post_layout = post_layout;
        edge.scene.key_triggers = Box::leak(Box::new([trigger]));
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut ui = Ui::default();
        let viewport = Rect { x: 0.0, y: 0.0, width: 900.0, height: 900.0 };
        let parent = Rect { x: 400.0, y: 400.0, width: 348.0, height: 220.0 };
        ui.frame(Input::default(), viewport, 0.0, |f| { nested_fixture::LAYOUT.render(f, parent, &mut state); });
        let events = state.take_motion_trigger_events();
        assert!(events.iter().any(|e| e.trigger.id == "marker_collision" && e.positive), "post-layout {post_layout}: {events:?}");
    }
}

#[test]
fn collision_trigger_can_target_motion_layout_root() {
    for post_layout in [false, true] {
        let mut edge = fixture::first_transition();
        let mut trigger = *edge.scene.key_triggers.iter().find(|t| t.id == "marker_collision").unwrap();
        trigger.collision = Some("motion");
        trigger.post_layout = post_layout;
        edge.scene.key_triggers = Box::leak(Box::new([trigger]));
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut ui = Ui::default();
        let bounds = Rect { x: 400.0, y: 400.0, width: 348.0, height: 220.0 };
        let render = |ui: &mut Ui, state: &mut LayoutState| {
            ui.frame(Input::default(), bounds, 0.0, |f| { fixture::LAYOUT.render(f, bounds, state); });
        };
        render(&mut ui, &mut state);
        assert!(state.take_motion_trigger_events().iter().any(|e| e.trigger.id == "marker_collision" && e.negative));
        state.view_translation.insert("motion".into(), [-400.0, -400.0]);
        render(&mut ui, &mut state);
        let entered = state.take_motion_trigger_events();
        assert_eq!(entered.iter().any(|e| e.trigger.id == "marker_collision" && e.positive), post_layout);
        if post_layout {
            state.view_translation.remove("motion");
            render(&mut ui, &mut state);
            assert!(state.take_motion_trigger_events().iter().any(|e| e.trigger.id == "marker_collision" && e.negative));
        }
    }
}

#[test]
fn collision_target_under_anonymous_invisible_parent_is_laid_out() {
    use bhoo::android_xml::Visibility;
    let mut edge = fixture::first_transition();
    let mut trigger = *edge.scene.key_triggers.iter().find(|t| t.id == "marker_collision").unwrap();
    trigger.collision = Some("first_row");
    trigger.post_layout = false;
    edge.scene.key_triggers = Box::leak(Box::new([trigger]));
    let mut root = *edge.start;
    let mut children = root.children.to_vec();
    let scroll = children.iter_mut().find(|child| child.id == "nested").unwrap();
    let mut content = scroll.children.to_vec();
    assert!(content[0].id.is_empty());
    content[0].visibility = Visibility::Invisible;
    scroll.children = Box::leak(content.into_boxed_slice());
    root.children = Box::leak(children.into_boxed_slice());
    edge.start = Box::leak(Box::new(root));
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { pointer: Some([300.0, 170.0]), ..Input::default() }, bounds, 0.0, |f| {
        fixture::LAYOUT.render(f, bounds, &mut state);
    });
    assert!(state.take_motion_trigger_events().iter().any(|e| e.trigger.id == "marker_collision" && e.positive));
    assert!(!ui.semantics().iter().any(|node| &*node.label == "First row"));
}

#[test]
fn collision_target_under_invisible_parent_does_not_become_interactive() {
    use bhoo::android_xml::Visibility;
    let mut edge = fixture::first_transition();
    let mut trigger = *edge.scene.key_triggers.iter().find(|t| t.id == "marker_collision").unwrap();
    trigger.collision = Some("first_row");
    trigger.post_layout = false;
    edge.scene.key_triggers = Box::leak(Box::new([trigger]));
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.visibility.insert("nested".into(), Visibility::Invisible);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { pointer: Some([300.0, 170.0]), ..Input::default() }, bounds, 0.0, |f| {
        fixture::LAYOUT.render(f, bounds, &mut state);
    });
    assert!(state.take_motion_trigger_events().iter().any(|e| e.trigger.id == "marker_collision" && e.positive));
    assert!(!ui.semantics().iter().any(|node| &*node.label == "First row"));
    assert_eq!(state.visibility.get("nested"), Some(&Visibility::Invisible));
}

#[test]
fn invisible_nested_collision_target_keeps_bounds_and_transform() {
    use bhoo::android_xml::Visibility;
    let mut edge = fixture::first_transition();
    let mut trigger = *edge.scene.key_triggers.iter().find(|t| t.id == "marker_collision").unwrap();
    trigger.collision = Some("first_row");
    trigger.post_layout = true;
    edge.scene.key_triggers = Box::leak(Box::new([trigger]));
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.visibility.insert("first_row".into(), Visibility::Invisible);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState| {
        ui.frame(Input::default(), bounds, 0.0, |f| { fixture::LAYOUT.render(f, bounds, state); });
    };
    render(&mut ui, &mut state);
    assert!(state.take_motion_trigger_events().iter().any(|e| e.trigger.id == "marker_collision" && e.positive));
    state.view_translation.insert("first_row".into(), [200.0, 0.0]);
    render(&mut ui, &mut state);
    assert!(state.take_motion_trigger_events().iter().any(|e| e.trigger.id == "marker_collision" && e.negative));
    state.view_translation.remove("first_row");
    render(&mut ui, &mut state);
    assert!(state.take_motion_trigger_events().iter().any(|e| e.trigger.id == "marker_collision" && e.positive));
}

#[test]
fn nested_collision_uses_unscrolled_child_layout_coordinates() {
    use bhoo::android_xml::Size;
    let mut edge = fixture::first_transition();
    let mut trigger = *edge.scene.key_triggers.iter().find(|t| t.id == "marker_collision").unwrap();
    trigger.target = "marker";
    trigger.collision = Some("scroll_content");
    trigger.post_layout = false;
    edge.scene.key_triggers = Box::leak(Box::new([trigger]));
    let mut root = *edge.start;
    let mut children = root.children.to_vec();
    let scroll = children.iter_mut().find(|child| child.id == "nested").unwrap();
    let mut content = scroll.children.to_vec();
    content[0].id = "scroll_content";
    let mut rows = content[0].children.to_vec();
    for row in &mut rows { row.height = Size::Dp(80.0); }
    content[0].children = Box::leak(rows.into_boxed_slice());
    scroll.children = Box::leak(content.into_boxed_slice());
    root.children = Box::leak(children.into_boxed_slice());
    edge.start = Box::leak(Box::new(root));
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState| {
        ui.frame(Input::default(), bounds, 0.0, |f| { fixture::LAYOUT.render(f, bounds, state); });
    };
    render(&mut ui, &mut state);
    assert!(state.take_motion_trigger_events().iter().any(|e| e.trigger.id == "marker_collision" && e.positive));
    state.offsets.insert("nested".into(), 96.0);
    render(&mut ui, &mut state);
    assert!(state.offsets["nested"] > 90.0);
    assert!(!state.take_motion_trigger_events().iter().any(|e| e.trigger.id == "marker_collision"));
}

#[test]
fn collision_trigger_uses_nested_targets_parent_local_bounds_and_matrix() {
    for post_layout in [false, true] {
        let mut edge = fixture::first_transition();
        let mut trigger = *edge.scene.key_triggers.iter().find(|t| t.id == "marker_collision").unwrap();
        trigger.collision = Some("first_row");
        trigger.post_layout = post_layout;
        edge.scene.key_triggers = Box::leak(Box::new([trigger]));
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut ui = Ui::default();
        let bounds = Rect { x: 30.0, y: 40.0, width: 348.0, height: 220.0 };
        let render = |ui: &mut Ui, state: &mut LayoutState| {
            ui.frame(Input::default(), bounds, 0.0, |f| { fixture::LAYOUT.render(f, bounds, state); });
        };
        render(&mut ui, &mut state);
        assert!(state.take_motion_trigger_events().iter().any(|e| e.trigger.id == "marker_collision" && e.positive && e.cross));
        state.view_translation.insert("first_row".into(), [200.0, 0.0]);
        render(&mut ui, &mut state);
        let translated = state.take_motion_trigger_events();
        assert_eq!(translated.iter().any(|e| e.trigger.id == "marker_collision" && e.negative), post_layout);
        state.view_translation.remove("first_row");
        render(&mut ui, &mut state);
        state.take_motion_trigger_events();
        state.set_motion_progress("motion", 1.0);
        render(&mut ui, &mut state);
        assert!(state.take_motion_trigger_events().iter().any(|e| e.trigger.id == "marker_collision" && e.negative));
    }
}

#[test]
fn collision_trigger_accepts_its_own_target() {
    let mut edge = fixture::first_transition();
    let mut trigger = *edge.scene.key_triggers.iter().find(|t| t.id == "marker_collision").unwrap();
    trigger.collision = Some(trigger.target);
    edge.scene.key_triggers = Box::leak(Box::new([trigger]));
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (progress, first) in [(0.0, true), (0.5, false), (1.0, false)] {
        state.set_motion_progress("motion", progress);
        ui.frame(Input::default(), bounds, 0.0, |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
        let events = state.take_motion_trigger_events();
        if first {
            assert!(events.iter().any(|e| e.trigger.id == "marker_collision" && e.positive && e.cross));
        } else {
            assert!(events.iter().all(|e| e.trigger.id != "marker_collision"));
        }
    }
}

#[test]
fn xml_collision_trigger_tracks_entry_exit_and_post_layout_translation() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    let mut seek = |state: &mut LayoutState, progress| {
        state.set_motion_progress("motion", progress);
        ui.frame(Input::default(), bounds, 0.0, |f| {
            fixture::LAYOUT.render(f, bounds, state);
        });
        state
            .take_motion_trigger_events()
            .into_iter()
            .find(|event| event.trigger.id == "marker_collision")
    };
    let initial = seek(&mut state, 0.0).unwrap();
    assert!(initial.negative && !initial.cross);
    let entered = seek(&mut state, 0.75).unwrap();
    assert!(entered.positive && entered.cross);
    assert_eq!(entered.trigger.receiver, "first_row");
    assert!(seek(&mut state, 0.75).is_none());

    state.view_translation.insert("marker".into(), [245.0, 0.0]);
    let exited = seek(&mut state, 0.75).unwrap();
    assert!(exited.negative && exited.cross);
    state.view_translation.remove("marker");
    assert!(seek(&mut state, 0.75).unwrap().positive);
    assert!(seek(&mut state, 1.0).unwrap().negative);
}

#[test]
fn relative_motion_preserves_explicit_angle_and_radius() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    for (progress, x, y) in [
        (0.0, 59.0, 64.0),
        (0.5, 94.70889, 150.20889),
        (1.0, 8.5, 114.5),
    ] {
        state.set_motion_progress("motion", progress);
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
        assert!(commands.iter().any(|command| matches!(command,
            DrawCommand::RoundedRect { bounds, color, .. }
            if *color == bhoo::Color(23, 130, 107, 255)
                && (bounds.x - x).abs() < 0.001 && (bounds.y - y).abs() < 0.001)));
    }
}

#[test]
fn selects_the_return_edge_without_losing_the_shared_state() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(
            Input {
                time,
                ..Input::default()
            },
            bounds,
            0.0,
            |f| {
                fixture::LAYOUT.render(f, bounds, state);
            },
        );
        ui.semantics()
            .iter()
            .find(|node| &*node.label == "Tap me")
            .unwrap()
            .bounds
    };
    assert_eq!(state.motion_current_state("motion"), Some("compact"));
    let compact = render(&mut ui, &mut state, 1.0);
    state.set_motion_progress("motion", 1.0);
    let expanded = render(&mut ui, &mut state, 1.1);
    assert_eq!(state.motion_current_state("motion"), Some("expanded"));
    assert!(!state.select_motion_transition("motion", "missing"));
    assert!(state.select_motion_transition("motion", "return"));
    assert_eq!(state.motion_progress("motion"), 0.0);
    assert_eq!(render(&mut ui, &mut state, 1.2), expanded);
    state.play_motion("motion", true);
    render(&mut ui, &mut state, 1.3);
    render(&mut ui, &mut state, 1.45);
    assert!((state.motion_progress("motion") - 0.5).abs() < 0.0001);
    assert_eq!(state.motion_current_state("motion"), None);
    assert_eq!(render(&mut ui, &mut state, 1.7), compact);
    assert_eq!(state.motion_current_state("motion"), Some("compact"));
}

#[test]
fn automatic_handoff_considers_other_edges_and_bounds_instant_cycles() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(
            Input {
                time,
                ..Input::default()
            },
            bounds,
            0.0,
            |f| {
                fixture::LAYOUT.render(f, bounds, state);
            },
        );
    };

    render(&mut ui, &mut state, 1.0);
    render(&mut ui, &mut state, 1.8);
    assert_eq!(state.motion_current_state("motion"), Some("expanded"));
    assert!(ui.next_wakeup().is_some());
    render(&mut ui, &mut state, 1.82);
    assert_eq!(state.motion_progress("motion"), 0.0);
    assert_eq!(state.motion_current_state("motion"), Some("expanded"));
    render(&mut ui, &mut state, 1.97);
    assert!((state.motion_progress("motion") - 0.5).abs() < 0.001);
    render(&mut ui, &mut state, 2.2);
    assert_eq!(state.motion_current_state("motion"), Some("compact"));

    fixture::install_motion_scenes(&mut state);
    ui.motion_preference = MotionPreference::Reduced;
    render(&mut ui, &mut state, 3.0);
    assert_eq!(state.motion_current_state("motion"), Some("expanded"));
    render(&mut ui, &mut state, 3.02);
    assert_eq!(state.motion_current_state("motion"), Some("compact"));
    render(&mut ui, &mut state, 3.04);
    assert_eq!(state.motion_current_state("motion"), Some("compact"));
    assert!(ui.next_wakeup().is_none());
}

#[test]
fn destination_selection_uses_specific_then_global_template() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(
            Input {
                time,
                ..Input::default()
            },
            bounds,
            0.0,
            |f| {
                fixture::LAYOUT.render(f, bounds, state);
            },
        );
    };
    assert!(!state.transition_motion_to_state("motion", "missing"));
    assert!(state.transition_motion_to_state("motion", "settled"));
    render(&mut ui, &mut state, 1.0);
    render(&mut ui, &mut state, 1.45);
    assert!((state.motion_progress("motion") - 0.5).abs() < 0.001);
    assert!(!state.transition_motion_to_state("motion", "missing"));
    render(&mut ui, &mut state, 2.0);
    assert_eq!(state.motion_current_state("motion"), Some("settled"));

    assert!(state.transition_motion_to_state("motion", "shared"));
    render(&mut ui, &mut state, 2.1);
    render(&mut ui, &mut state, 2.35);
    assert!((state.motion_progress("motion") - 0.5).abs() < 0.001);
    render(&mut ui, &mut state, 2.7);
    assert_eq!(state.motion_current_state("motion"), Some("shared"));
}

#[test]
fn retarget_from_rendered_pose_preserves_geometry_and_reaches_destination() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds
    };
    assert!(state.transition_motion_to_state("motion", "settled"));
    render(&mut ui, &mut state, 1.0);
    let before = render(&mut ui, &mut state, 1.45);
    state.take_motion_transition_events();
    assert!(state.transition_motion_to_state("motion", "shared"));
    assert_eq!(state.motion_current_state("motion"), None);
    assert_eq!(state.active_motion_transition("motion"), Some(""));
    let after = render(&mut ui, &mut state, 1.46);
    assert!((before.x - after.x).abs() < 0.01 && (before.y - after.y).abs() < 0.01
        && (before.width - after.width).abs() < 0.01 && (before.height - after.height).abs() < 0.01,
        "retarget jumped from {before:?} to {after:?}");
    render(&mut ui, &mut state, 2.5);
    assert_eq!(state.motion_current_state("motion"), Some("shared"));
    let events = state.take_motion_transition_events();
    assert!(events.iter().any(|event| matches!(event.kind, bhoo::android_xml::MotionTransitionEventKind::Started)));
    assert!(events.iter().any(|event| matches!(event.kind, bhoo::android_xml::MotionTransitionEventKind::Completed { state: "shared" })));
    assert!(events.iter().all(|event| event.start_state.is_empty() && event.end_state == "shared" && event.transition.is_empty()));
}

#[test]
fn repeated_retarget_does_not_reverse_to_generated_edges_artificial_start() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds
    };
    assert!(state.transition_motion_to_state("motion", "settled"));
    render(&mut ui, &mut state, 1.0);
    render(&mut ui, &mut state, 1.45);
    assert!(state.transition_motion_to_state("motion", "shared"));
    render(&mut ui, &mut state, 1.5);
    let before = render(&mut ui, &mut state, 1.7);
    assert!(state.transition_motion_to_state("motion", "compact"));
    assert_eq!(state.motion_current_state("motion"), None);
    let after = render(&mut ui, &mut state, 1.71);
    assert!((before.x - after.x).abs() < 0.01 && (before.y - after.y).abs() < 0.01);
    render(&mut ui, &mut state, 3.0);
    assert_eq!(state.motion_current_state("motion"), Some("compact"));
}

#[test]
fn retarget_preserves_sampled_rotation_then_interpolates_to_destination() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionEasing, MotionProperty, MotionPropertyTrack};
    let mut first = fixture::first_transition();
    first.scene.easing = MotionEasing::Linear; first.scene.stagger = 0.0;
    first.scene.quantizers = &[]; first.scene.position_tracks = &[]; first.scene.path_rotations = &[];
    first.scene.pivot_targets = &[];
    first.scene.property_tracks = &[
        MotionPropertyTrack { target: "moving", property: MotionProperty::Rotation, linear: true, keys: &[(0.0,0.0),(1.0,60.0)] },
        MotionPropertyTrack { target: "moving", property: MotionProperty::PivotX, linear: true, keys: &[(0.0,10.0),(1.0,30.0)] },
    ];
    first.scene.custom_tracks = &[MotionCustomTrack { target: "moving", name: "level", linear: true, keys: &[],
        start: Some(MotionCustomValue::Float(2.0)), end: Some(MotionCustomValue::Float(10.0)) }];
    let mut next = first;
    next.id = ""; next.end_state = "new_destination"; next.scene.duration = 1.0;
    next.scene.pivot_targets = &[("moving", "marker")];
    next.scene.property_tracks = &[
        MotionPropertyTrack { target: "moving", property: MotionProperty::Rotation, linear: true, keys: &[(0.5,10.0),(1.0,90.0)] },
        MotionPropertyTrack { target: "moving", property: MotionProperty::PivotX, linear: true, keys: &[(0.5,40.0),(1.0,50.0)] },
    ];
    next.scene.custom_tracks = &[
        MotionCustomTrack { target: "moving", name: "level", linear: true, keys: &[],
            start: Some(MotionCustomValue::Float(0.0)), end: Some(MotionCustomValue::Float(20.0)) },
        MotionCustomTrack { target: "moving", name: "keyed", linear: true,
            keys: &[(0.5, MotionCustomValue::Float(12.0))],
            start: Some(MotionCustomValue::Float(0.0)), end: Some(MotionCustomValue::Float(20.0)) },
    ];
    let concrete = bhoo::android_xml::MotionTransition {
        id: "concrete_destination", scene: bhoo::android_xml::MotionScene { duration: 0.1, ..next.scene }, ..next
    };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([first,concrete,next])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); })
    };
    state.set_motion_progress("motion", 0.5);
    let before = render(&mut ui, &mut state, 1.0);
    assert_eq!(state.motion_custom_value("motion", "moving", "level"), Some(MotionCustomValue::Float(6.0)));
    assert!(before.iter().any(|cmd| matches!(cmd, DrawCommand::PushTransform { rotation_rad, .. } if (rotation_rad.to_degrees() - 30.0).abs() < 0.01)));
    assert!(state.transition_motion_to_state("motion", "new_destination"));
    for (time, angle, pivot, keyed) in [(1.1,30.0,20.0,4.0),(1.35,20.0,30.0,8.0),(1.6,10.0,40.0,12.0),(2.1,90.0,50.0,20.0)] {
        let commands = render(&mut ui, &mut state, time);
        let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
        assert!(commands.iter().any(|cmd| matches!(cmd, DrawCommand::PushTransform { rotation_rad, origin, .. }
            if (rotation_rad.to_degrees() - angle).abs() < 0.01 && (origin[0] - rect.x - pivot).abs() < 0.01)), "time {time} angle {angle} pivot {pivot}, rect {rect:?}, commands {commands:?}");
        assert_eq!(state.motion_custom_value("motion", "moving", "level"), Some(MotionCustomValue::Float(if time < 2.1 { 6.0 } else { 20.0 })));
        assert_eq!(state.motion_custom_value("motion", "moving", "keyed"), Some(MotionCustomValue::Float(keyed)));
    }
}

#[test]
fn explicit_dimensions_animate_between_variants_of_current_state() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "responsive_expand"));
    let bounds = Rect { x: 0.0, y: 0.0, width: 390.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x
    };
    assert!((render(&mut ui, &mut state, 1.0) - 16.0).abs() < 0.01);
    assert_eq!(state.motion_current_state("motion"), Some("responsive"));
    assert!(state.transition_motion_to_state_with_dimensions("motion", "responsive", 450, 220, 1000));
    assert!((render(&mut ui, &mut state, 1.1) - 16.0).abs() < 0.01);
    let middle = render(&mut ui, &mut state, 1.6);
    assert!(middle > 16.0 && middle < 64.0, "variant transition midpoint {middle}");
    assert!((render(&mut ui, &mut state, 2.1) - 64.0).abs() < 0.01);
    assert_eq!(state.motion_current_state("motion"), Some("wide"));
    assert!(state.transition_motion_to_state("motion", "responsive"));
    assert!(state.transition_motion_to_state_with_dimensions("motion", "responsive", -1, -1, 1000));
    assert!((render(&mut ui, &mut state, 2.2) - 64.0).abs() < 0.01);
    assert_eq!(state.motion_current_state("motion"), Some("wide"));
    assert!(state.transition_motion_to_state_with_dimensions("motion", "responsive", 390, 220, 1000));
    assert!((render(&mut ui, &mut state, 2.3) - 64.0).abs() < 0.01);
    let middle = render(&mut ui, &mut state, 2.8);
    assert!(middle > 16.0 && middle < 64.0, "reverse variant midpoint {middle}");
    assert!((render(&mut ui, &mut state, 3.3) - 16.0).abs() < 0.01);
    assert_eq!(state.motion_current_state("motion"), Some("compact"));
}

#[test]
fn responsive_request_retargets_animated_replacement_to_selected_variant() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "responsive_expand"));
    let bounds = Rect { x: 0.0, y: 0.0, width: 390.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds
    };
    render(&mut ui, &mut state, 1.0);
    let mut changed = state.clone_motion_constraint_set("motion", "responsive").unwrap();
    changed.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(88.0);
    assert!(state.animate_motion_constraint_set("motion", "responsive", changed, 1.0));
    render(&mut ui, &mut state, 1.1);
    let before = render(&mut ui, &mut state, 1.6);
    assert!(state.transition_motion_to_state_with_dimensions("motion", "responsive", 450, 220, 1000));
    let after = render(&mut ui, &mut state, 1.7);
    assert!((before.x - after.x).abs() < 0.02 && (before.width - after.width).abs() < 0.02);
    let end = render(&mut ui, &mut state, 2.8);
    assert!((end.x - 64.0).abs() < 0.02, "selected wide variant: {end:?}");
}

#[test]
fn retarget_to_responsive_state_uses_explicit_physical_dimensions() {
    for density in [1.0, 2.0] {
        let mut ui = Ui::default();
        let mut state = LayoutState::default();
        state.density = density;
        fixture::install_motion_scenes(&mut state);
        state.set_motion_auto_transition_enabled("motion", false);
        let render = |ui: &mut Ui, state: &mut LayoutState, time, width| {
            let bounds = Rect { x: 0.0, y: 0.0, width, height: 220.0 * density };
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |frame| { fixture::LAYOUT.render(frame, bounds, state); });
            ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds
        };
        assert!(state.transition_motion_to_state("motion", "settled"));
        render(&mut ui, &mut state, 1.0, 450.0 * density);
        let start = render(&mut ui, &mut state, 1.45, 450.0 * density);
        assert!(state.transition_motion_to_state_with_dimensions("motion", "responsive", (450.0 * density) as i32, (220.0 * density) as i32, 1000));
        let captured = render(&mut ui, &mut state, 1.5, 390.0 * density);
        assert!((captured.x - start.x).abs() < 0.02);
        let end = render(&mut ui, &mut state, 2.6, 390.0 * density);
        assert_eq!(state.motion_current_state("motion"), Some("responsive"));
        assert!((end.x - 64.0 * density).abs() < 0.02, "density {density}, selected wide variant: {end:?}");
    }
}

#[test]
fn retarget_to_responsive_state_without_dimensions_uses_base_set() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let render = |ui: &mut Ui, state: &mut LayoutState, time, width| {
        let bounds = Rect { x: 0.0, y: 0.0, width, height: 220.0 };
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds
    };
    assert!(state.transition_motion_to_state("motion", "settled"));
    render(&mut ui, &mut state, 1.0, 450.0);
    let start = render(&mut ui, &mut state, 1.45, 450.0);
    assert!(state.transition_motion_to_state("motion", "responsive"));
    let captured = render(&mut ui, &mut state, 1.5, 450.0);
    assert!((captured.x - start.x).abs() < 0.01);
    render(&mut ui, &mut state, 1.7, 390.0);
    let end = render(&mut ui, &mut state, 3.0, 450.0);
    assert_eq!(state.motion_current_state("motion"), Some("responsive"));
    assert!((end.x - 16.0).abs() < 0.01, "unknown-size destination should use the base set: {end:?}");
}

#[test]
fn retarget_with_relative_destination_uses_unknown_start_geometry() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionPositionTrack, MotionQuantizer};
    let mut first = fixture::first_transition();
    first.scene.easing = MotionEasing::Linear; first.scene.stagger = 0.0;
    first.scene.path_arc = MotionPathArc::None; first.scene.child_path_arcs = &[];
    first.scene.quantizers = &[]; first.scene.position_tracks = &[]; first.scene.path_rotations = &[];
    first.scene.property_tracks = &[]; first.scene.relative_targets = &[];
    let mut next = first; next.id = ""; next.end_state = "new_destination"; next.scene.duration = 1.0;
    next.scene.relative_targets = &[("moving", "marker")];
    next.scene.quantizers = &[MotionQuantizer { target: "moving", steps: 2, phase: 0.5, easing: None }];
    next.scene.position_tracks = &[MotionPositionTrack { target: "moving", start_easing: Some(MotionEasing::EaseIn), linear: true, keys: &[] }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([first,next])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds
    };
    state.set_motion_progress("motion", 1.0);
    let end = render(&mut ui, &mut state, 0.5);
    state.set_motion_progress("motion", 0.25);
    let start = render(&mut ui, &mut state, 1.0);
    assert!(state.transition_motion_to_state("motion", "new_destination"));
    render(&mut ui, &mut state, 1.1);
    let middle = render(&mut ui, &mut state, 1.5);
    assert!((middle.x - (start.x * 0.6 + end.x * 0.4)).abs() < 0.02
        && (middle.y - (start.y * 0.6 + end.y * 0.4)).abs() < 0.02,
        "start {start:?}, middle {middle:?}, end {end:?}");
}

#[test]
fn negative_stagger_advances_retargeted_child_at_zero_progress() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, Node, RelativeRule, Size,
        RULE_CONSTRAINT_START_TO_START, RULE_CONSTRAINT_TOP_TO_TOP};
    let mut first = fixture::first_transition();
    let mut a = *first.start.children.iter().find(|child| child.id == "moving").unwrap();
    a.width = Size::Dp(40.0); a.height = Size::Dp(40.0); a.margin = [10.0,12.0,0.0,0.0]; a.margin_relative = [None;2];
    a.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" },
        RelativeRule { kind: RULE_CONSTRAINT_TOP_TO_TOP, anchor: "parent" }];
    let b = Node { id: "second", text: "Second", margin: [200.0,12.0,0.0,0.0], ..a };
    let start = Box::leak(Box::new(Node { children: Box::leak(vec![a,b].into_boxed_slice()), ..*first.start }));
    a.margin[0] = 110.0;
    let end = Box::leak(Box::new(Node { children: Box::leak(vec![a,b].into_boxed_slice()), ..*first.start }));
    first.start = start; first.scene.end = end; first.scene.duration = 1.0; first.scene.easing = MotionEasing::Linear;
    first.scene.stagger = 0.0; first.scene.path_arc = MotionPathArc::None; first.scene.child_path_arcs = &[];
    first.scene.position_tracks = &[]; first.scene.property_tracks = &[]; first.scene.path_rotations = &[];
    first.scene.quantizers = &[]; first.scene.pivot_targets = &[]; first.scene.relative_targets = &[];
    first.scene.custom_tracks = &[]; first.scene.cycles = &[]; first.scene.time_cycles = &[]; first.scene.key_triggers = &[];
    let mut next = first; next.id = ""; next.end_state = "new_destination"; next.scene.stagger = -0.5;
    let mut state = LayoutState::default(); state.install_motion_transitions("motion", Box::leak(Box::new([first,next])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default(); let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { start.render(frame, bounds, state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x
    };
    state.set_motion_progress("motion", 0.25);
    assert!((render(&mut ui, &mut state, 1.0) - 35.0).abs() < 0.02);
    assert!(state.transition_motion_to_state("motion", "new_destination"));
    assert!((render(&mut ui, &mut state, 1.1) - 60.0).abs() < 0.02);
    assert_eq!(state.motion_progress("motion"), 0.0);
}

#[test]
fn retargeted_native_endpoint_keys_override_captured_and_destination_values() {
    use bhoo::android_xml::{MotionEasing, MotionProperty, MotionPropertyTrack};
    let mut first = fixture::first_transition();
    first.scene.easing = MotionEasing::Linear; first.scene.stagger = 0.0;
    first.scene.quantizers = &[]; first.scene.pivot_targets = &[]; first.scene.path_rotations = &[];
    first.scene.property_tracks = &[MotionPropertyTrack { target: "moving", property: MotionProperty::Rotation,
        linear: true, keys: &[(0.0,30.0),(1.0,30.0)] }];
    let mut next = first; next.id = ""; next.end_state = "new_destination"; next.scene.duration = 1.0;
    next.scene.property_tracks = &[MotionPropertyTrack { target: "moving", property: MotionProperty::Rotation,
        linear: true, keys: &[(0.0,99.0),(1.0,88.0)] }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([first,next])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default(); let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    state.set_motion_progress("motion", 0.5);
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!(state.transition_motion_to_state("motion", "new_destination"));
    for (time, angle) in [(1.1,99.0),(1.6,93.5),(2.1,88.0)] {
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(commands.iter().any(|cmd| matches!(cmd, DrawCommand::PushTransform { rotation_rad, .. }
            if (rotation_rad.to_degrees() - angle).abs() < 0.01)), "time {time}, angle {angle}");
    }
}

#[test]
fn retarget_preserves_previously_active_progress_interpolator() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc};
    let mut first = fixture::first_transition();
    first.scene.easing = MotionEasing::EaseIn; first.scene.duration = 1.0; first.scene.stagger = 0.0;
    first.scene.path_arc = MotionPathArc::None; first.scene.child_path_arcs = &[];
    first.scene.quantizers = &[]; first.scene.position_tracks = &[]; first.scene.path_rotations = &[];
    first.scene.property_tracks = &[]; first.scene.relative_targets = &[];
    let mut next = first; next.id = ""; next.end_state = "new_destination"; next.scene.easing = MotionEasing::EaseOut;
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([first,next])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default(); let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds
    };
    state.set_motion_progress("motion", 1.0); let end = render(&mut ui, &mut state, 0.5);
    state.set_motion_progress("motion", 0.0); state.play_motion("motion", true);
    render(&mut ui, &mut state, 1.0); let start = render(&mut ui, &mut state, 1.5);
    assert!(state.transition_motion_to_state("motion", "new_destination"));
    assert_eq!(state.motion_start_state("motion"), None);
    assert_eq!(state.motion_end_state("motion"), Some("new_destination"));
    render(&mut ui, &mut state, 1.6); let middle = render(&mut ui, &mut state, 2.1);
    assert!((middle.x - (start.x * 0.75 + end.x * 0.25)).abs() < 0.02,
        "start {start:?}, middle {middle:?}, end {end:?}");
    let mut unanimated = LayoutState::default();
    unanimated.install_motion_transitions("motion", Box::leak(Box::new([first,next])));
    unanimated.set_motion_auto_transition_enabled("motion", false);
    unanimated.set_motion_progress("motion", 0.5);
    let start = render(&mut ui, &mut unanimated, 3.0);
    assert!(unanimated.transition_motion_to_state("motion", "new_destination"));
    render(&mut ui, &mut unanimated, 3.1);
    let middle = render(&mut ui, &mut unanimated, 3.6);
    assert!((middle.x - (start.x + end.x) * 0.5).abs() < 0.02, "without a prior timed interpolation: {middle:?}");
}

#[test]
fn retarget_from_stateful_view_transition_keeps_its_interpolator() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionViewTransition, Size};
    let mut first = fixture::first_transition();
    first.scene.easing = MotionEasing::Linear; first.scene.duration = 1.0; first.scene.stagger = 0.0;
    first.scene.path_arc = MotionPathArc::None; first.scene.child_path_arcs = &[];
    first.scene.quantizers = &[]; first.scene.position_tracks = &[]; first.scene.path_rotations = &[];
    first.scene.property_tracks = &[]; first.scene.relative_targets = &[];
    let mut next = first; next.id = ""; next.end_state = "new_destination";
    let transition = MotionViewTransition {
        id: "shrink", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
        sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::EaseIn,
        duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
        position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
        path_arc: MotionPathArc::None, margins: [None; 6], width: Some(Size::Dp(76.0)), height: None, alpha: None, visibility: None,
    };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([first, next])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    let mut ui = Ui::default(); let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds
    };
    state.set_motion_progress("motion", 1.0); let end = render(&mut ui, &mut state, 0.5);
    state.set_motion_progress("motion", 0.0);
    assert!(state.run_motion_view_transition("motion", "shrink"));
    render(&mut ui, &mut state, 1.0); let start = render(&mut ui, &mut state, 1.5);
    assert!(state.transition_motion_to_state("motion", "new_destination"));
    render(&mut ui, &mut state, 1.6); let middle = render(&mut ui, &mut state, 2.1);
    assert!((middle.x - (start.x * 0.75 + end.x * 0.25)).abs() < 0.02,
        "start {start:?}, middle {middle:?}, end {end:?}");
}

#[test]
fn retargeted_path_rotation_distinguishes_absent_from_explicit_zero() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack};
    for explicit in [false, true] {
        let mut first = fixture::first_transition();
        first.scene.easing = MotionEasing::Linear; first.scene.stagger = 0.0;
        first.scene.path_arc = MotionPathArc::None; first.scene.child_path_arcs = &[];
        first.scene.quantizers = &[]; first.scene.position_tracks = &[]; first.scene.path_rotations = &[];
        first.scene.pivot_targets = &[]; first.scene.relative_targets = &[];
        first.scene.property_tracks = &[MotionPropertyTrack { target: "moving", property: MotionProperty::Rotation,
            linear: true, keys: &[(0.0,30.0),(1.0,30.0)] }];
        let mut next = first; next.id = ""; next.end_state = "new_destination"; next.scene.duration = 1.0;
        next.scene.property_tracks = &[MotionPropertyTrack { target: "moving", property: MotionProperty::Rotation,
            linear: true, keys: &[(1.0,0.0)] }];
        next.scene.path_rotations = &[("moving", 90.0, 0.0)];
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([first,next])));
        state.install_motion_constraint_set_path_rotations("motion", "new_destination", if explicit { &[("moving",0.0)] } else { &[] });
        state.set_motion_auto_transition_enabled("motion", false);
        let mut ui = Ui::default(); let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let render = |ui: &mut Ui, state: &mut LayoutState, time| {
            let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |frame| { fixture::LAYOUT.render(frame, bounds, state); });
            let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
            (rect, commands)
        };
        state.set_motion_progress("motion", 1.0); let (end, _) = render(&mut ui, &mut state, 0.5);
        state.set_motion_progress("motion", 0.25); let (start, _) = render(&mut ui, &mut state, 1.0);
        let tangent = (end.y + end.height * 0.5 - start.y - start.height * 0.5)
            .atan2(end.x + end.width * 0.5 - start.x - start.width * 0.5).to_degrees();
        assert!(state.transition_motion_to_state("motion", "new_destination"));
        render(&mut ui, &mut state, 1.1);
        let (_, commands) = render(&mut ui, &mut state, 1.6);
        let expected = if explicit { tangent } else { 15.0 };
        assert!(commands.iter().any(|cmd| matches!(cmd, DrawCommand::PushTransform { rotation_rad, .. }
            if (rotation_rad.to_degrees() - expected).abs() < 0.1)), "explicit {explicit}, expected {expected}");
    }
}

#[test]
fn retargeted_endpoint_path_rotation_starts_at_androidx_default_offset() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc};
    let mut first = fixture::first_transition();
    first.scene.easing = MotionEasing::Linear; first.scene.stagger = 0.0;
    first.scene.path_arc = MotionPathArc::None; first.scene.child_path_arcs = &[];
    first.scene.quantizers = &[]; first.scene.position_tracks = &[]; first.scene.path_rotations = &[];
    first.scene.pivot_targets = &[]; first.scene.relative_targets = &[]; first.scene.property_tracks = &[];
    let mut next = first; next.id = ""; next.end_state = "new_destination"; next.scene.duration = 1.0;
    next.scene.path_rotations = &[("moving", 90.0, 90.0)];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([first,next])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default(); let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
        (rect, commands)
    };
    state.set_motion_progress("motion", 1.0); let (end, _) = render(&mut ui, &mut state, 0.5);
    state.set_motion_progress("motion", 0.25); let (start, _) = render(&mut ui, &mut state, 1.0);
    let dx = end.x + end.width * 0.5 - start.x - start.width * 0.5;
    let dy = end.y + end.height * 0.5 - start.y - start.height * 0.5;
    let tangent = dy.atan2(dx).to_degrees();
    assert!(state.transition_motion_to_state("motion", "new_destination"));
    for (time, offset) in [(1.1,0.0), (1.6,45.0)] {
        let (_, commands) = render(&mut ui, &mut state, time);
        assert!(commands.iter().any(|cmd| matches!(cmd, DrawCommand::PushTransform { rotation_rad, .. }
            if (rotation_rad.to_degrees() - tangent - offset).abs() < 0.1)), "time {time}, tangent {tangent}, offset {offset}");
    }
}

#[test]
fn retargeted_visibility_uses_captured_view_not_generated_start_set() {
    use bhoo::android_xml::{MotionEasing, Node, Visibility};
    let mut first = fixture::first_transition();
    first.scene.easing = MotionEasing::Linear; first.scene.stagger = 0.0; first.scene.quantizers = &[];
    let gone = |root: &'static Node| {
        let mut children = root.children.to_vec();
        children.iter_mut().find(|child| child.id == "moving").unwrap().visibility = Visibility::Gone;
        Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*root })) as &'static Node
    };
    let mut next = first; next.id = ""; next.end_state = "new_destination"; next.scene.duration = 1.0;
    next.start = gone(first.start); next.scene.end = gone(first.scene.end);
    next.scene.visibility_modes = &[("moving", true, false)];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([first,next])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default(); let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        ui.semantics().iter().any(|node| &*node.label == "Tap me")
    };
    state.set_motion_progress("motion", 0.5);
    assert!(render(&mut ui, &mut state, 1.0));
    assert!(state.transition_motion_to_state("motion", "new_destination"));
    assert!(render(&mut ui, &mut state, 1.1));
    assert!(render(&mut ui, &mut state, 1.6));
    assert!(!render(&mut ui, &mut state, 2.1));
    let mut hidden = first;
    hidden.start = gone(first.start); hidden.scene.end = gone(first.scene.end);
    let mut visible = first;
    visible.id = ""; visible.end_state = "visible_destination"; visible.scene.duration = 1.0;
    visible.scene.visibility_modes = &[("moving", true, false)];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([hidden,visible])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    state.set_motion_progress("motion", 0.5);
    assert!(!render(&mut ui, &mut state, 3.0));
    assert!(state.transition_motion_to_state("motion", "visible_destination"));
    assert!(!render(&mut ui, &mut state, 3.1));
    assert!(render(&mut ui, &mut state, 3.6));
    assert!(render(&mut ui, &mut state, 4.1));
}

#[test]
fn seeking_and_reversing_retargeted_transition_keep_captured_start() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionTransitionEventKind};
    let mut first = fixture::first_transition();
    first.scene.easing = MotionEasing::Linear; first.scene.stagger = 0.0;
    first.scene.path_arc = MotionPathArc::None; first.scene.child_path_arcs = &[];
    first.scene.quantizers = &[]; first.scene.position_tracks = &[]; first.scene.path_rotations = &[];
    first.scene.property_tracks = &[]; first.scene.relative_targets = &[];
    let mut next = first; next.id = ""; next.end_state = "new_destination"; next.scene.duration = 1.0;
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([first,next])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default(); let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds
    };
    state.set_motion_progress("motion", 1.0); let end = render(&mut ui, &mut state, 0.5);
    state.set_motion_progress("motion", 0.25); let captured = render(&mut ui, &mut state, 1.0);
    assert!(state.transition_motion_to_state("motion", "new_destination"));
    render(&mut ui, &mut state, 1.1);
    state.set_motion_progress("motion", 0.5);
    let middle = render(&mut ui, &mut state, 1.2);
    assert!((middle.x - (captured.x + end.x) * 0.5).abs() < 0.02);
    state.take_motion_transition_events();
    state.set_motion_progress("motion", 0.0);
    let start = render(&mut ui, &mut state, 1.3);
    assert!((start.x - captured.x).abs() < 0.02);
    assert_eq!(state.motion_current_state("motion"), None);
    assert!(!state.take_motion_transition_events().iter().any(|event| matches!(event.kind, MotionTransitionEventKind::Completed { .. })));
    state.play_motion("motion", true);
    render(&mut ui, &mut state, 1.4); render(&mut ui, &mut state, 2.5);
    assert_eq!(state.motion_current_state("motion"), Some("new_destination"));
}

#[test]
fn retarget_before_a_seek_is_rendered_uses_last_visible_pose() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds
    };
    let visible = render(&mut ui, &mut state, 1.0);
    assert!(state.select_motion_transition("motion", "return"));
    state.set_motion_progress("motion", 0.5);
    assert!(state.motion_view_layout_velocity("motion", "moving", [0.0,0.0], true).is_none());
    assert!(state.transition_motion_to_state("motion", "shared"));
    let first = render(&mut ui, &mut state, 1.1);
    assert!((first.x - visible.x).abs() < 0.01 && (first.y - visible.y).abs() < 0.01,
        "visible {visible:?}, retargeted {first:?}");
}

#[test]
fn retargeted_layout_and_transformed_velocity_use_captured_start() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack};
    let mut first = fixture::first_transition();
    first.scene.easing = MotionEasing::Linear; first.scene.stagger = 0.0;
    first.scene.path_arc = MotionPathArc::None; first.scene.child_path_arcs = &[];
    first.scene.quantizers = &[]; first.scene.position_tracks = &[]; first.scene.path_rotations = &[];
    first.scene.pivot_targets = &[]; first.scene.relative_targets = &[];
    first.scene.property_tracks = &[MotionPropertyTrack { target: "moving", property: MotionProperty::TranslationX,
        linear: true, keys: &[(0.0,20.0),(1.0,20.0)] }];
    let mut next = first; next.id = ""; next.end_state = "new_destination"; next.scene.duration = 1.0;
    next.scene.property_tracks = &[MotionPropertyTrack { target: "moving", property: MotionProperty::TranslationX,
        linear: true, keys: &[(1.0,0.0)] }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([first,next])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds
    };
    state.set_motion_progress("motion", 1.0);
    let end = render(&mut ui, &mut state, 0.5);
    state.set_motion_progress("motion", 0.25);
    let start = render(&mut ui, &mut state, 1.0);
    assert!(state.transition_motion_to_state("motion", "new_destination"));
    render(&mut ui, &mut state, 1.1);
    render(&mut ui, &mut state, 1.6);
    let expected = end.x - (start.x + 20.0);
    for static_velocity in [false, true] {
        let layout = state.motion_view_layout_velocity("motion", "moving", [0.0,0.0], static_velocity).unwrap();
        let transformed = state.motion_view_post_layout_velocity("motion", "moving", [0.0,0.0], static_velocity).unwrap();
        assert!((layout[0] - expected).abs() < 0.2, "layout {layout:?}, expected {expected}");
        assert!((transformed[0] - (expected - 20.0)).abs() < 0.2, "transformed {transformed:?}, expected {}", expected - 20.0);
    }
}

#[test]
fn retarget_preserves_captured_translation_when_density_changes() {
    use bhoo::android_xml::{MotionEasing, MotionProperty, MotionPropertyTrack};
    let mut first = fixture::first_transition();
    first.scene.easing = MotionEasing::Linear; first.scene.stagger = 0.0;
    first.scene.quantizers = &[]; first.scene.pivot_targets = &[]; first.scene.path_rotations = &[];
    first.scene.property_tracks = &[MotionPropertyTrack { target: "moving", property: MotionProperty::TranslationX,
        linear: true, keys: &[(0.0,8.0),(1.0,8.0)] }];
    let mut next = first; next.id = ""; next.end_state = "new_destination"; next.scene.duration = 1.0;
    next.scene.property_tracks = &[MotionPropertyTrack { target: "moving", property: MotionProperty::TranslationX,
        linear: true, keys: &[(1.0,0.0)] }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([first,next])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, state); });
    state.set_motion_progress("motion", 0.5);
    let before = render(&mut ui, &mut state, 1.0);
    let before_x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
    assert!(before.iter().any(|cmd| matches!(cmd, DrawCommand::PushTransform { translate, .. } if (translate[0] - 8.0).abs() < 0.01)));
    assert!(state.transition_motion_to_state("motion", "new_destination"));
    state.density = 2.0;
    let after = render(&mut ui, &mut state, 1.1);
    let after_x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
    assert!((after_x - before_x - 8.0).abs() < 0.01, "AndroidX captures getX including translation");
    assert!(after.iter().any(|cmd| matches!(cmd, DrawCommand::PushTransform { translate, .. } if (translate[0] - 8.0).abs() < 0.01)));
}

#[test]
fn retargeted_oscillators_take_precedence_over_captured_rotation() {
    use bhoo::android_xml::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionProperty, MotionPropertyTrack, MotionWave};
    for mode in [0, 1, 2] {
        let mut first = fixture::first_transition();
        first.scene.easing = MotionEasing::Linear; first.scene.stagger = 0.0;
        first.scene.quantizers = &[]; first.scene.pivot_targets = &[]; first.scene.path_rotations = &[];
        first.scene.property_tracks = &[MotionPropertyTrack { target: "moving", property: MotionProperty::Rotation,
            linear: true, keys: &[(0.0,0.0),(1.0,60.0)] }];
        first.scene.cycles = &[]; first.scene.time_cycles = &[];
        let mut next = first; next.id = ""; next.end_state = "new_destination"; next.scene.duration = 1.0;
        let cycle = MotionCycleTrack { target: "moving", property: MotionProperty::Rotation, wave: MotionWave::Sin, linear: true,
            keys: &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 10.0, phase: 0.0 }] };
        if mode != 1 { next.scene.cycles = Box::leak(Box::new([cycle])); }
        if mode != 0 {
            next.scene.time_cycles = &[MotionCycleTrack { target: "moving", property: MotionProperty::Rotation, wave: MotionWave::Sin, linear: true,
                keys: &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 20.0, phase: 0.0 }] }];
        }
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([first,next])));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let render = |ui: &mut Ui, state: &mut LayoutState, time| ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        state.set_motion_progress("motion", 0.5);
        let before = render(&mut ui, &mut state, 1.0);
        assert!(before.iter().any(|cmd| matches!(cmd, DrawCommand::PushTransform { rotation_rad, .. } if (rotation_rad.to_degrees() - 30.0).abs() < 0.01)));
        assert!(state.transition_motion_to_state("motion", "new_destination"));
        for time in [1.1, 1.35, 1.6] {
            let commands = render(&mut ui, &mut state, time);
            let expected = if mode == 1 { 20.0 } else { 10.0 };
            assert!(commands.iter().any(|cmd| matches!(cmd, DrawCommand::PushTransform { rotation_rad, .. }
                if (rotation_rad.to_degrees() - expected).abs() < 0.01)), "mode {mode}, time {time}");
        }
    }
}

#[test]
fn retargeted_depth_uses_captured_elevation_and_translation_z_at_keys() {
    use bhoo::android_xml::{MotionEasing, MotionProperty, MotionPropertyTrack};
    let mut first = fixture::first_transition();
    first.scene.easing = MotionEasing::Linear; first.scene.stagger = 0.0; first.scene.quantizers = &[];
    first.scene.property_tracks = &[
        MotionPropertyTrack { target: "marker", property: MotionProperty::Elevation, linear: true, keys: &[(0.0,4.0),(1.0,4.0)] },
        MotionPropertyTrack { target: "marker", property: MotionProperty::TranslationZ, linear: true, keys: &[(0.0,-2.0),(1.0,-2.0)] },
    ];
    let mut next = first; next.id = ""; next.end_state = "new_destination"; next.scene.duration = 1.0;
    next.scene.property_tracks = &[
        MotionPropertyTrack { target: "marker", property: MotionProperty::Elevation, linear: true, keys: &[(0.5,1.0),(1.0,2.0)] },
        MotionPropertyTrack { target: "marker", property: MotionProperty::TranslationZ, linear: true, keys: &[(0.5,-1.0),(1.0,1.0)] },
    ];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([first,next])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); }).iter().any(|command| matches!(command,
                DrawCommand::Shadow { bounds, .. } if bounds.width == 26.0 && bounds.height == 23.0))
    };
    state.set_motion_progress("motion", 0.5);
    assert!(render(&mut ui, &mut state, 1.0));
    assert!(state.transition_motion_to_state("motion", "new_destination"));
    assert!(render(&mut ui, &mut state, 1.1));
    assert!(!render(&mut ui, &mut state, 1.6));
    assert!(render(&mut ui, &mut state, 2.1));
}

#[test]
fn jump_to_state_stops_running_transition_and_preserves_its_edge() {
    use bhoo::android_xml::MotionTransitionEventKind;
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
    };
    let edge = state.active_motion_transition("motion");
    state.play_motion("motion", true);
    render(&mut ui, &mut state, 1.0);
    render(&mut ui, &mut state, 1.2);
    assert!(state.motion_progress("motion") > 0.0);
    assert!(state.jump_motion_to_state("motion", "expanded"));
    assert_eq!(state.active_motion_transition("motion"), edge);
    render(&mut ui, &mut state, 1.3);
    assert_eq!(state.motion_current_state("motion"), Some("expanded"));
    assert!(state.take_motion_transition_events().iter().any(|event| matches!(event.kind,
        MotionTransitionEventKind::Completed { state: "expanded" })));
    assert!(state.jump_motion_to_state("motion", "compact"));
    render(&mut ui, &mut state, 1.4);
    assert_eq!(state.motion_current_state("motion"), Some("compact"));
    assert_eq!(state.active_motion_transition("motion"), edge);
    assert!(state.jump_motion_to_state("motion", "settled"));
    assert_eq!(state.motion_current_state("motion"), Some("settled"));
    assert!(!state.jump_motion_to_state("motion", "missing"));
}

#[test]
fn transition_to_state_duration_applies_only_to_that_run() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
    };
    let default_duration = state.motion_transition_duration("motion").unwrap();
    assert!(state.transition_motion_to_state_with_duration("motion", "expanded", 2000));
    render(&mut ui, &mut state, 1.0);
    render(&mut ui, &mut state, 2.0);
    assert!((state.motion_progress("motion") - 0.5).abs() < 0.001);
    assert_eq!(state.motion_transition_duration("motion"), Some(default_duration));
    render(&mut ui, &mut state, 3.0);
    assert_eq!(state.motion_current_state("motion"), Some("expanded"));
    assert!(state.transition_motion_to_state_with_duration("motion", "compact", 0));
    render(&mut ui, &mut state, 4.0);
    render(&mut ui, &mut state, 4.0 + default_duration / 2.0);
    assert!((state.motion_progress("motion") - 0.5).abs() < 0.001);
    assert!(!state.transition_motion_to_state_with_duration("motion", "missing", 2000));
}

#[test]
fn defined_transitions_include_registered_anonymous_edges_but_not_generated_edges() {
    let first = fixture::first_transition();
    let anonymous = bhoo::android_xml::MotionTransition { id: "", start_state: "expanded", end_state: "other", ..first };
    let generated = bhoo::android_xml::MotionTransition { id: "", start_state: "other", end_state: "compact", ..first };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([first, anonymous, generated])));
    assert_eq!(state.motion_defined_transitions("motion").unwrap().len(), 1);
    assert!(!state.install_motion_declared_transition_indices("motion", &[0, 3]));
    assert!(!state.install_motion_declared_transition_indices("motion", &[0, 0]));
    assert!(state.install_motion_declared_transition_indices("motion", &[0, 1]));
    assert!(state.set_motion_transition_duration("motion", 900));
    let definitions = state.motion_defined_transitions("motion").unwrap();
    assert_eq!(definitions.len(), 2);
    assert_eq!((definitions[0].id, definitions[1].id), (first.id, ""));
    assert_eq!((definitions[1].start_state, definitions[1].end_state), ("expanded", "other"));
    assert!((definitions[0].scene.duration - 0.9).abs() < 0.0001);
    assert!(state.motion_defined_transitions("missing").is_none());
    assert!(!state.select_motion_defined_transition("motion", 2));
    assert!(state.select_motion_defined_transition("motion", 1));
    assert_eq!((state.motion_start_state("motion"), state.motion_end_state("motion")), (Some("expanded"), Some("other")));
    state.install_motion_transitions("motion", Box::leak(Box::new([first, anonymous, generated])));
    assert_eq!(state.motion_defined_transitions("motion").unwrap().len(), 1);
}

#[test]
fn set_transition_by_state_pair_selects_declared_and_generated_edges() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 1.0);
    assert!(state.set_motion_transition_between("motion", "compact", "expanded"));
    assert_eq!(state.active_motion_transition("motion"), Some("expand"));
    assert_eq!(state.motion_progress("motion"), 0.0);
    assert!(state.select_motion_transition("motion", "return"));
    assert!(state.set_motion_transition_between("motion", "responsive", "expanded"));
    assert_eq!(state.active_motion_transition("motion"), Some("expand"));
    assert!(state.select_motion_transition("motion", "responsive_expand"));
    assert!(state.set_motion_transition_between("motion", "responsive", "expanded"));
    assert_eq!(state.active_motion_transition("motion"), Some("responsive_expand"));
    let before = state.motion_defined_transitions("motion").unwrap().len();
    assert!(state.set_motion_transition_between("motion", "compact", "settled"));
    assert_eq!(state.active_motion_transition("motion"), Some(""));
    assert_eq!((state.motion_start_state("motion"), state.motion_end_state("motion")), (Some("compact"), Some("settled")));
    assert_eq!(state.motion_progress("motion"), 0.0);
    let definitions = state.motion_defined_transitions("motion").unwrap();
    assert_eq!(definitions.len(), before + 1);
    assert_eq!((definitions.last().unwrap().start_state, definitions.last().unwrap().end_state), ("compact", "settled"));
    assert!(state.set_motion_transition_between("motion", "compact", "settled"));
    assert_eq!(state.motion_defined_transitions("motion").unwrap().len(), before + 1);
    assert!(!state.set_motion_transition_between("motion", "missing", "settled"));
    assert!(!state.set_motion_transition_between("missing", "compact", "settled"));
    assert_eq!(state.motion_end_state("motion"), Some("settled"));
}

#[test]
fn generated_edge_registration_distinguishes_known_and_unknown_starts() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let initial = state.motion_defined_transitions("motion").unwrap().len();
    assert!(state.transition_motion_to_state("motion", "settled"));
    let definitions = state.motion_defined_transitions("motion").unwrap();
    assert_eq!(definitions.len(), initial + 1);
    assert_eq!((definitions.last().unwrap().start_state, definitions.last().unwrap().end_state), ("compact", "settled"));
    let mut interrupted = LayoutState::default();
    fixture::install_motion_scenes(&mut interrupted);
    interrupted.set_motion_auto_transition_enabled("motion", false);
    interrupted.set_motion_progress("motion", 0.25);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut interrupted); });
    assert!(interrupted.transition_motion_to_state("motion", "settled"));
    assert_eq!(interrupted.motion_start_state("motion"), None);
    assert_eq!(interrupted.motion_defined_transitions("motion").unwrap().len(), initial);
}

#[test]
fn state_pair_uses_first_variant_matching_unspecified_dimensions() {
    use bhoo::android_xml::MotionStateVariant;
    let first = fixture::first_transition();
    let variant_one = bhoo::android_xml::MotionTransition { id: "variant_one_edge", start_state: "variant_one", ..first };
    let variant_two = bhoo::android_xml::MotionTransition { id: "variant_two_edge", start_state: "variant_two", ..first };
    let logical = bhoo::android_xml::MotionTransition { id: "logical_edge", start_state: "responsive",
        start_variants: &[MotionStateVariant { limits: [None, None, Some(100.0), None] },
            MotionStateVariant { limits: [None, None, Some(200.0), None] }], ..first };
    let mut state = LayoutState::default();
    state.density = 2.0;
    state.install_motion_transitions("motion", Box::leak(Box::new([first, variant_one, variant_two, logical])));
    state.install_motion_responsive_tag_sets("motion", "responsive", &["compact", "variant_one", "variant_two"]);
    assert!(state.set_motion_transition_between("motion", "responsive", "expanded"));
    assert_eq!(state.active_motion_transition("motion"), Some("variant_one_edge"));
    assert_eq!(state.motion_start_state("motion"), Some("variant_one"));
}

#[test]
fn reselecting_transition_resets_interior_progress_and_preserves_end_state() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.4);
    state.play_motion("motion", true);
    assert!(state.select_motion_transition("motion", "expand"));
    assert_eq!(state.motion_progress("motion"), 0.0);
    assert_eq!(state.motion_target_progress("motion"), Some(0.0));
    state.set_motion_progress("motion", 1.0);
    assert!(state.select_motion_transition("motion", "expand"));
    assert_eq!(state.motion_progress("motion"), 1.0);
    assert_eq!(state.motion_current_state("motion"), Some("expanded"));
    state.set_motion_progress("motion", 0.4);
    assert!(state.select_motion_defined_transition("motion", 0));
    assert_eq!(state.motion_progress("motion"), 0.0);
}

#[test]
fn selecting_underlying_edge_replaces_temporary_transition() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    set.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(88.0);
    assert!(state.animate_motion_constraint_set("motion", "compact", set, 1.0));
    assert_eq!(state.motion_start_state("motion"), Some("@androidx/view_transition"));
    assert!(state.select_motion_transition("motion", "expand"));
    assert_eq!(state.active_motion_transition("motion"), Some("expand"));
    assert_eq!(state.motion_start_state("motion"), Some("compact"));
    assert_eq!(state.motion_end_state("motion"), Some("expanded"));
    state.set_motion_progress("motion", 1.0);
    let mut end = state.clone_motion_constraint_set("motion", "expanded").unwrap();
    end.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(88.0);
    assert!(state.animate_motion_constraint_set("motion", "expanded", end, 1.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for time in [1.0, 1.5] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.motion_current_state("motion"), None);
    assert!(state.select_motion_transition("motion", "expand"));
    assert_eq!(state.motion_progress("motion"), 0.0);
}

#[test]
fn named_transition_definition_reflects_runtime_overrides() {
    use bhoo::android_xml::MotionPathArc;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.motion_transition_definition("missing", "expand").is_none());
    assert!(state.motion_transition_definition("motion", "missing").is_none());
    assert!(state.motion_transition_definition("motion", "").is_none());
    assert!(state.set_motion_transition_duration("motion", 900));
    assert!(state.set_motion_transition_path_arc("motion", Some(MotionPathArc::StartHorizontal)));
    assert!(state.set_motion_transition_enabled("motion", "expand", false));
    let edge = state.motion_transition_definition("motion", "expand").unwrap();
    assert_eq!((edge.start_state, edge.end_state), ("compact", "expanded"));
    assert!(edge.disabled);
    assert!((edge.scene.duration - 0.9).abs() < 0.0001);
    assert!(matches!(edge.scene.path_arc, MotionPathArc::StartHorizontal));
    let other = state.motion_transition_definition("motion", "return").unwrap();
    assert!(!other.disabled);
    assert!((other.scene.duration - 0.3).abs() < 0.0001);
}

#[test]
fn transition_listener_orders_start_changed_and_completion() {
    use bhoo::android_xml::MotionTransitionEventKind::{Changed, Completed, Started};
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    let render = |ui: &mut Ui, state: &mut LayoutState| {
        ui.frame(Input::default(), bounds, 0.0, |f| {
            fixture::LAYOUT.render(f, bounds, state);
        });
        state
            .take_motion_transition_events()
            .into_iter()
            .collect::<Vec<_>>()
    };

    assert!(render(&mut ui, &mut state).is_empty());
    state.set_motion_progress("motion", 0.5);
    let midway = render(&mut ui, &mut state);
    assert_eq!(
        midway.iter().map(|event| event.kind).collect::<Vec<_>>(),
        [Started, Changed { progress: 0.5 }]
    );
    assert!(midway.iter().all(|event| event.transition == "expand"));
    assert!(render(&mut ui, &mut state).is_empty());

    state.set_motion_progress("motion", 1.0);
    let completion = render(&mut ui, &mut state);
    assert_eq!(
        completion
            .iter()
            .map(|event| event.kind)
            .collect::<Vec<_>>(),
        [Changed { progress: 1.0 }, Completed { state: "expanded" }]
    );

    assert!(state.select_motion_transition("motion", "return"));
    assert!(render(&mut ui, &mut state).is_empty());
    ui.motion_preference = MotionPreference::Reduced;
    state.play_motion("motion", true);
    let jump = render(&mut ui, &mut state);
    assert_eq!(
        jump.iter().map(|event| event.kind).collect::<Vec<_>>(),
        [
            Started,
            Changed { progress: 1.0 },
            Completed { state: "compact" }
        ]
    );
    assert!(
        jump.iter()
            .all(|event| event.transition == "return" && event.start_state == "expanded")
    );
}

#[test]
fn scheduled_destinations_follow_completion_in_order() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(
            Input {
                time,
                ..Input::default()
            },
            bounds,
            0.0,
            |f| {
                fixture::LAYOUT.render(f, bounds, state);
            },
        );
    };

    assert!(!state.schedule_motion_transition_to("motion", "missing"));
    assert!(state.schedule_motion_transition_to("motion", "settled"));
    assert!(state.schedule_motion_transition_to("motion", "shared"));
    render(&mut ui, &mut state, 1.0);
    assert_eq!(state.motion_current_state("motion"), Some("compact"));
    state.play_motion("motion", true);
    render(&mut ui, &mut state, 1.1);
    render(&mut ui, &mut state, 1.9);
    assert_eq!(state.motion_current_state("motion"), Some("expanded"));
    assert!(ui.next_wakeup().is_some());
    render(&mut ui, &mut state, 2.0);
    render(&mut ui, &mut state, 3.0);
    assert_eq!(state.motion_current_state("motion"), Some("settled"));
    render(&mut ui, &mut state, 3.1);
    render(&mut ui, &mut state, 3.7);
    assert_eq!(state.motion_current_state("motion"), Some("shared"));

    assert!(state.transition_motion_to_state("motion", "compact"));
    render(&mut ui, &mut state, 4.0);
    render(&mut ui, &mut state, 4.25);
    assert!((state.motion_progress("motion") - 0.5).abs() < 0.001);
    assert!(state.schedule_motion_transition_to("motion", "shared"));
    render(&mut ui, &mut state, 4.3);
    render(&mut ui, &mut state, 4.7);
    assert_eq!(state.motion_current_state("motion"), Some("shared"));
}

#[test]
fn touch_after_retarget_selects_real_incident_swipe_edge() {
    use bhoo::android_xml::{MotionSwipeDirection, MotionSwipeRelease};
    let first = fixture::first_transition();
    let mut swipe = fixture::transition("nested_scroll").scene.swipe.unwrap();
    swipe.anchor = None; swipe.region = None; swipe.bounds = None; swipe.threshold = 0.0;
    swipe.direction = MotionSwipeDirection::Left; swipe.release = MotionSwipeRelease::Stop;
    let mut fake = first; fake.id = "legacy"; fake.end_state = "new_destination"; fake.scene.duration = 0.1; fake.scene.swipe = Some(swipe);
    let mut real = first; real.id = "real_swipe"; real.start_state = "new_destination"; real.end_state = "next";
    swipe.direction = MotionSwipeDirection::Right; real.scene.swipe = Some(swipe);
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([first,fake,real])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default(); let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    state.set_motion_progress("motion", 0.25);
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!(state.transition_motion_to_state("motion", "new_destination"));
    for time in [1.1, 1.3] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.motion_current_state("motion"), Some("new_destination"));
    for (time,x,pressed) in [(1.4,100.0,true),(1.5,160.0,false)] {
        ui.frame(Input { time, pointer: Some([x,100.0]), pointer_kind: bhoo::PointerKind::Touch, pressed, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.active_motion_transition("motion"), Some("real_swipe"));
    assert!(state.motion_progress("motion") > 0.0);
}

#[test]
fn retargeted_legacy_edge_does_not_inherit_its_swipe_handler() {
    let first = fixture::transition("nested_scroll");
    assert!(first.scene.swipe.is_some());
    let mut next = first;
    next.id = "legacy_concrete"; next.end_state = "new_destination"; next.scene.duration = 1.0;
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([first,next])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default(); let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    state.set_motion_progress("motion", 0.25);
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!(state.transition_motion_to_state("motion", "new_destination"));
    ui.frame(Input { time: 1.1, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    let before = state.motion_progress("motion");
    ui.frame(Input { pointer: Some([300.0,180.0]), scroll: [0.0,55.0], time: 1.1, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert_eq!(state.motion_progress("motion"), before, "generated AndroidX transition has no copied OnSwipe");
}

#[test]
fn scheduling_during_motion_retargets_then_runs_existing_queue() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
    };
    assert!(state.schedule_motion_transition_to("motion", "settled"));
    state.play_motion("motion", true);
    render(&mut ui, &mut state, 1.0);
    render(&mut ui, &mut state, 1.3);
    assert_eq!(state.motion_current_state("motion"), None);
    assert!(state.schedule_motion_transition_to("motion", "shared"));
    render(&mut ui, &mut state, 1.4);
    render(&mut ui, &mut state, 2.5);
    assert_eq!(state.motion_current_state("motion"), Some("shared"));
    assert!(ui.next_wakeup().is_some());
    render(&mut ui, &mut state, 2.6);
    render(&mut ui, &mut state, 4.0);
    assert_eq!(state.motion_current_state("motion"), Some("settled"));
}

#[test]
fn scheduled_transition_follows_out_of_range_endpoint_seek() {
  for (initial, endpoint) in [(1.25, "expanded"), (-0.25, "compact")] {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.schedule_motion_transition_to("motion", "settled"));
    state.set_motion_progress("motion", initial);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
    };
    render(&mut ui, &mut state, 1.0);
    assert_eq!(state.motion_current_state("motion"), Some(endpoint));
    assert!(ui.next_wakeup().is_some(), "completion should wake the queued transition");
    render(&mut ui, &mut state, 1.1);
    render(&mut ui, &mut state, 2.1);
    assert_eq!(state.motion_current_state("motion"), Some("settled"));
  }
}

#[test]
fn imported_swipe_claims_after_threshold_and_settles_on_release() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    let render = |ui: &mut Ui, state: &mut LayoutState, time, x, pressed, released, cancelled| {
        ui.frame(
            Input {
                pointer: Some([x, 100.0]),
                time,
                pressed,
                released,
                cancelled,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                assert_eq!(fixture::LAYOUT.render(frame, bounds, state), None);
            },
        );
        state.motion_progress("motion")
    };
    assert_eq!(
        render(&mut ui, &mut state, 1.0, 40.0, true, false, false),
        0.0
    );
    assert_eq!(
        render(&mut ui, &mut state, 1.1, 45.0, false, false, false),
        0.0
    );
    assert!((render(&mut ui, &mut state, 1.2, 172.0, false, false, false) - 0.6).abs() < 0.001);
    render(&mut ui, &mut state, 1.4, 172.0, false, true, false);
    assert!((render(&mut ui, &mut state, 1.6, 172.0, false, false, false) - 0.624).abs() < 0.001);
    assert_eq!(
        render(&mut ui, &mut state, 2.7, 172.0, false, false, false),
        1.0
    );
    render(&mut ui, &mut state, 2.8, 172.0, true, false, false);
    assert!((render(&mut ui, &mut state, 2.9, 106.0, false, false, false) - 0.3).abs() < 0.001);
    render(&mut ui, &mut state, 3.0, 106.0, false, false, true);
    assert!((render(&mut ui, &mut state, 3.1, 40.0, false, false, false) - 0.3).abs() < 0.001);
    assert!(state.select_motion_transition("motion", "return"));
    state.set_motion_progress("motion", 0.0);
    render(&mut ui, &mut state, 4.0, 170.0, true, false, false);
    assert!((render(&mut ui, &mut state, 5.0, 60.0, false, false, false) - 0.5).abs() < 0.001);
    render(&mut ui, &mut state, 5.05, 60.0, false, true, false);
    assert!((render(&mut ui, &mut state, 5.25, 60.0, false, false, false) - 0.575).abs() < 0.001);
    assert!((render(&mut ui, &mut state, 5.65, 60.0, false, false, false) - 0.6).abs() < 0.001);
    assert!(state.select_motion_transition("motion", "spring"));
    state.set_motion_progress("motion", 0.0);
    render(&mut ui, &mut state, 6.0, 40.0, true, false, false);
    assert!((render(&mut ui, &mut state, 6.1, 172.0, false, false, false) - 0.6).abs() < 0.001);
    render(&mut ui, &mut state, 6.3, 172.0, false, true, false);
    let samples: Vec<f32> = (1..=180)
        .map(|tick| {
            render(
                &mut ui,
                &mut state,
                6.3 + tick as f64 / 60.0,
                172.0,
                false,
                false,
                false,
            )
        })
        .collect();
    assert!(samples[4] > 0.68 && samples[4] < 0.75);
    assert!(samples[8..15].iter().any(|&progress| progress > 0.98));
    assert!(samples[15..24].iter().any(|&progress| progress < 0.93));
    assert_eq!(samples.last(), Some(&1.0));
    let events = state.take_motion_transition_events();
    use bhoo::android_xml::MotionTransitionEventKind;
    assert_eq!(
        events
            .iter()
            .filter(|event| event.transition == "spring"
                && matches!(
                    event.kind,
                    MotionTransitionEventKind::Completed { state: "expanded" }
                ))
            .count(),
        1
    );
}

#[test]
fn imported_rotational_swipe_unwraps_angle_across_the_left_axis() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    assert!(state.select_motion_transition("motion", "rotate"));
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    let mut render = |time, point, pressed, released| {
        let commands = ui.frame(
            Input {
                pointer: Some(point),
                time,
                pressed,
                released,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, &mut state);
            },
        );
        let expected = match time {
            1.1 => Some(4.535_898),
            1.2 => Some(8.0),
            1.3 => Some(4.535_898),
            _ => None,
        };
        if let Some(expected) = expected {
            assert!(commands.iter().any(|command| matches!(command,
                DrawCommand::PushTransform { translate, .. }
                if (translate[0] - expected).abs() < 0.001 && translate[1] == 0.0)));
        }
        state.motion_progress("motion")
    };
    assert_eq!(render(1.0, [274.0, 110.0], true, false), 0.0);
    assert!((render(1.1, [174.0, 210.0], false, false) - 0.25).abs() < 0.001);
    assert!((render(1.2, [74.0, 110.0], false, false) - 0.5).abs() < 0.001);
    assert!((render(1.3, [174.0, 10.0], false, false) - 0.75).abs() < 0.001);
    assert!((render(1.4, [74.0, 110.0], false, false) - 0.5).abs() < 0.001);
    assert!((render(1.5, [74.0, 110.0], false, true) - 0.5).abs() < 0.001);
}

#[test]
fn vertical_swipe_selects_enabled_edge_from_current_state() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    for (time, y, pressed, released) in [
        (1.0, 125.0, true, false),
        (1.1, 180.0, false, false),
        (1.2, 180.0, false, true),
    ] {
        ui.frame(
            Input {
                pointer: Some([174.0, y]),
                time,
                pressed,
                released,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, &mut state);
            },
        );
    }
    assert!((state.motion_progress("motion") - 0.25).abs() < 0.001);
    let events = state.take_motion_transition_events();
    assert!(!events.is_empty());
    assert!(
        events
            .iter()
            .all(|event| event.transition == "slide" && event.end_state == "swiped")
    );
}

#[test]
fn nested_scroll_endpoint_runs_automatic_transition_before_wheel_idle() {
    use bhoo::android_xml::MotionAutoTransition;
    let mut scroll = fixture::transition("nested_scroll");
    scroll.scene.auto_transition = MotionAutoTransition::None;
    let mut next = fixture::first_transition();
    next.id = "after_scroll";
    next.start_state = "swiped";
    next.end_state = "done";
    next.scene.auto_transition = MotionAutoTransition::JumpToEnd;
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([scroll, next])));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, delta) in [(1.0, 0.0), (1.1, 300.0), (1.11, 0.0)] {
        ui.frame(Input { time, pointer: Some([300.0, 180.0]), scroll: [0.0, delta], ..Input::default() }, bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
    }
    assert_eq!(state.motion_current_state("motion"), Some("done"));
}

#[test]
fn nested_scroll_advances_swipe_then_yields_at_resting_endpoint() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "nested_scroll"));
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    let mut render = |time, x, wheel| {
        ui.frame(
            Input {
                pointer: Some([x, 180.0]),
                scroll: [0.0, wheel],
                time,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, &mut state);
            },
        );
        if time == 1.2 {
            assert!(
                ui.next_wakeup()
                    .is_some_and(|wake| (wake - 1.22).abs() < 0.001)
            );
        }
        state.motion_progress("motion")
    };
    assert_eq!(render(1.0, 20.0, 55.0), 0.0);
    assert!((render(1.1, 300.0, 55.0) - 0.25).abs() < 0.001);
    assert!((render(1.2, 300.0, 0.0) - 0.25).abs() < 0.001);
    assert!((render(1.25, 300.0, 0.0) - 0.25).abs() < 0.001);
    assert_eq!(render(4.0, 300.0, 0.0), 1.0);
    assert_eq!(render(4.1, 300.0, 18.0), 1.0);
    // A negative wheel tick at the endpoint belongs to the child while it can scroll back.
    assert_eq!(render(4.2, 300.0, -8.0), 1.0);
}

#[test]
fn spring_unset_parameters_follow_frame_and_reduced_motion_lifecycle() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionSpringConfig, MotionSwipeRelease, MotionTransitionEventKind};
    for (stiffness, threshold) in [(f64::NAN, f64::NAN), (100.0, f64::NAN), (f64::NAN, 0.001)] {
        let mut edge = fixture::transition("spring");
        edge.scene.easing = MotionEasing::Linear; edge.scene.path_arc = MotionPathArc::None;
        edge.scene.auto_transition = bhoo::android_xml::MotionAutoTransition::None;
        edge.scene.time_cycles = &[]; edge.scene.cycles = &[];
        let mut swipe = edge.scene.swipe.unwrap();
        swipe.anchor = None; swipe.region = None; swipe.bounds = None; swipe.release = MotionSwipeRelease::End;
        swipe.spring = Some(MotionSpringConfig { mass: 1.0, stiffness, damping: 10.0, threshold,
            bounce_start: false, bounce_end: false });
        edge.scene.swipe = Some(swipe);
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for (time, x, pressed, released) in [(1.0,40.0,true,false),(1.1,172.0,false,false),(1.2,172.0,false,true)] {
            ui.frame(Input { pointer: Some([x,35.0]), pointer_kind: bhoo::PointerKind::Touch, pressed, released, time, ..Input::default() }, bounds, 0.0,
                |frame| { edge.start.render(frame, bounds, &mut state); });
        }
        let released = state.motion_progress("motion");
        assert!(released > 0.0 && released < 1.0, "released {released}");
        state.take_motion_transition_events();
        for time in [1.216, 1.233, 1.283] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |frame| { edge.start.render(frame, bounds, &mut state); });
            let progress = state.motion_progress("motion");
            if stiffness.is_nan() { assert_eq!(progress, released); }
            else if time == 1.283 { assert!(progress > released, "progress {progress}, released {released}"); }
            assert!(ui.next_wakeup().is_some(), "spring should keep scheduling frames");
            assert!(!state.take_motion_transition_events().iter().any(|event| matches!(event.kind, MotionTransitionEventKind::Completed { .. })));
        }
        ui.motion_preference = MotionPreference::Reduced;
        ui.frame(Input { time: 1.3, ..Input::default() }, bounds, 0.0,
            |frame| { edge.start.render(frame, bounds, &mut state); });
        assert_eq!(state.motion_progress("motion"), 1.0);
        assert!(ui.next_wakeup().is_none());
        assert!(state.take_motion_transition_events().iter().any(|event| matches!(event.kind, MotionTransitionEventKind::Completed { .. })));
    }
}

#[test]
fn spring_overshoot_extrapolates_child_layout() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionSpringConfig, MotionSwipeRelease, Node, RelativeRule,
        RULE_CONSTRAINT_START_TO_START, RULE_CONSTRAINT_TOP_TO_TOP};
    let mut edge = fixture::transition("spring");
    let mut moving = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
    moving.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" },
        RelativeRule { kind: RULE_CONSTRAINT_TOP_TO_TOP, anchor: "parent" }];
    moving.margin = [16.0,12.0,0.0,0.0]; moving.margin_relative = [None; 2];
    let start = Box::leak(Box::new(Node { children: Box::leak(vec![moving].into_boxed_slice()), ..*edge.start }));
    moving.margin[0] = 116.0;
    let end = Box::leak(Box::new(Node { children: Box::leak(vec![moving].into_boxed_slice()), ..*edge.start }));
    edge.start = start; edge.scene.end = end;
    edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0; edge.scene.path_arc = MotionPathArc::None;
    edge.scene.relative_targets = &[]; edge.scene.quantizers = &[]; edge.scene.position_tracks = &[];
    edge.scene.path_rotations = &[]; edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
    let mut swipe = edge.scene.swipe.unwrap();
    swipe.anchor = None; swipe.region = None; swipe.bounds = None; swipe.release = MotionSwipeRelease::End;
    swipe.spring = Some(MotionSpringConfig { mass: 1.0, stiffness: 100.0, damping: 1.0, threshold: 0.001,
        bounce_start: false, bounce_end: false });
    edge.scene.swipe = Some(swipe);
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time,x,pressed,released) in [(1.0,40.0,true,false),(1.1,172.0,false,false),(1.2,172.0,false,true)] {
        ui.frame(Input { pointer: Some([x,35.0]), pointer_kind: bhoo::PointerKind::Touch, pressed, released, time, ..Input::default() }, bounds, 0.0,
            |frame| { start.render(frame, bounds, &mut state); });
    }
    let mut observed = false;
    for tick in 1..=90 {
        ui.frame(Input { time: 1.2 + tick as f64/60.0, ..Input::default() }, bounds, 0.0,
            |frame| { start.render(frame, bounds, &mut state); });
        let progress = state.motion_progress("motion");
        if progress > 1.02 {
            let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
            assert!((rect.x - (16.0 + 100.0*progress)).abs() < 0.05, "overshoot {progress} {rect:?}");
            assert_eq!(state.motion_current_state("motion"), Some(edge.end_state));
            observed = true;
            break;
        }
    }
    assert!(observed, "spring never rendered beyond its endpoint");
    state.take_motion_transition_events();
    for progress in [-0.1, 1.25] {
        state.set_motion_progress("motion", progress);
        ui.frame(Input { time: 4.0, ..Input::default() }, bounds, 0.0,
            |frame| { start.render(frame, bounds, &mut state); });
        let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
        assert_eq!(state.motion_progress("motion"), progress);
        assert!((rect.x - (16.0 + 100.0 * progress)).abs() < 0.05, "seek {progress} {rect:?}");
        assert_eq!(state.motion_current_state("motion"), Some(if progress < 0.0 { edge.start_state } else { edge.end_state }));
        let expected = if progress < 0.0 { edge.start_state } else { edge.end_state };
        assert!(state.take_motion_transition_events().iter().any(|event| matches!(event.kind,
            bhoo::android_xml::MotionTransitionEventKind::Completed { state } if state == expected)));
    }
    assert!(state.set_motion_progress_with_velocity("motion", 1.25, -1.0));
    assert_eq!(state.motion_progress("motion"), 1.25);
}

#[test]
fn interpolated_seek_retains_interpolator_overshoot() {
    use bhoo::android_xml::MotionEasing;
    let mut edge = fixture::transition("spring");
    edge.scene.easing = MotionEasing::Overshoot;
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    assert!(state.set_motion_interpolated_progress("motion", 0.8));
    assert!(state.motion_progress("motion") > 1.0);
}

#[test]
fn interpolated_seek_evaluates_outside_input_like_android_interpolators() {
    use bhoo::android_xml::MotionEasing;
    for (easing, input, expected) in [
        (MotionEasing::Linear, -0.5, -0.5),
        (MotionEasing::EaseIn, -0.5, 0.25),
        (MotionEasing::EaseOut, 1.5, 0.75),
        (MotionEasing::Anticipate, -0.5, -0.875),
        (MotionEasing::Overshoot, 1.5, 1.875),
        (MotionEasing::Cubic([0.4, 0.0, 0.2, 1.0]), -0.5, 0.0),
        (MotionEasing::Cubic([0.4, 0.0, 0.2, 1.0]), 1.5, 1.0),
        (MotionEasing::Path(&[(0.0, 0.0), (1.0, 1.0)]), -0.5, 0.0),
        (MotionEasing::Path(&[(0.0, 0.0), (1.0, 1.0)]), 1.5, 1.0),
    ] {
        let mut edge = fixture::transition("spring");
        edge.scene.easing = easing;
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        assert!(state.set_motion_interpolated_progress("motion", input));
        assert!((state.motion_progress("motion") - expected).abs() < 0.0001);
    }
}

#[test]
fn expandable_list_changes_during_motion_gesture() {
    use bhoo::android_expandable_list::{ExpandableChild, ExpandableGroup};
    use bhoo::android_xml::{Kind, Node, Size};
    let mut edge = fixture::transition("nested_scroll");
    let wrap = |root: &'static Node| {
        let mut children = root.children.to_vec();
        let slot = children.iter().position(|node| node.id == "nested").unwrap();
        let original = children[slot];
        let nested = Node { kind: Kind::ExpandableListView, width: Size::Match, height: Size::Match, margin: [0.0; 4], margin_relative: [None; 2],
            relative_rules: &[], children: &[], ..original };
        children[slot] = Node { kind: Kind::Frame, id: "scroll_wrapper", children: Box::leak(vec![nested].into_boxed_slice()), ..original };
        Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*root })) as &'static Node
    };
    let root = wrap(edge.start);
    edge.start = root; edge.scene.end = wrap(edge.scene.end);
    let mut state = LayoutState::default();
    let list = state.expandable_lists.entry("nested".to_owned()).or_default();
    list.set_groups(vec![ExpandableGroup { id: 1, label: "Group".to_owned(), children: (0..20)
        .map(|i| ExpandableChild { id: i, label: format!("Child {i}"), selectable: true }).collect() }]).unwrap();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { pointer: Some([300.0,180.0]), pointer_kind: bhoo::PointerKind::Touch, pressed: true, time: 1.0, ..Input::default() }, bounds, 0.0,
        |frame| { root.render(frame, bounds, &mut state); });
    assert!(state.expandable_lists.get_mut("nested").unwrap().expand(0));
    ui.frame(Input { pointer: Some([300.0,155.0]), pointer_kind: bhoo::PointerKind::Touch, time: 1.1, ..Input::default() }, bounds, 0.0,
        |frame| { root.render(frame, bounds, &mut state); });
    assert_eq!(state.motion_progress("motion"),0.0);
    assert!((state.offsets["nested"]-17.0).abs() < 0.001, "expanded list scroll {}", state.offsets["nested"]);
    assert!(state.expandable_lists.get_mut("nested").unwrap().collapse(0));
    ui.frame(Input { pointer: Some([300.0,235.0]), pointer_kind: bhoo::PointerKind::Touch, time: 1.3, ..Input::default() }, bounds, 0.0,
        |frame| { root.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion")-80.0/220.0).abs() < 0.001, "collapsed handoff {}", state.motion_progress("motion"));
    assert_eq!(state.offsets["nested"],0.0);
}

#[test]
fn horizontal_recycler_scroll_drives_motion_swipe() {
    use bhoo::android_xml::{Kind, MotionSwipeDirection, Node, RelativeRule, Size, RULE_RECYCLER_LAYOUT_EXT};
    let mut edge = fixture::transition("nested_scroll");
    let wrap = |root: &'static Node| {
        let mut children = root.children.to_vec();
        let slot = children.iter().position(|node| node.id == "nested").unwrap();
        let original = children[slot];
        let nested = Node { kind: Kind::ListView, width: Size::Match, height: Size::Match, margin: [0.0; 4], margin_relative: [None; 2],
            relative_rules: &[RelativeRule { kind: RULE_RECYCLER_LAYOUT_EXT, anchor: "linear|h|1|0|0" }], children: &[], ..original };
        children[slot] = Node { kind: Kind::Frame, id: "scroll_wrapper", children: Box::leak(vec![nested].into_boxed_slice()), ..original };
        Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*root })) as &'static Node
    };
    let root = wrap(edge.start);
    edge.start = root; edge.scene.end = wrap(edge.scene.end);
    let mut swipe = edge.scene.swipe.unwrap(); swipe.direction = MotionSwipeDirection::Right; swipe.anchor = None;
    edge.scene.swipe = Some(swipe);
    let mut state = LayoutState::default();
    state.list_items.insert("nested".to_owned(), (0..20).map(|i| format!("Item {i}")).collect());
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { pointer: Some([300.0,180.0]), scroll: [55.0,0.0], time: 1.0, ..Input::default() }, bounds, 0.0,
        |frame| { root.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion")-0.25).abs() < 0.001, "horizontal recycler wheel {}", state.motion_progress("motion"));
    let mut touch = LayoutState::default();
    touch.list_items.insert("nested".to_owned(), (0..20).map(|i| format!("Item {i}")).collect());
    touch.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    touch.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    for (time,x,pressed) in [(2.0,300.0,true),(2.1,275.0,false),(2.3,355.0,false)] {
        ui.frame(Input { pointer: Some([x,180.0]), pointer_kind: bhoo::PointerKind::Touch, pressed, time, ..Input::default() }, bounds, 0.0,
            |frame| { root.render(frame, bounds, &mut touch); });
    }
    assert!((touch.motion_progress("motion")-63.0/220.0).abs() < 0.001, "horizontal recycler touch {}", touch.motion_progress("motion"));
    assert_eq!(touch.offsets["nested"],0.0);
}

#[test]
fn nested_list_view_hands_touch_and_wheel_to_motion() {
    use bhoo::android_xml::{Kind, Node, RelativeRule, Size, RULE_RECYCLER_LAYOUT_EXT};
  for (kind, rules) in [(Kind::ListView, &[][..]), (Kind::GridView, &[][..]),
      (Kind::ListView, &[RelativeRule { kind: RULE_RECYCLER_LAYOUT_EXT, anchor: "linear|v|1|0|0" }][..])] {
    let mut edge = fixture::transition("nested_scroll");
    let wrap = |root: &'static Node| {
        let mut children = root.children.to_vec();
        let slot = children.iter().position(|node| node.id == "nested").unwrap();
        let original = children[slot];
        let nested = Node { kind, width: Size::Match, height: Size::Match, margin: [0.0; 4], margin_relative: [None; 2],
            relative_rules: rules, children: &[], ..original };
        children[slot] = Node { kind: Kind::Frame, id: "scroll_wrapper", children: Box::leak(vec![nested].into_boxed_slice()), ..original };
        Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*root })) as &'static Node
    };
    let root = wrap(edge.start);
    edge.start = root; edge.scene.end = wrap(edge.scene.end);
    let mut state = LayoutState::default();
    state.list_items.insert("nested".to_owned(), (0..20).map(|i| format!("Item {i}")).collect());
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time,y,pressed) in [(1.0,180.0,true),(1.1,155.0,false)] {
        ui.frame(Input { pointer: Some([300.0,y]), pointer_kind: bhoo::PointerKind::Touch, pressed, time, ..Input::default() }, bounds, 0.0,
            |frame| { root.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.motion_progress("motion"), 0.0);
    assert!((state.offsets["nested"]-17.0).abs() < 0.001);
    ui.frame(Input { pointer: Some([300.0,235.0]), pointer_kind: bhoo::PointerKind::Touch, time: 1.3, ..Input::default() }, bounds, 0.0,
        |frame| { root.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion")-63.0/220.0).abs() < 0.001, "list handoff {}", state.motion_progress("motion"));
    assert_eq!(state.offsets["nested"],0.0);
    ui.frame(Input { pointer: Some([300.0,155.0]), pointer_kind: bhoo::PointerKind::Touch, time: 1.5, ..Input::default() }, bounds, 0.0,
        |frame| { root.render(frame, bounds, &mut state); });
    assert_eq!(state.motion_progress("motion"),0.0);
    assert!((state.offsets["nested"]-17.0).abs() < 0.001, "return to list {}", state.offsets["nested"]);
    state.list_items.get_mut("nested").unwrap().clear();
    ui.frame(Input { pointer: Some([300.0,235.0]), pointer_kind: bhoo::PointerKind::Touch, time: 1.7, ..Input::default() }, bounds, 0.0,
        |frame| { root.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion")-80.0/220.0).abs() < 0.001, "cleared list handoff {}", state.motion_progress("motion"));
    assert_eq!(state.offsets["nested"],0.0);
    let mut wheel = LayoutState::default();
    wheel.list_items.insert("nested".to_owned(), (0..20).map(|i| format!("Item {i}")).collect());
    wheel.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    wheel.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    ui.frame(Input { pointer: Some([300.0,180.0]), scroll: [0.0,55.0], time: 2.0, ..Input::default() }, bounds, 0.0,
        |frame| { root.render(frame, bounds, &mut wheel); });
    assert!((wheel.motion_progress("motion")-0.25).abs() < 0.001, "list wheel {}", wheel.motion_progress("motion"));
    wheel.set_motion_progress("motion",0.0);
    wheel.offsets.insert("nested".to_owned(),30.0);
    ui.frame(Input { pointer: Some([300.0,180.0]), scroll: [0.0,-10.0], time: 2.2, ..Input::default() }, bounds, 0.0,
        |frame| { root.render(frame, bounds, &mut wheel); });
    assert_eq!(wheel.motion_progress("motion"),0.0);
    assert!((wheel.offsets["nested"]-20.0).abs() < 0.001, "list wheel priority {}", wheel.offsets["nested"]);
  }
}

#[test]
fn nested_scroll_swipe_uses_static_descendant_transform() {
    use bhoo::android_xml::{Kind, Node, RelativeRule, Size, RULE_VIEW_TRANSFORM};
    let mut edge = fixture::transition("nested_scroll");
    let wrap = |root: &'static Node, transform: &'static str| {
        let mut children = root.children.to_vec();
        let slot = children.iter().position(|node| node.id == "nested").unwrap();
        let original = children[slot];
        let nested = Node { width: Size::Match, height: Size::Match, margin: [0.0; 4], margin_relative: [None; 2],
            relative_rules: Box::leak(vec![RelativeRule { kind: RULE_VIEW_TRANSFORM, anchor: transform }].into_boxed_slice()), ..original };
        children[slot] = Node { kind: Kind::Frame, id: "scroll_wrapper", children: Box::leak(vec![nested].into_boxed_slice()), ..original };
        Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*root })) as &'static Node
    };
    let root = wrap(edge.start, "-20,0,1,1,0,center,center");
    edge.start = root; edge.scene.end = wrap(edge.scene.end, "-20,0,1,1,0,center,center");
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time,x,expected) in [(1.0,330.0,0.0),(1.1,270.0,0.25)] {
        ui.frame(Input { pointer: Some([x,180.0]), scroll: [0.0,55.0], time, ..Input::default() }, bounds, 0.0,
            |frame| { root.render(frame, bounds, &mut state); });
        assert!((state.motion_progress("motion")-expected).abs() < 0.001, "x {x}: {}", state.motion_progress("motion"));
    }
    let mut touch = LayoutState::default();
    touch.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    touch.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    for (time,y,pressed) in [(1.0,180.0,true),(1.1,155.0,false),(1.3,235.0,false)] {
        ui.frame(Input { pointer: Some([270.0,y]), pointer_kind: bhoo::PointerKind::Touch, pressed, time, ..Input::default() }, bounds, 0.0,
            |frame| { root.render(frame, bounds, &mut touch); });
    }
    assert!((touch.motion_progress("motion")-63.0/220.0).abs() < 0.001, "static transformed touch: {}", touch.motion_progress("motion"));
    let mut scaled_edge = fixture::transition("nested_scroll");
    let scaled_root = wrap(scaled_edge.start, "0,0,1,2,0,center,center");
    scaled_edge.start = scaled_root; scaled_edge.scene.end = wrap(scaled_edge.scene.end, "0,0,1,2,0,center,center");
    let mut scaled = LayoutState::default();
    scaled.install_motion_transitions("motion", Box::leak(Box::new([scaled_edge])));
    scaled.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    for (time,y,pressed,expected_offset) in [(1.0,205.0,true,0.0),(1.1,155.0,false,17.0),(1.3,315.0,false,0.0)] {
        ui.frame(Input { pointer: Some([300.0,y]), pointer_kind: bhoo::PointerKind::Touch, pressed, time, ..Input::default() }, bounds, 0.0,
            |frame| { scaled_root.render(frame, bounds, &mut scaled); });
        let offset = scaled.offsets.get("nested").copied().unwrap_or(0.0);
        assert!((offset-expected_offset).abs() < 0.001, "scaled offset {offset}, expected {expected_offset}");
    }
    assert!((scaled.motion_progress("motion")-126.0/220.0).abs() < 0.001, "scaled touch handoff: {}", scaled.motion_progress("motion"));
    ui.frame(Input { pointer: Some([300.0,155.0]), pointer_kind: bhoo::PointerKind::Touch, time: 1.5, ..Input::default() }, bounds, 0.0,
        |frame| { scaled_root.render(frame, bounds, &mut scaled); });
    assert_eq!(scaled.motion_progress("motion"), 0.0);
    let offset = scaled.offsets.get("nested").copied().unwrap_or(0.0);
    assert!((offset-17.0).abs() < 0.001, "scaled return to scroll: {offset}");
}

#[test]
fn nested_scroll_swipe_uses_motion_transformed_viewport() {
    use bhoo::android_xml::{Kind, MotionProperty, MotionPropertyTrack, Node, Size};
    let mut edge = fixture::transition("nested_scroll");
    let wrap = |root: &'static Node| {
        let mut children = root.children.to_vec();
        let slot = children.iter().position(|node| node.id == "nested").unwrap();
        let original = children[slot];
        let nested = Node { width: Size::Match, height: Size::Match, margin: [0.0; 4], margin_relative: [None; 2], relative_rules: &[], ..original };
        children[slot] = Node { kind: Kind::Frame, id: "scroll_wrapper", children: Box::leak(vec![nested].into_boxed_slice()), ..original };
        Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*root })) as &'static Node
    };
    let root = wrap(edge.start);
    edge.start = root; edge.scene.end = wrap(edge.scene.end);
    edge.scene.property_tracks = &[MotionPropertyTrack { target: "scroll_wrapper", property: MotionProperty::TranslationX,
        linear: true, keys: &[(0.0,-100.0),(1.0,-100.0)] }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, x, expected) in [(1.0,300.0,0.0),(1.1,200.0,0.25)] {
        ui.frame(Input { pointer: Some([x,180.0]), scroll: [0.0,55.0], time, ..Input::default() }, bounds, 0.0,
            |frame| { root.render(frame, bounds, &mut state); });
        assert!((state.motion_progress("motion")-expected).abs() < 0.001, "x {x}: {}", state.motion_progress("motion"));
    }
    let mut touch = LayoutState::default();
    touch.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    touch.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    for (time,y,pressed) in [(1.0,180.0,true),(1.1,155.0,false),(1.3,235.0,false)] {
        ui.frame(Input { pointer: Some([200.0,y]), pointer_kind: bhoo::PointerKind::Touch, pressed, time, ..Input::default() }, bounds, 0.0,
            |frame| { root.render(frame, bounds, &mut touch); });
    }
    assert!((touch.motion_progress("motion")-63.0/220.0).abs() < 0.001, "translated touch handoff: {}", touch.motion_progress("motion"));
    edge.scene.property_tracks = &[MotionPropertyTrack { target: "scroll_wrapper", property: MotionProperty::Rotation,
        linear: true, keys: &[(0.0,90.0),(1.0,90.0)] }];
    let mut rotated = LayoutState::default();
    rotated.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    rotated.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    ui.frame(Input { pointer: Some([280.0,150.0]), scroll: [0.0,55.0], time: 2.0, ..Input::default() }, bounds, 0.0,
        |frame| { root.render(frame, bounds, &mut rotated); });
    assert!((rotated.motion_progress("motion")-0.25).abs() < 0.001, "rotated viewport: {}", rotated.motion_progress("motion"));
}

#[test]
fn nested_scroll_cache_tracks_view_animator_selection() {
    use bhoo::android_xml::{Kind, Node, Size};
    let mut edge = fixture::transition("nested_scroll");
    let wrap = |root: &'static Node| {
        let mut children = root.children.to_vec();
        let slot = children.iter().position(|node| node.id == "nested").unwrap();
        let original = children[slot];
        let nested = Node { width: Size::Match, height: Size::Match, margin: [0.0; 4], margin_relative: [None; 2], relative_rules: &[], ..original };
        let empty = Node { kind: Kind::Frame, id: "empty_page", children: &[], ..nested };
        children[slot] = Node { kind: Kind::ViewAnimator, id: "pages", children: Box::leak(vec![empty, nested].into_boxed_slice()), ..original };
        Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*root })) as &'static Node
    };
    let root = wrap(edge.start);
    edge.start = root; edge.scene.end = wrap(edge.scene.end);
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0,
        |frame| { root.render(frame, bounds, &mut state); });
    state.displayed_children.insert("pages".to_owned(), 1);
    ui.frame(Input { pointer: Some([300.0,180.0]), scroll: [0.0,55.0], time: 1.1, ..Input::default() }, bounds, 0.0,
        |frame| { root.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion") - 0.25).abs() < 0.001, "newly visible scroll region must receive the first wheel event");
}

#[test]
fn nested_scroll_grandchild_hands_touch_back_and_forth() {
    use bhoo::android_xml::{Kind, Node, Size};
    let mut edge = fixture::transition("nested_scroll");
    let wrap = |root: &'static Node| {
        let mut children = root.children.to_vec();
        let slot = children.iter().position(|node| node.id == "nested").unwrap();
        let original = children[slot];
        let nested = Node { width: Size::Match, height: Size::Match, margin: [0.0; 4], margin_relative: [None; 2], relative_rules: &[], ..original };
        children[slot] = Node { kind: Kind::Frame, id: "scroll_wrapper", children: Box::leak(vec![nested].into_boxed_slice()), ..original };
        Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*root })) as &'static Node
    };
    let root = wrap(edge.start);
    edge.start = root; edge.scene.end = wrap(edge.scene.end);
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut render = |time, y, pressed, released| {
        ui.frame(Input { pointer: Some([300.0,y]), pointer_kind: bhoo::PointerKind::Touch, time, pressed, released,
            ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        (state.motion_progress("motion"), state.offsets.get("nested").copied().unwrap_or(0.0))
    };
    assert_eq!(render(1.0, 180.0, true, false), (0.0,0.0));
    assert_eq!(render(1.1, 155.0, false, false), (0.0,17.0));
    let (progress, offset) = render(1.3, 235.0, false, false);
    assert!((progress-63.0/220.0).abs() < 0.001 && offset == 0.0, "handoff {progress} {offset}");
    let (progress, offset) = render(1.5, 155.0, false, false);
    assert_eq!(progress, 0.0);
    assert!((offset-17.0).abs() < 0.001, "return to scroll {offset}");
    render(1.7, 235.0, false, false);
    render(1.85, 235.0, false, true);
    assert_eq!(render(4.0, 235.0, false, false).0, 1.0);
    drop(render);
    state.set_motion_progress("motion", 0.0);
    state.offsets.insert("nested".to_owned(), 0.0);
    ui.frame(Input { pointer: Some([5.0,180.0]), scroll: [0.0,55.0], time: 4.5, ..Input::default() }, bounds, 0.0,
        |frame| { root.render(frame, bounds, &mut state); });
    assert_eq!(state.motion_progress("motion"), 0.0, "outside nested region");
    ui.frame(Input { pointer: Some([300.0,180.0]), scroll: [0.0,55.0], time: 5.0, ..Input::default() }, bounds, 0.0,
        |frame| { root.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion")-0.25).abs() < 0.001, "nested wheel");
    state.set_motion_progress("motion", 0.0);
    state.offsets.insert("nested".to_owned(), 0.0);
    ui.frame(Input { time: 5.2, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    state.view_translation.insert("scroll_wrapper".to_owned(), [-100.0,0.0]);
    ui.frame(Input { pointer: Some([200.0,180.0]), scroll: [0.0,55.0], time: 5.3, ..Input::default() }, bounds, 0.0,
        |frame| { root.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion")-0.25).abs() < 0.001, "translation changed between frames: {}", state.motion_progress("motion"));
    state.set_motion_progress("motion", 0.0);
    state.offsets.insert("nested".to_owned(), 0.0);
    state.view_translation.remove("scroll_wrapper");
    ui.frame(Input { time: 5.4, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    set.child_mut("scroll_wrapper").unwrap().margin_relative[1] = Some(104.0);
    assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
    ui.frame(Input { pointer: Some([200.0,180.0]), scroll: [0.0,55.0], time: 5.5, ..Input::default() }, bounds, 0.0,
        |frame| { root.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion")-0.25).abs() < 0.001, "constraint changed between frames");
    state.set_motion_progress("motion", 0.0);
    state.offsets.insert("nested".to_owned(), 0.0);
    ui.frame(Input { pointer: Some([200.0,180.0]), time: 5.6, ..Input::default() }, bounds, 0.0,
        |frame| { root.render(frame, bounds, &mut state); });
    assert!(state.reset_motion_constraint_set("motion", edge.start_state));
    ui.frame(Input { pointer: Some([300.0,180.0]), scroll: [0.0,55.0], time: 5.7, ..Input::default() }, bounds, 0.0,
        |frame| { root.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion")-0.25).abs() < 0.001, "reset must refresh the nested hit region");
    state.set_motion_progress("motion", 0.0);
    state.offsets.insert("nested".to_owned(), 0.0);
    let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    set.child_mut("scroll_wrapper").unwrap().margin_relative[1] = Some(4.0);
    assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
    let resized = Rect { width: 448.0, ..bounds };
    ui.frame(Input { pointer: Some([400.0,180.0]), scroll: [0.0,55.0], time: 6.0, ..Input::default() }, resized, 0.0,
        |frame| { root.render(frame, resized, &mut state); });
    assert!((state.motion_progress("motion")-0.25).abs() < 0.001, "nested wheel after resize");
}

#[test]
fn nested_touch_hands_off_to_motion_after_child_returns_to_top() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "nested_scroll"));
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    let mut render = |time, y, pressed, released| {
        ui.frame(
            Input {
                pointer: Some([300.0, y]),
                pointer_kind: bhoo::PointerKind::Touch,
                time,
                pressed,
                released,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, &mut state);
            },
        );
        (state.motion_progress("motion"), state.offsets["nested"])
    };
    assert_eq!(render(1.0, 180.0, true, false), (0.0, 0.0));
    assert_eq!(render(1.1, 155.0, false, false), (0.0, 17.0));
    let (progress, offset) = render(1.3, 235.0, false, false);
    assert!((progress - 63.0 / 220.0).abs() < 0.001);
    assert_eq!(offset, 0.0);
    let (progress, offset) = render(1.5, 155.0, false, false);
    assert_eq!(progress, 0.0);
    assert!((offset - 17.0).abs() < 0.001);
    let (progress, offset) = render(1.7, 235.0, false, false);
    assert!((progress - 63.0 / 220.0).abs() < 0.001);
    assert_eq!(offset, 0.0);
    render(1.85, 235.0, false, true);
    assert_eq!(render(4.0, 235.0, false, false).0, 1.0);
}

#[test]
fn time_cycle_animates_at_fixed_progress_and_freezes_under_reduced_motion() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "rotate"));
    state.set_motion_progress("motion", 0.5);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    for (time, preference, expected) in [
        (1.0, MotionPreference::Full, 8.0),
        (1.25, MotionPreference::Full, 12.0),
        (1.75, MotionPreference::Full, 4.0),
        (2.25, MotionPreference::Reduced, 4.0),
        (4.0, MotionPreference::Full, 4.0),
    ] {
        if time == 4.0 {
            assert!(state.select_motion_transition("motion", "spring"));
            assert!(state.select_motion_transition("motion", "rotate"));
            state.set_motion_progress("motion", 0.5);
        }
        ui.motion_preference = preference;
        let commands = ui.frame(
            Input {
                time,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, &mut state);
            },
        );
        assert_eq!(state.motion_progress("motion"), 0.5);
        let expected_custom = 8.0 + (expected - 8.0) * 0.75;
        let custom = state.motion_custom_value("motion", "orbit", "timeFloat");
        assert!(
            matches!(custom, Some(bhoo::android_xml::MotionCustomValue::Float(value))
            if (value - expected_custom).abs() < 0.001)
        );
        assert!(
            commands.iter().any(|command| matches!(command,
            DrawCommand::PushTransform { translate, .. }
                if (translate[0] - 20.0).abs() < 0.001 && (translate[1] - expected).abs() < 0.001))
        );
        let velocity = state
            .motion_view_post_layout_velocity("motion", "orbit", [0.0; 2], false)
            .unwrap();
        if time == 1.25 {
            assert_eq!(velocity, [0.0, 16.0]);
        } else if preference == MotionPreference::Reduced {
            assert_eq!(velocity, [0.0; 2]);
        }
        let wave = (expected - 8.0) / 4.0;
        let tint = if wave > 0.0 {
            [255, 0, 0, 128]
        } else {
            [0, 0, 0, 0]
        };
        assert_eq!(
            state.motion_custom_value("motion", "orbit", "timeTint"),
            Some(bhoo::android_xml::MotionCustomValue::Color(tint))
        );
        let dimension = state.motion_custom_value("motion", "orbit", "timeDimension");
        assert!(
            matches!(dimension, Some(bhoo::android_xml::MotionCustomValue::DimensionPx(value))
            if (value - 5.0 * wave).abs() < 0.001)
        );
        assert_eq!(
            ui.next_wakeup().is_some(),
            preference == MotionPreference::Full
        );
    }
}

#[test]
fn imported_custom_cycle_matches_androidx_wave_samples() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    assert!(state.select_motion_transition("motion", "rotate"));
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    for (progress, expected) in [
        (0.125, 21.0),
        (0.25, 30.0),
        (0.5, 20.0),
        (0.75, 24.875),
    ] {
        state.set_motion_progress("motion", progress);
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
        let custom = state.motion_custom_value("motion", "orbit", "cycleFloat");
        let expected_custom = 20.0 + (expected - 20.0) * 0.2;
        assert!(
            matches!(custom, Some(bhoo::android_xml::MotionCustomValue::Float(value))
            if (value - expected_custom).abs() < 0.001)
        );
        assert!(commands.iter().any(|command| matches!(command,
            DrawCommand::PushTransform { translate, .. }
                if (translate[0] - expected).abs() < 0.001)));
    }
}

#[test]
fn responsive_resize_keeps_collision_trigger_without_frame_armed_state() {
    let mut edge = fixture::transition("responsive_expand");
    let mut trigger = *fixture::first_transition().scene.key_triggers.iter()
        .find(|trigger| trigger.id == "marker_collision").unwrap();
    trigger.threshold = f32::NAN;
    trigger.collision = Some(trigger.target);
    let triggers = Box::leak(Box::new([trigger]));
    edge.scene.key_triggers = triggers;
    let mut pairs = edge.responsive_pairs.to_vec();
    for pair in &mut pairs { pair.scene.key_triggers = triggers; }
    edge.responsive_pairs = Box::leak(pairs.into_boxed_slice());
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    for (width, expected) in [(390.0, 1), (450.0, 0), (390.0, 0)] {
        let bounds = Rect { x: 0.0, y: 0.0, width, height: 220.0 };
        ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let count = state.take_motion_trigger_events().iter().filter(|event| event.positive).count();
        assert_eq!(count, expected, "width {width}");
    }
}

#[test]
fn responsive_resize_keeps_key_trigger_crossing_history() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "responsive_expand"));
    state.set_motion_progress("motion", 0.95);
    for (width, expected) in [(390.0, 1), (450.0, 0), (390.0, 0)] {
        let bounds = Rect { x: 0.0, y: 0.0, width, height: 220.0 };
        ui.frame(Input::default(), bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
        let count = state.take_motion_trigger_events().into_iter()
            .filter(|event| event.trigger.id == "responsive_cross" && event.positive)
            .count();
        assert_eq!(count, expected);
    }
}

#[test]
fn state_set_selects_wide_variant_and_preserves_progress_on_resize() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "responsive_expand"));
    let mut render = |state: &mut LayoutState, width| {
        let bounds = Rect {
            x: 0.0,
            y: 0.0,
            width,
            height: 220.0,
        };
        ui.frame(Input::default(), bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, state);
        });
        ui.semantics()
            .iter()
            .find(|node| &*node.label == "Tap me")
            .unwrap()
            .bounds
            .x
    };
    assert!((render(&mut state, 399.0) - 16.0).abs() < 0.001);
    assert!((render(&mut state, 400.0) - 64.0).abs() < 0.001);
    assert_eq!(state.motion_current_state("motion"), Some("responsive"));
    state.set_motion_progress("motion", 0.5);
    let wide = render(&mut state, 450.0);
    let narrow = render(&mut state, 399.0);
    assert!((wide - narrow).abs() > 10.0);
    assert_eq!(
        state.motion_custom_value("motion", "orbit", "intensity"),
        Some(bhoo::android_xml::MotionCustomValue::Float(2.25))
    );
    assert_eq!(state.motion_progress("motion"), 0.5);
    state.set_motion_progress("motion", 0.0);
    assert!((render(&mut state, 399.0) - 16.0).abs() < 0.001);
    assert!((render(&mut state, 450.0) - 64.0).abs() < 0.001);
    assert!(state.transition_motion_to_state("motion", "settled"));
    let mut set = state.clone_motion_constraint_set("motion", "responsive").unwrap();
    assert_eq!(set.child_mut("moving").unwrap().margin_relative[0], Some(64.0));

}

#[test]
fn runtime_constraint_sets_apply_to_every_edge_that_shares_the_state() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    let mut render_width = |state: &mut LayoutState| {
        ui.frame(Input::default(), bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, state);
        });
        ui.semantics()
            .iter()
            .find(|node| &*node.label == "Tap me")
            .unwrap()
            .bounds
            .width
    };
    let mut changed = state
        .clone_motion_constraint_set("motion", "compact")
        .unwrap();
    changed.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(88.0);
    assert_eq!(render_width(&mut state), 116.0);
    assert!(state.update_motion_constraint_set("motion", "compact", changed.clone()));
    assert_eq!(render_width(&mut state), 88.0);
    changed.child_mut("moving").unwrap().id = "invalid";
    assert!(!state.update_motion_constraint_set("motion", "compact", changed));
    assert!(state.select_motion_transition("motion", "return"));
    assert_eq!(state.motion_progress("motion"), 1.0);
    assert_eq!(render_width(&mut state), 88.0);
    assert!(state.reset_motion_constraint_set("motion", "compact"));
    assert_eq!(render_width(&mut state), 116.0);
}

#[test]
fn resetting_destination_rebuilds_an_active_constraint_set_animation() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    set.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(88.0);
    assert!(state.animate_motion_constraint_set("motion", "compact", set, 1.0));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut ui = Ui::default();
    for time in [1.0, 1.5] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert!(state.reset_motion_constraint_set("motion", "compact"));
    ui.frame(Input { time: 1.5, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert_eq!(state.motion_current_state("motion"), None);
    let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
    assert_eq!(width, 116.0);
    ui.frame(Input { time: 2.0, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert_eq!(state.motion_current_state("motion"), Some("compact"));
}

#[test]
fn updating_destination_rebuilds_an_active_constraint_set_animation() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    clear_fixture_start_easing(&mut state);
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    set.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(88.0);
    assert!(state.animate_motion_constraint_set("motion", "compact", set, 1.0));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut ui = Ui::default();
    for time in [1.0, 1.5] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    set.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(60.0);
    assert!(state.update_motion_constraint_set("motion", "compact", set));
    ui.frame(Input { time: 1.5, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
    assert!((width - 88.0).abs() < 0.01, "updated midpoint width {width}");
    assert_eq!(state.motion_current_state("motion"), None);
    ui.frame(Input { time: 2.0, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
    assert_eq!(width, 60.0);
    assert_eq!(state.motion_current_state("motion"), Some("compact"));
}

#[test]
fn updating_another_constraint_set_keeps_the_current_set_animation_running() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    clear_fixture_start_easing(&mut state);
    let mut current = state.clone_motion_constraint_set("motion", "compact").unwrap();
    current.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(88.0);
    assert!(state.animate_motion_constraint_set("motion", "compact", current, 1.0));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut ui = Ui::default();
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    let mut other = state.clone_motion_constraint_set("motion", "expanded").unwrap();
    other.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(75.0);
    assert!(state.update_motion_constraint_set("motion", "expanded", other));
    ui.frame(Input { time: 1.5, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
    assert!((width - 102.0).abs() < 0.01, "temporary animation width {width}");
    assert_eq!(state.motion_current_state("motion"), None);
    assert!(matches!(state.clone_motion_constraint_set("motion", "expanded").unwrap().child_mut("moving").unwrap().width, bhoo::android_xml::Size::Dp(75.0)));
    assert!(state.reset_motion_constraint_set("motion", "expanded"));
    ui.frame(Input { time: 1.75, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
    assert!(width > 92.0 && width < 93.0, "temporary animation after reset {width}");
    ui.frame(Input { time: 2.0, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert_eq!(state.motion_current_state("motion"), Some("compact"));
}

#[test]
fn animated_constraint_replacement_uses_a_temporary_layout_timeline() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    clear_fixture_start_easing(&mut state);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    let mut render_width = |state: &mut LayoutState, time, preference| {
        ui.motion_preference = preference;
        ui.frame(
            Input {
                time,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, state);
            },
        );
        ui.semantics()
            .iter()
            .find(|node| &*node.label == "Tap me")
            .unwrap()
            .bounds
            .width
    };
    let mut changed = state
        .clone_motion_constraint_set("motion", "compact")
        .unwrap();
    changed.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(88.0);
    assert!(!state.animate_motion_constraint_set("motion", "expanded", changed.clone(), 1.0));
    assert!(state.animate_motion_constraint_set("motion", "compact", changed.clone(), 1.0));
    assert_eq!(state.motion_current_state("motion"), Some("@androidx/view_transition"));
    assert_eq!(state.motion_start_state("motion"), Some("@androidx/view_transition"));
    assert_eq!(state.motion_end_state("motion"), Some("compact"));
    assert_eq!(state.active_motion_transition("motion"), Some(""));
    assert_eq!(state.motion_transition_duration("motion"), Some(1.0));
    assert_eq!(state.motion_target_progress("motion"), Some(1.0));
    assert_eq!(state.motion_progress("motion"), 0.0);
    assert_eq!(state.motion_velocity("motion"), Some(0.0));
    assert_eq!(render_width(&mut state, 1.0, MotionPreference::Full), 116.0);
    let quarter = render_width(&mut state, 1.25, MotionPreference::Full);
    assert!((state.motion_progress("motion") - 0.25).abs() < 0.0001);
    assert!((state.motion_velocity("motion").unwrap() - 1.0).abs() < 0.0001);
    assert!((quarter - (116.0 - 28.0 * (1.0 - (std::f32::consts::PI * 0.25).cos()) * 0.5)).abs() < 0.01);
    assert_eq!(render_width(&mut state, 1.5, MotionPreference::Full), 102.0);
    assert!((state.motion_progress("motion") - 0.5).abs() < 0.0001);
    assert_eq!(state.motion_current_state("motion"), None);
    assert_eq!(render_width(&mut state, 2.0, MotionPreference::Full), 88.0);
    assert_eq!(state.motion_progress("motion"), 1.0);
    assert_eq!(state.motion_target_progress("motion"), Some(1.0));
    assert_eq!(state.active_motion_transition("motion"), Some(""));
    assert_eq!(state.motion_start_state("motion"), Some("@androidx/view_transition"));
    assert_eq!(state.motion_end_state("motion"), Some("compact"));
    assert_eq!(state.motion_transition_duration("motion"), Some(1.0));
    assert_eq!(render_width(&mut state, 2.1, MotionPreference::Full), 88.0);
    assert_eq!(state.motion_progress("motion"), 1.0);
    assert!(state.set_motion_transition_duration("motion", 500));
    assert_eq!(state.motion_transition_duration("motion"), Some(0.5));
    state.set_motion_progress("motion", 0.0);
    assert_eq!(state.motion_progress("motion"), 0.0);
    changed.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(64.0);
    assert!(state.animate_motion_constraint_set("motion", "compact", changed, 1.0));
    assert_eq!(
        render_width(&mut state, 3.0, MotionPreference::Reduced),
        64.0
    );
}

#[test]
fn animated_constraint_replacement_clamps_short_duration() {
    for duration in [0.0, -0.2, 0.001] {
        let mut state = LayoutState::default();
        fixture::install_motion_scenes(&mut state);
        state.set_motion_auto_transition_enabled("motion", false);
        clear_fixture_start_easing(&mut state);
        let mut changed = state.clone_motion_constraint_set("motion", "compact").unwrap();
        changed.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(88.0);
        assert!(!state.animate_motion_constraint_set("motion", "compact", changed.clone(), f64::NAN));
        assert!(state.animate_motion_constraint_set("motion", "compact", changed, duration));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let render = |ui: &mut Ui, state: &mut LayoutState, time| {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, state); });
            ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width
        };
        assert_eq!(render(&mut ui, &mut state, 1.0), 116.0);
        assert!((render(&mut ui, &mut state, 1.004) - 102.0).abs() < 0.01);
        assert_eq!(render(&mut ui, &mut state, 1.009), 88.0);
    }
}

#[test]
fn animated_constraint_replacement_reports_temporary_transition() {
    use bhoo::android_xml::MotionTransitionEventKind::{Started, Changed, Completed};
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let mut changed = state.clone_motion_constraint_set("motion", "compact").unwrap();
    changed.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(88.0);
    assert!(state.animate_motion_constraint_set("motion", "compact", changed, 1.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut all = Vec::new();
    for time in [1.0, 1.5, 2.0, 2.5] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        all.extend(state.take_motion_transition_events());
    }
    assert_eq!(all.iter().map(|event| event.kind).collect::<Vec<_>>(),
        [Started, Changed { progress: 0.5 }, Changed { progress: 1.0 }, Completed { state: "compact" }]);
    assert!(all.iter().all(|event| event.transition.is_empty() && event.start_state == "@androidx/view_transition" && event.end_state == "compact"));
}

#[test]
fn scheduled_transition_follows_animated_constraint_replacement() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.schedule_motion_transition_to("motion", "expanded"));
    let mut changed = state.clone_motion_constraint_set("motion", "compact").unwrap();
    changed.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(88.0);
    assert!(state.animate_motion_constraint_set("motion", "compact", changed, 1.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for time in [1.0, 1.5, 2.0] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.motion_current_state("motion"), Some("compact"));
    assert!(ui.next_wakeup().is_some());
    for time in [2.1, 3.0] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.motion_current_state("motion"), Some("expanded"));
}

#[test]
fn scheduling_during_animated_replacement_retargets_from_current_pose() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    clear_fixture_start_easing(&mut state);
    let mut changed = state.clone_motion_constraint_set("motion", "compact").unwrap();
    changed.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(88.0);
    assert!(state.animate_motion_constraint_set("motion", "compact", changed, 1.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width
    };
    render(&mut ui, &mut state, 1.0);
    assert_eq!(render(&mut ui, &mut state, 1.5), 102.0);
    assert!(state.schedule_motion_transition_to("motion", "expanded"));
    assert_eq!(render(&mut ui, &mut state, 1.6), 102.0);
    render(&mut ui, &mut state, 2.5);
    assert_eq!(state.motion_current_state("motion"), Some("expanded"));
}

#[test]
fn direct_state_request_continues_replacement_with_duration() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    clear_fixture_start_easing(&mut state);
    let mut changed = state.clone_motion_constraint_set("motion", "compact").unwrap();
    changed.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(88.0);
    assert!(state.animate_motion_constraint_set("motion", "compact", changed, 1.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width
    };
    render(&mut ui, &mut state, 1.0);
    assert_eq!(render(&mut ui, &mut state, 1.5), 102.0);
    assert!(state.transition_motion_to_state_with_duration("motion", "compact", 2000));
    for (time, progress) in [(1.6, 0.55_f32), (2.0, 0.75)] {
        let expected = 116.0 - 28.0 * (1.0 - (std::f32::consts::PI * progress).cos()) * 0.5;
        assert!((render(&mut ui, &mut state, time) - expected).abs() < 0.01);
    }
    assert!((render(&mut ui, &mut state, 2.5) - 88.0).abs() < 0.01);
    assert_eq!(state.motion_current_state("motion"), Some("compact"));
}

#[test]
fn scheduled_transition_follows_stateful_view_transition() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.schedule_motion_transition_to("motion", "expanded"));
    assert!(state.run_motion_view_transition("motion", "shrink"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for time in [1.0, 1.5, 2.0] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert!(state.motion_view_has_tag("motion", "moving", "shrunk"));
    assert!(ui.next_wakeup().is_some());
    for time in [2.1, 3.0] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.motion_current_state("motion"), Some("expanded"));
}

#[test]
fn animated_constraint_replacement_interpolates_runtime_alpha() {
    use bhoo::android_xml::MotionProperty;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    clear_fixture_start_easing(&mut state);
    let mut changed = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(changed.set_view_property("moving", MotionProperty::Alpha, 0.2));
    assert!(state.animate_motion_constraint_set("motion", "compact", changed, 1.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.5, 0.6), (2.0, 0.2)] {
        if time == 1.5 {
            ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        }
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushLayer { alpha, .. }
            if (*alpha - expected).abs() < 0.001)), "time {time}: {commands:?}");
    }
}

#[test]
fn time_cycle_bounce_wave_samples_at_fixed_progress() {
    use bhoo::android_xml::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionProperty, MotionWave};
    let mut edge = fixture::first_transition();
    edge.scene.time_cycles = &[MotionCycleTrack { target: "marker", property: MotionProperty::Custom("pulse"), wave: MotionWave::Bounce, linear: true,
        keys: &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(8.0), period: 1.0, offset: 0.0, phase: 0.0 }] }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.5);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 0.0), (1.125, 6.0), (1.25, 8.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(matches!(state.motion_custom_value("motion", "marker", "pulse"),
            Some(MotionCustomValue::Float(value)) if (value - expected).abs() < 0.001), "time {time}");
    }
}

#[test]
fn native_time_cycle_preserves_dimension_units() {
    use bhoo::android_xml::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionOffsetUnit, MotionProperty, MotionWave};
    let mut edge = fixture::first_transition();
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[];
    edge.scene.property_tracks = &[];
    edge.scene.cycles = &[];
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.time_cycles = &[MotionCycleTrack {
        target: "moving", property: MotionProperty::TranslationX,
        wave: MotionWave::WithOffsetUnits(&MotionWave::Sin, &[MotionOffsetUnit::Px, MotionOffsetUnit::Dp]), linear: true,
        keys: &[
            MotionCycleKey { progress: 0.25, amplitude: MotionCustomValue::DimensionPx(4.0), period: 1.0, offset: 2.0, phase: 0.0 },
            MotionCycleKey { progress: 0.75, amplitude: MotionCustomValue::DimensionSp(4.0), period: 1.0, offset: 2.0, phase: 0.0 },
        ],
    }];
    let mut state = LayoutState::default();
    state.density = 2.0;
    state.font_scale = 1.5;
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.5);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 3.0), (1.25, 11.0), (1.75, -5.0)] {
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(commands.iter().any(|command| matches!(command,
            DrawCommand::PushTransform { translate, .. } if (translate[0] - expected).abs() < 0.001)), "time {time}");
    }
}

#[test]
fn mixed_dimension_time_cycles_apply_pixel_offsets() {
    use bhoo::android_xml::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionOffsetUnit, MotionProperty, MotionWave};
    let mut edge = fixture::first_transition();
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[];
    edge.scene.property_tracks = &[];
    edge.scene.cycles = &[];
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.time_cycles = &[MotionCycleTrack {
        target: "moving", property: MotionProperty::Custom("translationX"), wave: MotionWave::WithOffsetUnits(&MotionWave::Sin, &[MotionOffsetUnit::Dp, MotionOffsetUnit::Sp]), linear: true,
        keys: &[
            MotionCycleKey { progress: 0.25, amplitude: MotionCustomValue::DimensionDp(4.0), period: 1.0, offset: 2.0, phase: 0.0 },
            MotionCycleKey { progress: 0.75, amplitude: MotionCustomValue::DimensionPx(12.0), period: 1.0, offset: 6.0, phase: 0.0 },
        ],
    }];
    let mut state = LayoutState::default();
    state.density = 2.0;
    state.font_scale = 1.5;
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.5);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 11.0), (1.25, 21.0), (1.75, 1.0)] {
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(commands.iter().any(|command| matches!(command,
            DrawCommand::PushTransform { translate, .. } if (translate[0] - expected).abs() < 0.001)), "time {time}");
        assert!(matches!(state.motion_custom_value("motion", "moving", "translationX"),
            Some(MotionCustomValue::DimensionPx(value)) if (value - expected).abs() < 0.001));
    }
}

#[test]
fn mixed_custom_dimensions_interpolate_in_device_pixels() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionEasing};
    let mut edge = fixture::first_transition();
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[];
    edge.scene.property_tracks = &[];
    edge.scene.path_rotations = &[];
    edge.scene.pivot_targets = &[];
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.custom_tracks = &[MotionCustomTrack {
        target: "moving", name: "translationX", linear: true,
        start: Some(MotionCustomValue::DimensionDp(2.0)),
        end: Some(MotionCustomValue::DimensionSp(2.0)),
        keys: &[(0.5, MotionCustomValue::DimensionPx(12.0))],
    }];
    let mut state = LayoutState::default();
    state.density = 2.0;
    state.font_scale = 1.5;
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (progress, expected_px) in [(0.0, 4.0), (0.25, 8.0), (0.5, 12.0), (0.75, 9.0), (1.0, 6.0)] {
        state.set_motion_progress("motion", progress);
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(commands.iter().any(|command| matches!(command,
            DrawCommand::PushTransform { translate, .. } if (translate[0] - expected_px).abs() < 0.001)), "progress {progress}: {commands:?}");
        assert_eq!(state.motion_custom_value("motion", "moving", "translationX"), Some(MotionCustomValue::DimensionDp(expected_px / 2.0)));
    }
}

#[test]
fn stateful_custom_keys_use_old_and_new_constraint_values() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionEasing, MotionPathArc, MotionViewTransition};
    let transition = MotionViewTransition {
        id: "custom", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
        sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
        duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
        position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], path_arc: MotionPathArc::Unspecified,
        custom_tracks: &[MotionCustomTrack { target: "", name: "pulse", start: None, end: None, linear: true,
            keys: &[(0.5, MotionCustomValue::Float(0.1))] }],
        margins: [None; 6], width: None, height: None, alpha: None, visibility: None,
    };
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    state.install_motion_constraint_set_custom("motion", "compact", &[("moving", "pulse", MotionCustomValue::Float(0.4))]);
    state.install_motion_view_custom_delta("motion", "custom", &[("pulse", MotionCustomValue::Float(0.8))]);
    clear_fixture_start_easing(&mut state);
    assert!(state.set_motion_state("motion", "compact"));
    assert!(state.run_motion_view_transition("motion", "custom"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 0.4), (1.25, 0.25), (1.5, 0.1), (1.75, 0.45)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(matches!(state.motion_custom_value("motion", "moving", "pulse"), Some(MotionCustomValue::Float(value)) if (value - expected).abs() < 0.001), "time {time}");
    }
}

#[test]
fn stateful_custom_delta_overrides_time_cycle_for_same_attribute() {
    use bhoo::android_xml::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionPathArc, MotionProperty, MotionViewTransition, MotionWave};
    let transition = MotionViewTransition {
        id: "custom", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
        sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
        duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
        position_tracks: &[], cycles: &[], keys: &[], custom_tracks: &[], path_arc: MotionPathArc::Unspecified,
        time_cycles: &[MotionCycleTrack { target: "moving", property: MotionProperty::Custom("alpha"),
            wave: MotionWave::Sin, linear: true, keys: &[MotionCycleKey { progress: 0.5,
                amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 0.2, phase: 0.0 }] }],
        margins: [None; 6], width: None, height: None, alpha: None, visibility: None,
    };
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    state.install_motion_constraint_set_custom("motion", "compact", &[("moving", "alpha", MotionCustomValue::Float(0.4))]);
    state.install_motion_view_custom_delta("motion", "custom", &[("alpha", MotionCustomValue::Float(0.8))]);
    assert!(state.set_motion_state("motion", "compact"));
    assert!(state.run_motion_view_transition("motion", "custom"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 0.4), (1.5, 0.6)] {
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(matches!(state.motion_custom_value("motion", "moving", "alpha"), Some(MotionCustomValue::Float(value)) if (value - expected).abs() < 0.001));
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushLayer { alpha, .. } if (*alpha - expected).abs() < 0.001)));
    }
}

#[test]
fn runtime_custom_endpoints_override_native_property_spline() {
    use bhoo::android_xml::{MotionCustomValue, MotionEasing, MotionProperty, MotionPropertyTrack};
    let mut edge = fixture::first_transition();
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[];
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.custom_tracks = &[];
    edge.scene.cycles = &[];
    edge.scene.time_cycles = &[];
    edge.scene.property_tracks = &[MotionPropertyTrack { target: "moving", property: MotionProperty::Alpha,
        linear: true, keys: &[(0.5, 0.2)] }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    for (name, value) in [(edge.start_state, 0.4), (edge.end_state, 0.8)] {
        let mut set = state.clone_motion_constraint_set("motion", name).unwrap();
        assert!(set.set_custom_value("moving", "alpha", Some(MotionCustomValue::Float(value))));
        assert!(state.update_motion_constraint_set("motion", name, set));
    }
    state.set_motion_progress("motion", 0.5);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushLayer { alpha, .. } if (*alpha - 0.6).abs() < 0.001)));
}

#[test]
fn endpoint_custom_properties_follow_custom_cycle_application_order() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionProperty, MotionPropertyTrack, MotionWave};
    for (mode, expected) in [(0, 0.6), (1, 0.9), (2, 0.3)] {
        let mut edge = fixture::first_transition();
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.position_tracks = &[];
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.property_tracks = &[MotionPropertyTrack { target: "moving", property: MotionProperty::Alpha,
            linear: true, keys: &[(0.5, 0.2)] }];
        edge.scene.custom_tracks = if mode == 2 { &[] } else { &[MotionCustomTrack { target: "moving", name: "alpha", linear: true, keys: &[],
            start: Some(MotionCustomValue::Float(0.4)), end: Some(MotionCustomValue::Float(0.8)) }] };
        edge.scene.time_cycles = &[MotionCycleTrack { target: "moving", property: MotionProperty::Custom("alpha"),
            wave: MotionWave::Sin, linear: true, keys: &[MotionCycleKey { progress: 0.5,
                amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 0.3, phase: 0.0 }] }];
        edge.scene.cycles = if mode == 1 { &[MotionCycleTrack { target: "moving", property: MotionProperty::Custom("alpha"),
            wave: MotionWave::Sin, linear: true, keys: &[MotionCycleKey { progress: 0.5,
                amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 0.9, phase: 0.0 }] }] } else { &[] };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", 0.5);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(commands.iter().any(|command| matches!(command,
            DrawCommand::PushLayer { alpha, .. } if (*alpha - expected).abs() < 0.001)), "mode {mode}");
        assert!(matches!(state.motion_custom_value("motion", "moving", "alpha"), Some(MotionCustomValue::Float(value)) if (value - expected).abs() < 0.001));
    }
}

#[test]
fn scene_custom_setter_uses_the_winning_track_name() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionProperty, MotionPropertyTrack, MotionWave};
    for (progress_cycle, expected) in [(false, 0.6), (true, 0.9)] {
        let mut edge = fixture::first_transition();
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.position_tracks = &[];
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.property_tracks = &[MotionPropertyTrack { target: "moving", property: MotionProperty::Alpha,
            linear: true, keys: &[(0.5, 0.2)] }];
        let endpoint_name = if progress_cycle { "alpha" } else { "Alpha" };
        edge.scene.custom_tracks = Box::leak(Box::new([MotionCustomTrack { target: "moving", name: endpoint_name,
            linear: true, keys: &[], start: Some(MotionCustomValue::Float(0.4)), end: Some(MotionCustomValue::Float(0.8)) }]));
        let cycle = MotionCycleTrack { target: "moving", property: MotionProperty::Custom(if progress_cycle { "Alpha" } else { "alpha" }),
            wave: MotionWave::Sin, linear: true, keys: Box::leak(Box::new([MotionCycleKey { progress: 0.5,
                amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: if progress_cycle { 0.9 } else { 0.3 }, phase: 0.0 }])) };
        let tracks = Box::leak(Box::new([cycle]));
        edge.scene.cycles = if progress_cycle { tracks } else { &[] };
        edge.scene.time_cycles = if progress_cycle { &[] } else { tracks };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", 0.5);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(commands.iter().any(|command| matches!(command,
            DrawCommand::PushLayer { alpha, .. } if (*alpha - expected).abs() < 0.001)), "progress cycle {progress_cycle}");
    }
}

#[test]
fn view_transition_units_distinguish_explicit_key_targets() {
    use bhoo::android_xml::{MotionDimensionUnit, MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition, Size};
    static SHARED_KEYS: &[(f32, f32)] = &[(0.5, 30.0)];
    for independent in [false, true] {
        let transition = MotionViewTransition { id: "target_units", target: "marker", targets: &["marker", "moving"],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent,
            all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[], custom_tracks: &[],
            keys: Box::leak(Box::new([
                MotionPropertyTrack { target: "marker", property: MotionProperty::TranslationX, linear: true, keys: SHARED_KEYS },
                MotionPropertyTrack { target: "moving", property: MotionProperty::TranslationX, linear: true, keys: SHARED_KEYS },
            ])), path_arc: MotionPathArc::None, margins: [None; 6], width: Some(Size::Dp(48.0)), height: None, alpha: None, visibility: None };
        let mut edge = fixture::first_transition();
        edge.scene.property_tracks = &[];
        edge.scene.cycles = &[];
        edge.scene.time_cycles = &[];
        let mut state = LayoutState::default();
        state.density = 2.0;
        state.font_scale = 1.5;
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        clear_fixture_start_easing(&mut state);
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
        assert!(state.install_motion_view_target_key_units("motion", "target_units", "marker", MotionProperty::TranslationX, &[MotionDimensionUnit::Px]));
        assert!(state.install_motion_view_target_key_units("motion", "target_units", "moving", MotionProperty::TranslationX, &[MotionDimensionUnit::Sp]));
        if independent {
            assert!(state.run_motion_view_transition_on_children("motion", "target_units", &["marker"]));
            assert!(state.run_motion_view_transition_on_children("motion", "target_units", &["moving"]));
        } else {
            assert!(state.run_motion_view_transition_on_children("motion", "target_units", &["marker", "moving"]));
        }
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 696.0, height: 440.0 };
        for time in [1.0, 1.5] {
            let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
            if time == 1.5 {
                for expected in [30.0, 90.0] {
                    assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
                        if (translate[0] - expected).abs() < 0.001)), "independent {independent}, expected {expected}");
                }
            }
        }
    }
}

#[test]
fn view_transition_native_key_attributes_preserve_units() {
    use bhoo::android_xml::{MotionDimensionUnit, MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition, Size};
    for independent in [false, true] {
        let transition = MotionViewTransition { id: "unit_key", target: "marker", targets: &["marker"],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent,
            all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[], custom_tracks: &[],
            keys: &[MotionPropertyTrack { target: "", property: MotionProperty::TranslationX, linear: true,
                keys: &[(0.25, 40.0), (0.75, 20.0)] }],
            path_arc: MotionPathArc::None, margins: [None; 6], width: Some(Size::Dp(48.0)), height: None, alpha: None, visibility: None };
        let mut state = LayoutState::default();
        state.density = 2.0;
        state.font_scale = 1.5;
        fixture::install_motion_scenes(&mut state);
        state.set_motion_auto_transition_enabled("motion", false);
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
        assert!(state.install_motion_view_key_units("motion", "unit_key", MotionProperty::TranslationX,
            &[MotionDimensionUnit::Px, MotionDimensionUnit::Sp]));
        assert!(state.run_motion_view_transition("motion", "unit_key"));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 696.0, height: 440.0 };
        for (time, expected) in [(1.0, None), (1.25, Some(40.0)), (1.5, Some(50.0)), (1.75, Some(60.0))] {
            let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
            if let Some(expected) = expected {
                assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
                    if (translate[0] - expected).abs() < 0.001)), "independent {independent}, time {time}");
            }
        }
    }
}

#[test]
fn native_key_units_follow_pattern_rebuild_and_duplicate_selection() {
    use bhoo::android_xml::{MotionDimensionUnit, MotionEasing, MotionProperty, MotionPropertyTrack};
    let mut edge = fixture::first_transition();
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.property_tracks = &[MotionPropertyTrack { target: "marker", property: MotionProperty::TranslationX,
        linear: true, keys: &[(0.5, 40.0)] }];
    let mut state = LayoutState::default();
    state.density = 2.0;
    state.font_scale = 1.5;
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.install_motion_property_key_candidate_with_unit("motion", 0, 0, "marker", MotionProperty::TranslationX,
        50, 40.0, MotionDimensionUnit::Px, 0, 0, Some(true), None, true));
    assert!(state.install_motion_property_key_candidate_with_unit("motion", 0, 0, "marker", MotionProperty::TranslationX,
        50, 30.0, MotionDimensionUnit::Sp, 0, 1, Some(true), Some("selected"), false));
    state.set_motion_progress("motion", 0.5);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 696.0, height: 440.0 };
    for (tag, expected) in [("other", 40.0), ("selected", 90.0), ("other", 40.0)] {
        assert!(state.set_motion_constraint_tag("motion", "marker", Some(tag)));
        assert!(state.rebuild_motion_keyframe_targets("motion"));
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
            if (translate[0] - expected).abs() < 0.001)), "tag {tag}");
    }
}

#[test]
fn native_key_attributes_preserve_pixel_and_sp_units() {
    use bhoo::android_xml::{MotionDimensionUnit, MotionEasing, MotionProperty, MotionPropertyTrack};
    let mut edge = fixture::first_transition();
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.property_tracks = &[MotionPropertyTrack { target: "marker", property: MotionProperty::TranslationX,
        linear: true, keys: &[(0.25, 40.0), (0.75, 20.0)] }];
    let mut state = LayoutState::default();
    state.density = 2.0;
    state.font_scale = 1.5;
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    for (frame, value, unit, order) in [(25, 40.0, MotionDimensionUnit::Px, 0), (75, 20.0, MotionDimensionUnit::Sp, 1)] {
        assert!(state.install_motion_property_key_candidate_with_unit("motion", 0, 0, "marker", MotionProperty::TranslationX,
            frame, value, unit, 0, order, Some(true), None, true));
    }
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 696.0, height: 440.0 };
    for (progress, expected) in [(0.25, 40.0), (0.5, 50.0), (0.75, 60.0)] {
        state.set_motion_progress("motion", progress);
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
            if (translate[0] - expected).abs() < 0.001)), "progress {progress}");
    }
}

#[test]
fn independent_view_transition_updates_nested_progress_bar_with_custom_integer() {
    use bhoo::android_xml::{Kind, MotionCustomTrack, MotionCustomValue, MotionEasing, MotionPathArc, MotionViewTransition, Node};
    let mut edge = fixture::first_transition();
    let wrap = |root: &'static Node| {
        let mut children = root.children.to_vec();
        let slot = children.iter().position(|node| node.id == "moving").unwrap();
        let mut bar = children[slot];
        bar.kind = Kind::ProgressBar;
        bar.id = "nested_bar";
        bar.relative_rules = &[];
        bar.min = 0.0;
        bar.max = 100.0;
        let mut wrapper = children[slot];
        wrapper.kind = Kind::Frame;
        wrapper.id = "bar_wrapper";
        wrapper.children = Box::leak(vec![bar].into_boxed_slice());
        children[slot] = wrapper;
        Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*root })) as &'static Node
    };
    edge.start = wrap(edge.start);
    edge.scene.end = wrap(edge.scene.end);
    let transition = MotionViewTransition { id: "bar_progress", target: "nested_bar", targets: &["nested_bar"],
        if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
        easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
        all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[],
        custom_tracks: &[MotionCustomTrack { target: "", name: "Progress", linear: true, start: None, end: None,
            keys: &[(0.0, MotionCustomValue::Integer(0)), (1.0, MotionCustomValue::Integer(80))] }],
        path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    assert!(state.run_motion_view_transition_on_children("motion", "bar_progress", &["nested_bar"]));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut ui = Ui::default();
    for (time, expected) in [(1.0, 0.0), (1.5, 40.0), (2.0, 80.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { edge.start.render(frame, bounds, &mut state); });
        assert_eq!(state.progress.get("nested_bar"), Some(&expected));
    }
    state.progress.insert("nested_bar".to_owned(), 0.0);
    assert!(state.run_motion_view_transition_on_children("motion", "bar_progress", &["nested_bar"]));
    ui.motion_preference = MotionPreference::Reduced;
    ui.frame(Input { time: 3.0, ..Input::default() }, bounds, 0.0,
        |frame| { edge.start.render(frame, bounds, &mut state); });
    assert_eq!(state.progress.get("nested_bar"), Some(&80.0));
}

#[test]
fn independent_view_transition_drives_motionlayout_inside_a_container() {
    use bhoo::android_xml::{Kind, MotionCustomTrack, MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition, MotionWave, Node, Size};
    let mut inner = fixture::first_transition();
    let mut inner_start = inner.start.clone();
    inner_start.id = "nested_motion";
    inner_start.width = Size::Dp(200.0);
    inner_start.height = Size::Dp(150.0);
    inner_start.relative_rules = &[];
    inner.start = Box::leak(Box::new(inner_start));
    let mut inner_end = inner.scene.end.clone();
    inner_end.id = "nested_motion";
    inner.scene.end = Box::leak(Box::new(inner_end));
    let mut outer = fixture::first_transition();
    let wrap = |root: &'static Node| {
        let mut wrapper = *inner.start;
        wrapper.id = "nested_wrapper";
        wrapper.kind = Kind::Frame;
        wrapper.children = Box::leak(vec![*inner.start].into_boxed_slice());
        Box::leak(Box::new(Node { children: Box::leak(vec![wrapper].into_boxed_slice()), ..*root })) as &'static Node
    };
    outer.start = wrap(outer.start);
    outer.scene.end = wrap(outer.scene.end);
    let transition = MotionViewTransition { id: "nested_progress", target: "nested_motion", targets: &["nested_motion"],
        if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
        easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
        all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[], custom_tracks: &[],
        keys: &[MotionPropertyTrack { target: "", property: MotionProperty::Progress, linear: true, keys: &[(0.0, 0.0), (1.0, 1.0)] }],
        path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([outer])));
    state.install_motion_transitions("nested_motion", Box::leak(Box::new([inner])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_auto_transition_enabled("nested_motion", false);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    assert!(state.run_motion_view_transition_on_children("motion", "nested_progress", &["nested_motion"]));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 0.0), (1.5, 0.5)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { outer.start.render(frame, bounds, &mut state); });
        assert_eq!(state.motion_animated_view_progress("motion", "nested_motion"), Some(expected));
        assert!((state.motion_progress("nested_motion") - expected).abs() < 0.001);
    }
    ui.frame(Input { time: 2.0, ..Input::default() }, bounds, 0.0,
        |frame| { outer.start.render(frame, bounds, &mut state); });
    assert_eq!(state.motion_progress("nested_motion"), 1.0);
    for (time, time_driven, expected) in [(3.0, false, 0.7), (4.0, true, 0.3)] {
        let cycle = MotionCycleTrack { target: "", property: MotionProperty::Progress, wave: MotionWave::Sin, linear: true,
            keys: Box::leak(Box::new([MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: expected, phase: 0.0 }])) };
        let mut changed = transition;
        changed.keys = &[];
        if time_driven { changed.time_cycles = Box::leak(Box::new([cycle])); }
        else { changed.cycles = Box::leak(Box::new([cycle])); }
        state.install_motion_view_transitions("motion", Box::leak(Box::new([changed])));
        assert!(state.run_motion_view_transition_on_children("motion", "nested_progress", &["nested_motion"]));
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { outer.start.render(frame, bounds, &mut state); });
        assert!((state.motion_progress("nested_motion") - expected).abs() < 0.001);
    }
    let mut custom = transition;
    custom.keys = &[];
    custom.custom_tracks = &[MotionCustomTrack { target: "", name: "Progress", linear: true, start: None, end: None,
        keys: &[(0.0, MotionCustomValue::Float(0.2)), (1.0, MotionCustomValue::Float(0.8))] }];
    state.install_motion_view_transitions("motion", Box::leak(Box::new([custom])));
    assert!(state.run_motion_view_transition_on_children("motion", "nested_progress", &["nested_motion"]));
    for (time, expected) in [(5.0, 0.2), (5.5, 0.5), (6.0, 0.8)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { outer.start.render(frame, bounds, &mut state); });
        assert!((state.motion_progress("nested_motion") - expected).abs() < 0.001);
    }
    state.set_motion_progress("nested_motion", 0.0);
    assert!(state.run_motion_view_transition_on_children("motion", "nested_progress", &["nested_motion"]));
    ui.motion_preference = MotionPreference::Reduced;
    ui.frame(Input { time: 7.0, ..Input::default() }, bounds, 0.0,
        |frame| { outer.start.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("nested_motion") - 0.8).abs() < 0.001);
    let mut timed = transition;
    timed.keys = &[];
    timed.time_cycles = &[MotionCycleTrack { target: "", property: MotionProperty::Progress, wave: MotionWave::Sin, linear: true,
        keys: &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 0.35, phase: 0.0 }] }];
    state.install_motion_view_transitions("motion", Box::leak(Box::new([timed])));
    assert!(state.run_motion_view_transition_on_children("motion", "nested_progress", &["nested_motion"]));
    ui.frame(Input { time: 8.0, ..Input::default() }, bounds, 0.0,
        |frame| { outer.start.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("nested_motion") - 0.35).abs() < 0.001);
}

#[test]
fn native_motion_progress_drives_a_registered_nested_scene() {
    use bhoo::android_xml::{Kind, MotionEasing, MotionProperty, MotionPropertyTrack, MotionResponsivePair, MotionStateVariant, Size};
    let mut nested_start = fixture::LAYOUT.clone();
    nested_start.id = "nested_motion";
    nested_start.width = Size::Dp(200.0);
    nested_start.height = Size::Dp(150.0);
    let mut inner_edge = fixture::first_transition();
    inner_edge.start = Box::leak(Box::new(nested_start.clone()));
    inner_edge.scene.easing = MotionEasing::Linear;
    inner_edge.scene.stagger = 0.0;
    inner_edge.scene.quantizers = &[];
    let mut nested_end = inner_edge.scene.end.clone();
    nested_end.id = "nested_motion";
    inner_edge.scene.end = Box::leak(Box::new(nested_end));
    let mut variant_start = nested_start.clone();
    let mut variant_children = variant_start.children.to_vec();
    let variant_child = variant_children.iter_mut().find(|child| child.id == "moving").unwrap();
    variant_child.width = Size::Dp(160.0);
    variant_child.text = "Nested variant";
    variant_start.children = Box::leak(variant_children.into_boxed_slice());
    inner_edge.start_variants = &[MotionStateVariant { limits: [Some(150.0), None, None, None] }];
    inner_edge.responsive_pairs = Box::leak(Box::new([MotionResponsivePair {
        start: Box::leak(Box::new(variant_start)), scene: inner_edge.scene,
    }]));
    let mut parent_edge = fixture::first_transition();
    parent_edge.scene.easing = MotionEasing::Linear;
    parent_edge.scene.stagger = 0.0;
    parent_edge.scene.quantizers = &[];
    parent_edge.scene.property_tracks = &[MotionPropertyTrack { target: "nested_motion", property: MotionProperty::Progress,
        linear: true, keys: &[(0.0, 0.0), (1.0, 1.0)] }];
    let replace_marker = |root: &bhoo::android_xml::Node| {
        let mut copy = root.clone();
        let marker = copy.children.iter().find(|child| child.id == "marker").unwrap();
        let mut nested = nested_start.clone();
        nested.kind = Kind::ConstraintLayout;
        nested.relative_rules = marker.relative_rules;
        copy.children = Box::leak(vec![nested].into_boxed_slice());
        copy
    };
    parent_edge.start = Box::leak(Box::new(replace_marker(parent_edge.start)));
    parent_edge.scene.end = Box::leak(Box::new(replace_marker(parent_edge.scene.end)));
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([parent_edge])));
    state.install_motion_transitions("nested_motion", Box::leak(Box::new([inner_edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_auto_transition_enabled("nested_motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut widths = Vec::new();
    for progress in [0.25, 0.75] {
        state.set_motion_progress("motion", progress);
        ui.frame(Input::default(), bounds, 0.0, |frame| { parent_edge.start.render(frame, bounds, &mut state); });
        assert!((state.motion_progress("nested_motion") - progress).abs() < 0.001);
        assert!(state.motion_view_layout_velocity("nested_motion", "moving", [0.5, 0.5], false).is_some());
        widths.push(ui.semantics().iter().find(|node| &*node.label == "Nested variant").unwrap().bounds.width);
    }
    assert!(widths[0] > 160.0 && widths[1] > widths[0], "widths {widths:?}");
}

#[test]
fn motion_progress_endpoints_and_view_transition_deltas_are_sampled() {
    use bhoo::android_xml::{MotionEasing, MotionNativeValue, MotionPathArc, MotionProperty, MotionViewTransition};
    for mode in 0..3 {
        let mut edge = fixture::first_transition();
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.property_tracks = &[];
        edge.scene.cycles = &[];
        edge.scene.time_cycles = &[];
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.install_motion_constraint_set_progress("motion", edge.start_state, &[("marker", 0.2)]);
        state.install_motion_constraint_set_progress("motion", edge.end_state, &[("marker", 0.8)]);
        if mode == 1 {
            let mut end = state.clone_motion_constraint_set("motion", edge.end_state).unwrap();
            assert!(end.set_view_property("marker", MotionProperty::Progress, 1.0));
            assert!(!end.set_view_property_value("marker", MotionProperty::Progress, MotionNativeValue::Px(1.0)));
            assert!(state.update_motion_constraint_set("motion", edge.end_state, end));
        }
        if mode == 2 {
            let transition = MotionViewTransition { id: "progress_delta", target: "marker", targets: &["marker"],
                if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
                easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: false,
                all_states: false, disabled: false, position_tracks: &[], keys: &[], cycles: &[], time_cycles: &[], custom_tracks: &[],
                path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
            state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
            state.install_motion_view_native_typed_delta("motion", "progress_delta", &[(MotionProperty::Progress, MotionNativeValue::Dp(0.8))]);
            assert!(state.run_motion_view_transition("motion", "progress_delta"));
        } else {
            state.set_motion_progress("motion", 0.5);
        }
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for time in [1.0, 1.5] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        }
        let expected = if mode == 1 { 0.6 } else { 0.5 };
        assert!(state.motion_animated_view_progress("motion", "marker").is_some_and(|value| (value - expected).abs() < 0.001), "mode {mode}");
    }
}

#[test]
fn native_motion_progress_tracks_are_available_to_hosts() {
    use bhoo::android_xml::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionPathArc,
        MotionProperty, MotionPropertyTrack, MotionViewTransition, MotionWave};
    for mode in 0..6 {
        let track = MotionPropertyTrack { target: "marker", property: MotionProperty::Progress,
            linear: true, keys: &[(0.5, 0.6)] };
        let cycle = MotionCycleTrack { target: "marker", property: MotionProperty::Progress, wave: MotionWave::Sin,
            linear: true, keys: &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(0.0),
                period: 1.0, offset: 0.6, phase: 0.0 }] };
        let track = Box::leak(Box::new([track]));
        let cycle = Box::leak(Box::new([cycle]));
        let mut edge = fixture::first_transition();
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.property_tracks = if mode == 0 { track } else { &[] };
        edge.scene.cycles = if mode == 1 { cycle } else { &[] };
        edge.scene.time_cycles = if mode == 2 { cycle } else { &[] };
        let transition = MotionViewTransition { id: "progress", target: "marker", targets: &["marker"],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
            all_states: false, disabled: false, position_tracks: &[],
            keys: if mode == 3 { track } else { &[] }, cycles: if mode == 4 { cycle } else { &[] },
            time_cycles: if mode == 5 { cycle } else { &[] }, custom_tracks: &[],
            path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", 0.5);
        if mode >= 3 {
            state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
            assert!(state.run_motion_view_transition("motion", "progress"));
        }
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for time in [1.0, 1.5] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        }
        assert!(state.motion_animated_view_progress("motion", "marker").is_some_and(|value| (value - 0.6).abs() < 0.001), "mode {mode}");
        assert_eq!(state.motion_animated_view_progress("motion", "moving"), None);
        if mode >= 3 {
            ui.frame(Input { time: 2.1, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
            let expected = if mode == 3 { 0.0 } else { 0.6 };
            assert!(state.motion_animated_view_progress("motion", "marker").is_some_and(|value| (value - expected).abs() < 0.001), "mode {mode}");
        }
    }
}

#[test]
fn endpoint_and_stateful_view_transition_alpha_interpolate_overshoot() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionProperty, MotionViewTransition};
    for stateful in [false, true] {
        let mut edge = fixture::first_transition();
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.property_tracks = &[];
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        if stateful {
            let transition = MotionViewTransition { id: "alpha_delta", target: "marker", targets: &["marker"],
                if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
                easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: false,
                all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[], custom_tracks: &[],
                keys: &[], path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None,
                alpha: Some(-1.0), visibility: None };
            state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
            assert!(state.run_motion_view_transition("motion", "alpha_delta"));
        } else {
            let mut start = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
            assert!(start.set_view_property("marker", MotionProperty::Alpha, -1.0));
            assert!(state.update_motion_constraint_set("motion", edge.start_state, start));
            let mut end = state.clone_motion_constraint_set("motion", edge.end_state).unwrap();
            assert!(end.set_view_property("marker", MotionProperty::Alpha, 1.0));
            assert!(state.update_motion_constraint_set("motion", edge.end_state, end));
            state.set_motion_progress("motion", 0.75);
        }
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let render = |ui: &mut Ui, state: &mut LayoutState, time| ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        if stateful { render(&mut ui, &mut state, 1.0); }
        let commands = render(&mut ui, &mut state, 1.25);
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushLayer { alpha, .. }
            if (*alpha - 0.5).abs() < 0.001)), "stateful {stateful}");
    }
}

#[test]
fn alpha_keyframes_interpolate_before_render_clamping() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition};
    for independent in [false, true] {
        let track = MotionPropertyTrack { target: "marker", property: MotionProperty::Alpha,
            linear: true, keys: &[(0.25, -1.0), (0.75, 1.0)] };
        let mut edge = fixture::first_transition();
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.property_tracks = if independent { &[] } else { Box::leak(Box::new([track])) };
        let transition = MotionViewTransition { id: "alpha_overshoot", target: "marker", targets: &["marker"],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
            all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[], custom_tracks: &[],
            keys: Box::leak(Box::new([track])), path_arc: MotionPathArc::None, margins: [None; 6],
            width: None, height: None, alpha: None, visibility: None };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", 0.625);
        if independent {
            state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
            assert!(state.run_motion_view_transition("motion", "alpha_overshoot"));
        }
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let render = |ui: &mut Ui, state: &mut LayoutState, time| ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        if independent { render(&mut ui, &mut state, 1.0); }
        let commands = render(&mut ui, &mut state, 1.625);
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushLayer { alpha, .. }
            if (*alpha - 0.5).abs() < 0.001)), "independent {independent}");
    }
}

#[test]
fn scene_pivot_cycles_drive_rotation_origin() {
    use bhoo::android_xml::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionProperty, MotionPropertyTrack, MotionWave};
    for mode in 0..4 {
        let mut edge = fixture::first_transition();
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.easing = MotionEasing::Linear;
        if mode >= 2 { edge.scene.pivot_targets = &[]; }
        edge.scene.property_tracks = &[MotionPropertyTrack { target: "moving", property: MotionProperty::Rotation,
            linear: true, keys: &[(0.0, 30.0), (1.0, 30.0)] }];
        let cycle = MotionCycleTrack { target: "moving", property: if mode % 2 == 0 { MotionProperty::PivotX }
            else { MotionProperty::Custom("PivotX") }, wave: MotionWave::Sin, linear: true,
            keys: &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 20.0, phase: 0.0 }] };
        let cycle = Box::leak(Box::new([cycle]));
        edge.scene.cycles = if mode < 2 { cycle } else { &[] };
        edge.scene.time_cycles = if mode >= 2 { cycle } else { &[] };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", 0.5);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let button = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { origin, .. }
            if (origin[0] - button.bounds.x - 20.0).abs() < 0.001)), "mode {mode}");
    }
}

#[test]
fn endpoint_custom_rotation_and_pivot_override_path_and_target_pivot() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionProperty, MotionPropertyTrack, MotionWave};
    for progress_cycle in [false, true] {
        let mut edge = fixture::first_transition();
        assert!(edge.scene.pivot_targets.iter().any(|(target, _)| *target == "moving"));
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.position_tracks = &[];
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.property_tracks = &[MotionPropertyTrack { target: "moving", property: MotionProperty::PathRotate, linear: true, keys: &[(0.5, 45.0)] }];
        edge.scene.custom_tracks = &[
            MotionCustomTrack { target: "moving", name: "rotation", linear: true, keys: &[], start: Some(MotionCustomValue::Float(30.0)), end: Some(MotionCustomValue::Float(30.0)) },
            MotionCustomTrack { target: "moving", name: "pivotX", linear: true, keys: &[], start: Some(MotionCustomValue::Float(20.0)), end: Some(MotionCustomValue::Float(20.0)) },
            MotionCustomTrack { target: "moving", name: "pivotY", linear: true, keys: &[], start: Some(MotionCustomValue::Float(30.0)), end: Some(MotionCustomValue::Float(30.0)) },
        ];
        edge.scene.cycles = if progress_cycle { &[MotionCycleTrack { target: "moving", property: MotionProperty::PathRotate,
            wave: MotionWave::Sin, linear: true, keys: &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 90.0, phase: 0.0 }] }] } else { &[] };
        edge.scene.time_cycles = &[];
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", 0.5);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let button = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
        assert!(commands.iter().any(|command| matches!(command,
            DrawCommand::PushTransform { origin, rotation_rad, .. }
            if (origin[0] - button.bounds.x - 20.0).abs() < 0.001
                && (origin[1] - button.bounds.y - 30.0).abs() < 0.001
                && (((*rotation_rad - 30.0_f32.to_radians()).abs() < 0.001) != progress_cycle))), "cycle {progress_cycle}");
    }
}

#[test]
fn endpoint_custom_alpha_applies_after_native_splines_but_before_cycles() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionProperty, MotionPropertyTrack, MotionWave};
    for (mode, expected) in [(0, 0.6), (1, 0.6), (2, 0.9)] {
        let mut edge = fixture::first_transition();
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.position_tracks = &[];
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.property_tracks = &[MotionPropertyTrack { target: "moving", property: MotionProperty::Alpha,
            linear: true, keys: &[(0.5, 0.2)] }];
        edge.scene.custom_tracks = &[MotionCustomTrack { target: "moving", name: "alpha", linear: true, keys: &[],
            start: Some(MotionCustomValue::Float(0.4)), end: Some(MotionCustomValue::Float(0.8)) }];
        edge.scene.cycles = if mode == 2 { &[MotionCycleTrack { target: "moving", property: MotionProperty::Alpha,
            wave: MotionWave::Sin, linear: true, keys: &[MotionCycleKey { progress: 0.5,
                amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 0.9, phase: 0.0 }] }] } else { &[] };
        edge.scene.time_cycles = if mode == 1 { &[MotionCycleTrack { target: "moving", property: MotionProperty::Alpha,
            wave: MotionWave::Sin, linear: true, keys: &[MotionCycleKey { progress: 0.5,
                amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 0.3, phase: 0.0 }] }] } else { &[] };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", 0.5);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(commands.iter().any(|command| matches!(command,
            DrawCommand::PushLayer { alpha, .. } if (*alpha - expected).abs() < 0.001)), "mode {mode}");
    }
}

#[test]
fn custom_float_view_properties_apply_to_motion_visuals() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionEasing};
    let mut edge = fixture::first_transition();
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[];
    edge.scene.property_tracks = &[];
    edge.scene.cycles = &[];
    edge.scene.time_cycles = &[];
    edge.scene.path_rotations = &[];
    edge.scene.pivot_targets = &[];
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.custom_tracks = &[
        MotionCustomTrack { target: "moving", name: "alpha", linear: true, keys: &[], start: Some(MotionCustomValue::Float(0.2)), end: Some(MotionCustomValue::Float(0.8)) },
        MotionCustomTrack { target: "moving", name: "rotation", linear: true, keys: &[], start: Some(MotionCustomValue::Float(0.0)), end: Some(MotionCustomValue::Float(60.0)) },
        MotionCustomTrack { target: "moving", name: "scaleX", linear: true, keys: &[], start: Some(MotionCustomValue::Float(1.0)), end: Some(MotionCustomValue::Float(2.0)) },
        MotionCustomTrack { target: "moving", name: "scaleY", linear: true, keys: &[], start: Some(MotionCustomValue::DimensionSp(0.0)), end: Some(MotionCustomValue::DimensionSp(2.0)) },
        MotionCustomTrack { target: "moving", name: "translationX", linear: true, keys: &[], start: Some(MotionCustomValue::PixelDimensionDp(0.0)), end: Some(MotionCustomValue::PixelDimensionDp(10.0)) },
        MotionCustomTrack { target: "moving", name: "translationY", linear: true, keys: &[], start: Some(MotionCustomValue::Float(0.0)), end: Some(MotionCustomValue::Float(20.0)) },
        MotionCustomTrack { target: "moving", name: "pivotX", linear: true, keys: &[], start: Some(MotionCustomValue::Float(0.0)), end: Some(MotionCustomValue::Float(20.0)) },
        MotionCustomTrack { target: "moving", name: "pivotY", linear: true, keys: &[], start: Some(MotionCustomValue::DimensionDp(0.0)), end: Some(MotionCustomValue::DimensionDp(20.0)) },
        MotionCustomTrack { target: "moving", name: "elevation", linear: true, keys: &[], start: Some(MotionCustomValue::Float(0.0)), end: Some(MotionCustomValue::Float(12.0)) },
        MotionCustomTrack { target: "moving", name: "translationZ", linear: true, keys: &[], start: Some(MotionCustomValue::Float(0.0)), end: Some(MotionCustomValue::Float(4.0)) },
    ];
    let mut state = LayoutState::default();
    state.density = 2.0;
    state.font_scale = 1.5;
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.5);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushLayer { alpha, .. } if (*alpha - 0.5).abs() < 0.001)));
    let button = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
    assert!(commands.iter().any(|command| matches!(command,
        DrawCommand::PushTransform { scale, translate, rotation_rad, origin, .. }
        if (scale[0] - 1.5).abs() < 0.001 && (scale[1] - 3.0).abs() < 0.001 && (translate[0] - 20.0).abs() < 0.001 && (translate[1] - 10.0).abs() < 0.001 && (*rotation_rad - 30.0_f32.to_radians()).abs() < 0.001
            && (origin[0] - button.bounds.x - 10.0).abs() < 0.001 && (origin[1] - button.bounds.y - 20.0).abs() < 0.001)));
    assert!(commands.iter().any(|command| matches!(command, DrawCommand::Shadow { .. })));
    let button_index = commands.iter().position(|command| matches!(command, DrawCommand::Text { text, .. } if text.as_ref() == "Tap me")).unwrap();
    let marker_index = commands.iter().position(|command| matches!(command, DrawCommand::RoundedRect { color, .. } if *color == bhoo::Color(224, 135, 52, 255))).unwrap();
    assert!(button_index > marker_index);
}

#[test]
fn custom_integer_progress_updates_progress_and_seek_bars() {
    use bhoo::android_xml::{Kind, MotionCustomTrack, MotionCustomValue, MotionEasing};
    for kind in [Kind::ProgressBar, Kind::SeekBar] {
        let mut children = fixture::LAYOUT.children.to_vec();
        let marker = children.iter_mut().find(|child| child.id == "marker").unwrap();
        marker.kind = kind;
        marker.min = 20.0;
        marker.max = 80.0;
        marker.indeterminate = false;
        let mut root = fixture::LAYOUT;
        root.children = Box::leak(children.into_boxed_slice());
        let root: &'static bhoo::android_xml::Node = Box::leak(Box::new(root));
        let mut edge = fixture::first_transition();
        edge.start = root;
        edge.scene.end = root;
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.position_tracks = &[];
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.custom_tracks = &[MotionCustomTrack {
            target: "marker", name: "progress", linear: true, keys: &[],
            start: Some(MotionCustomValue::Integer(10)), end: Some(MotionCustomValue::Integer(90)),
        }];
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for (progress, expected) in [(0.0, 20.0), (0.5, 50.0), (1.0, 80.0)] {
            state.set_motion_progress("motion", progress);
            ui.frame(Input::default(), bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
            assert_eq!(state.progress.get("marker"), Some(&expected));
        }
    }
}

#[test]
fn custom_text_color_updates_text_view_and_button() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionEasing};
    let mut edge = fixture::first_transition();
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[];
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.custom_tracks = &[
        MotionCustomTrack { target: "moving", name: "textColor", linear: true, keys: &[],
            start: Some(MotionCustomValue::Color([255, 0, 0, 255])), end: Some(MotionCustomValue::Color([0, 0, 255, 255])) },
        MotionCustomTrack { target: "caption", name: "TextColor", linear: true, keys: &[],
            start: Some(MotionCustomValue::Color([255, 0, 0, 255])), end: Some(MotionCustomValue::Color([0, 0, 255, 255])) },
    ];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (progress, expected) in [(0.5, bhoo::Color(186, 0, 186, 255)), (1.0, bhoo::Color(0, 0, 255, 255))] {
        state.set_motion_progress("motion", progress);
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        for label in ["Tap me", "Expanded"] {
            assert!(commands.iter().any(|command| matches!(command,
                DrawCommand::Text { text, color, .. } if text.as_ref() == label && *color == expected)), "{label} at {progress}: {commands:?}");
        }
    }
}

#[test]
fn custom_background_color_replaces_gradient_and_outline() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, RelativeRule, RULE_GRADIENT};
    let mut children = fixture::LAYOUT.children.to_vec();
    let marker = children.iter_mut().find(|child| child.id == "marker").unwrap();
    let mut rules = marker.relative_rules.to_vec();
    rules.push(RelativeRule { kind: RULE_GRADIENT, anchor: "0,255,0,0,255,0,0,255,255" });
    marker.relative_rules = Box::leak(rules.into_boxed_slice());
    marker.radius = 8.0;
    marker.background_stroke = Some(bhoo::Color(0, 255, 0, 255));
    marker.background_stroke_width = 2.0;
    let mut root = fixture::LAYOUT;
    root.children = Box::leak(children.into_boxed_slice());
    let root: &'static bhoo::android_xml::Node = Box::leak(Box::new(root));
    let mut edge = fixture::first_transition();
    edge.start = root;
    edge.scene.end = root;
    edge.scene.stagger = 0.0;
    edge.scene.custom_tracks = &[MotionCustomTrack {
        target: "marker", name: "backgroundColor", linear: true, keys: &[],
        start: Some(MotionCustomValue::Color([4, 5, 6, 255])),
        end: Some(MotionCustomValue::Color([4, 5, 6, 255])),
    }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    assert!(commands.iter().any(|command| matches!(command,
        DrawCommand::RoundedRect { color, radius, bounds, .. } if *color == bhoo::Color(4, 5, 6, 255) && *radius == 0.0 && bounds.width == 26.0 && bounds.height == 23.0)));
    assert!(!commands.iter().any(|command| matches!(command,
        DrawCommand::Outline { color, .. } if *color == bhoo::Color(0, 255, 0, 255))));
}

#[test]
fn custom_background_color_is_applied_to_the_target_view() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue};
    let mut edge = fixture::first_transition();
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[];
    edge.scene.easing = bhoo::android_xml::MotionEasing::Linear;
    edge.scene.custom_tracks = &[MotionCustomTrack {
        target: "marker", name: "backgroundColor", linear: true, keys: &[],
        start: Some(MotionCustomValue::Color([255, 0, 0, 255])),
        end: Some(MotionCustomValue::Color([0, 0, 255, 255])),
    }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (progress, expected) in [(0.0, bhoo::Color(255, 0, 0, 255)), (0.5, bhoo::Color(186, 0, 186, 255)), (1.0, bhoo::Color(0, 0, 255, 255))] {
        state.set_motion_progress("motion", progress);
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(commands.iter().any(|command| matches!(command,
            DrawCommand::RoundedRect { color, bounds, .. } if *color == expected && bounds.width == 26.0 && bounds.height == 23.0)), "progress {progress}: {commands:?}");
    }
}

#[test]
fn endpoint_alpha_keys_override_constraint_alpha() {
    use bhoo::android_xml::{MotionEasing, MotionProperty, MotionPropertyTrack};
    let mut edge = fixture::first_transition();
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.position_tracks = &[];
    edge.scene.property_tracks = &[MotionPropertyTrack {
        target: "moving", property: MotionProperty::Alpha, linear: true,
        keys: &[(0.0, 0.2), (0.5, 0.4), (1.0, 0.8)],
    }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (progress, expected) in [(0.0, 0.2), (0.25, 0.3), (0.5, 0.4), (1.0, 0.8)] {
        state.set_motion_progress("motion", progress);
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(commands.iter().any(|command| matches!(command,
            DrawCommand::PushLayer { alpha, .. } if (*alpha - expected).abs() < 0.001)), "progress {progress}");
    }
}

#[test]
fn custom_endpoint_keys_preserve_androidx_constraint_values() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue};
    let mut edge = fixture::first_transition();
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.custom_tracks = &[MotionCustomTrack {
        target: "moving", name: "amount", start: Some(MotionCustomValue::Float(2.0)),
        end: Some(MotionCustomValue::Float(8.0)), linear: true,
        keys: &[(0.0, MotionCustomValue::Float(40.0)), (1.0, MotionCustomValue::Float(90.0))],
    }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (progress, expected) in [(0.0, 2.0), (0.5, 5.0), (1.0, 8.0)] {
        state.set_motion_progress("motion", progress);
        ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert_eq!(state.motion_custom_value("motion", "moving", "amount"), Some(MotionCustomValue::Float(expected)));
    }
}

#[test]
fn custom_boolean_keys_use_androidx_threshold_and_ignore_endpoint_values() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue};
    let mut edge = fixture::first_transition();
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.custom_tracks = &[MotionCustomTrack {
        target: "moving", name: "enabled", start: Some(MotionCustomValue::Boolean(true)),
        end: Some(MotionCustomValue::Boolean(false)), linear: true,
        keys: &[(0.25, MotionCustomValue::Boolean(false)), (0.75, MotionCustomValue::Boolean(true))],
    }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (progress, expected) in [(0.0, false), (0.5, false), (0.51, true), (1.0, true)] {
        state.set_motion_progress("motion", progress);
        ui.frame(Input::default(), bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
        assert_eq!(state.motion_custom_value("motion", "moving", "enabled"), Some(MotionCustomValue::Boolean(expected)), "progress {progress}");
    }
}

#[test]
fn custom_attributes_expose_typed_values_from_the_rendered_timeline() {
    use bhoo::android_xml::MotionCustomValue;
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    assert!(state.select_motion_transition("motion", "spring"));
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    for (progress, intensity, rgb, label) in [
        (0.0, 2.0, 0, "compact"),
        (0.5, 4.0, 186, "compact"),
        (1.0, 6.0, 255, "expanded"),
    ] {
        state.set_motion_progress("motion", progress);
        ui.frame(Input::default(), bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
        assert_eq!(
            state.motion_custom_value("motion", "orbit", "intensity"),
            Some(MotionCustomValue::Float(intensity))
        );
        assert_eq!(
            state.motion_custom_value("motion", "orbit", "tint"),
            Some(MotionCustomValue::Color([rgb, rgb, rgb, 255]))
        );
        assert_eq!(
            state.motion_custom_value("motion", "orbit", "setLabel"),
            Some(MotionCustomValue::Text(label))
        );
    }
}

#[test]
fn custom_key_attribute_interpolates_across_both_segments() {
    use bhoo::android_xml::MotionCustomValue;
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "rotate"));
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    for (progress, expected) in [
        (0.0, 2.0),
        (0.25, 6.0),
        (0.5, 10.0),
        (0.75, 8.0),
        (1.0, 6.0),
    ] {
        state.set_motion_progress("motion", progress);
        ui.frame(Input::default(), bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
        assert_eq!(
            state.motion_custom_value("motion", "orbit", "intensity"),
            Some(MotionCustomValue::Float(expected))
        );
    }
}

#[test]
fn visibility_ignore_keeps_application_visibility_during_motion() {
    use bhoo::android_xml::Visibility;
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "responsive_expand"));
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 450.0,
        height: 220.0,
    };
    for (progress, override_visibility, expected) in [
        (0.0, None, true),
        (0.5, Some(Visibility::Invisible), false),
        (1.0, Some(Visibility::Gone), false),
        (1.0, None, true),
    ] {
        if let Some(visibility) = override_visibility {
            state.visibility.insert("orbit".into(), visibility);
        } else {
            state.visibility.remove("orbit");
        }
        state.set_motion_progress("motion", progress);
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
        let visible = commands.iter().any(|command| {
            matches!(command,
            DrawCommand::RoundedRect { color, .. } if *color == bhoo::Color(23, 130, 107, 255))
        });
        assert_eq!(visible, expected, "at progress {progress}");
    }
}

#[test]
fn runtime_enablement_changes_swipe_candidates_and_falls_back_at_endpoint() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert_eq!(
        state.motion_transition_enabled("motion", "disabled_slide"),
        Some(false)
    );
    assert!(state.set_motion_transition_enabled("motion", "disabled_slide", true));
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    for (time, y, pressed, released) in [
        (1.0, 125.0, true, false),
        (1.1, 180.0, false, false),
        (1.2, 180.0, false, true),
    ] {
        ui.frame(
            Input {
                pointer: Some([174.0, y]),
                time,
                pressed,
                released,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, &mut state);
            },
        );
    }
    assert_eq!(
        state.active_motion_transition("motion"),
        Some("disabled_slide")
    );
    state.set_motion_progress("motion", 0.0);
    assert!(state.set_motion_transition_enabled("motion", "disabled_slide", false));
    assert_eq!(state.active_motion_transition("motion"), Some("expand"));
    assert_eq!(state.motion_current_state("motion"), Some("compact"));
    assert_eq!(
        state.motion_transition_enabled("motion", "disabled_slide"),
        Some(false)
    );
}

#[test]
fn velocity_seek_selects_direction_then_uses_scene_timing() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    let mut render = |state: &mut LayoutState, time| {
        ui.frame(
            Input {
                time,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, state);
            },
        );
        state.motion_progress("motion")
    };
    assert_eq!(state.motion_target_progress("missing"), None);
    assert_eq!(state.motion_velocity("missing"), None);
    assert!(state.set_motion_progress_with_velocity("motion", 0.25, 0.1));
    assert_eq!(state.motion_target_progress("motion"), Some(1.0));
    assert_eq!(render(&mut state, 1.0), 0.25);
    assert!((render(&mut state, 1.175) - 0.5).abs() < 0.0001);
    assert!((state.motion_velocity("motion").unwrap() - 1.0 / 0.7).abs() < 0.0001);
    let slope = state
        .motion_view_layout_velocity("motion", "moving", [0.5, 0.5], true)
        .unwrap();
    let speed = state
        .motion_view_layout_velocity("motion", "moving", [0.5, 0.5], false)
        .unwrap();
    assert!(slope[0].hypot(slope[1]) > 1.0);
    let post_layout = state
        .motion_view_post_layout_velocity("motion", "moving", [0.5, 0.5], true)
        .unwrap();
    let post_layout_speed = state
        .motion_view_post_layout_velocity("motion", "moving", [0.5, 0.5], false)
        .unwrap();
    assert!((post_layout[0] - slope[0]).hypot(post_layout[1] - slope[1]) > 1.0);
    for (slope, speed) in post_layout.into_iter().zip(post_layout_speed) {
        assert!((speed - slope / 0.7).abs() < 0.01);
    }
    for (slope, speed) in slope.into_iter().zip(speed) {
        assert!((speed - slope / 0.7).abs() < 0.01);
    }
    assert_eq!(
        state.motion_view_layout_velocity("motion", "missing", [0.0; 2], true),
        None
    );
    assert!(state.set_motion_progress_with_velocity("motion", 0.75, -10.0));
    assert_eq!(state.motion_target_progress("motion"), Some(0.0));
    assert_eq!(render(&mut state, 2.0), 0.75);
    assert!((render(&mut state, 2.175) - 0.5).abs() < 0.0001);
    assert!((state.motion_velocity("motion").unwrap() + 1.0 / 0.7).abs() < 0.0001);
    assert!(state.set_motion_progress_with_velocity("motion", 0.5, 0.0));
    assert_eq!(render(&mut state, 3.0), 0.5);
    assert!(!state.set_motion_progress_with_velocity("motion", 0.7, f32::NAN));
    assert_eq!(render(&mut state, 4.0), 0.0);
    state.set_motion_progress("motion", 0.4);
    assert_eq!(state.motion_target_progress("motion"), Some(0.4));
    assert_eq!(state.motion_velocity("motion"), Some(0.0));
}

#[test]
fn transition_duration_override_is_local_to_the_active_edge() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert_eq!(state.motion_transition_duration("motion"), Some(0.7));
    assert!(state.set_motion_transition_duration("motion", 400));
    state.play_motion("motion", true);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    for time in [1.0, 1.1] {
        ui.frame(
            Input {
                time,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, &mut state);
            },
        );
    }
    assert!((state.motion_progress("motion") - 0.25).abs() < 0.0001);
    assert!(state.select_motion_transition("motion", "return"));
    assert_eq!(state.motion_transition_duration("motion"), Some(0.3));
    assert!(state.set_motion_transition_duration("motion", 0));
    assert_eq!(state.motion_transition_duration("motion"), Some(0.008));
    assert!(state.select_motion_transition("motion", "expand"));
    assert_eq!(state.motion_transition_duration("motion"), Some(0.4));
    fixture::install_motion_scenes(&mut state);
    assert_eq!(state.motion_transition_duration("motion"), Some(0.7));
}

#[test]
fn transition_arc_override_survives_responsive_endpoint_switches() {
    use bhoo::android_xml::MotionPathArc;
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "responsive_expand"));
    state.set_motion_progress("motion", 0.75);
    let mut render = |state: &mut LayoutState, width| {
        let bounds = Rect {
            x: 0.0,
            y: 0.0,
            width,
            height: 220.0,
        };
        ui.frame(Input::default(), bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, state);
        });
        ui.semantics()
            .iter()
            .find(|node| &*node.label == "Tap me")
            .unwrap()
            .bounds
    };
    let wide_arc = render(&mut state, 450.0);
    assert!(state.set_motion_transition_path_arc("motion", Some(MotionPathArc::None)));
    let wide_linear = render(&mut state, 450.0);
    assert!((wide_arc.y - wide_linear.y).abs() > 2.0);
    render(&mut state, 390.0);
    assert_eq!(render(&mut state, 450.0), wide_linear);
    assert!(state.set_motion_transition_path_arc("motion", None));
    assert_eq!(render(&mut state, 450.0), wide_arc);
}

#[test]
fn disabling_motion_interaction_preserves_child_actions_and_programmatic_playback() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.set_motion_interaction_enabled("motion", false));
    assert_eq!(state.motion_interaction_enabled("motion"), Some(false));
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    let mut render = |state: &mut LayoutState, time, pointer, pressed, released| {
        let mut action = None;
        ui.frame(
            Input {
                time,
                pointer,
                pressed,
                released,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                action = fixture::LAYOUT.render(frame, bounds, state);
            },
        );
        action
    };
    render(&mut state, 1.0, Some([32.0, 36.0]), true, false);
    assert_eq!(
        render(&mut state, 1.1, Some([32.0, 36.0]), false, true),
        Some("moving")
    );
    render(&mut state, 1.2, Some([40.0, 100.0]), true, false);
    render(&mut state, 1.3, Some([172.0, 100.0]), false, false);
    render(&mut state, 1.4, Some([172.0, 100.0]), false, true);
    render(&mut state, 2.5, None, false, false);
    assert_eq!(state.motion_progress("motion"), 0.0);
    state.play_motion("motion", true);
    render(&mut state, 3.0, None, false, false);
    render(&mut state, 4.0, None, false, false);
    assert_eq!(state.motion_progress("motion"), 1.0);
    assert!(state.set_motion_interaction_enabled("motion", true));
    assert_eq!(state.motion_interaction_enabled("motion"), Some(true));
}

#[test]
fn interpolated_seek_applies_the_active_curve_once() {
    use bhoo::android_xml::MotionCustomValue;
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "responsive_expand"));
    assert!(state.set_motion_interpolated_progress("motion", 0.5));
    assert_eq!(state.motion_progress("motion"), 0.0625);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 399.0,
        height: 220.0,
    };
    for _ in 0..2 {
        ui.frame(Input::default(), bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
        assert_eq!(
            state.motion_custom_value("motion", "orbit", "intensity"),
            Some(MotionCustomValue::Float(2.25))
        );
        state.set_motion_progress("motion", 0.5);
    }
}

#[test]
fn view_transition_animates_a_delta_on_the_current_state() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    clear_fixture_start_easing(&mut state);
    assert!(!state.run_motion_view_transition("motion", "missing"));
    assert!(state.run_motion_view_transition("motion", "shrink"));
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    for (time, width) in [(1.0, 116.0), (1.5, 113.5), (2.0, 76.0)] {
        ui.frame(
            Input {
                time,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, &mut state);
            },
        );
        let button = ui
            .semantics()
            .iter()
            .find(|node| &*node.label == "Tap me")
            .unwrap();
        assert_eq!(button.bounds.width, width);
        assert_eq!(
            state.motion_view_has_tag("motion", "moving", "shrunk"),
            time >= 2.0
        );
        assert_eq!(state.motion_current_state("motion"), if time == 1.0 { Some("@androidx/view_transition") }
            else if time < 2.0 { None } else { Some("compact") });
    }
    let events = state.take_motion_transition_events();
    assert_eq!(events.iter().map(|event| event.kind).collect::<Vec<_>>(), [
        bhoo::android_xml::MotionTransitionEventKind::Started,
        bhoo::android_xml::MotionTransitionEventKind::Changed { progress: 0.5 },
        bhoo::android_xml::MotionTransitionEventKind::Changed { progress: 1.0 },
        bhoo::android_xml::MotionTransitionEventKind::Completed { state: "compact" },
    ]);
    assert!(events.iter().all(|event| event.start_state == "@androidx/view_transition" && event.end_state == "compact"));
    assert!(!state.run_motion_view_transition("motion", "shrink"));
    state.set_motion_view_tag("motion", "moving", "shrunk", false);
    assert!(!state.motion_view_has_tag("motion", "moving", "shrunk"));
    assert!(state.select_motion_transition("motion", "return"));
    state.set_motion_progress("motion", 0.0);
    let mut expanded = state
        .clone_motion_constraint_set("motion", "expanded")
        .unwrap();
    assert!(matches!(
        expanded.child_mut("moving").unwrap().width,
        bhoo::android_xml::Size::Dp(184.0)
    ));
}

#[test]
fn inserted_constraint_snapshot_can_be_cloned_updated_and_cleared_on_reinstall() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    let mut snapshot = state.clone_motion_constraint_set("motion", "compact").unwrap();
    snapshot.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(77.0);
    assert!(snapshot.set_constraint_tag("moving", Some("inserted")));
    assert!(state.insert_motion_constraint_set("motion", "runtime", "compact", snapshot));
    let mut inserted = state.clone_motion_constraint_set("motion", "runtime").unwrap();
    assert!(matches!(inserted.child_mut("moving").unwrap().width, bhoo::android_xml::Size::Dp(77.0)));
    assert_eq!(inserted.constraint_tag("moving"), Some("inserted"));
    inserted.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(91.0);
    assert!(state.update_motion_constraint_set("motion", "runtime", inserted));
    assert!(matches!(state.clone_motion_constraint_set("motion", "runtime").unwrap().child_mut("moving").unwrap().width, bhoo::android_xml::Size::Dp(91.0)));
    assert!(state.reset_motion_constraint_set("motion", "runtime"));
    let mut reset = state.clone_motion_constraint_set("motion", "runtime").unwrap();
    assert!(matches!(reset.child_mut("moving").unwrap().width, bhoo::android_xml::Size::Dp(77.0)));
    assert_eq!(reset.constraint_tag("moving"), Some("inserted"));
    assert!(!state.insert_motion_constraint_set("motion", "runtime", "compact", state.clone_motion_constraint_set("motion", "compact").unwrap()));
    assert!(state.transition_motion_to_state("motion", "runtime"));
    fixture::install_motion_scenes(&mut state);
    assert!(state.clone_motion_constraint_set("motion", "runtime").is_none());
}

#[test]
fn resetting_inserted_set_keeps_all_states_view_transition_changes() {
    use bhoo::android_xml::MotionCustomValue;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    set.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(77.0);
    assert!(state.insert_motion_constraint_set("motion", "runtime", "compact", set));
    state.install_motion_view_constraint_tag_delta("motion", "shrink_all", "all_changed");
    state.install_motion_view_custom_delta("motion", "shrink_all", &[("pulse", MotionCustomValue::Float(5.0))]);
    assert!(state.run_motion_view_transition("motion", "shrink_all"));
    assert!(state.reset_motion_constraint_set("motion", "runtime"));
    let mut reset = state.clone_motion_constraint_set("motion", "runtime").unwrap();
    assert!(matches!(reset.child_mut("moving").unwrap().width, bhoo::android_xml::Size::Dp(76.0)));
    assert_eq!(reset.constraint_tag("moving"), Some("all_changed"));
    assert_eq!(reset.custom_value("moving", "pulse"), Some(MotionCustomValue::Float(5.0)));
}

#[test]
fn resetting_inserted_set_keeps_all_states_typed_width_and_pivot() {
    use bhoo::android_xml::{MotionNativeValue, MotionSizeBound, MotionSizeValue};
    let mut state = LayoutState::default();
    state.density = 2.0;
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(state.insert_motion_constraint_set("motion", "runtime", "compact", set));
    assert!(state.install_motion_view_size_delta("motion", "shrink_all", &[(MotionSizeBound::Width,
        MotionSizeValue::LayoutDimension(MotionNativeValue::Px(120.0)))]));
    state.install_motion_view_pivot_delta("motion", "shrink_all", "marker");
    assert!(state.run_motion_view_transition("motion", "shrink_all"));
    assert!(state.reset_motion_constraint_set("motion", "runtime"));
    let reset = state.clone_motion_constraint_set("motion", "runtime").unwrap();
    assert_eq!(reset.pivot_target("moving"), Some("marker"));
    assert!(state.set_motion_state("motion", "runtime"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 696.0, height: 440.0 };
    ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
    assert!((width - 120.0).abs() < 0.01, "width {width}");
}

#[test]
fn inserted_constraint_snapshot_can_be_selected_and_animated() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.set_motion_scene_default_duration("motion", 1000));
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    set.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(200.0);
    assert!(state.insert_motion_constraint_set("motion", "runtime", "compact", set));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    let initial = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
    assert!(state.transition_motion_to_state("motion", "runtime"));
    // The registered global template lasts 500 ms. The compact set's
    // child easing reaches 20% of the geometry transition at its midpoint.
    for (time, expected) in [(1.1, initial), (1.35, initial + (200.0 - initial) * 0.2), (1.7, 200.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let actual = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        assert!((actual - expected).abs() < 0.05, "time {time}: {actual} expected {expected}");
    }
    assert_eq!(state.motion_current_state("motion"), Some("runtime"));
    assert!(state.set_motion_state("motion", "compact"));
    assert!(state.set_motion_state("motion", "runtime"));
    assert_eq!(state.motion_current_state("motion"), Some("runtime"));
}

#[test]
fn explicit_pair_can_include_an_inserted_constraint_set() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    set.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(200.0);
    assert!(state.insert_motion_constraint_set("motion", "runtime", "compact", set));
    assert!(!state.set_motion_transition_between("motion", "runtime", "missing"));
    assert!(state.set_motion_transition_between("motion", "runtime", "compact"));
    assert_eq!(state.motion_start_state("motion"), Some("runtime"));
    assert_eq!(state.motion_end_state("motion"), Some("compact"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (progress, expected) in [(0.0, 200.0), (1.0, 116.0)] {
        state.set_motion_progress("motion", progress);
        ui.frame(Input::default(), bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let actual = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        assert!((actual - expected).abs() < 0.01, "progress {progress}: {actual}");
    }
}

#[test]
fn runtime_inserted_edge_uses_registered_global_transition_template() {
    let mut edge = fixture::first_transition();
    edge.scene.duration = 1.7;
    edge.scene.easing = bhoo::android_xml::MotionEasing::Linear;
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    assert!(state.install_motion_transition_template("motion", None, 0));
    let snapshot = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    assert!(state.insert_motion_constraint_set("motion", "runtime", edge.start_state, snapshot));
    assert!(state.set_motion_transition_between("motion", edge.end_state, "runtime"));
    assert_eq!(state.motion_transition_duration("motion"), Some(1.7));
    assert_eq!(state.motion_start_state("motion"), Some(edge.end_state));
    assert_eq!(state.motion_end_state("motion"), Some("runtime"));
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    let snapshot = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    assert!(state.insert_motion_constraint_set("motion", "runtime", edge.start_state, snapshot));
    assert!(state.set_motion_transition_between("motion", edge.end_state, "runtime"));
    assert_eq!(state.motion_transition_duration("motion"), Some(0.4));
}

#[test]
fn runtime_inserted_template_preserves_pattern_keys_and_units() {
    use bhoo::android_xml::{MotionDimensionUnit, MotionEasing, MotionProperty, MotionPropertyTrack};
    let mut edge = fixture::first_transition();
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.property_tracks = &[MotionPropertyTrack { target: "marker", property: MotionProperty::TranslationX,
        linear: true, keys: &[(0.5, 40.0)] }];
    let mut state = LayoutState::default();
    state.density = 2.0;
    state.font_scale = 1.5;
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.install_motion_property_key_candidate_with_unit("motion", 0, 0, "marker", MotionProperty::TranslationX,
        50, 40.0, MotionDimensionUnit::Px, 0, 0, Some(true), None, true));
    assert!(state.install_motion_property_key_candidate_with_unit("motion", 0, 0, "marker", MotionProperty::TranslationX,
        50, 30.0, MotionDimensionUnit::Sp, 0, 1, Some(true), Some("selected"), false));
    assert!(state.install_motion_transition_template("motion", None, 0));
    let snapshot = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    assert!(state.insert_motion_constraint_set("motion", "runtime", edge.start_state, snapshot));
    assert!(state.set_motion_transition_between("motion", edge.end_state, "runtime"));
    state.set_motion_progress("motion", 0.5);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 696.0, height: 440.0 };
    for (tag, expected) in [("other", 40.0), ("selected", 90.0)] {
        assert!(state.set_motion_constraint_tag("motion", "marker", Some(tag)));
        assert!(state.rebuild_motion_keyframe_targets("motion"));
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
            if (translate[0] - expected).abs() < 0.001)), "tag {tag}");
    }
}

#[test]
fn runtime_inserted_edge_uses_source_set_quantization_not_template_endpoint() {
    use bhoo::android_xml::{MotionEasing, MotionQuantizer};
    let mut source = fixture::first_transition();
    source.scene.easing = MotionEasing::Linear;
    source.scene.stagger = 0.0;
    source.scene.position_tracks = &[];
    source.scene.quantizers = &[MotionQuantizer { target: "moving", steps: 2, phase: 0.0, easing: None }];
    let mut template = source;
    template.id = "template_representative";
    template.scene.quantizers = &[MotionQuantizer { target: "moving", steps: 4, phase: 0.0, easing: None }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([source, template])));
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.install_motion_transition_template("motion", None, 1));
    let mut set = state.clone_motion_constraint_set("motion", source.end_state).unwrap();
    set.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(200.0);
    assert!(state.insert_motion_constraint_set("motion", "runtime", source.end_state, set));
    assert!(state.set_motion_transition_between("motion", source.start_state, "runtime"));
    state.set_motion_progress("motion", 0.3);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
    assert!((width - 158.0).abs() < 0.01, "width {width}");
}

#[test]
fn runtime_inserted_edge_uses_source_child_easing() {
    use bhoo::android_xml::{MotionEasing, MotionPositionTrack};
    for template_has_track in [false, true] {
        let mut source = fixture::first_transition();
        source.scene.easing = MotionEasing::Linear;
        source.scene.stagger = 0.0;
        source.scene.quantizers = &[];
        source.scene.position_tracks = &[MotionPositionTrack { target: "moving", start_easing: Some(MotionEasing::EaseIn), linear: true, keys: &[] }];
        let mut template = source;
        template.id = "template_representative";
        template.scene.position_tracks = if template_has_track {
            &[MotionPositionTrack { target: "moving", start_easing: Some(MotionEasing::EaseOut), linear: true, keys: &[] }]
        } else { &[] };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([source, template])));
        state.set_motion_auto_transition_enabled("motion", false);
        assert!(state.install_motion_transition_template("motion", None, 1));
        let mut set = state.clone_motion_constraint_set("motion", source.end_state).unwrap();
        set.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(200.0);
        assert!(state.insert_motion_constraint_set("motion", "runtime", source.end_state, set));
        assert!(state.set_motion_transition_between("motion", source.start_state, "runtime"));
        state.set_motion_progress("motion", 0.5);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        assert!((width - 137.0).abs() < 0.02, "template track {template_has_track}, width {width}");
    }
}

#[test]
fn runtime_constraint_snapshot_edits_child_easing() {
    use bhoo::android_xml::MotionEasing;
    let mut edge = fixture::first_transition();
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    assert!(!set.set_motion_easing("missing", Some(MotionEasing::EaseIn)));
    assert!(!set.set_motion_easing("moving", Some(MotionEasing::Cubic([f32::NAN, 0.0, 1.0, 1.0]))));
    assert!(!set.set_motion_easing("moving", Some(MotionEasing::Spline(&[0.0]))));
    assert!(!set.set_motion_easing("moving", Some(MotionEasing::Path(&[(0.0, 0.0), (0.7, 0.5), (0.4, 0.7), (1.0, 1.0)]))));
    assert!(set.set_motion_easing("moving", Some(MotionEasing::EaseIn)));
    assert!(state.insert_motion_constraint_set("motion", "runtime", edge.start_state, set));
    assert!(state.set_motion_transition_between("motion", "runtime", edge.end_state));
    state.set_motion_progress("motion", 0.5);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
    assert!((width - 133.0).abs() < 0.02, "width {width}");
    let mut changed = state.clone_motion_constraint_set("motion", "runtime").unwrap();
    assert!(changed.set_motion_easing("moving", None));
    assert!(state.update_motion_constraint_set("motion", "runtime", changed));
    for (reset, expected) in [(false, 150.0), (true, 133.0)] {
        if reset { assert!(state.reset_motion_constraint_set("motion", "runtime")); }
        ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        assert!((width - expected).abs() < 0.02, "inserted reset {reset}: width {width}");
    }

    let mut existing = LayoutState::default();
    existing.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    existing.set_motion_auto_transition_enabled("motion", false);
    let mut set = existing.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    assert!(set.set_motion_easing("moving", Some(MotionEasing::EaseIn)));
    assert!(existing.update_motion_constraint_set("motion", edge.start_state, set));
    existing.set_motion_progress("motion", 0.5);
    for (reset, expected) in [(false, 133.0), (true, 150.0)] {
        if reset { assert!(existing.reset_motion_constraint_set("motion", edge.start_state)); }
        ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut existing); });
        let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        assert!((width - expected).abs() < 0.02, "reset {reset}: width {width}");
    }
}

#[test]
fn animated_constraint_replacement_uses_runtime_source_easing() {
    use bhoo::android_xml::MotionEasing;
    let mut edge = fixture::first_transition();
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut source = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    assert!(source.set_motion_easing("moving", Some(MotionEasing::EaseIn)));
    assert!(state.update_motion_constraint_set("motion", edge.start_state, source));
    let mut destination = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    destination.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(200.0);
    assert!(destination.set_motion_easing("moving", Some(MotionEasing::EaseOut)));
    assert!(state.animate_motion_constraint_set("motion", edge.start_state, destination, 1.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 116.0), (1.5, 137.0), (2.1, 200.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        assert!((width - expected).abs() < 0.02, "time {time}: {width}");
    }
}

#[test]
fn animated_constraint_replacement_uses_authored_source_easing() {
    use bhoo::android_xml::{MotionEasing, MotionPositionTrack};
    let mut edge = fixture::first_transition();
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[MotionPositionTrack { target: "moving", start_easing: Some(MotionEasing::EaseIn), linear: true, keys: &[] }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut destination = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    destination.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(200.0);
    assert!(state.animate_motion_constraint_set("motion", edge.start_state, destination, 1.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 116.0), (1.5, 137.0), (2.1, 200.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        assert!((width - expected).abs() < 0.02, "time {time}: {width}");
    }
}

#[test]
fn imported_constraint_replacement_uses_authored_source_easing() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let mut destination = state.clone_motion_constraint_set("motion", "compact").unwrap();
    destination.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(88.0);
    assert!(state.animate_motion_constraint_set("motion", "compact", destination, 1.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 116.0), (1.5, 110.4), (2.1, 88.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        assert!((width - expected).abs() < 0.02, "time {time}: {width}");
    }
}

#[test]
fn imported_constraint_replacement_uses_authored_source_quantization() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let mut destination = state.clone_motion_constraint_set("motion", "compact").unwrap();
    destination.child_mut("marker").unwrap().width = bhoo::android_xml::Size::Dp(66.0);
    assert!(destination.set_motion_quantization("marker", None, 0.0, None));
    assert!(state.animate_motion_constraint_set("motion", "compact", destination, 1.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 26.0), (1.1, 26.0), (1.25, 36.0), (1.5, 46.0), (2.1, 66.0)] {
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let width = commands.iter().find_map(|command| match command {
            DrawCommand::RoundedRect { bounds, color, .. } if *color == bhoo::Color(224, 135, 52, 255) => Some(bounds.width),
            _ => None,
        }).unwrap();
        assert!((width - expected).abs() < 0.02, "time {time}: {width}");
    }
}

#[test]
fn animated_constraint_replacement_uses_authored_source_quantization() {
    use bhoo::android_xml::MotionQuantizer;
    let mut edge = fixture::first_transition();
    edge.scene.stagger = 0.0;
    edge.scene.position_tracks = &[];
    edge.scene.quantizers = &[MotionQuantizer { target: "moving", steps: 2, phase: 0.0, easing: None }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut destination = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    destination.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(200.0);
    assert!(destination.set_motion_quantization("moving", None, 0.0, None));
    assert!(state.animate_motion_constraint_set("motion", edge.start_state, destination, 1.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 116.0), (1.3, 116.0), (1.5, 158.0), (1.8, 200.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        assert!((width - expected).abs() < 0.02, "time {time}: {width}");
    }
}

#[test]
fn animated_constraint_replacement_uses_runtime_source_quantization() {
    let mut edge = fixture::first_transition();
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut source = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    assert!(source.set_motion_quantization("moving", Some(2), 0.0, None));
    assert!(state.update_motion_constraint_set("motion", edge.start_state, source));
    let mut destination = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    destination.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(200.0);
    assert!(destination.set_motion_quantization("moving", None, 0.0, None));
    assert!(state.animate_motion_constraint_set("motion", edge.start_state, destination, 1.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 116.0), (1.3, 116.0), (1.5, 158.0), (1.8, 200.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        assert!((width - expected).abs() < 0.02, "time {time}: {width}");
    }
}

#[test]
fn animated_constraint_replacement_uses_runtime_source_path_arc() {
    use bhoo::android_xml::{MotionNativeValue, MotionPathArc, MotionSizeBound, MotionSizeValue};
    let sample = |arc| {
        let mut edge = fixture::first_transition();
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.position_tracks = &[];
        edge.scene.child_path_arcs = &[];
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut source = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(source.set_motion_path_arc("moving", arc));
        assert!(state.update_motion_constraint_set("motion", edge.start_state, source));
        let mut destination = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(destination.set_constraint_size_bound("moving", MotionSizeBound::MarginStart,
            Some(MotionSizeValue::Margin(MotionNativeValue::Dp(96.0)))));
        assert!(destination.set_constraint_size_bound("moving", MotionSizeBound::MarginTop,
            Some(MotionSizeValue::Margin(MotionNativeValue::Dp(92.0)))));
        assert!(destination.set_motion_path_arc("moving", None));
        assert!(state.animate_motion_constraint_set("motion", edge.start_state, destination, 1.0));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for time in [1.0, 1.5] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        }
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds
    };
    let straight = sample(None);
    let curved = sample(Some(MotionPathArc::StartVertical));
    assert!((straight.x - curved.x).abs() + (straight.y - curved.y).abs() > 1.0, "straight {straight:?}, curved {curved:?}");
}

#[test]
fn animated_constraint_replacement_uses_runtime_source_relative_motion() {
    use bhoo::android_xml::MotionNativeValue;
    let sample = |relative| {
        let mut edge = fixture::first_transition();
        edge.scene.relative_targets = &[];
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.position_tracks = &[];
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut source = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(source.set_motion_relative_to("orbit", if relative { Some("marker") } else { None }));
        assert!(state.update_motion_constraint_set("motion", edge.start_state, source));
        let mut destination = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(destination.set_constraint_circle("orbit", "marker", MotionNativeValue::Dp(80.0), 180.0));
        assert!(destination.set_motion_relative_to("orbit", None));
        assert!(state.animate_motion_constraint_set("motion", edge.start_state, destination, 1.0));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let mut result = None;
        for time in [1.0, 1.5] {
            let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
            result = commands.iter().find_map(|command| match command {
                DrawCommand::RoundedRect { bounds, color, .. } if *color == bhoo::Color(23, 130, 107, 255) => Some(*bounds),
                _ => None,
            });
        }
        result.unwrap()
    };
    let absolute = sample(false);
    let relative = sample(true);
    assert!((absolute.x - relative.x).abs() + (absolute.y - relative.y).abs() > 1.0, "absolute {absolute:?}, relative {relative:?}");
}

#[test]
fn imported_constraint_replacement_uses_authored_source_path_arc() {
    use bhoo::android_xml::{MotionNativeValue, MotionSizeBound, MotionSizeValue};
    let sample = |curved: bool| {
        let mut state = LayoutState::default();
        fixture::install_motion_scenes(&mut state);
        state.set_motion_auto_transition_enabled("motion", false);
        assert!(state.set_motion_state("motion", "wide"));
        if !curved {
            let mut source = state.clone_motion_constraint_set("motion", "wide").unwrap();
            assert!(source.set_motion_path_arc("moving", None));
            assert!(state.update_motion_constraint_set("motion", "wide", source));
        }
        let mut destination = state.clone_motion_constraint_set("motion", "wide").unwrap();
        assert!(destination.set_constraint_size_bound("moving", MotionSizeBound::MarginStart,
            Some(MotionSizeValue::Margin(MotionNativeValue::Dp(96.0)))));
        assert!(destination.set_constraint_size_bound("moving", MotionSizeBound::MarginTop,
            Some(MotionSizeValue::Margin(MotionNativeValue::Dp(92.0)))));
        assert!(destination.set_motion_path_arc("moving", None));
        assert!(state.animate_motion_constraint_set("motion", "wide", destination, 1.0));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for time in [1.0, 1.5] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        }
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds
    };
    let straight = sample(false);
    let curved = sample(true);
    assert!((straight.x - curved.x).abs() + (straight.y - curved.y).abs() > 1.0, "straight {straight:?}, curved {curved:?}");
}

#[test]
fn animated_constraint_replacement_uses_authored_source_path_arc() {
    use bhoo::android_xml::{MotionNativeValue, MotionPathArc, MotionSizeBound, MotionSizeValue};
    let sample = |arc: Option<MotionPathArc>| {
        let mut edge = fixture::first_transition();
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.position_tracks = &[];
        edge.scene.child_path_arcs = if arc.is_some() { &[("moving", MotionPathArc::StartVertical)] } else { &[] };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut destination = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(destination.set_constraint_size_bound("moving", MotionSizeBound::MarginStart,
            Some(MotionSizeValue::Margin(MotionNativeValue::Dp(96.0)))));
        assert!(destination.set_constraint_size_bound("moving", MotionSizeBound::MarginTop,
            Some(MotionSizeValue::Margin(MotionNativeValue::Dp(92.0)))));
        assert!(destination.set_motion_path_arc("moving", None));
        assert!(state.animate_motion_constraint_set("motion", edge.start_state, destination, 1.0));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for time in [1.0, 1.5] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        }
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds
    };
    let straight = sample(None);
    let curved = sample(Some(MotionPathArc::StartVertical));
    assert!((straight.x - curved.x).abs() + (straight.y - curved.y).abs() > 1.0, "straight {straight:?}, curved {curved:?}");
}

#[test]
fn imported_constraint_replacement_uses_authored_source_relative_motion() {
    use bhoo::android_xml::MotionNativeValue;
    let sample = |relative: bool| {
        let mut state = LayoutState::default();
        fixture::install_motion_scenes(&mut state);
        state.set_motion_auto_transition_enabled("motion", false);
        if !relative {
            let mut source = state.clone_motion_constraint_set("motion", "compact").unwrap();
            assert!(source.set_motion_relative_to("orbit", None));
            assert!(state.update_motion_constraint_set("motion", "compact", source));
        }
        let mut destination = state.clone_motion_constraint_set("motion", "compact").unwrap();
        assert!(destination.set_constraint_circle("orbit", "marker", MotionNativeValue::Dp(80.0), 180.0));
        assert!(destination.set_motion_relative_to("orbit", None));
        assert!(state.animate_motion_constraint_set("motion", "compact", destination, 1.0));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let mut result = None;
        for time in [1.0, 1.5] {
            let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
            result = commands.iter().find_map(|command| match command {
                DrawCommand::RoundedRect { bounds, color, .. } if *color == bhoo::Color(23, 130, 107, 255) => Some(*bounds),
                _ => None,
            });
        }
        result.unwrap()
    };
    let absolute = sample(false);
    let relative = sample(true);
    assert!((absolute.x - relative.x).abs() + (absolute.y - relative.y).abs() > 1.0, "absolute {absolute:?}, relative {relative:?}");
}

#[test]
fn animated_constraint_replacement_uses_authored_source_relative_motion() {
    use bhoo::android_xml::MotionNativeValue;
    let sample = |relative| {
        let mut edge = fixture::first_transition();
        edge.scene.relative_targets = if relative { &[("orbit", "marker")] } else { &[] };
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.position_tracks = &[];
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut destination = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(destination.set_constraint_circle("orbit", "marker", MotionNativeValue::Dp(80.0), 180.0));
        assert!(destination.set_motion_relative_to("orbit", None));
        assert!(state.animate_motion_constraint_set("motion", edge.start_state, destination, 1.0));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let mut result = None;
        for time in [1.0, 1.5] {
            let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
            result = commands.iter().find_map(|command| match command {
                DrawCommand::RoundedRect { bounds, color, .. } if *color == bhoo::Color(23, 130, 107, 255) => Some(*bounds),
                _ => None,
            });
        }
        result.unwrap()
    };
    let absolute = sample(false);
    let relative = sample(true);
    assert!((absolute.x - relative.x).abs() + (absolute.y - relative.y).abs() > 1.0, "absolute {absolute:?}, relative {relative:?}");
}

#[test]
fn runtime_constraint_snapshot_exposes_motion_settings_across_insert_and_reset() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc};
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(set.set_motion_easing("moving", Some(MotionEasing::EaseIn)));
    assert!(set.set_motion_stagger("moving", Some(0.75)));
    assert!(set.set_motion_quantization("moving", Some(3), 0.25, Some(MotionEasing::Linear)));
    assert!(set.set_motion_path_arc("moving", Some(MotionPathArc::StartVertical)));
    assert!(set.set_motion_relative_to("moving", Some("marker")));
    assert!(state.insert_motion_constraint_set("motion", "runtime", "compact", set));
    let mut set = state.clone_motion_constraint_set("motion", "runtime").unwrap();
    assert!(matches!(set.motion_easing("moving"), Some(MotionEasing::EaseIn)));
    assert_eq!(set.motion_stagger("moving"), Some(0.75));
    let quantizer = set.motion_quantization("moving").unwrap();
    assert_eq!(quantizer.steps, 3);
    assert_eq!(quantizer.phase, 0.25);
    assert!(matches!(quantizer.easing, Some(MotionEasing::Linear)));
    assert!(matches!(set.motion_path_arc("moving"), Some(MotionPathArc::StartVertical)));
    assert_eq!(set.motion_relative_to("moving"), Some("marker"));
    assert!(set.motion_easing("missing").is_none() && set.motion_stagger("missing").is_none()
        && set.motion_quantization("missing").is_none() && set.motion_path_arc("missing").is_none()
        && set.motion_relative_to("missing").is_none());
    assert!(set.set_motion_relative_to("moving", None));
    assert!(set.set_motion_stagger("moving", None));
    assert!(state.update_motion_constraint_set("motion", "runtime", set));
    let changed = state.clone_motion_constraint_set("motion", "runtime").unwrap();
    assert!(changed.motion_relative_to("moving").is_none() && changed.motion_stagger("moving").is_none());
    assert!(state.reset_motion_constraint_set("motion", "runtime"));
    let reset = state.clone_motion_constraint_set("motion", "runtime").unwrap();
    assert_eq!(reset.motion_relative_to("moving"), Some("marker"));
    assert_eq!(reset.motion_stagger("moving"), Some(0.75));
}

#[test]
fn runtime_constraint_snapshot_edits_motion_stagger() {
    use bhoo::android_xml::MotionEasing;
    for inserted in [false, true] {
        let mut edge = fixture::first_transition();
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.stagger = 0.5;
        edge.scene.quantizers = &[];
        edge.scene.position_tracks = &[];
        edge.scene.stagger_weights = &[];
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        if inserted { assert!(state.install_motion_transition_template("motion", None, 0)); }
        let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(!set.set_motion_stagger("missing", Some(1.0)));
        assert!(!set.set_motion_stagger("moving", Some(f32::NAN)));
        assert!(set.set_motion_stagger("moving", Some(0.0)));
        assert!(set.set_motion_stagger("marker", Some(1.0)));
        let name = if inserted {
            assert!(state.insert_motion_constraint_set("motion", "runtime", edge.start_state, set));
            assert!(state.set_motion_transition_between("motion", "runtime", edge.end_state));
            "runtime"
        } else {
            assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
            edge.start_state
        };
        state.set_motion_progress("motion", 0.5);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for (reverse, expected) in [(false, 116.0), (true, 184.0)] {
            if reverse {
                let mut set = state.clone_motion_constraint_set("motion", name).unwrap();
                assert!(set.set_motion_stagger("moving", Some(1.0)));
                assert!(set.set_motion_stagger("marker", Some(0.0)));
                assert!(state.update_motion_constraint_set("motion", name, set));
            }
            ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
            let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
            assert!((width - expected).abs() < 0.02, "inserted {inserted}, reverse {reverse}: {width}");
        }
        if inserted {
            assert!(state.reset_motion_constraint_set("motion", name));
            ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
            let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
            assert!((width - 116.0).abs() < 0.02, "reset width {width}");
        }
    }
}

#[test]
fn runtime_constraint_snapshot_edits_motion_quantization() {
    use bhoo::android_xml::MotionEasing;
    for inserted in [false, true] {
        let mut edge = fixture::first_transition();
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.position_tracks = &[];
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        if inserted { assert!(state.install_motion_transition_template("motion", None, 0)); }
        let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(!set.set_motion_quantization("missing", Some(2), 0.0, None));
        assert!(!set.set_motion_quantization("moving", Some(0), 0.0, None));
        assert!(!set.set_motion_quantization("moving", Some(2), f32::NAN, None));
        assert!(!set.set_motion_quantization("moving", Some(2), 0.0, Some(MotionEasing::Cycle(f32::NAN))));
        assert!(set.set_motion_quantization("moving", Some(2), 0.0, None));
        let name = if inserted {
            assert!(state.insert_motion_constraint_set("motion", "runtime", edge.start_state, set));
            assert!(state.set_motion_transition_between("motion", "runtime", edge.end_state));
            "runtime"
        } else {
            assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
            edge.start_state
        };
        state.set_motion_progress("motion", 0.3);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for (clear, expected) in [(false, 150.0), (true, 136.4)] {
            if clear {
                let mut set = state.clone_motion_constraint_set("motion", name).unwrap();
                assert!(set.set_motion_quantization("moving", None, 0.0, None));
                assert!(state.update_motion_constraint_set("motion", name, set));
            }
            ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
            let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
            assert!((width - expected).abs() < 0.02, "inserted {inserted}, clear {clear}: {width}");
        }
        assert!(state.reset_motion_constraint_set("motion", name));
        ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        let expected = if inserted { 150.0 } else { 136.4 };
        assert!((width - expected).abs() < 0.02, "inserted {inserted}, reset: {width}");
    }
}

#[test]
fn runtime_constraint_snapshot_edits_child_path_arc() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc};
    let mut edge = fixture::first_transition();
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[];
    edge.scene.relative_targets = &[];
    edge.scene.path_arc = MotionPathArc::Unspecified;
    edge.scene.child_path_arcs = &[];
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState| {
        state.set_motion_progress("motion", 0.5);
        ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds
    };
    let mut baseline_ui = Ui::default();
    let mut baseline = LayoutState::default();
    baseline.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    baseline.set_motion_auto_transition_enabled("motion", false);
    let straight = render(&mut baseline_ui, &mut baseline);
    let mut reference = edge;
    reference.scene.child_path_arcs = &[("moving", MotionPathArc::StartVertical)];
    baseline.install_motion_transitions("motion", Box::leak(Box::new([reference])));
    let curved = render(&mut baseline_ui, &mut baseline);
    assert!((straight.x - curved.x).abs() + (straight.y - curved.y).abs() > 1.0);
    for inserted in [false, true] {
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        if inserted { assert!(state.install_motion_transition_template("motion", None, 0)); }
        let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(!set.set_motion_path_arc("missing", Some(MotionPathArc::StartVertical)));
        assert!(set.set_motion_path_arc("moving", Some(MotionPathArc::StartVertical)));
        let name = if inserted {
            assert!(state.insert_motion_constraint_set("motion", "runtime", edge.start_state, set));
            assert!(state.set_motion_transition_between("motion", "runtime", edge.end_state));
            "runtime"
        } else {
            assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
            edge.start_state
        };
        let mut ui = Ui::default();
        let actual = render(&mut ui, &mut state);
        assert!((actual.x - curved.x).abs() < 0.02 && (actual.y - curved.y).abs() < 0.02, "inserted {inserted}: {actual:?}, expected {curved:?}");
        let mut set = state.clone_motion_constraint_set("motion", name).unwrap();
        assert!(set.set_motion_path_arc("moving", None));
        assert!(state.update_motion_constraint_set("motion", name, set));
        let actual = render(&mut ui, &mut state);
        assert!((actual.x - straight.x).abs() < 0.02 && (actual.y - straight.y).abs() < 0.02);
        if inserted {
            assert!(state.reset_motion_constraint_set("motion", name));
            let actual = render(&mut ui, &mut state);
            assert!((actual.x - curved.x).abs() < 0.02 && (actual.y - curved.y).abs() < 0.02);
        }
    }
}

#[test]
fn runtime_constraint_snapshot_edits_relative_motion() {
    let mut edge = fixture::first_transition();
    edge.scene.relative_targets = &[];
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState| {
        state.set_motion_progress("motion", 0.5);
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        commands.iter().find_map(|command| match command {
            DrawCommand::RoundedRect { bounds, color, .. } if *color == bhoo::Color(23, 130, 107, 255) => Some(*bounds),
            _ => None,
        }).unwrap()
    };
    let mut ui = Ui::default();
    let mut baseline = LayoutState::default();
    baseline.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    baseline.set_motion_auto_transition_enabled("motion", false);
    let absolute = render(&mut ui, &mut baseline);
    let mut reference = edge;
    reference.scene.relative_targets = &[("orbit", "marker")];
    baseline.install_motion_transitions("motion", Box::leak(Box::new([reference])));
    let relative = render(&mut ui, &mut baseline);
    assert!((absolute.x - relative.x).abs() + (absolute.y - relative.y).abs() > 1.0);
    for inserted in [false, true] {
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        if inserted { assert!(state.install_motion_transition_template("motion", None, 0)); }
        let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(!set.set_motion_relative_to("missing", Some("marker")));
        assert!(!set.set_motion_relative_to("orbit", Some("missing")));
        assert!(!set.set_motion_relative_to("orbit", Some("orbit")));
        assert!(set.set_motion_relative_to("orbit", Some("marker")));
        assert!(!set.set_motion_relative_to("marker", Some("orbit")));
        let name = if inserted {
            assert!(state.insert_motion_constraint_set("motion", "runtime", edge.start_state, set));
            assert!(state.set_motion_transition_between("motion", "runtime", edge.end_state));
            "runtime"
        } else {
            assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
            edge.start_state
        };
        let mut ui = Ui::default();
        let actual = render(&mut ui, &mut state);
        assert!((actual.x - relative.x).abs() < 0.02 && (actual.y - relative.y).abs() < 0.02, "inserted {inserted}: {actual:?}, expected {relative:?}");
        let mut set = state.clone_motion_constraint_set("motion", name).unwrap();
        assert!(set.set_motion_relative_to("orbit", None));
        assert!(state.update_motion_constraint_set("motion", name, set));
        let actual = render(&mut ui, &mut state);
        assert!((actual.x - absolute.x).abs() < 0.02 && (actual.y - absolute.y).abs() < 0.02);
        if inserted {
            assert!(state.reset_motion_constraint_set("motion", name));
            let actual = render(&mut ui, &mut state);
            assert!((actual.x - relative.x).abs() < 0.02 && (actual.y - relative.y).abs() < 0.02);
        }
    }
}

#[test]
fn runtime_relative_anchor_drives_rotational_swipe_center() {
    let mut edge = fixture::transition("rotate");
    edge.scene.relative_targets = &[];
    let mut swipe = edge.scene.swipe.unwrap();
    swipe.anchor = Some("orbit");
    swipe.rotation_center = None;
    swipe.region = None;
    swipe.bounds = None;
    swipe.threshold = 0.0;
    edge.scene.swipe = Some(swipe);
    let mut reference = edge;
    reference.scene.relative_targets = &[("orbit", "marker")];
    let mut expected = LayoutState::default();
    expected.install_motion_transitions("motion", Box::leak(Box::new([reference])));
    expected.set_motion_auto_transition_enabled("motion", false);
    let mut actual = LayoutState::default();
    actual.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    actual.set_motion_auto_transition_enabled("motion", false);
    let mut set = actual.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    assert!(set.set_motion_relative_to("orbit", Some("marker")));
    assert!(actual.update_motion_constraint_set("motion", edge.start_state, set));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let run = |state: &mut LayoutState| {
        let mut ui = Ui::default();
        let commands = ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        let marker = commands.iter().find_map(|command| match command {
            DrawCommand::RoundedRect { bounds, color, .. } if *color == bhoo::Color(224, 135, 52, 255) => Some(*bounds),
            _ => None,
        }).unwrap();
        let center = [marker.x + marker.width * 0.5, marker.y + marker.height * 0.5];
        for (time, point, pressed) in [(1.1, [center[0] + 30.0, center[1]], true),
            (1.2, [center[0], center[1] + 30.0], false)] {
            ui.frame(Input { time, pointer: Some(point), pressed, ..Input::default() }, bounds, 0.0,
                |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        }
        state.motion_progress("motion")
    };
    let expected = run(&mut expected);
    let actual = run(&mut actual);
    assert!(expected > 0.01, "reference progress {expected}");
    assert!((actual - expected).abs() < 0.001, "actual {actual}, reference {expected}");
    let mut without_anchor = LayoutState::default();
    without_anchor.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    without_anchor.set_motion_auto_transition_enabled("motion", false);
    let without_anchor = run(&mut without_anchor);
    assert!((without_anchor - expected).abs() > 0.01, "missing anchor should change the swipe: {without_anchor}");
}

#[test]
fn runtime_inserted_edge_combines_source_and_key_position_easing() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionPositionKey, MotionPositionMode, MotionPositionTrack};
    let mut source = fixture::first_transition();
    source.scene.easing = MotionEasing::Linear;
    source.scene.stagger = 0.0;
    source.scene.quantizers = &[];
    source.scene.position_tracks = &[MotionPositionTrack { target: "moving", start_easing: Some(MotionEasing::EaseIn), linear: true, keys: &[] }];
    let mut template = source;
    template.id = "template_representative";
    template.scene.position_tracks = &[MotionPositionTrack { target: "moving", start_easing: None, linear: true,
        keys: &[MotionPositionKey { time: 0.5, mode: MotionPositionMode::Delta, arc: MotionPathArc::Unspecified,
            easing: Some(MotionEasing::EaseOut), x: None, y: None, width: Some(0.75), height: None }] }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([source, template])));
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.install_motion_transition_template("motion", None, 1));
    let mut set = state.clone_motion_constraint_set("motion", source.end_state).unwrap();
    set.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(200.0);
    assert!(state.insert_motion_constraint_set("motion", "runtime", source.end_state, set));
    assert!(state.set_motion_transition_between("motion", source.start_state, "runtime"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (progress, expected) in [(0.25, 131.75), (0.5, 179.0), (0.75, 194.75)] {
        state.set_motion_progress("motion", progress);
        ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        assert!((width - expected).abs() < 0.02, "progress {progress}: width {width}, expected {expected}");
    }
}

#[test]
fn runtime_inserted_edge_uses_source_relative_motion() {
    let source = fixture::first_transition();
    assert!(!source.scene.relative_targets.is_empty());
    let mut template = source;
    template.id = "template_representative";
    template.scene.relative_targets = &[];
    let mut expected = LayoutState::default();
    expected.install_motion_transitions("motion", Box::leak(Box::new([source])));
    expected.set_motion_auto_transition_enabled("motion", false);
    let mut actual = LayoutState::default();
    actual.install_motion_transitions("motion", Box::leak(Box::new([source, template])));
    actual.set_motion_auto_transition_enabled("motion", false);
    assert!(actual.install_motion_transition_template("motion", None, 1));
    let set = actual.clone_motion_constraint_set("motion", source.end_state).unwrap();
    assert!(actual.insert_motion_constraint_set("motion", "runtime", source.end_state, set));
    assert!(actual.set_motion_transition_between("motion", source.start_state, "runtime"));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut expected_ui = Ui::default();
    let mut actual_ui = Ui::default();
    for progress in [0.25, 0.5, 0.75] {
        let render = |ui: &mut Ui, state: &mut LayoutState| {
            state.set_motion_progress("motion", progress);
            let commands = ui.frame(Input::default(), bounds, 0.0,
                |frame| { fixture::LAYOUT.render(frame, bounds, state); });
            commands.iter().find_map(|command| match command {
                DrawCommand::RoundedRect { bounds, color, .. } if *color == bhoo::Color(23, 130, 107, 255) => Some(*bounds),
                _ => None,
            }).unwrap()
        };
        let a = render(&mut expected_ui, &mut expected);
        let b = render(&mut actual_ui, &mut actual);
        assert!((a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01, "progress {progress}: {a:?}, {b:?}");
    }
}

#[test]
fn runtime_inserted_template_uses_actual_custom_endpoint_values() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionEasing};
    let mut edge = fixture::first_transition();
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.custom_tracks = &[MotionCustomTrack { target: "moving", name: "level", linear: true,
        start: Some(MotionCustomValue::Float(2.0)), end: Some(MotionCustomValue::Float(10.0)),
        keys: &[(0.5, MotionCustomValue::Float(8.0))] }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_constraint_set_custom("motion", edge.end_state, &[("moving", "level", MotionCustomValue::Float(50.0))]);
    assert!(state.install_motion_transition_template("motion", None, 0));
    let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    assert!(set.set_custom_value("moving", "level", Some(MotionCustomValue::Float(100.0))));
    assert!(state.insert_motion_constraint_set("motion", "runtime", edge.start_state, set));
    assert!(state.set_motion_transition_between("motion", edge.end_state, "runtime"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (progress, expected) in [(0.0, 50.0), (0.5, 8.0), (1.0, 100.0)] {
        state.set_motion_progress("motion", progress);
        ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(matches!(state.motion_custom_value("motion", "moving", "level"),
            Some(MotionCustomValue::Float(value)) if (value - expected).abs() < 0.01), "progress {progress}");
    }
}

#[test]
fn runtime_inserted_template_uses_actual_start_pivot_target() {
    use bhoo::android_xml::{MotionProperty, MotionPropertyTrack};
    let mut edge = fixture::first_transition();
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.pivot_targets = &[("moving", "orbit")];
    edge.scene.property_tracks = &[MotionPropertyTrack { target: "moving", property: MotionProperty::Rotation,
        linear: true, keys: &[(0.0, 30.0), (1.0, 30.0)] }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_constraint_set_pivot_targets("motion", edge.end_state, &[("moving", "marker")]);
    assert!(state.install_motion_transition_template("motion", None, 0));
    let set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    assert!(state.insert_motion_constraint_set("motion", "runtime", edge.start_state, set));
    assert!(state.set_motion_transition_between("motion", edge.end_state, "runtime"));
    state.set_motion_progress("motion", 0.5);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    let target = commands.iter().find_map(|command| match command {
        DrawCommand::RoundedRect { bounds, color, .. } if *color == bhoo::Color(224, 135, 52, 255) => Some(*bounds),
        _ => None,
    }).unwrap();
    assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { origin, .. }
        if (origin[0] - target.x - target.width * 0.5).abs() < 0.001
            && (origin[1] - target.y - target.height * 0.5).abs() < 0.001)));
}

#[test]
fn runtime_inserted_template_does_not_inherit_path_rotation_from_other_sets() {
    let mut edge = fixture::first_transition();
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.property_tracks = &[];
    edge.scene.cycles = &[];
    edge.scene.time_cycles = &[];
    edge.scene.path_rotations = &[("moving", 90.0, 90.0)];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_constraint_set_path_rotations("motion", edge.start_state, &[]);
    state.install_motion_constraint_set_path_rotations("motion", edge.end_state, &[]);
    assert!(state.install_motion_transition_template("motion", None, 0));
    let set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    assert!(state.insert_motion_constraint_set("motion", "runtime", edge.start_state, set));
    assert!(state.set_motion_transition_between("motion", edge.end_state, "runtime"));
    state.set_motion_progress("motion", 0.5);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    let mut rotations = Vec::new();
    for command in commands {
        match command {
            DrawCommand::PushTransform { rotation_rad, .. } => rotations.push(rotation_rad),
            DrawCommand::PopTransform => { rotations.pop(); },
            DrawCommand::Text { text, .. } if &*text == "Tap me" => {
                assert!(rotations.iter().all(|rotation| rotation.abs() < 0.01), "{rotations:?}");
            }
            _ => {}
        }
    }
}

#[test]
fn runtime_inserted_template_uses_actual_start_visibility_mode() {
    use bhoo::android_xml::Visibility;
    let mut edge = fixture::first_transition();
    edge.scene.visibility_modes = &[("moving", true, false)];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.install_motion_transition_template("motion", None, 0));
    let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    assert!(set.set_visibility("moving", Visibility::Gone));
    assert!(state.insert_motion_constraint_set("motion", "runtime", edge.start_state, set));
    assert!(state.set_motion_transition_between("motion", edge.end_state, "runtime"));
    state.set_motion_progress("motion", 1.0);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!(!ui.semantics().iter().any(|node| &*node.label == "Tap me"));
}

#[test]
fn runtime_constraint_snapshot_edits_visibility_mode() {
    use bhoo::android_xml::Visibility;
    for inserted in [false, true] {
        let mut edge = fixture::first_transition();
        edge.scene.visibility_modes = &[];
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut end = state.clone_motion_constraint_set("motion", edge.end_state).unwrap();
        assert!(end.set_visibility("moving", Visibility::Gone));
        assert!(state.update_motion_constraint_set("motion", edge.end_state, end));
        let mut start = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(!start.set_visibility_mode_ignored("missing", true));
        assert!(start.set_visibility_mode_ignored("moving", true));
        let name = if inserted {
            assert!(state.insert_motion_constraint_set("motion", "runtime", edge.start_state, start));
            assert!(state.set_motion_transition_between("motion", "runtime", edge.end_state));
            "runtime"
        } else {
            assert!(state.update_motion_constraint_set("motion", edge.start_state, start));
            edge.start_state
        };
        state.set_motion_progress("motion", 1.0);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for (ignored, expected_visible) in [(true, true), (false, false)] {
            if !ignored {
                let mut set = state.clone_motion_constraint_set("motion", name).unwrap();
                assert!(set.set_visibility_mode_ignored("moving", false));
                assert!(state.update_motion_constraint_set("motion", name, set));
            }
            ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
            assert_eq!(ui.semantics().iter().any(|node| &*node.label == "Tap me"), expected_visible, "inserted {inserted}, ignored {ignored}");
        }
    }
}

#[test]
fn runtime_inserted_template_interpolates_actual_path_rotation_endpoints() {
    use bhoo::android_xml::MotionProperty;
    let rotation = |start: f32, end: f32| {
        let mut edge = fixture::first_transition();
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.property_tracks = &[];
        edge.scene.cycles = &[];
        edge.scene.time_cycles = &[];
        edge.scene.path_rotations = &[("moving", 90.0, 90.0)];
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.install_motion_constraint_set_path_rotations("motion", edge.start_state, &[]);
        state.install_motion_constraint_set_path_rotations("motion", edge.end_state,
            Box::leak(Box::new([("moving", start)])));
        assert!(state.install_motion_transition_template("motion", None, 0));
        let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(set.set_view_property("moving", MotionProperty::PathRotate, end));
        assert!(state.insert_motion_constraint_set("motion", "runtime", edge.start_state, set));
        assert!(state.set_motion_transition_between("motion", edge.end_state, "runtime"));
        state.set_motion_progress("motion", 0.5);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let mut stack = Vec::new();
        for command in commands {
            match command {
                DrawCommand::PushTransform { rotation_rad, .. } => stack.push(rotation_rad),
                DrawCommand::PopTransform => { stack.pop(); },
                DrawCommand::Text { text, .. } if &*text == "Tap me" => return stack.iter().sum::<f32>(),
                _ => {}
            }
        }
        panic!("button was not rendered");
    };
    let tangent = rotation(0.0, 0.0);
    let actual = rotation(30.0, 60.0);
    assert!((actual - tangent - 45.0_f32.to_radians()).abs() < 0.002, "{tangent}, {actual}");
}

#[test]
fn inserted_constraint_snapshot_can_be_queued_and_retargeted_mid_animation() {
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds
    };
    let setup = || {
        let mut state = LayoutState::default();
        fixture::install_motion_scenes(&mut state);
        state.set_motion_auto_transition_enabled("motion", false);
        let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
        set.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(200.0);
        assert!(state.insert_motion_constraint_set("motion", "runtime", "compact", set));
        state
    };
    let mut state = setup();
    let mut ui = Ui::default();
    assert!(state.schedule_motion_transition_to("motion", "runtime"));
    render(&mut ui, &mut state, 1.0);
    state.play_motion("motion", true);
    render(&mut ui, &mut state, 1.1);
    render(&mut ui, &mut state, 2.0);
    render(&mut ui, &mut state, 2.1);
    render(&mut ui, &mut state, 3.0);
    assert_eq!(state.motion_current_state("motion"), Some("runtime"));

    let mut state = setup();
    let mut ui = Ui::default();
    assert!(state.transition_motion_to_state("motion", "settled"));
    render(&mut ui, &mut state, 4.0);
    let before = render(&mut ui, &mut state, 4.45);
    assert!(state.transition_motion_to_state("motion", "runtime"));
    let after = render(&mut ui, &mut state, 4.46);
    assert!((before.x - after.x).abs() < 0.01 && (before.width - after.width).abs() < 0.01);
    let end = render(&mut ui, &mut state, 5.5);
    assert_eq!(state.motion_current_state("motion"), Some("runtime"));
    assert!((end.width - 200.0).abs() < 0.01);
}

#[test]
fn all_states_view_transition_preserves_responsive_set_geometry() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition("motion", "shrink_all"));
    let mut render = |state: &mut LayoutState, time, width| {
        let bounds = Rect {
            x: 0.0,
            y: 0.0,
            width,
            height: 220.0,
        };
        ui.frame(
            Input {
                time,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, state);
            },
        );
        ui.semantics()
            .iter()
            .find(|node| &*node.label == "Tap me")
            .unwrap()
            .bounds
    };
    assert_eq!(render(&mut state, 1.0, 348.0).width, 116.0);
    assert_eq!(render(&mut state, 2.0, 348.0).width, 76.0);
    assert!(state.select_motion_transition("motion", "return"));
    state.set_motion_progress("motion", 0.0);
    assert_eq!(render(&mut state, 3.0, 348.0).width, 76.0);
    assert!(state.select_motion_transition("motion", "responsive_expand"));
    state.set_motion_progress("motion", 0.0);
    let narrow = render(&mut state, 4.0, 399.0);
    let wide = render(&mut state, 5.0, 450.0);
    assert_eq!((narrow.x, narrow.width), (16.0, 76.0));
    assert_eq!((wide.x, wide.width), (64.0, 76.0));
}

#[test]
fn no_state_view_transition_animates_while_scene_progress_is_held() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.25);
    assert!(state.run_motion_view_transition("motion", "nudge"));
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    for (time, nudged) in [(1.0, false), (1.5, true), (2.0, false)] {
        let commands = ui.frame(
            Input {
                time,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, &mut state);
            },
        );
        assert_eq!(commands.iter().any(|command| matches!(command,
            DrawCommand::PushTransform { translate, .. } if (translate[0] - 20.0).abs() < 0.001 && translate[1] == 0.0)), nudged);
        assert_eq!(state.motion_progress("motion"), 0.25);
    }
}

#[test]
fn touch_events_do_not_reverse_independent_transition_between_scene_states() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.25);
    assert!(state.run_motion_view_transition("motion", "nudge"));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, released, expected) in [(1.0, false, false), (1.25, true, false), (1.5, false, true)] {
        let commands = ui.frame(Input { time, released, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let translated = commands.iter().any(|command| matches!(command,
            DrawCommand::PushTransform { translate, .. } if (translate[0] - 20.0).abs() < 0.001));
        assert_eq!(translated, expected, "time {time}");
    }
}

#[test]
fn independent_custom_cycles_override_scene_property_tracks() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionPathArc,
        MotionProperty, MotionPropertyTrack, MotionViewTransition, MotionWave};
    for time_cycle in [false, true] {
        let mut edge = fixture::first_transition();
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.cycles = &[];
        edge.scene.time_cycles = &[];
        edge.scene.property_tracks = &[MotionPropertyTrack { target: "marker", property: MotionProperty::Alpha,
            linear: true, keys: &[(0.0, 0.3), (1.0, 0.3)] }];
        edge.scene.custom_tracks = &[MotionCustomTrack { target: "marker", name: "alpha", linear: true,
            start: Some(MotionCustomValue::Float(0.2)), end: Some(MotionCustomValue::Float(0.2)), keys: &[] }];
        let cycle = MotionCycleTrack { target: "marker", property: MotionProperty::Custom("Alpha"), wave: MotionWave::Sin,
            linear: true, keys: Box::leak(Box::new([MotionCycleKey { progress: 0.5,
                amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 0.8, phase: 0.0 }])) };
        let tracks: &'static [MotionCycleTrack] = Box::leak(Box::new([cycle]));
        let transition = MotionViewTransition { id: "custom_cycle", target: "marker", targets: &["marker"],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
            all_states: false, disabled: false, position_tracks: &[], cycles: if time_cycle { &[] } else { tracks },
            time_cycles: if time_cycle { tracks } else { &[] }, keys: &[], custom_tracks: &[],
            path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
        state.set_motion_progress("motion", 0.25);
        assert!(state.run_motion_view_transition("motion", "custom_cycle"));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for (time, expected) in [(1.0, 0.8), (1.5, 0.8), (2.1, 0.8)] {
            let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
            assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushLayer { alpha, .. }
                if (*alpha - expected).abs() < 0.001)), "time cycle {time_cycle}, time {time}");
        }
    }
}

#[test]
fn independent_translation_preserves_scene_custom_alpha() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing,
        MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition, MotionWave};
    for mode in 0..3 {
        let mut edge = fixture::first_transition();
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.property_tracks = &[MotionPropertyTrack { target: "marker", property: MotionProperty::Alpha,
            linear: true, keys: &[(0.0, 0.2), (1.0, 0.2)] }];
        edge.scene.custom_tracks = if mode == 0 { &[MotionCustomTrack { target: "marker", name: "alpha", linear: true,
            start: Some(MotionCustomValue::Float(0.6)), end: Some(MotionCustomValue::Float(0.6)), keys: &[] }] } else { &[] };
        let cycle = &[MotionCycleTrack { target: "marker", property: MotionProperty::Custom("alpha"), wave: MotionWave::Sin,
            linear: true, keys: &[MotionCycleKey { progress: 0.5, amplitude: MotionCustomValue::Float(0.0),
                period: 1.0, offset: 0.6, phase: 0.0 }] }];
        edge.scene.cycles = if mode == 1 { cycle } else { &[] };
        edge.scene.time_cycles = if mode == 2 { cycle } else { &[] };
        let transition = MotionViewTransition { id: "translation", target: "marker", targets: &["marker"],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
            all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[],
            keys: &[MotionPropertyTrack { target: "marker", property: MotionProperty::TranslationX,
                linear: true, keys: &[(0.0, 0.0), (1.0, 20.0)] }], custom_tracks: &[],
            path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
        state.set_motion_progress("motion", 0.5);
        assert!(state.run_motion_view_transition("motion", "translation"));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for time in [1.0, 1.5, 2.1] {
            let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
            assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushLayer { alpha, .. }
                if (*alpha - 0.6).abs() < 0.001)), "mode {mode}, time {time}");
        }
    }
}

#[test]
fn independent_progress_cycles_override_other_time_cycle_setters() {
    use bhoo::android_xml::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionPathArc,
        MotionProperty, MotionViewTransition, MotionWave};
    for custom_progress in [false, true] {
        let progress = MotionCycleTrack { target: "marker",
            property: if custom_progress { MotionProperty::Custom("alpha") } else { MotionProperty::Alpha },
            wave: MotionWave::Sin, linear: true, keys: &[MotionCycleKey { progress: 0.5,
                amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 0.8, phase: 0.0 }] };
        let timed = MotionCycleTrack { target: "marker",
            property: if custom_progress { MotionProperty::Alpha } else { MotionProperty::Custom("alpha") },
            wave: MotionWave::Sin, linear: true, keys: &[MotionCycleKey { progress: 0.5,
                amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 0.2, phase: 0.0 }] };
        let transition = MotionViewTransition { id: "competing_cycles", target: "marker", targets: &["marker"],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
            all_states: false, disabled: false, position_tracks: &[], cycles: Box::leak(Box::new([progress])),
            time_cycles: Box::leak(Box::new([timed])), keys: &[], custom_tracks: &[],
            path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let mut state = LayoutState::default();
        fixture::install_motion_scenes(&mut state);
        state.set_motion_auto_transition_enabled("motion", false);
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
        assert!(state.run_motion_view_transition("motion", "competing_cycles"));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let commands = ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushLayer { alpha, .. }
            if (*alpha - 0.8).abs() < 0.001)), "custom progress {custom_progress}");
    }
}

#[test]
fn independent_custom_keys_override_scene_property_track() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionEasing, MotionPathArc,
        MotionProperty, MotionPropertyTrack, MotionViewTransition};
    let mut edge = fixture::first_transition();
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.cycles = &[];
    edge.scene.time_cycles = &[];
    edge.scene.property_tracks = &[MotionPropertyTrack { target: "marker", property: MotionProperty::Alpha,
        linear: true, keys: &[(0.0, 0.3), (1.0, 0.3)] }];
    edge.scene.custom_tracks = &[MotionCustomTrack { target: "marker", name: "alpha", linear: true,
        start: Some(MotionCustomValue::Float(0.2)), end: Some(MotionCustomValue::Float(0.2)), keys: &[] }];
    let transition = MotionViewTransition { id: "custom_keys", target: "marker", targets: &["marker"],
        if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
        easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
        all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[],
        custom_tracks: &[MotionCustomTrack { target: "marker", name: "Alpha", start: None, end: None, linear: true,
            keys: &[(0.0, MotionCustomValue::Float(0.8)), (1.0, MotionCustomValue::Float(0.8))] }],
        path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    state.set_motion_progress("motion", 0.25);
    assert!(state.run_motion_view_transition("motion", "custom_keys"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 0.8), (1.5, 0.8), (2.1, 0.8)] {
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushLayer { alpha, .. }
            if (*alpha - expected).abs() < 0.001)), "time {time}");
    }
}

#[test]
fn release_reverses_active_independent_action_down_transition() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition("motion", "nudge"));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, released, expected) in [(1.0, false, 0.0), (1.5, false, 20.0), (1.6, true, 20.0), (2.2, false, 0.0)] {
        let commands = ui.frame(Input { time, released, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let translated = commands.iter().any(|command| matches!(command,
            DrawCommand::PushTransform { translate, .. } if (translate[0] - 20.0).abs() < 0.001));
        assert_eq!(translated, expected == 20.0, "time {time}");
    }
}

#[test]
fn invisible_view_can_trigger_touch_view_transition() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionViewTouch, MotionViewTransition, Visibility};
    let transition = MotionViewTransition { id: "invisible_hit", target: "marker", targets: &["marker"],
        if_tag_set: None, if_tag_not_set: None, sets_tag: Some("triggered"), clears_tag: None, shared_value: None,
        easing: MotionEasing::Linear, duration: 0.1, up_duration: None, touch: Some(MotionViewTouch::Down),
        independent: true, all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[],
        keys: &[], custom_tracks: &[], path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    state.visibility.insert("marker".into(), Visibility::Invisible);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, pressed) in [(1.0, true), (1.2, false)] {
        ui.frame(Input { time, pointer: Some([60.0, 120.0]), pressed, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert!(state.motion_view_has_tag("motion", "marker", "triggered"));
}

#[test]
fn view_transition_touch_down_requires_a_hit_on_the_target() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "rotate"));
    state.set_motion_progress("motion", 0.0);
    state.view_translation.insert("marker".into(), [40.0, 0.0]);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    for (time, point, pressed, released, expected) in [
        (1.0, [64.0, 120.0], true, false, false),
        (1.5, [180.0, 100.0], false, true, false),
        (2.0, [135.0, 120.0], true, false, false),
        (2.5, [135.0, 120.0], false, false, true),
    ] {
        if time == 2.0 {
            state.view_translation.insert("marker".into(), [70.0, 0.0]);
        }
        let commands = ui.frame(
            Input {
                time,
                pointer: Some(point),
                pressed,
                released,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, &mut state);
            },
        );
        assert_eq!(commands.iter().any(|command| matches!(command,
            DrawCommand::PushTransform { translate, .. } if (translate[0] - 90.0).abs() < 0.001 && translate[1] == 0.0)), expected, "time {time}: {commands:?}");
    }
}

#[test]
fn direct_view_transition_touch_uses_integer_hit_rect() {
    for (x, expected) in [(77.9, true), (78.4, false)] {
        let mut ui = Ui::default();
        let mut state = LayoutState::default();
        fixture::install_motion_scenes(&mut state);
        state.set_motion_auto_transition_enabled("motion", false);
        assert!(state.select_motion_transition("motion", "spring"));
        state.set_motion_progress("motion", 0.0);
        state.view_translation.insert("marker".into(), [0.6, 0.0]);
        state.set_motion_view_transition_enabled("motion", "pattern_resize", false);
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for (time, pressed) in [(1.0, true), (1.5, false)] {
            let commands = ui.frame(Input { time, pointer: Some([x, 120.0]), pressed, ..Input::default() },
                bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
            if !pressed {
                let running = commands.iter().any(|command| matches!(command,
                    DrawCommand::PushTransform { translate, .. } if (translate[0] - 20.6).abs() < 0.01));
                assert_eq!(running, expected, "pointer {x}: {commands:?}");
            }
        }
    }
}

#[test]
fn view_transition_hit_reapplies_runtime_translation_to_an_active_overlay() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "spring"));
    state.set_motion_progress("motion", 0.0);
    assert!(state.run_motion_view_transition("motion", "nudge"));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for time in [1.0, 1.5] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
    }
    state.view_translation.insert("marker".into(), [60.0, 0.0]);
    let commands = ui.frame(
        Input { time: 1.6, pressed: true, pointer: Some([145.0, 120.0]), ..Input::default() },
        bounds,
        0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); },
    );
    assert!(commands.iter().any(|command| matches!(command,
        DrawCommand::PushTransform { translate, .. } if *translate == [60.0, 0.0])));
}

#[test]
fn view_transition_down_up_holds_then_reverses_at_its_own_rate() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.set_motion_view_transition_enabled("motion", "pattern_resize", false));
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    for (time, pressed, released, expected) in [
        (1.0, true, false, 0.0),
        (1.5, false, false, 6.0),
        (2.0, false, false, 24.0),
        (3.0, false, false, 24.0),
        (3.1, false, true, 24.0),
        (3.3, false, false, 6.0),
        (3.6, false, false, 0.0),
    ] {
        if time == 3.0 {
            state.view_translation.insert("orbit".into(), [0.0, -20.0]);
        }
        let commands = ui.frame(
            Input {
                time,
                pointer: Some(if time >= 3.0 { [64.0, 72.0] } else { [64.0, 70.0] }),
                pressed,
                released,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, &mut state);
            },
        );
        let translate = commands
            .iter()
            .filter_map(|command| match command {
                DrawCommand::PushTransform { translate, .. } if translate[0] == 0.0 => {
                    Some(translate[1] + if time >= 3.0 { 20.0 } else { 0.0 })
                }
                _ => None,
            })
            .fold(0.0_f32, f32::max);
        assert!(
            (translate - expected).abs() < 0.001,
            "at {time}: {translate}"
        );
        assert_eq!(
            state.motion_view_has_tag("motion", "orbit", "held"),
            time >= 2.0
        );
        assert_eq!(state.motion_progress("motion"), 0.0);
    }
}

#[test]
fn early_release_reverses_independent_transition_from_last_rendered_pose() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.set_motion_view_transition_enabled("motion", "pattern_resize", false));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, pressed, released, expected) in [(1.0, true, false, 0.0), (1.25, false, false, 1.5),
        (1.5, false, true, 1.5), (1.6, false, false, 0.0)] {
        let commands = ui.frame(Input { time, pointer: Some([64.0, 70.0]), pressed, released, ..Input::default() },
            bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let translation = commands.iter().filter_map(|command| match command {
            DrawCommand::PushTransform { translate, .. } if translate[0] == 0.0 => Some(translate[1]),
            _ => None,
        }).fold(0.0_f32, f32::max);
        assert!((translation - expected).abs() < 0.001, "time {time}: {translation}; {commands:?}");
    }
}

#[test]
fn key_trigger_dispatches_independent_transition_to_nested_receiver() {
    check_key_trigger_dispatches_independent_transition("moving");
}

#[test]
fn key_trigger_dispatches_independent_transition_to_root_receiver() {
    check_key_trigger_dispatches_independent_transition("motion");
}

fn check_key_trigger_dispatches_independent_transition(receiver: &'static str) {
    use bhoo::android_xml::{Kind, MotionEasing, MotionKeyTrigger, MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition, Node};
    let mut edge = fixture::first_transition();
    let wrap = |root: &'static Node| {
        let mut children = root.children.to_vec();
        let slot = children.iter().position(|node| node.id == "moving").unwrap();
        let mut nested = children[slot];
        nested.relative_rules = &[];
        let mut wrapper = children[slot];
        wrapper.id = "receiver_wrapper";
        wrapper.kind = Kind::Frame;
        wrapper.children = Box::leak(vec![nested].into_boxed_slice());
        children[slot] = wrapper;
        Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*root })) as &'static Node
    };
    edge.start = wrap(edge.start);
    edge.scene.end = wrap(edge.scene.end);
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.property_tracks = &[];
    edge.scene.cycles = &[];
    edge.scene.time_cycles = &[];
    edge.scene.key_triggers = Box::leak(Box::new([MotionKeyTrigger { target: "marker", receiver, id: "nested_trigger", threshold: 0.5,
        slack: 0.1, collision: None, post_layout: false, on_cross: "", on_positive: "", on_negative: "",
        view_transitions: [None, Some("nested_nudge"), None], custom: [&[], &[], &[]] }]));
    let transition = MotionViewTransition { id: "nested_nudge", target: "moving", targets: &["moving"],
        if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
        easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
        all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[], custom_tracks: &[],
        keys: &[MotionPropertyTrack { target: "", property: MotionProperty::TranslationX, linear: true, keys: &[(0.0, 0.0), (0.5, 20.0), (1.0, 0.0)] }],
        path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, progress, nudged) in [(1.0, 0.25, false), (1.1, 0.75, false), (1.2, 0.75, false), (1.7, 0.75, true)] {
        state.set_motion_progress("motion", progress);
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { edge.start.render(frame, bounds, &mut state); });
        assert_eq!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
            if (translate[0] - 20.0).abs() < 0.01)), nudged, "time {time}");
    }
    assert!(state.take_motion_trigger_events().iter().any(|event| event.positive && event.trigger.receiver == receiver));
}

#[test]
fn positive_key_trigger_dispatches_view_transition_to_its_receiver() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "spring"));
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    for (time, progress, nudged) in [
        (1.0, 0.25, false),
        (1.1, 0.75, false),
        (1.2, 0.75, false),
        (1.7, 0.75, true),
        (2.3, 0.25, false),
        (2.8, 0.25, false),
    ] {
        state.set_motion_progress("motion", progress);
        let commands = ui.frame(
            Input {
                time,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, &mut state);
            },
        );
        assert_eq!(commands.iter().any(|command| matches!(command,
            DrawCommand::PushTransform { translate, .. } if (translate[0] - 20.0).abs() < 0.001 && translate[1] == 0.0)), nudged);
    }
    let events = state.take_motion_trigger_events();
    assert!(
        events
            .iter()
            .any(|event| event.positive && event.trigger.receiver == "orbit")
    );
    assert!(
        events
            .iter()
            .any(|event| event.negative && event.trigger.receiver == "orbit")
    );
}

#[test]
fn shared_value_view_transition_uses_updated_constraint_tags() {
    let mut state = LayoutState::default();
    state.attach_motion_shared_values(&bhoo::android_xml::MotionSharedValues::default());
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.set_motion_view_target_pattern("motion", "shared_nudge", "active_.*"));
    assert!(state.set_motion_constraint_tag("motion", "moving", Some("active_moving")));
    assert_eq!(state.set_motion_shared_value("demo_signal", 7), 1);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for time in [1.0, 1.5] {
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        if time == 1.5 {
            assert!(commands.iter().any(|command| matches!(command,
                DrawCommand::PushTransform { translate, .. } if (translate[1] - 15.0).abs() < 0.001)));
        }
    }
}

#[test]
fn view_transition_patterns_support_lookaround_and_backreferences() {
    use bhoo::android_xml::Size;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    assert!(state.set_motion_view_target_pattern("motion", "pattern_resize", r"review_(?=item)(item)_\1"));
    assert!(state.set_motion_constraint_tag("motion", "moving", Some("review_item_item")));
    assert!(state.set_motion_constraint_tag("motion", "marker", Some("review_item_other")));
    assert!(state.run_motion_view_transition("motion", "pattern_resize"));
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(matches!(set.child_mut("moving").unwrap().width, Size::Dp(96.0)));
    assert!(matches!(set.child_mut("marker").unwrap().width, Size::Dp(26.0)));
}

#[test]
fn responsive_custom_snapshot_uses_selected_variant_and_animates() {
    use bhoo::android_xml::MotionCustomValue;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_constraint_set_custom("motion", "compact", &[("moving", "pulse", MotionCustomValue::Float(2.0))]);
    state.install_motion_constraint_set_custom("motion", "wide", &[("moving", "pulse", MotionCustomValue::Float(4.0))]);
    state.install_motion_constraint_set_custom("motion", "expanded", &[("moving", "pulse", MotionCustomValue::Float(8.0))]);
    state.install_motion_responsive_tag_sets("motion", "responsive", &["compact", "wide"]);
    assert!(state.select_motion_transition("motion", "responsive_expand"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 450.0, height: 220.0 };
    ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    let mut set = state.clone_motion_constraint_set("motion", "responsive").unwrap();
    assert_eq!(set.custom_value("moving", "pulse"), Some(MotionCustomValue::Float(4.0)));
    assert!(set.set_custom_value("moving", "pulse", Some(MotionCustomValue::Float(10.0))));
    assert!(state.update_motion_constraint_set("motion", "responsive", set));
    ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert_eq!(state.motion_custom_value("motion", "moving", "pulse"), Some(MotionCustomValue::Float(10.0)));
    state.set_motion_progress("motion", 0.5);
    ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!(matches!(state.motion_custom_value("motion", "moving", "pulse"), Some(MotionCustomValue::Float(value)) if value > 8.0 && value < 10.0));
    state.set_motion_progress("motion", 1.0);
    ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert_eq!(state.motion_custom_value("motion", "moving", "pulse"), Some(MotionCustomValue::Float(8.0)));
}

#[test]
fn responsive_constraint_snapshot_captures_selected_visibility_mode() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_constraint_set_visibility_modes("motion", "compact", &[]);
    state.install_motion_constraint_set_visibility_modes("motion", "wide", &["moving"]);
    state.install_motion_responsive_tag_sets("motion", "responsive", &["compact", "wide"]);
    assert!(state.select_motion_transition("motion", "responsive_expand"));
    let mut ui = Ui::default();
    for (width, expected) in [(348.0, false), (450.0, true)] {
        let bounds = Rect { x: 0.0, y: 0.0, width, height: 220.0 };
        ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let snapshot = state.clone_motion_constraint_set("motion", "responsive").unwrap();
        assert_eq!(snapshot.visibility_mode_ignored("moving"), Some(expected), "width {width}");
    }
}

#[test]
fn transition_from_responsive_variant_to_inserted_set_preserves_start_geometry() {
    use bhoo::android_xml::MotionCustomValue;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_constraint_set_custom("motion", "compact", &[("moving", "pulse", MotionCustomValue::Float(2.0))]);
    state.install_motion_constraint_set_custom("motion", "wide", &[("moving", "pulse", MotionCustomValue::Float(4.0))]);
    state.install_motion_responsive_tag_sets("motion", "responsive", &["compact", "wide"]);
    assert!(state.select_motion_transition("motion", "responsive_expand"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 450.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds
    };
    let before = render(&mut ui, &mut state, 1.0);
    assert_eq!(state.clone_motion_constraint_set("motion", "responsive").unwrap().custom_value("moving", "pulse"), Some(MotionCustomValue::Float(4.0)));
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    set.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(200.0);
    assert!(state.insert_motion_constraint_set("motion", "runtime", "compact", set));
    assert!(state.transition_motion_to_state("motion", "runtime"));
    let after = render(&mut ui, &mut state, 1.1);
    assert_eq!(state.motion_custom_value("motion", "moving", "pulse"), Some(MotionCustomValue::Float(4.0)));
    assert!((before.x - after.x).abs() < 0.01 && (before.width - after.width).abs() < 0.01,
        "before {before:?}, after {after:?}");
    let end = render(&mut ui, &mut state, 2.0);
    assert!((end.width - 200.0).abs() < 0.01);
    assert!(state.select_motion_transition("motion", "responsive_expand"));
    state.set_motion_progress("motion", 0.0);
    let narrow = Rect { width: 348.0, ..bounds };
    ui.frame(Input { time: 3.0, ..Input::default() }, narrow, 0.0,
        |frame| { fixture::LAYOUT.render(frame, narrow, &mut state); });
    let before = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
    assert!(state.transition_motion_to_state("motion", "runtime"));
    ui.frame(Input { time: 3.1, ..Input::default() }, narrow, 0.0,
        |frame| { fixture::LAYOUT.render(frame, narrow, &mut state); });
    let after = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
    assert!((before.x - after.x).abs() < 0.01 && (before.width - after.width).abs() < 0.01);
    assert_eq!(state.motion_custom_value("motion", "moving", "pulse"), Some(MotionCustomValue::Float(2.0)));
}

#[test]
fn inserted_state_transitions_to_responsive_variant_with_explicit_dimensions() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    set.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(200.0);
    assert!(state.insert_motion_constraint_set("motion", "runtime", "compact", set));
    assert!(state.set_motion_state("motion", "runtime"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 390.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds
    };
    render(&mut ui, &mut state, 1.0);
    assert!(state.transition_motion_to_state_with_dimensions("motion", "responsive", 450, 220, 1000));
    render(&mut ui, &mut state, 1.1);
    let end = render(&mut ui, &mut state, 2.2);
    assert!((end.x - 64.0).abs() < 0.02, "end {end:?}");
}

#[test]
fn inserted_state_can_retarget_midflight_to_responsive_variant() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    set.child_mut("moving").unwrap().width = bhoo::android_xml::Size::Dp(200.0);
    assert!(state.insert_motion_constraint_set("motion", "runtime", "compact", set));
    assert!(state.set_motion_state("motion", "runtime"));
    assert!(state.transition_motion_to_state_with_duration("motion", "expanded", 1000));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 390.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds
    };
    render(&mut ui, &mut state, 1.0);
    let before = render(&mut ui, &mut state, 1.4);
    assert!(state.transition_motion_to_state_with_dimensions("motion", "responsive", 450, 220, 1000));
    let after = render(&mut ui, &mut state, 1.5);
    assert!((before.x - after.x).abs() < 0.02 && (before.width - after.width).abs() < 0.02);
    let end = render(&mut ui, &mut state, 2.6);
    assert!((end.x - 64.0).abs() < 0.02, "end {end:?}");
}

#[test]
fn inserted_state_unspecified_responsive_destination_uses_base_constraint_set() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(state.insert_motion_constraint_set("motion", "runtime", "compact", set));
    assert!(state.set_motion_state("motion", "runtime"));
    assert!(state.transition_motion_to_state("motion", "responsive"));
    assert_eq!(state.motion_target_progress("motion"), Some(0.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 450.0, height: 220.0 };
    for time in [1.0, 2.0] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    assert_eq!(state.motion_current_state("motion"), Some("compact"));
    let button = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
    assert!((button.bounds.x - 16.0).abs() < 0.01, "{:?}", button.bounds);
}

#[test]
fn inserted_state_dimension_request_uses_concrete_state_template() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.install_motion_transition_template("motion", Some("responsive"), 0));
    let set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(state.insert_motion_constraint_set("motion", "runtime", "compact", set));
    assert!(state.set_motion_state("motion", "runtime"));
    assert!(state.transition_motion_to_state_with_dimensions("motion", "responsive", 450, 220, 0));
    assert_eq!(state.motion_end_state("motion"), Some("wide"));
    assert_eq!(state.motion_transition_duration("motion"), Some(0.5));
}

#[test]
fn inserted_state_explicit_pair_uses_logical_destination_template() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    let expected = state.motion_transition_definition("motion", "expand").unwrap().scene.duration;
    assert!(state.install_motion_transition_template("motion", Some("responsive"), 0));
    let set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(state.insert_motion_constraint_set("motion", "runtime", "compact", set));
    assert!(state.set_motion_transition_between("motion", "runtime", "responsive"));
    assert_eq!(state.motion_end_state("motion"), Some("compact"));
    assert_eq!(state.motion_transition_duration("motion"), Some(expected));
}

#[test]
fn stateful_view_transition_animates_dimension_ratio() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionViewTransition, Node, RelativeRule, Size, RULE_CONSTRAINT_DIMENSION_RATIO};
    let mut edge = fixture::first_transition();
    let mut children = edge.start.children.to_vec();
    let moving = children.iter_mut().find(|child| child.id == "moving").unwrap();
    moving.width = Size::Dp(0.0);
    let mut rules = moving.relative_rules.to_vec();
    rules.push(RelativeRule { kind: RULE_CONSTRAINT_DIMENSION_RATIO, anchor: "W,2:1" });
    moving.relative_rules = Box::leak(rules.into_boxed_slice());
    let root = Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*edge.start }));
    edge.start = root;
    edge.scene.end = root;
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[];
    edge.scene.path_rotations = &[];
    edge.scene.property_tracks = &[];
    edge.scene.pivot_targets = &[];
    let transition = MotionViewTransition {
        id: "ratio", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
        sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
        duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
        position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
        path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None,
    };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(!state.install_motion_view_ratio_delta("motion", "ratio", "1:0"));
    assert!(state.install_motion_view_ratio_delta("motion", "ratio", "W,4:1"));
    assert!(state.run_motion_view_transition("motion", "ratio"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 104.0), (1.5, 156.0), (2.1, 208.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let moving = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
        assert!((moving.bounds.width - expected).abs() < 0.01, "time {time}: {:?}", moving.bounds);
    }
    let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    assert!(!set.set_constraint_ratio("moving", Some("W,0:1")));
    assert!(set.set_constraint_ratio("moving", Some("W,3:1")));
    assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
    ui.frame(Input::default(), bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    let moving = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
    assert!((moving.bounds.width - 156.0).abs() < 0.01);
    let mut all = LayoutState::default();
    all.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    all.install_motion_view_transitions("motion", Box::leak(Box::new([MotionViewTransition { all_states: true, ..transition }])));
    all.set_motion_auto_transition_enabled("motion", false);
    assert!(all.install_motion_view_ratio_delta("motion", "ratio", "W,4:1"));
    assert!(all.run_motion_view_transition("motion", "ratio"));
    assert!(all.set_motion_state("motion", edge.end_state));
    ui.frame(Input::default(), bounds, 0.0, |frame| { root.render(frame, bounds, &mut all); });
    let moving = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
    assert!((moving.bounds.width - 208.0).abs() < 0.01);
}

#[test]
fn runtime_percent_updates_flow_helper_box() {
    use bhoo::android_xml::{MotionEasing, Node, RelativeRule, Size, RULE_FLOW,
        RULE_CONSTRAINT_START_TO_START, RULE_CONSTRAINT_END_TO_END, RULE_CONSTRAINT_TOP_TO_TOP};
    let mut edge = fixture::first_transition();
    let moving = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
    let marker = *edge.start.children.iter().find(|child| child.id == "marker").unwrap();
    let flow = Node { id: "flow", width: Size::Dp(0.0), height: Size::Dp(64.0), margin: [0.0; 4],
        margin_relative: [None; 2], relative_rules: &[
            RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" },
            RelativeRule { kind: RULE_CONSTRAINT_END_TO_END, anchor: "parent" },
            RelativeRule { kind: RULE_CONSTRAINT_TOP_TO_TOP, anchor: "parent" },
            RelativeRule { kind: RULE_FLOW, anchor: "h|none|0,0|moving,marker" },
        ], ..marker };
    let root = Box::leak(Box::new(Node { children: Box::leak(vec![flow, moving, marker].into_boxed_slice()), ..*edge.start }));
    edge.start = root;
    edge.scene.end = root;
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[];
    edge.scene.path_rotations = &[];
    edge.scene.property_tracks = &[];
    edge.scene.pivot_targets = &[];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (percent, expected) in [(0.5, 87.0), (0.75, 43.5)] {
        let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(set.set_constraint_percent("flow", true, Some(percent)));
        assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
        ui.frame(Input::default(), bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let moving = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
        assert!((moving.bounds.x - expected).abs() < 0.01, "percent {percent}: {:?}", moving.bounds);
    }
    for (bias, expected) in [(0.0, 0.0), (1.0, 174.0)] {
        let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(set.set_constraint_percent("flow", true, Some(0.5)));
        assert!(set.set_constraint_bias("flow", true, Some(bias)));
        assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
        ui.frame(Input::default(), bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let moving = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
        assert!((moving.bounds.x - expected).abs() < 0.01, "flow bias {bias}: {:?}", moving.bounds);
    }
}

#[test]
fn runtime_percent_selects_the_other_dimension_for_ratio() {
    use bhoo::android_xml::{MotionEasing, Node, RelativeRule, Size, RULE_CONSTRAINT_DIMENSION_RATIO};
    let mut edge = fixture::first_transition();
    let mut children = edge.start.children.to_vec();
    let moving = children.iter_mut().find(|child| child.id == "moving").unwrap();
    moving.width = Size::Dp(0.0);
    moving.height = Size::Dp(0.0);
    let mut rules = moving.relative_rules.to_vec();
    rules.push(RelativeRule { kind: RULE_CONSTRAINT_DIMENSION_RATIO, anchor: "2:1" });
    moving.relative_rules = Box::leak(rules.into_boxed_slice());
    let root = Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*edge.start }));
    edge.start = root;
    edge.scene.end = root;
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[];
    edge.scene.path_rotations = &[];
    edge.scene.property_tracks = &[];
    edge.scene.pivot_targets = &[];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    assert!(set.set_constraint_percent("moving", true, Some(0.5)));
    assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input::default(), bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    let moving = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
    assert!((moving.bounds.width - 174.0).abs() < 0.01 && (moving.bounds.height - 87.0).abs() < 0.01, "{:?}", moving.bounds);
    let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    assert!(set.set_constraint_ratio("moving", Some("4:1")));
    assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
    ui.frame(Input::default(), bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    let moving = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
    assert!((moving.bounds.width - 174.0).abs() < 0.01 && (moving.bounds.height - 43.5).abs() < 0.01, "{:?}", moving.bounds);
}

#[test]
fn stateful_view_transition_animates_match_constraint_percentage() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionViewTransition, Node, RelativeRule, Size, RULE_CONSTRAINT_WIDTH_PERCENT};
    let mut edge = fixture::first_transition();
    let mut children = edge.start.children.to_vec();
    let moving = children.iter_mut().find(|child| child.id == "moving").unwrap();
    moving.width = Size::Dp(0.0);
    let mut rules = moving.relative_rules.to_vec();
    rules.push(RelativeRule { kind: RULE_CONSTRAINT_WIDTH_PERCENT, anchor: "0.25" });
    moving.relative_rules = Box::leak(rules.into_boxed_slice());
    let root = Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*edge.start }));
    edge.start = root;
    edge.scene.end = root;
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[];
    edge.scene.path_rotations = &[];
    edge.scene.property_tracks = &[];
    edge.scene.pivot_targets = &[];
    let transition = MotionViewTransition {
        id: "percent", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
        sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
        duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
        position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
        path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None,
    };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_percent_delta("motion", "percent", &[(true, 0.75)]);
    assert!(state.run_motion_view_transition("motion", "percent"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 87.0), (1.5, 174.0), (2.1, 261.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let moving = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
        assert!((moving.bounds.width - expected).abs() < 0.01, "time {time}: {:?}", moving.bounds);
    }
    let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    assert!(!set.set_constraint_percent("moving", true, Some(1.5)));
    assert!(set.set_constraint_percent("moving", true, Some(0.5)));
    assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
    ui.frame(Input::default(), bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    let moving = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
    assert!((moving.bounds.width - 174.0).abs() < 0.01);
}

#[test]
fn runtime_constraint_bias_updates_packed_chain() {
    use bhoo::android_xml::{MotionEasing, Node, RelativeRule, RULE_CHAIN_STYLE_H,
        RULE_CONSTRAINT_START_TO_START, RULE_CONSTRAINT_START_TO_END,
        RULE_CONSTRAINT_END_TO_START, RULE_CONSTRAINT_END_TO_END};
    let mut edge = fixture::first_transition();
    let mut moving = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
    let mut marker = *edge.start.children.iter().find(|child| child.id == "marker").unwrap();
    moving.margin = [0.0; 4]; moving.margin_relative = [None; 2];
    marker.margin = [0.0; 4]; marker.margin_relative = [None; 2];
    moving.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" },
        RelativeRule { kind: RULE_CONSTRAINT_END_TO_START, anchor: "marker" },
        RelativeRule { kind: RULE_CHAIN_STYLE_H, anchor: "packed" }];
    marker.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_END, anchor: "moving" },
        RelativeRule { kind: RULE_CONSTRAINT_END_TO_END, anchor: "parent" }];
    let root = Box::leak(Box::new(Node { children: Box::leak(vec![moving, marker].into_boxed_slice()), ..*edge.start }));
    edge.start = root;
    edge.scene.end = root;
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[];
    edge.scene.path_rotations = &[];
    edge.scene.property_tracks = &[];
    edge.scene.pivot_targets = &[];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (bias, expected) in [(0.0, 0.0), (1.0, 206.0)] {
        let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(set.set_constraint_bias("moving", true, Some(bias)));
        assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
        ui.frame(Input::default(), bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let moving = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
        assert!((moving.bounds.x - expected).abs() < 0.01, "bias {bias}: {:?}", moving.bounds);
    }
}

#[test]
fn stateful_view_transition_animates_constraint_bias() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionViewTransition, Node, RelativeRule, RULE_CONSTRAINT_END_TO_END};
    let mut edge = fixture::first_transition();
    let mut children = edge.start.children.to_vec();
    let moving = children.iter_mut().find(|child| child.id == "moving").unwrap();
    let mut rules = moving.relative_rules.to_vec();
    rules.push(RelativeRule { kind: RULE_CONSTRAINT_END_TO_END, anchor: "parent" });
    moving.relative_rules = Box::leak(rules.into_boxed_slice());
    let root = Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*edge.start }));
    edge.start = root;
    edge.scene.end = root;
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[];
    edge.scene.path_rotations = &[];
    edge.scene.property_tracks = &[];
    edge.scene.pivot_targets = &[];
    let transition = MotionViewTransition {
        id: "bias", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
        sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
        duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
        position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
        path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None,
    };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_bias_delta("motion", "bias", &[(true, 1.0)]);
    assert!(state.run_motion_view_transition("motion", "bias"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 124.0), (1.5, 178.0), (2.1, 232.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let moving = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
        assert!((moving.bounds.x - expected).abs() < 0.01, "time {time}: {:?}", moving.bounds);
    }
    let mut rtl = LayoutState::default();
    rtl.rtl = true;
    rtl.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    rtl.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    rtl.set_motion_auto_transition_enabled("motion", false);
    rtl.install_motion_view_bias_delta("motion", "bias", &[(true, 1.0)]);
    assert!(rtl.run_motion_view_transition("motion", "bias"));
    for (time, expected) in [(3.0, 108.0), (3.5, 54.0), (4.1, 0.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut rtl); });
        let moving = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
        assert!((moving.bounds.x - expected).abs() < 0.01, "RTL time {time}: {:?}", moving.bounds);
    }
    let mut all = LayoutState::default();
    all.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    all.install_motion_view_transitions("motion", Box::leak(Box::new([MotionViewTransition { all_states: true, ..transition }])));
    all.set_motion_auto_transition_enabled("motion", false);
    all.install_motion_view_bias_delta("motion", "bias", &[(true, 1.0)]);
    assert!(all.run_motion_view_transition("motion", "bias"));
    assert!(all.set_motion_state("motion", edge.end_state));
    ui.frame(Input::default(), bounds, 0.0, |frame| { root.render(frame, bounds, &mut all); });
    let moving = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
    assert!((moving.bounds.x - 232.0).abs() < 0.01);
    let mut set = all.clone_motion_constraint_set("motion", edge.end_state).unwrap();
    assert!(!set.set_constraint_bias("moving", true, Some(1.5)));
    assert!(set.set_constraint_bias("moving", true, Some(0.0)));
    assert!(all.update_motion_constraint_set("motion", edge.end_state, set));
    ui.frame(Input::default(), bounds, 0.0, |frame| { root.render(frame, bounds, &mut all); });
    let moving = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
    assert!((moving.bounds.x - 16.0).abs() < 0.01);
}

#[test]
fn stateful_view_transition_interpolates_path_rotation_delta() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionProperty, MotionViewTransition};
    let mut edge = fixture::first_transition();
    edge.scene.path_rotations = &[];
    edge.scene.property_tracks = &[];
    let transition = MotionViewTransition {
        id: "turn_path", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
        sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
        duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
        position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
        path_arc: MotionPathArc::None, margins: [None, None, None, None, Some(96.0), None], width: None, height: None, alpha: None, visibility: None,
    };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    clear_fixture_start_easing(&mut state);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    state.install_motion_view_native_delta("motion", "turn_path", &[(MotionProperty::PathRotate, 90.0)]);
    assert!(state.set_motion_state("motion", edge.start_state));
    assert!(state.run_motion_view_transition("motion", "turn_path"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    let commands = ui.frame(Input { time: 1.5, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { rotation_rad, .. }
        if (*rotation_rad - 45.0_f32.to_radians()).abs() < 0.002)));
}

#[test]
fn all_states_view_transition_updates_pivot_targets_and_snapshot_edits() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.install_motion_constraint_set_pivot_targets("motion", "compact", &[("moving", "marker")]);
    state.install_motion_view_pivot_delta("motion", "shrink_all", "orbit");
    assert!(state.set_motion_state("motion", "compact"));
    assert!(state.run_motion_view_transition("motion", "shrink_all"));
    for name in ["compact", "expanded"] {
        assert_eq!(state.clone_motion_constraint_set("motion", name).unwrap().pivot_target("moving"), Some("orbit"));
    }
    let mut set = state.clone_motion_constraint_set("motion", "expanded").unwrap();
    assert!(!set.set_pivot_target("moving", Some("missing")));
    assert!(!set.set_pivot_target("moving", Some("moving")));
    assert!(set.set_pivot_target("moving", None));
    assert!(state.update_motion_constraint_set("motion", "expanded", set));
    assert_eq!(state.clone_motion_constraint_set("motion", "expanded").unwrap().pivot_target("moving"), None);
}

#[test]
fn view_transition_pivot_target_uses_old_then_updated_set() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionProperty, MotionViewTransition};
    let mut edge = fixture::first_transition();
    edge.scene.path_rotations = &[];
    edge.scene.property_tracks = &[];
    let transition = MotionViewTransition {
        id: "turn", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
        sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
        duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
        position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
        path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: None, height: None, alpha: None, visibility: None,
    };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_constraint_set_pivot_targets("motion", "compact", &[("moving", "marker")]);
    state.install_motion_view_pivot_delta("motion", "turn", "orbit");
    state.install_motion_view_native_delta("motion", "turn", &[(MotionProperty::Rotation, 90.0)]);
    assert!(state.set_motion_state("motion", "compact"));
    assert!(state.run_motion_view_transition("motion", "turn"));
    assert_eq!(state.clone_motion_constraint_set("motion", "compact").unwrap().pivot_target("moving"), Some("orbit"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, old) in [(1.0, true), (1.5, true), (2.1, false)] {
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        if time == 1.0 { continue; }
        let color = if old { bhoo::Color(224, 135, 52, 255) } else { bhoo::Color(23, 130, 107, 255) };
        let target = commands.iter().find_map(|command| match command {
            DrawCommand::RoundedRect { bounds, color: actual, .. } if *actual == color => Some(*bounds),
            _ => None,
        }).unwrap();
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { origin, .. }
            if (origin[0] - target.x - target.width * 0.5).abs() < 0.001
                && (origin[1] - target.y - target.height * 0.5).abs() < 0.001)), "time {time}: {commands:?}");
    }
}

#[test]
fn end_state_pivot_target_survives_without_outgoing_edge() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionProperty, MotionViewTransition};
    let edge = fixture::first_transition();
    let transition = MotionViewTransition {
        id: "turn", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
        sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
        duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
        position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
        path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: None, height: None, alpha: None, visibility: None,
    };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    state.install_motion_constraint_set_pivot_targets("motion", edge.end_state, &[("moving", "marker")]);
    state.install_motion_view_native_delta("motion", "turn", &[(MotionProperty::Rotation, 90.0)]);
    assert!(state.set_motion_state("motion", edge.end_state));
    assert!(state.run_motion_view_transition("motion", "turn"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    let commands = ui.frame(Input { time: 1.5, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { origin, .. }
        if (origin[0] - 65.0).abs() < 0.001 && (origin[1] - 120.5).abs() < 0.001)));
}

#[test]
fn stateful_view_transition_keeps_current_pivot_target() {
    use bhoo::android_xml::MotionProperty;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_native_delta("motion", "shrink", &[(MotionProperty::Rotation, 90.0)]);
    assert!(state.set_motion_state("motion", "compact"));
    assert!(state.run_motion_view_transition("motion", "shrink"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    let commands = ui.frame(Input { time: 1.5, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { origin, .. }
        if (origin[0] - 65.0).abs() < 0.001 && (origin[1] - 120.5).abs() < 0.001)));
}

#[test]
fn runtime_pivot_delta_respects_pivot_target() {
    use bhoo::android_xml::{MotionEasing, MotionProperty, MotionPropertyTrack};
    let mut edge = fixture::first_transition();
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.pivot_targets = &[("moving", "marker")];
    edge.scene.path_rotations = &[];
    edge.scene.property_tracks = &[MotionPropertyTrack { target: "moving", property: MotionProperty::Rotation,
        linear: true, keys: &[(0.5, 30.0)] }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    for name in [edge.start_state, edge.end_state] {
        let mut set = state.clone_motion_constraint_set("motion", name).unwrap();
        assert!(set.set_view_property("moving", MotionProperty::PivotX, 10.0));
        assert!(set.set_view_property("moving", MotionProperty::PivotY, 20.0));
        assert!(state.update_motion_constraint_set("motion", name, set));
    }
    state.set_motion_progress("motion", 0.5);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { origin, rotation_rad, .. }
        if (origin[0] - 65.0).abs() < 0.001 && (origin[1] - 120.5).abs() < 0.001
            && (*rotation_rad - 30.0_f32.to_radians()).abs() < 0.001)));
}

#[test]
fn all_states_view_transition_persists_native_transform_on_other_endpoint() {
    use bhoo::android_xml::MotionProperty;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_native_delta("motion", "shrink_all", &[(MotionProperty::TranslationX, 20.0)]);
    assert!(state.set_motion_state("motion", "compact"));
    assert!(state.run_motion_view_transition("motion", "shrink_all"));
    assert!(state.set_motion_state("motion", "expanded"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. } if (translate[0] - 20.0).abs() < 0.001)));
}

#[test]
fn runtime_native_elevation_and_translation_z_control_shadow() {
    use bhoo::android_xml::MotionProperty;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.set_motion_state("motion", "compact"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (z, expected) in [(-6.0, false), (0.0, true)] {
        let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
        assert!(set.set_view_property("marker", MotionProperty::Elevation, 6.0));
        assert!(set.set_view_property("marker", MotionProperty::TranslationZ, z));
        assert!(state.update_motion_constraint_set("motion", "compact", set));
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let shadow = commands.iter().any(|command| matches!(command, DrawCommand::Shadow { bounds, .. }
            if bounds.width == 26.0 && bounds.height == 23.0));
        assert_eq!(shadow, expected, "translation Z {z}");
    }
}

#[test]
fn runtime_native_delta_dimensions_follow_density_and_font_scale() {
    use bhoo::android_xml::{MotionEasing, MotionNativeValue, MotionProperty};
    let mut edge = fixture::first_transition();
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.cycles = &[];
    edge.scene.time_cycles = &[];
    edge.scene.property_tracks = &[];
    let mut state = LayoutState::default();
    state.density = 2.0;
    state.font_scale = 1.5;
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    for (name, value) in [(edge.start_state, MotionNativeValue::Px(20.0)), (edge.end_state, MotionNativeValue::Sp(20.0))] {
        let mut set = state.clone_motion_constraint_set("motion", name).unwrap();
        assert!(set.set_view_property_value("marker", MotionProperty::TranslationX, value));
        assert!(!set.set_view_property_value("marker", MotionProperty::Rotation, MotionNativeValue::Px(10.0)));
        assert!(state.update_motion_constraint_set("motion", name, set));
    }
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 696.0, height: 440.0 };
    for (progress, expected) in [(0.0, 20.0), (0.5, 40.0), (1.0, 60.0)] {
        state.set_motion_progress("motion", progress);
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
            if (translate[0] - expected).abs() < 0.001)), "progress {progress}");
    }
}

#[test]
fn runtime_constraint_set_alpha_interpolates_between_endpoints() {
    use bhoo::android_xml::{MotionEasing, MotionNativeValue, MotionProperty};
    let mut edge = fixture::first_transition();
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.cycles = &[];
    edge.scene.time_cycles = &[];
    edge.scene.property_tracks = &[];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    for (name, value) in [(edge.start_state, 0.2), (edge.end_state, 0.8)] {
        let mut set = state.clone_motion_constraint_set("motion", name).unwrap();
        assert!(set.set_view_property("marker", MotionProperty::Alpha, value));
        assert!(!set.set_view_property("missing", MotionProperty::Alpha, value));
        assert!(!set.set_view_property("marker", MotionProperty::Alpha, f32::NAN));
        assert!(!set.set_view_property_value("marker", MotionProperty::Alpha, MotionNativeValue::Px(1.0)));
        assert!(set.set_view_property_value("marker", MotionProperty::Alpha, MotionNativeValue::Dp(value)));
        assert!(state.update_motion_constraint_set("motion", name, set));
    }
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (progress, expected) in [(0.0, 0.2), (0.5, 0.5), (1.0, 0.8)] {
        state.set_motion_progress("motion", progress);
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushLayer { alpha, .. }
            if (*alpha - expected).abs() < 0.001)), "progress {progress}: {commands:?}");
    }
}

#[test]
fn runtime_constraint_set_visibility_fades_and_hides_at_endpoint() {
    use bhoo::android_xml::{MotionEasing, Visibility};
    let mut edge = fixture::first_transition();
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.cycles = &[];
    edge.scene.time_cycles = &[];
    edge.scene.property_tracks = &[];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut end = state.clone_motion_constraint_set("motion", edge.end_state).unwrap();
    assert!(!end.set_visibility("missing", Visibility::Invisible));
    assert!(end.set_visibility("marker", Visibility::Invisible));
    assert!(state.update_motion_constraint_set("motion", edge.end_state, end));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (progress, visible) in [(0.0, true), (0.5, true), (1.0, false)] {
        state.set_motion_progress("motion", progress);
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert_eq!(commands.iter().any(|command| matches!(command, DrawCommand::RoundedRect { color, .. }
            if *color == bhoo::Color(224, 135, 52, 255))), visible, "progress {progress}");
        if progress == 0.5 {
            assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushLayer { alpha, .. }
                if (*alpha - 0.5).abs() < 0.001)));
        }
    }
}

#[test]
fn runtime_constraint_set_native_properties_interpolate_between_endpoints() {
    use bhoo::android_xml::{MotionEasing, MotionProperty};
    let mut edge = fixture::first_transition();
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.cycles = &[];
    edge.scene.time_cycles = &[];
    edge.scene.property_tracks = &[];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    for (name, value) in [(edge.start_state, 20.0), (edge.end_state, 40.0)] {
        let mut set = state.clone_motion_constraint_set("motion", name).unwrap();
        assert!(set.set_view_property("marker", MotionProperty::TranslationX, value));
        assert!(!set.set_view_property("missing", MotionProperty::TranslationX, value));
        assert!(!set.set_view_property("marker", MotionProperty::TranslationX, f32::NAN));
        assert!(state.update_motion_constraint_set("motion", name, set));
    }
    state.set_motion_progress("motion", 0.5);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. } if (translate[0] - 30.0).abs() < 0.001)));
}

#[cfg(feature = "gles")]
#[test]
fn motion_rotation_y_emits_interpolated_projective_transform() {
    use bhoo::android_xml::{MotionEasing, MotionProperty};
    let mut edge = fixture::first_transition();
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.cycles = &[];
    edge.scene.time_cycles = &[];
    edge.scene.property_tracks = &[];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    for (name, value) in [(edge.start_state, 0.0), (edge.end_state, 60.0)] {
        let mut set = state.clone_motion_constraint_set("motion", name).unwrap();
        assert!(set.set_view_property("marker", MotionProperty::RotationY, value));
        assert!(state.update_motion_constraint_set("motion", name, set));
    }
    state.set_motion_progress("motion", 0.5);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let commands = Ui::default().frame(Input::default(), bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!(commands.iter().any(|command| matches!(command,
        DrawCommand::PushProjective { matrix } if (matrix[2][0] - 0.5 / 576.0).abs() < 0.00001)), "{commands:?}");
    assert!(state.set_view_camera_distance("marker", 2560.0));
    let commands = Ui::default().frame(Input::default(), bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!(commands.iter().any(|command| matches!(command,
        DrawCommand::PushProjective { matrix } if (matrix[2][0] - 0.5 / 1152.0).abs() < 0.00001)), "{commands:?}");
}

#[cfg(feature = "gles")]
#[test]
fn motion_authored_3d_endpoint_transforms_interpolate() {
    use bhoo::android_xml::{MotionEasing, RelativeRule, RULE_VIEW_TRANSFORM};
    let mut edge = fixture::first_transition();
    let with_rotation = |root: &bhoo::android_xml::Node, encoded: &'static str| {
        let mut root = root.clone();
        let mut children = root.children.to_vec();
        let marker = children.iter_mut().find(|child| child.id == "marker").unwrap();
        let mut rules = marker.relative_rules.to_vec();
        rules.retain(|rule| rule.kind != RULE_VIEW_TRANSFORM);
        rules.push(RelativeRule { kind: RULE_VIEW_TRANSFORM, anchor: encoded });
        marker.relative_rules = Box::leak(rules.into_boxed_slice());
        root.children = Box::leak(children.into_boxed_slice());
        Box::leak(Box::new(root)) as &'static bhoo::android_xml::Node
    };
    edge.start = with_rotation(edge.start, "0,0,1,1,0,center,center,0,0");
    edge.scene.end = with_rotation(edge.scene.end, "0,0,1,1,0,center,center,0,60");
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.cycles = &[];
    edge.scene.time_cycles = &[];
    edge.scene.property_tracks = &[];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_progress("motion", 0.5);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let commands = Ui::default().frame(Input::default(), bounds, 0.0,
        |frame| { edge.start.render(frame, bounds, &mut state); });
    assert!(commands.iter().any(|command| matches!(command,
        DrawCommand::PushProjective { matrix } if (matrix[2][0] - 0.5 / 576.0).abs() < 0.00001)), "{commands:?}");
}

#[cfg(feature = "gles")]
#[test]
fn motion_custom_camera_distance_animates_projection() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionEasing, MotionProperty};
    let mut edge=fixture::first_transition();
    edge.scene.easing=MotionEasing::Linear;edge.scene.stagger=0.0;
    edge.scene.quantizers=&[];edge.scene.cycles=&[];edge.scene.time_cycles=&[];edge.scene.property_tracks=&[];
    edge.scene.custom_tracks=&[MotionCustomTrack { target:"marker",name:"cameraDistance",linear:true,keys:&[],
        start:Some(MotionCustomValue::Float(1280.0)),end:Some(MotionCustomValue::Float(2560.0)) }];
    let mut state=LayoutState::default();
    state.install_motion_transitions("motion",Box::leak(Box::new([edge])));
    for name in [edge.start_state,edge.end_state] {
        let mut set=state.clone_motion_constraint_set("motion",name).unwrap();
        assert!(set.set_view_property("marker",MotionProperty::RotationY,60.0));
        assert!(state.update_motion_constraint_set("motion",name,set));
    }
    state.set_motion_progress("motion",0.5);
    let bounds=Rect{x:0.0,y:0.0,width:348.0,height:220.0};
    let commands=Ui::default().frame(Input::default(),bounds,0.0,
        |frame| { fixture::LAYOUT.render(frame,bounds,&mut state); });
    assert!((state.view_camera_distance("marker")-1920.0).abs()<0.01);
    assert!(commands.iter().any(|command| matches!(command,DrawCommand::PushProjective {matrix}
        if (matrix[2][0]-60.0_f32.to_radians().sin()/864.0).abs()<0.00001)),"{commands:?}");
}

#[cfg(feature = "gles")]
#[test]
fn motion_3d_rotation_cycles_drive_projective_matrix() {
    use bhoo::android_xml::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionProperty, MotionWave};
    for custom_method in [false,true] {
    let mut edge=fixture::first_transition();edge.scene.easing=MotionEasing::Linear;
    edge.scene.stagger=0.0;edge.scene.quantizers=&[];edge.scene.property_tracks=&[];
    edge.scene.cycles=&[MotionCycleTrack {target:"marker",property:MotionProperty::RotationY,wave:MotionWave::Sin,linear:true,
        keys:&[MotionCycleKey {progress:0.5,amplitude:MotionCustomValue::Float(0.0),period:1.0,offset:60.0,phase:0.0}]}];
    edge.scene.time_cycles=Box::leak(Box::new([MotionCycleTrack {target:"marker",property:if custom_method {MotionProperty::Custom("setRotationX")} else {MotionProperty::RotationX},wave:MotionWave::Sin,linear:true,
        keys:&[MotionCycleKey {progress:0.5,amplitude:MotionCustomValue::Float(0.0),period:1.0,offset:30.0,phase:0.0}]}]));
    let mut state=LayoutState::default();state.install_motion_transitions("motion",Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion",false);state.set_motion_progress("motion",0.5);
    let bounds=Rect{x:0.0,y:0.0,width:348.0,height:220.0};
    let commands=Ui::default().frame(Input{time:1.0,..Input::default()},bounds,0.0,
        |frame| {fixture::LAYOUT.render(frame,bounds,&mut state);});
    let expected_x=30.0_f32.to_radians().cos()*60.0_f32.to_radians().sin()/576.0;
    let expected_y=-30.0_f32.to_radians().sin()/576.0;
    assert!(commands.iter().any(|c| matches!(c,DrawCommand::PushProjective {matrix}
        if (matrix[2][0]-expected_x).abs()<0.00001 && (matrix[2][1]-expected_y).abs()<0.00001)),"{commands:?}");
    }
}

#[test]
fn stateful_view_transition_animates_and_persists_native_transforms() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionProperty, MotionViewTransition};
    let transition = MotionViewTransition {
        id: "transform", target: "marker", targets: &["marker"], if_tag_set: None, if_tag_not_set: None,
        sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
        duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
        position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
        path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: None, height: None, alpha: None, visibility: None,
    };
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    state.install_motion_view_native_delta("motion", "transform", &[(MotionProperty::Rotation, 90.0),
        (MotionProperty::ScaleX, 2.0), (MotionProperty::TranslationX, 20.0),
        (MotionProperty::PivotX, 20.0), (MotionProperty::PivotY, 10.0)]);
    assert!(state.set_motion_state("motion", "compact"));
    assert!(state.run_motion_view_transition("motion", "transform"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, angle, scale_x, translation) in [(1.0, 0.0_f32, 1.0_f32, 0.0_f32), (1.5, 45.0, 1.5, 10.0), (2.1, 90.0, 2.0, 20.0)] {
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        if time == 1.0 { continue; } // Identity transforms need no draw command.
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { rotation_rad, scale, translate, origin, .. }
            if (*rotation_rad - angle.to_radians()).abs() < 0.001 && (scale[0] - scale_x).abs() < 0.001 && (translate[0] - translation).abs() < 0.001
                && (origin[0] - (52.0 + translation)).abs() < 0.001 && (origin[1] - (109.0 + translation * 0.5)).abs() < 0.001)), "time {time}: {commands:?}");
    }
}

#[cfg(feature = "gles")]
#[test]
fn stateful_view_transition_interpolates_3d_rotation() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionProperty, MotionViewTransition};
    for all_states in [false,true] {
        let transition=MotionViewTransition {id:"tilt",target:"marker",targets:&["marker"],
            if_tag_set:None,if_tag_not_set:None,sets_tag:None,clears_tag:None,shared_value:None,
            easing:MotionEasing::Linear,duration:1.0,up_duration:None,touch:None,independent:false,
            all_states,disabled:false,position_tracks:&[],cycles:&[],time_cycles:&[],keys:&[],custom_tracks:&[],
            path_arc:MotionPathArc::Unspecified,margins:[None;6],width:None,height:None,alpha:None,visibility:None};
        let mut state=LayoutState::default();fixture::install_motion_scenes(&mut state);
        state.set_motion_auto_transition_enabled("motion",false);
        state.install_motion_view_transitions("motion",Box::leak(Box::new([transition])));
        state.install_motion_view_native_delta("motion","tilt",&[(MotionProperty::RotationX,60.0),(MotionProperty::RotationY,60.0)]);
        assert!(state.set_motion_state("motion","compact"));assert!(state.run_motion_view_transition("motion","tilt"));
        let bounds=Rect{x:0.0,y:0.0,width:348.0,height:220.0};let mut ui=Ui::default();
        for (time,angle) in [(1.0,0.0_f32),(1.5,30.0),(2.1,60.0)] {
            let commands=ui.frame(Input{time,..Input::default()},bounds,0.0,
                |frame| {fixture::LAYOUT.render(frame,bounds,&mut state);});
            if angle>0.0 {
                let sin=angle.to_radians().sin();let cos=angle.to_radians().cos();
                assert!(commands.iter().any(|c| matches!(c,DrawCommand::PushProjective {matrix}
                    if (matrix[2][0]-sin*cos/576.0).abs()<0.00001 && (matrix[2][1]+sin/576.0).abs()<0.00001)),"time {time}: {commands:?}");
            }
        }
        if all_states {
            assert!(state.set_motion_state("motion","expanded"));
            let commands=ui.frame(Input{time:3.0,..Input::default()},bounds,0.0,
                |frame| {fixture::LAYOUT.render(frame,bounds,&mut state);});
            assert!(commands.iter().any(|c| matches!(c,DrawCommand::PushProjective {matrix}
                if (matrix[2][1]+60.0_f32.to_radians().sin()/576.0).abs()<0.00001)),"{commands:?}");
        }
    }
}

#[test]
fn all_states_view_transition_updates_custom_snapshots() {
    use bhoo::android_xml::MotionCustomValue;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.install_motion_constraint_set_custom("motion", "compact", &[("moving", "pulse", MotionCustomValue::Float(2.0))]);
    state.install_motion_constraint_set_custom("motion", "expanded", &[("moving", "pulse", MotionCustomValue::Float(4.0))]);
    state.install_motion_view_custom_delta("motion", "shrink_all", &[("pulse", MotionCustomValue::Float(10.0))]);
    assert!(state.set_motion_state("motion", "compact"));
    assert!(state.run_motion_view_transition("motion", "shrink_all"));
    for name in ["compact", "expanded"] {
        assert_eq!(state.clone_motion_constraint_set("motion", name).unwrap().custom_value("moving", "pulse"), Some(MotionCustomValue::Float(10.0)));
    }
    assert!(state.set_motion_state("motion", "expanded"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert_eq!(state.motion_custom_value("motion", "moving", "pulse"), Some(MotionCustomValue::Float(10.0)));
}

#[test]
fn stateful_view_transition_animates_and_persists_custom_delta() {
    use bhoo::android_xml::MotionCustomValue;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_constraint_set_custom("motion", "compact", &[("moving", "pulse", MotionCustomValue::Float(2.0))]);
    state.install_motion_view_custom_delta("motion", "shrink", &[("pulse", MotionCustomValue::Float(10.0))]);
    assert!(state.set_motion_state("motion", "compact"));
    assert!(state.run_motion_view_transition("motion", "shrink"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 2.0), (1.5, 2.5), (2.1, 10.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
        assert_eq!(state.motion_custom_value("motion", "moving", "pulse"), Some(MotionCustomValue::Float(expected)));
    }
    assert_eq!(state.clone_motion_constraint_set("motion", "compact").unwrap().custom_value("moving", "pulse"), Some(MotionCustomValue::Float(10.0)));
}

#[test]
fn animated_constraint_set_interpolates_and_renders_custom_color() {
    use bhoo::android_xml::MotionCustomValue;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_constraint_set_custom("motion", "compact", &[("marker", "backgroundColor", MotionCustomValue::Color([0, 0, 0, 255]))]);
    assert!(state.set_motion_state("motion", "compact"));
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(set.set_custom_value("marker", "backgroundColor", Some(MotionCustomValue::Color([255, 255, 255, 255]))));
    assert!(state.animate_motion_constraint_set("motion", "compact", set, 1.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, color) in [(1.0, 0), (1.5, 186), (2.1, 255)] {
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert_eq!(state.motion_custom_value("motion", "marker", "backgroundColor"), Some(MotionCustomValue::Color([color, color, color, 255])));
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::RoundedRect { color: actual, .. } if *actual == bhoo::Color(color, color, color, 255))), "time {time}");
    }
}

#[test]
fn animated_constraint_set_interpolates_custom_values() {
    use bhoo::android_xml::MotionCustomValue;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.set_motion_state("motion", "compact"));
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(set.set_custom_value("orbit", "intensity", Some(MotionCustomValue::Float(10.0))));
    assert!(state.animate_motion_constraint_set("motion", "compact", set, 1.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 2.0), (1.5, 6.0), (2.1, 10.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
        assert_eq!(state.motion_custom_value("motion", "orbit", "intensity"), Some(MotionCustomValue::Float(expected)));
    }
}

#[test]
fn runtime_constraint_set_custom_values_follow_endpoints_and_reset() {
    use bhoo::android_xml::MotionCustomValue;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert_eq!(set.custom_value("orbit", "intensity"), Some(MotionCustomValue::Float(2.0)));
    assert!(!set.set_custom_value("missing", "intensity", Some(MotionCustomValue::Float(10.0))));
    assert!(set.set_custom_value("orbit", "intensity", Some(MotionCustomValue::Float(10.0))));
    assert!(state.update_motion_constraint_set("motion", "compact", set));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (progress, expected) in [(0.0, 10.0), (0.5, 8.0), (1.0, 6.0)] {
        state.set_motion_progress("motion", progress);
        ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert_eq!(state.motion_custom_value("motion", "orbit", "intensity"), Some(MotionCustomValue::Float(expected)));
    }
    assert!(state.reset_motion_constraint_set("motion", "compact"));
    assert_eq!(state.clone_motion_constraint_set("motion", "compact").unwrap().custom_value("orbit", "intensity"), Some(MotionCustomValue::Float(2.0)));
}

#[test]
fn view_transition_patterns_use_java_ascii_character_classes() {
    use bhoo::android_xml::Size;
    for (pattern, matching, nonmatching) in [
        (r"\w+", "item_1", "élan"),
        (r"[\w]+", "item_1", "élan"),
        (r"\d+", "123", "١٢٣"),
        (r"[\W]+", "é", "a"),
        (r"\s+", " \t", "\u{a0}"),
        (r"(?i)k", "K", "K"),
        (r"(?i:k)", "K", "K"),
        (r"(?i)(?=k)k", "K", "K"),
        (r"(?i)(k)\1", "KK", "KK"),
    ] {
        let mut state = LayoutState::default();
        fixture::install_motion_scenes(&mut state);
        assert!(state.set_motion_view_target_pattern("motion", "pattern_resize", pattern), "{pattern}");
        assert!(state.set_motion_constraint_tag("motion", "moving", Some(matching)));
        assert!(state.set_motion_constraint_tag("motion", "marker", Some(nonmatching)));
        assert!(state.run_motion_view_transition("motion", "pattern_resize"), "{pattern}");
        let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
        assert!(matches!(set.child_mut("moving").unwrap().width, Size::Dp(96.0)), "{pattern}");
        assert!(matches!(set.child_mut("marker").unwrap().width, Size::Dp(26.0)), "{pattern}");
    }
}

#[test]
fn stateful_view_transition_updates_constraint_tag_snapshot() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_constraint_set_tags("motion", "compact", &[("moving", "old")]);
    state.install_motion_view_constraint_tag_delta("motion", "shrink", "new");
    assert!(state.set_motion_state("motion", "compact"));
    assert!(state.run_motion_view_transition("motion", "shrink"));
    assert_eq!(state.clone_motion_constraint_set("motion", "compact").unwrap().constraint_tag("moving"), Some("new"));
    assert_eq!(state.clone_motion_constraint_set("motion", "expanded").unwrap().constraint_tag("moving"), None);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for time in [1.0, 2.1] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
    }
    assert!(state.set_motion_state("motion", "compact"));
    assert!(state.set_motion_view_target_pattern("motion", "pattern_resize", "new"));
    assert!(state.run_motion_view_transition("motion", "pattern_resize"));
}

#[test]
fn all_states_view_transition_updates_constraint_tag_snapshots() {
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.install_motion_constraint_set_tags("motion", "compact", &[("moving", "old")]);
    state.install_motion_constraint_set_tags("motion", "expanded", &[("moving", "old")]);
    state.install_motion_view_constraint_tag_delta("motion", "shrink_all", "new");
    assert!(state.set_motion_state("motion", "compact"));
    assert!(state.run_motion_view_transition("motion", "shrink_all"));
    assert_eq!(state.clone_motion_constraint_set("motion", "compact").unwrap().constraint_tag("moving"), Some("new"));
    assert_eq!(state.clone_motion_constraint_set("motion", "expanded").unwrap().constraint_tag("moving"), Some("new"));
}

#[test]
fn animated_set_replacement_keeps_live_tags_until_set_is_applied() {
    use bhoo::android_xml::Size;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_constraint_set_tags("motion", "compact", &[("moving", "selected"), ("marker", "other")]);
    assert!(state.set_motion_state("motion", "compact"));
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(set.set_constraint_tag("moving", Some("other")));
    assert!(set.set_constraint_tag("marker", Some("selected")));
    assert!(state.animate_motion_constraint_set("motion", "compact", set, 1.0));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for time in [1.0, 2.1] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| {
            fixture::LAYOUT.render(frame, bounds, &mut state);
        });
    }
    assert!(state.set_motion_view_target_pattern("motion", "pattern_resize", "selected"));
    assert!(state.run_motion_view_transition("motion", "pattern_resize"));
    let mut result = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(matches!(result.child_mut("moving").unwrap().width, Size::Dp(96.0)));
    assert!(matches!(result.child_mut("marker").unwrap().width, Size::Dp(26.0)));
}

#[test]
fn runtime_constraint_set_tags_follow_replacement_and_reset() {
    use bhoo::android_xml::Size;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.install_motion_constraint_set_tags("motion", "compact", &[("moving", "old"), ("marker", "other")]);
    assert!(state.set_motion_state("motion", "compact"));
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert_eq!(set.constraint_tag("moving"), Some("old"));
    assert!(!set.set_constraint_tag("missing", Some("selected")));
    assert!(set.set_constraint_tag("moving", Some("other")));
    assert!(set.set_constraint_tag("marker", Some("selected")));
    assert!(state.update_motion_constraint_set("motion", "compact", set));
    let mut copy = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert_eq!(copy.constraint_tag("marker"), Some("selected"));
    assert!(copy.set_constraint_tag("marker", None));
    assert_eq!(copy.constraint_tag("marker"), None);
    assert_eq!(state.clone_motion_constraint_set("motion", "compact").unwrap().constraint_tag("marker"), Some("selected"));
    assert!(state.set_motion_view_target_pattern("motion", "pattern_resize", "selected"));
    assert!(state.run_motion_view_transition("motion", "pattern_resize"));
    let mut result = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(matches!(result.child_mut("marker").unwrap().width, Size::Dp(96.0)));
    assert!(state.reset_motion_constraint_set("motion", "compact"));
    assert_eq!(state.clone_motion_constraint_set("motion", "compact").unwrap().constraint_tag("marker"), Some("other"));
}

#[test]
fn responsive_state_applies_variant_constraint_tags() {
    use bhoo::android_xml::Size;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_constraint_set_tags("motion", "compact", &[("moving", "selected"), ("marker", "other")]);
    state.install_motion_constraint_set_tags("motion", "wide", &[("moving", "other"), ("marker", "selected")]);
    state.install_motion_responsive_tag_sets("motion", "responsive", &["compact", "wide"]);
    assert!(state.set_motion_view_target_pattern("motion", "pattern_resize", "selected"));
    assert!(state.set_motion_state("motion", "responsive"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 450.0, height: 220.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| {
        fixture::LAYOUT.render(frame, bounds, &mut state);
    });
    assert!(state.run_motion_view_transition("motion", "pattern_resize"));
    let mut set = state.clone_motion_constraint_set("motion", "responsive").unwrap();
    assert!(matches!(set.child_mut("marker").unwrap().width, Size::Dp(96.0)));
    assert!(!matches!(set.child_mut("moving").unwrap().width, Size::Dp(96.0)));
}

#[test]
fn explicit_motion_state_applies_registered_constraint_tags() {
    use bhoo::android_xml::Size;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.install_motion_constraint_set_tags("motion", "compact", &[("moving", "selected"), ("marker", "other")]);
    state.install_motion_constraint_set_tags("motion", "expanded", &[("moving", "other"), ("marker", "selected")]);
    assert!(state.set_motion_view_target_pattern("motion", "pattern_resize", "selected"));
    assert!(state.set_motion_state("motion", "expanded"));
    assert!(state.run_motion_view_transition("motion", "pattern_resize"));
    let mut set = state.clone_motion_constraint_set("motion", "expanded").unwrap();
    assert!(matches!(set.child_mut("marker").unwrap().width, Size::Dp(96.0)));
    assert!(!matches!(set.child_mut("moving").unwrap().width, Size::Dp(96.0)));
    fixture::install_motion_scenes(&mut state);
    state.install_motion_constraint_set_tags("motion", "compact", &[("moving", "selected"), ("marker", "other")]);
    assert!(state.set_motion_view_target_pattern("motion", "pattern_resize", "selected"));
    assert!(state.set_motion_state("motion", "compact"));
    assert!(state.run_motion_view_transition("motion", "pattern_resize"));
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(matches!(set.child_mut("moving").unwrap().width, Size::Dp(96.0)));
    assert!(matches!(set.child_mut("marker").unwrap().width, Size::Dp(26.0)));
}

#[test]
fn view_transition_patterns_support_java_quoted_literals() {
    use bhoo::android_xml::Size;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    assert!(state.set_motion_view_target_pattern("motion", "pattern_resize", r"review_\Qitem.+\E[\Q-]\E]"));
    assert!(state.set_motion_constraint_tag("motion", "moving", Some("review_item.+]")));
    assert!(state.set_motion_constraint_tag("motion", "marker", Some("review_itemxx-")));
    assert!(state.run_motion_view_transition("motion", "pattern_resize"));
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(matches!(set.child_mut("moving").unwrap().width, Size::Dp(96.0)));
    assert!(matches!(set.child_mut("marker").unwrap().width, Size::Dp(26.0)));
    fixture::install_motion_scenes(&mut state);
    assert!(state.set_motion_view_target_pattern("motion", "pattern_resize", r"\Qreview_end.+"));
    assert!(state.set_motion_constraint_tag("motion", "marker", Some("review_end.+")));
    assert!(state.run_motion_view_transition("motion", "pattern_resize"));
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(matches!(set.child_mut("marker").unwrap().width, Size::Dp(96.0)));
}

#[test]
fn view_transition_patterns_use_java_ascii_case_with_disabled_flags() {
    use bhoo::android_xml::Size;
    for pattern in [r"(?im-s)k", r"(?i-s:k)"] {
        let mut state = LayoutState::default();
        fixture::install_motion_scenes(&mut state);
        assert!(state.set_motion_view_target_pattern("motion", "pattern_resize", pattern));
        assert!(state.set_motion_constraint_tag("motion", "moving", Some("K")));
        assert!(state.set_motion_constraint_tag("motion", "marker", Some("K")));
        assert!(state.run_motion_view_transition("motion", "pattern_resize"));
        let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
        assert!(matches!(set.child_mut("moving").unwrap().width, Size::Dp(96.0)));
        assert!(matches!(set.child_mut("marker").unwrap().width, Size::Dp(26.0)));
    }
}

#[test]
fn view_transition_patterns_support_java_named_backreferences() {
    use bhoo::android_xml::Size;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    assert!(state.set_motion_view_target_pattern("motion", "pattern_resize", r"review_(?<part>item)_\k<part>"));
    assert!(state.set_motion_constraint_tag("motion", "moving", Some("review_item_item")));
    assert!(state.set_motion_constraint_tag("motion", "marker", Some("review_item_other")));
    assert!(state.run_motion_view_transition("motion", "pattern_resize"));
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(matches!(set.child_mut("moving").unwrap().width, Size::Dp(96.0)));
    assert!(matches!(set.child_mut("marker").unwrap().width, Size::Dp(26.0)));
}

#[test]
fn view_transition_patterns_follow_runtime_constraint_tags() {
    use bhoo::android_xml::Size;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    let scene = String::from("motion");
    let transition = String::from("pattern_resize");
    let child = String::from("moving");
    assert!(state.set_motion_view_target_pattern(&scene, &transition, "review_.*"));
    assert!(!state.set_motion_view_target_pattern("motion", "pattern_resize", "("));
    assert!(!state.set_motion_constraint_tag("motion", "missing", Some("review_missing")));
    assert!(state.set_motion_constraint_tag(&scene, &child, Some("review_moving")));
    assert!(state.set_motion_constraint_tag("motion", "caption", Some("other")));
    assert!(state.set_motion_constraint_tag("motion", "marker", None));
    assert!(state.run_motion_view_transition("motion", "pattern_resize"));
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(matches!(set.child_mut("moving").unwrap().width, Size::Dp(96.0)));
    assert!(matches!(set.child_mut("caption").unwrap().width, Size::Dp(144.0)));
    assert!(matches!(set.child_mut("marker").unwrap().width, Size::Dp(26.0)));
    fixture::install_motion_scenes(&mut state);
    assert!(state.run_motion_view_transition("motion", "pattern_resize"));
    let mut reset = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(matches!(reset.child_mut("moving").unwrap().width, Size::Dp(116.0)));
    assert!(matches!(reset.child_mut("caption").unwrap().width, Size::Dp(96.0)));
    assert!(matches!(reset.child_mut("marker").unwrap().width, Size::Dp(96.0)));
}

#[test]
fn view_transition_touch_uses_updated_constraint_tags() {
    use bhoo::android_xml::Size;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.set_motion_view_target_pattern("motion", "pattern_resize", "review_.*"));
    assert!(state.set_motion_constraint_tag("motion", "moving", Some("review_moving")));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 1.0, pointer: Some([32.0, 36.0]), pressed: true, ..Input::default() }, bounds, 0.0, |frame| {
        fixture::LAYOUT.render(frame, bounds, &mut state);
    });
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(matches!(set.child_mut("moving").unwrap().width, Size::Dp(96.0)));
    assert!(matches!(set.child_mut("marker").unwrap().width, Size::Dp(26.0)));
}

#[test]
fn view_transition_pattern_updates_all_matching_children() {
    use bhoo::android_xml::Size;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    assert!(state.run_motion_view_transition("motion", "pattern_resize"));
    let mut set = state
        .clone_motion_constraint_set("motion", "compact")
        .unwrap();
    for target in ["caption", "marker"] {
        assert!(matches!(
            set.child_mut(target).unwrap().width,
            Size::Dp(96.0)
        ));
    }
    assert!(matches!(
        set.child_mut("moving").unwrap().width,
        Size::Dp(116.0)
    ));
}

#[test]
fn view_transition_explicit_children_override_the_xml_target_pattern() {
    use bhoo::android_xml::Size;
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    let moving = String::from("moving");
    assert!(!state.run_motion_view_transition_on_children("motion", "pattern_resize", &["missing"]));
    assert!(state.run_motion_view_transition_on_children(
        "motion", "pattern_resize", &[moving.as_str(), "marker", "marker"],
    ));
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    assert!(matches!(set.child_mut("moving").unwrap().width, Size::Dp(96.0)));
    assert!(matches!(set.child_mut("marker").unwrap().width, Size::Dp(96.0)));
    assert!(matches!(set.child_mut("caption").unwrap().width, Size::Dp(144.0)));
}

#[test]
fn view_transition_touch_dispatches_to_overlapping_pattern_targets() {
    use bhoo::android_xml::{Size, Visibility};
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.visibility.insert("caption".into(), Visibility::Visible);
    state.view_translation.insert("marker".into(), [-36.0, -45.0]);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, pressed) in [(1.0, false), (1.1, true)] {
        ui.frame(
            Input { time, pressed, pointer: Some([24.0, 75.0]), ..Input::default() },
            bounds,
            0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); },
        );
    }
    let mut set = state.clone_motion_constraint_set("motion", "compact").unwrap();
    for target in ["caption", "marker"] {
        assert!(matches!(set.child_mut(target).unwrap().width, Size::Dp(96.0)));
    }
}

#[test]
fn shared_value_registry_removes_key_and_all_listeners_without_clearing_values() {
    use bhoo::android_xml::MotionSharedValues;
    use std::sync::{Arc, Mutex};
    let registry = MotionSharedValues::default();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let recorded = seen.clone();
    let listener = registry.add_listener("first", move |key, value, previous| recorded.lock().unwrap().push((key, value, previous)));
    registry.add_listener_for_key("second", &listener);
    assert!(registry.set("first", 1));
    assert!(registry.set("second", 2));
    registry.remove_listener("first", &listener);
    assert!(registry.set("first", 3));
    assert!(registry.set("second", 4));
    assert_eq!(*seen.lock().unwrap(), vec![("first", 1, -1), ("second", 2, -1), ("second", 4, 2)]);
    registry.remove_listener_from_all(&listener);
    assert!(registry.set("second", 5));
    assert_eq!(seen.lock().unwrap().len(), 3);
    registry.add_listener_for_key("first", &listener);
    registry.clear_listeners();
    assert_eq!(registry.get_value("first"), 3);
    assert!(registry.set("first", 6));
    assert_eq!(seen.lock().unwrap().len(), 3);
}

#[test]
fn clearing_shared_value_listeners_keeps_pending_layout_events() {
    use bhoo::android_xml::MotionSharedValues;
    let registry = MotionSharedValues::default();
    let mut state = LayoutState::default();
    state.attach_motion_shared_values(&registry);
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(registry.set("demo_signal", 7));
    registry.clear_listeners();
    assert_eq!(state.synchronize_motion_shared_values(), 1);
    assert!(registry.set("demo_signal", 8));
    assert_eq!(state.synchronize_motion_shared_values(), 0);
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(registry.set("demo_signal", 7));
    assert_eq!(state.synchronize_motion_shared_values(), 1);
}

#[test]
fn shared_value_registry_supports_weak_scoped_callbacks() {
    use bhoo::android_xml::MotionSharedValues;
    use std::sync::{Arc, Mutex};
    let registry = MotionSharedValues::default();
    let nested = registry.clone();
    let events = Arc::new(Mutex::new(Vec::new()));
    let recorded = events.clone();
    let listener = registry.add_listener("signal", move |key, value, previous| {
        assert_eq!(key, "signal");
        recorded.lock().unwrap().push((value, previous));
        nested.set("secondary", value);
    });
    assert_eq!(registry.get_value("signal"), -1);
    assert!(!registry.set("signal", -1));
    assert!(registry.set("other", 1));
    assert!(registry.set("signal", 7));
    assert!(!registry.set("signal", 7));
    assert!(registry.set("signal", 8));
    assert_eq!(*events.lock().unwrap(), vec![(7, -1), (8, 7)]);
    assert_eq!(registry.get_value("secondary"), 8);
    drop(listener);
    assert!(registry.set("signal", 9));
    assert_eq!(events.lock().unwrap().len(), 2);
}

#[test]
fn shared_value_registry_wakes_the_host_without_holding_registry_lock() {
    use bhoo::android_xml::MotionSharedValues;
    use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};
    let registry = MotionSharedValues::default();
    let other = registry.clone();
    let wakes = Arc::new(AtomicUsize::new(0));
    let observed = wakes.clone();
    let mut state = LayoutState::default();
    state.attach_motion_shared_values_with_wake(&registry, move || {
        observed.fetch_add(1, Ordering::SeqCst);
        other.set("wake_secondary", 1);
    });
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(registry.set("unrelated_signal", 3));
    assert_eq!(wakes.load(Ordering::SeqCst), 0);
    assert!(registry.set("demo_signal", 7));
    assert_eq!(wakes.load(Ordering::SeqCst), 1);
    assert_eq!(state.synchronize_motion_shared_values(), 1);
    assert!(!registry.set("demo_signal", 7));
    assert_eq!(wakes.load(Ordering::SeqCst), 1);
    state.install_motion_view_transitions("motion", &[]);
    assert!(registry.set("demo_signal", 8));
    assert_eq!(wakes.load(Ordering::SeqCst), 1);
    fixture::install_motion_scenes(&mut state);
    assert!(registry.set("demo_signal", 7));
    assert_eq!(wakes.load(Ordering::SeqCst), 2);
    drop(state);
    assert!(registry.set("demo_signal", 8));
    assert_eq!(wakes.load(Ordering::SeqCst), 2);
}

#[test]
fn layout_states_use_process_shared_values_by_default() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionViewTransition};
    let transition = MotionViewTransition {
        id: "process_signal", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
        sets_tag: None, clears_tag: None, shared_value: Some(("bhoo_process_shared_unique_test", 1, true)),
        easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
        all_states: false, disabled: false, position_tracks: &[], time_cycles: &[], cycles: &[],
        custom_tracks: &[], keys: &[], path_arc: MotionPathArc::Unspecified, margins: [None; 6],
        width: None, height: None, alpha: None, visibility: None,
    };
    let edges = Box::leak(Box::new([fixture::first_transition()]));
    let views = Box::leak(Box::new([transition]));
    let mut first = LayoutState::default();
    let mut second = LayoutState::default();
    for state in [&mut first, &mut second] {
        state.install_motion_transitions("motion", edges);
        state.install_motion_view_transitions("motion", views);
        state.set_motion_auto_transition_enabled("motion", false);
    }
    assert_eq!(first.set_motion_shared_value("bhoo_process_shared_unique_test", 1), 1);
    assert_eq!(second.motion_shared_value("bhoo_process_shared_unique_test"), Some(1));
    assert_eq!(second.synchronize_motion_shared_values(), 1);
}

#[test]
fn shared_values_global_registry_is_shared_between_handles() {
    use bhoo::android_xml::MotionSharedValues;
    let first = MotionSharedValues::global();
    let second = MotionSharedValues::global();
    assert!(first.set("global_registry_unique_test_key", 42));
    assert_eq!(second.get("global_registry_unique_test_key"), Some(42));
}

#[test]
fn shared_value_registry_dispatches_ordered_events_to_independent_layout_states() {
    use bhoo::android_xml::MotionSharedValues;
    let registry = MotionSharedValues::default();
    let mut first = LayoutState::default();
    let mut second = LayoutState::default();
    first.attach_motion_shared_values(&registry);
    second.attach_motion_shared_values(&registry);
    fixture::install_motion_scenes(&mut first);
    fixture::install_motion_scenes(&mut second);
    first.set_motion_auto_transition_enabled("motion", false);
    second.set_motion_auto_transition_enabled("motion", false);
    assert_eq!(first.set_motion_shared_value("demo_signal", 7), 1);
    assert_eq!(second.motion_shared_value("demo_signal"), Some(7));
    assert_eq!(second.synchronize_motion_shared_values(), 1);
    assert_eq!(second.set_motion_shared_value("demo_signal", 7), 0);
    assert!(registry.set("demo_signal", 8));
    assert!(registry.set("demo_signal", 7));
    assert_eq!(first.synchronize_motion_shared_values(), 2);
    assert_eq!(second.synchronize_motion_shared_values(), 2);
    assert!(registry.set("demo_signal", 8));
    let mut cloned = first.clone();
    assert_eq!(first.synchronize_motion_shared_values(), 1);
    assert_eq!(second.synchronize_motion_shared_values(), 1);
    assert_eq!(cloned.synchronize_motion_shared_values(), 1);
    assert_eq!(cloned.synchronize_motion_shared_values(), 0);
}

#[test]
fn shared_value_registry_dispatches_on_render_without_replaying_old_values() {
    use bhoo::android_xml::MotionSharedValues;
    let registry = MotionSharedValues::default();
    assert!(registry.set("demo_signal", 7));
    let mut state = LayoutState::default();
    state.attach_motion_shared_values(&registry);
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert_eq!(state.motion_shared_value("demo_signal"), Some(7));
    assert_eq!(state.synchronize_motion_shared_values(), 0);
    assert!(registry.set("demo_signal", 8));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0,
        |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    assert!(state.motion_view_has_tag("motion", "orbit", "signal_unset"));
    assert_eq!(state.synchronize_motion_shared_values(), 0);
}

#[test]
fn attaching_shared_values_after_scene_install_subscribes_existing_listeners() {
    use bhoo::android_xml::MotionSharedValues;
    let registry = MotionSharedValues::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.attach_motion_shared_values(&registry);
    assert!(registry.set("demo_signal", 7));
    assert_eq!(state.synchronize_motion_shared_values(), 1);
}

#[test]
fn shared_values_respect_unset_and_new_listener_initial_value() {
    let mut state = LayoutState::default();
    state.attach_motion_shared_values(&bhoo::android_xml::MotionSharedValues::default());
    assert_eq!(state.set_motion_shared_value("demo_signal", -1), 0);
    assert_eq!(state.motion_shared_value("demo_signal"), None);
    assert_eq!(state.set_motion_shared_value("demo_signal", 8), 0);
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    // The global value changed, but a newly installed AndroidX listener starts at UNSET (-1).
    assert_eq!(state.set_motion_shared_value("demo_signal", -1), 0);
    assert_eq!(state.motion_shared_value("demo_signal"), Some(-1));
    assert_eq!(state.set_motion_shared_value("demo_signal", 8), 1);
    fixture::install_motion_scenes(&mut state);
    // Reinstallation creates new listeners with the same UNSET initial value.
    assert_eq!(state.set_motion_shared_value("demo_signal", -1), 0);
    assert_eq!(state.set_motion_shared_value("demo_signal", 7), 1);
}

#[test]
fn shared_values_dispatch_on_changed_equal_and_unequal_values() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    state.attach_motion_shared_values(&bhoo::android_xml::MotionSharedValues::default());
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert_eq!(state.motion_shared_value("demo_signal"), None);
    assert_eq!(state.set_motion_shared_value("demo_signal", 7), 1);
    assert_eq!(state.set_motion_shared_value("demo_signal", 7), 0);
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    let mut render = |state: &mut LayoutState, time| {
        ui.frame(
            Input {
                time,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, state);
            },
        )
    };
    render(&mut state, 1.0);
    let commands = render(&mut state, 1.5);
    assert!(commands.iter().any(|command| matches!(command,
        DrawCommand::PushTransform { translate, .. } if (translate[1] - 15.0).abs() < 0.001)));
    assert!(!state.motion_view_has_tag("motion", "orbit", "signal_unset"));
    assert_eq!(state.set_motion_shared_value("demo_signal", 8), 1);
    assert_eq!(state.motion_shared_value("demo_signal"), Some(8));
    render(&mut state, 2.0);
    assert!(state.motion_view_has_tag("motion", "orbit", "signal_unset"));
}

#[test]
fn view_transition_enablement_applies_to_programmatic_and_shared_dispatch() {
    let mut state = LayoutState::default();
    state.attach_motion_shared_values(&bhoo::android_xml::MotionSharedValues::default());
    fixture::install_motion_scenes(&mut state);
    assert_eq!(
        state.motion_view_transition_enabled("motion", "shared_nudge"),
        Some(true)
    );
    assert!(state.set_motion_view_transition_enabled("motion", "shared_nudge", false));
    assert!(!state.run_motion_view_transition("motion", "shared_nudge"));
    assert_eq!(state.set_motion_shared_value("demo_signal", 7), 0);
    assert!(state.set_motion_view_transition_enabled("motion", "shared_nudge", true));
    assert!(state.run_motion_view_transition("motion", "shared_nudge"));
    assert!(!state.set_motion_view_transition_enabled("motion", "missing", true));
    assert!(state.set_motion_view_transition_enabled("motion", "shared_nudge", false));
    fixture::install_motion_scenes(&mut state);
    assert_eq!(
        state.motion_view_transition_enabled("motion", "shared_nudge"),
        Some(true)
    );
}

#[test]
fn stateful_view_transition_moves_margins_along_its_arc() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    clear_fixture_start_easing(&mut state);
    assert!(state.run_motion_view_transition("motion", "arc_move"));
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    let mut render = |time| {
        let commands = ui.frame(
            Input {
                time,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, &mut state);
            },
        );
        assert_eq!(commands.iter().any(|command| matches!(command,
            DrawCommand::PushTransform { translate, .. } if (translate[0] - 12.0).abs() < 0.001 && translate[1] == 0.0)), time == 1.5);
        ui.semantics()
            .iter()
            .find(|node| &*node.label == "Tap me")
            .unwrap()
            .bounds
    };
    let start = render(1.0);
    let mid = render(1.5);
    let end = render(2.0);
    assert_eq!((start.x, start.y), (16.0, 12.0));
    assert_eq!((end.x, end.y), (96.0, 92.0));
    assert!(mid.x < 45.0 && mid.y > 60.0, "{mid:?}");
}

#[test]
fn stateful_view_transition_follows_a_position_key_and_returns() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    clear_fixture_start_easing(&mut state);
    assert!(state.run_motion_view_transition("motion", "waypoint"));
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    for (time, x, y) in [(1.0, 16.0, 12.0), (1.5, 116.0, 84.0), (2.0, 16.0, 12.0)] {
        ui.frame(
            Input {
                time,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, &mut state);
            },
        );
        let button = ui
            .semantics()
            .iter()
            .find(|node| &*node.label == "Tap me")
            .unwrap();
        assert_eq!((button.bounds.x, button.bounds.y), (x, y));
    }
}

#[test]
fn active_independent_collision_observes_earlier_completed_controller() {
    let mut state = LayoutState::default();
    view_trigger_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition("motion", "end_order_mover"));
    assert!(state.run_motion_view_transition("motion", "long_order_observer"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, positive) in [(1.0, false), (2.0, true)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, &mut state); });
        let events: Vec<_> = state.take_motion_trigger_events().into_iter().filter(|e| e.trigger.id == "long_order_collision").collect();
        assert_eq!(events.iter().any(|e| e.positive), positive, "time {time}: {events:?}");
    }
}

#[test]
fn completed_independent_collision_observes_earlier_controller_terminal_pose() {
    let mut state = LayoutState::default();
    view_trigger_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition("motion", "end_order_mover"));
    assert!(state.run_motion_view_transition("motion", "end_order_observer"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, positive) in [(1.0, false), (2.0, true)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, &mut state); });
        let events: Vec<_> = state.take_motion_trigger_events().into_iter().filter(|e| e.trigger.id == "end_order_collision").collect();
        assert_eq!(events.iter().any(|e| e.positive), positive, "time {time}: {events:?}");
    }
}

#[test]
fn completed_independent_collision_observes_later_controller_previous_frame() {
    let mut state = LayoutState::default();
    view_trigger_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition("motion", "end_order_observer"));
    assert!(state.run_motion_view_transition("motion", "end_order_mover"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, state); });
        state.take_motion_trigger_events().into_iter().filter(|e| e.trigger.id == "end_order_collision").collect::<Vec<_>>()
    };
    assert!(render(&mut ui, &mut state, 1.0).iter().any(|e| e.negative));
    assert!(render(&mut ui, &mut state, 1.5).iter().all(|e| !e.positive));
    let completed = render(&mut ui, &mut state, 2.0);
    assert!(completed.iter().any(|e| e.positive), "{completed:?}");
}

#[test]
fn independent_collision_and_threshold_events_follow_key_order() {
    let mut state = LayoutState::default();
    view_trigger_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition("motion", "order_observer"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, &mut state); });
    state.take_motion_trigger_events();
    ui.frame(Input { time: 1.7, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, &mut state); });
    let actual: Vec<_> = state.take_motion_trigger_events().into_iter().filter(|e| e.positive && e.trigger.id.starts_with("order_")).map(|e| e.trigger.id).collect();
    assert_eq!(actual, ["order_collision", "order_threshold"]);
}

#[test]
fn independent_collisions_observe_later_controller_previous_frame() {
    for observer_first in [true, false] {
        let mut state = LayoutState::default();
        view_trigger_fixture::install_motion_scenes(&mut state);
        state.set_motion_auto_transition_enabled("motion", false);
        let order = if observer_first { ["order_observer", "order_mover"] } else { ["order_mover", "order_observer"] };
        for transition in order { assert!(state.run_motion_view_transition("motion", transition)); }
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let render = |ui: &mut Ui, state: &mut LayoutState, time| {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, state); });
            state.take_motion_trigger_events().into_iter().filter(|e| e.trigger.id == "order_collision").collect::<Vec<_>>()
        };
        assert!(render(&mut ui, &mut state, 1.0).iter().any(|e| e.negative));
        let middle = render(&mut ui, &mut state, 1.5);
        assert_eq!(middle.iter().any(|e| e.positive), !observer_first, "observer_first {observer_first}: {middle:?}");
        let next = render(&mut ui, &mut state, 1.51);
        assert_eq!(next.iter().any(|e| e.positive), observer_first, "observer_first {observer_first}: {next:?}");
    }
}

#[test]
fn independent_transition_captures_previous_finished_transform() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition};
    for keep_translation in [false, true] { for first_finishes in [false, true] {
    let mut edge = fixture::first_transition(); edge.scene.time_cycles = &[]; edge.scene.cycles = &[];
    let first = MotionViewTransition { id: "first", target: "marker", targets: &["marker"],
        if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
        easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
        all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[], custom_tracks: &[],
        keys: &[MotionPropertyTrack { target: "", property: MotionProperty::TranslationY, linear: true, keys: &[(1.0, -80.0)] }],
        path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
    let second_keys = if keep_translation {
        &[MotionPropertyTrack { target: "", property: MotionProperty::Alpha, linear: true, keys: &[(1.0, 0.5)] }][..]
    } else { &[MotionPropertyTrack { target: "", property: MotionProperty::TranslationY, linear: true, keys: &[(1.0, 0.0)] }][..] };
    let second = MotionViewTransition { id: "second", keys: second_keys, ..first };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([first, second])));
    assert!(state.run_motion_view_transition("motion", "first"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let first_time = if first_finishes { 2.0 } else { 1.5 };
    let captured = if first_finishes { -80.0 } else { -40.0 };
    for (time, expected) in [(1.0, 0.0), (first_time, captured), (3.0, captured), (3.5, if keep_translation { captured } else { captured / 2.0 }), (4.0, if keep_translation { captured } else { 0.0 })] {
        if time == 3.0 { assert!(state.run_motion_view_transition("motion", "second")); }
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
        if expected != 0.0 {
            assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. } if (translate[1] - expected).abs() < 0.01)), "time {time}");
        }
    }
    } }
}

#[test]
fn chained_nested_and_root_translation_retains_pixels_across_density_change() {
    use bhoo::android_xml::{Kind, MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition, Node};
    for root_target in [false, true] { for property in [MotionProperty::TranslationX, MotionProperty::TranslationY] {
        let mut edge = fixture::first_transition(); edge.scene.time_cycles = &[]; edge.scene.cycles = &[];
        if !root_target {
            let wrap = |root: &'static Node| {
                let mut children = root.children.to_vec();
                let slot = children.iter().position(|node| node.id == "moving").unwrap();
                let mut nested = children[slot]; nested.relative_rules = &[];
                let mut wrapper = children[slot]; wrapper.id = "wrapper"; wrapper.kind = Kind::Frame;
                wrapper.children = Box::leak(vec![nested].into_boxed_slice()); children[slot] = wrapper;
                Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*root })) as &'static Node
            };
            edge.start = wrap(edge.start); edge.scene.end = wrap(edge.scene.end);
        }
        let target = if root_target { "motion" } else { "moving" };
        let first = MotionViewTransition { id: "density_first", target, targets: &[],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
            all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[], custom_tracks: &[],
            keys: Box::leak(Box::new([MotionPropertyTrack { target: "", property, linear: true, keys: &[(1.0, -80.0)] }])),
            path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let second = MotionViewTransition { id: "density_second", keys: &[MotionPropertyTrack {
            target: "", property: MotionProperty::Alpha, linear: true, keys: &[(1.0, 0.5)] }], ..first };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.install_motion_view_transitions("motion", Box::leak(Box::new([first, second])));
        assert!(state.run_motion_view_transition_on_children("motion", "density_first", &[target]));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for time in [1.0, 2.0, 3.0] {
            if time == 3.0 { assert!(state.run_motion_view_transition_on_children("motion", "density_second", &[target])); }
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { edge.start.render(f, bounds, &mut state); });
        }
        state.density = 2.0;
        let commands = ui.frame(Input { time: 3.5, ..Input::default() }, bounds, 0.0, |f| { edge.start.render(f, bounds, &mut state); });
        let axis = usize::from(property == MotionProperty::TranslationY);
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
            if (translate[axis] + 80.0).abs() < 0.01)), "root {root_target}, axis {axis}: {commands:?}");
    } }
}

#[test]
fn finished_nested_and_root_independent_views_keep_pose_until_seek() {
    use bhoo::android_xml::{Kind, MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition, Node};
    for root_target in [false, true] { for first_finishes in [false, true] { for keep_translation in [false, true] {
        let mut edge = fixture::first_transition();
        edge.scene.time_cycles = &[]; edge.scene.cycles = &[];
        if !root_target {
            let wrap = |root: &'static Node| {
                let mut children = root.children.to_vec();
                let slot = children.iter().position(|node| node.id == "moving").unwrap();
                let mut nested = children[slot]; nested.relative_rules = &[];
                let mut wrapper = children[slot]; wrapper.id = "wrapper"; wrapper.kind = Kind::Frame;
                wrapper.children = Box::leak(vec![nested].into_boxed_slice()); children[slot] = wrapper;
                Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*root })) as &'static Node
            };
            edge.start = wrap(edge.start); edge.scene.end = wrap(edge.scene.end);
        }
        let target = if root_target { "motion" } else { "moving" };
        let transition = MotionViewTransition { id: "retain_nested", target, targets: &[],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
            all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[], custom_tracks: &[],
            keys: &[MotionPropertyTrack { target: "", property: MotionProperty::TranslationY, linear: true, keys: &[(1.0, -80.0)] }],
            path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        let second_keys = if keep_translation {
            &[MotionPropertyTrack { target: "", property: MotionProperty::Alpha, linear: true, keys: &[(1.0, 0.5)] }][..]
        } else { &[MotionPropertyTrack { target: "", property: MotionProperty::TranslationY, linear: true, keys: &[(1.0, 0.0)] }][..] };
        let second = MotionViewTransition { id: "continue_nested", keys: second_keys, ..transition };
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition, second])));
        assert!(state.run_motion_view_transition_on_children("motion", "retain_nested", &[target]));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let captured = if first_finishes { -80.0 } else { -40.0 };
        let first_time = if first_finishes { 2.0 } else { 1.5 };
        let mut samples = vec![(1.0, 0.0), (first_time, captured)];
        if first_finishes { samples.push((2.2, captured)); }
        samples.extend([(3.0, captured), (3.5, if keep_translation { captured } else { captured / 2.0 }), (4.0, if keep_translation { captured } else { 0.0 }), (4.2, 0.0)]);
        for (time, expected) in samples {
            if time == 3.0 { assert!(state.run_motion_view_transition_on_children("motion", "continue_nested", &[target])); }
            if time == 4.2 { state.set_motion_progress("motion", 0.0); }
            let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { edge.start.render(f, bounds, &mut state); });
            if expected != 0.0 {
                assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. } if (translate[1] - expected).abs() < 0.01)), "root {root_target}, time {time}");
            }
        }
    } } }
}

#[test]
fn finished_independent_view_keeps_pose_until_scene_seek() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition};
    let mut edge = fixture::first_transition();
    edge.scene.time_cycles = &[];
    edge.scene.cycles = &[];
    let transition = MotionViewTransition { id: "retain", target: "marker", targets: &["marker"],
        if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
        easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None, independent: true,
        all_states: false, disabled: false, position_tracks: &[], cycles: &[], time_cycles: &[], custom_tracks: &[],
        keys: &[MotionPropertyTrack { target: "", property: MotionProperty::TranslationY, linear: true, keys: &[(1.0, -80.0)] }],
        path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    assert!(state.run_motion_view_transition("motion", "retain"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, retained) in [(1.0, false), (2.0, true), (2.2, true), (2.4, false)] {
        if time == 2.4 { state.set_motion_progress("motion", 0.0); }
        let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
        let translated = commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. } if (translate[1] + 80.0).abs() < 0.01));
        assert_eq!(translated, retained, "time {time}");
    }
}

#[test]
fn independent_threshold_events_follow_start_order() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionViewTransition};
    for targets in [["moving", "marker"], ["marker", "moving"]] {
        let mut state = LayoutState::default();
        fixture::install_motion_scenes(&mut state);
        state.set_motion_auto_transition_enabled("motion", false);
        let base = MotionViewTransition { if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None,
            shared_value: None, id: "first", targets: &[], target: targets[0], easing: MotionEasing::Linear,
            duration: 1.0, up_duration: None, touch: None, independent: true, position_tracks: &[], time_cycles: &[],
            cycles: &[], custom_tracks: &[], keys: &[], all_states: false, disabled: false,
            path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let second = MotionViewTransition { id: "second", target: targets[1], ..base };
        state.install_motion_view_transitions("motion", Box::leak(Box::new([base, second])));
        let mut trigger = *fixture::first_transition().scene.key_triggers.iter().find(|t| t.id == "caption_midpoint").unwrap();
        trigger.id = "ordered"; trigger.receiver = ""; trigger.threshold = 0.505; trigger.collision = None; trigger.view_transitions = [None; 3];
        let triggers = Box::leak(Box::new([trigger]));
        assert!(state.install_motion_view_key_triggers("motion", "first", triggers));
        assert!(state.install_motion_view_key_triggers("motion", "second", triggers));
        assert!(state.run_motion_view_transition_on_children("motion", "first", &[targets[0]]));
        assert!(state.run_motion_view_transition_on_children("motion", "second", &[targets[1]]));
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let mut ui = Ui::default();
        for time in [1.0, 1.8] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { fixture::LAYOUT.render(f, bounds, &mut state); });
        }
        let actual: Vec<_> = state.take_motion_trigger_events().into_iter().filter(|e| e.trigger.id == "ordered" && e.positive).map(|e| e.trigger.target).collect();
        assert_eq!(actual, targets);
    }
}

#[test]
fn independent_final_collision_uses_terminal_transform() {
    for (transition, trigger) in [("final_collision", "final_collision_trigger"), ("final_custom", "final_custom_trigger")] {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    view_trigger_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition("motion", transition));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, positive) in [(1.0, false), (2.0, true)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, &mut state); });
        let events: Vec<_> = state.take_motion_trigger_events().into_iter().filter(|e| e.trigger.id == trigger).collect();
        assert_eq!(events.iter().any(|e| e.positive), positive, "time {time}: {events:?}");
    }
    let mut reduced_state = LayoutState::default();
    view_trigger_fixture::install_motion_scenes(&mut reduced_state);
    reduced_state.set_motion_auto_transition_enabled("motion", false);
    assert!(reduced_state.run_motion_view_transition("motion", transition));
    let mut reduced_ui = Ui::default();
    reduced_ui.motion_preference = MotionPreference::Reduced;
    reduced_ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, &mut reduced_state); });
    assert!(reduced_state.take_motion_trigger_events().iter().any(|e| e.trigger.id == trigger && e.positive));
    }
}

#[test]
fn stateful_view_transition_without_delta_accepts_nested_and_root_targets() {
    for (transition, target, tag) in [("nested_stateful", "nested_target", "nested_stateful_done"),
        ("root_stateful", "motion", "root_stateful_done")] {
        let mut state = LayoutState::default();
        nested_collision_fixture::install_motion_scenes(&mut state);
        state.set_motion_auto_transition_enabled("motion", false);
        assert!(state.run_motion_view_transition_on_children("motion", transition, &[target]));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 200.0, height: 100.0 };
        for time in [1.0, 1.5, 2.0] {
            let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { nested_collision_fixture::LAYOUT.render(f, bounds, &mut state); });
            assert!(!commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. } if translate[0] == 90.0)), "{transition}, time {time}");
            assert_eq!(state.motion_view_has_tag("motion", target, tag), time == 2.0);
        }
    }
}

#[test]
fn scene_collision_trigger_runs_empty_stateful_transition_on_nested_receiver() {
    let mut state = LayoutState::default();
    stateful_trigger_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 80.0, height: 100.0 };
    for time in [1.0, 1.1, 1.6, 2.1, 2.2] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| {
            stateful_trigger_fixture::LAYOUT.render(f, bounds, &mut state);
        });
    }
    assert!(state.take_motion_trigger_events().iter().any(|event| event.trigger.id == "start_collision" && event.positive));
    assert!(state.motion_view_has_tag("motion", "nested_target", "nested_stateful_done"));
}

#[test]
fn independent_view_transition_with_empty_keyframe_set_completes_and_sets_tag() {
    let mut state = LayoutState::default();
    stateful_trigger_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition_on_children("motion", "empty_independent", &["marker"]));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 200.0, height: 100.0 };
    for (time, done) in [(1.0, false), (1.5, false), (2.0, true)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| {
            stateful_trigger_fixture::LAYOUT.render(f, bounds, &mut state);
        });
        assert_eq!(state.motion_view_has_tag("motion", "marker", "empty_done"), done);
    }
}

#[test]
fn independent_nested_collision_probes_invisible_target_ancestor() {
    use bhoo::android_xml::Visibility;
    let mut state = LayoutState::default();
    nested_view_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.visibility.insert("wrapper".into(), Visibility::Invisible);
    let mut trigger = *fixture::first_transition().scene.key_triggers.iter().find(|t| t.id == "marker_collision").unwrap();
    trigger.id = "hidden_target_collision";
    trigger.collision = Some("marker"); trigger.receiver = ""; trigger.post_layout = true; trigger.view_transitions = [None; 3];
    assert!(state.install_motion_view_key_triggers("motion", "nudge", Box::leak(Box::new([trigger]))));
    assert!(state.run_motion_view_transition_on_children("motion", "nudge", &["nested_target"]));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 200.0, height: 100.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |f| { nested_view_fixture::LAYOUT.render(f, bounds, &mut state); });
    let initial = state.take_motion_trigger_events();
    assert!(initial.iter().any(|e| e.trigger.id == "hidden_target_collision" && e.negative), "{initial:?}");
    state.view_translation.insert("nested_target".into(), [130.0, 0.0]);
    ui.frame(Input { time: 1.01, ..Input::default() }, bounds, 0.0, |f| { nested_view_fixture::LAYOUT.render(f, bounds, &mut state); });
    let entered = state.take_motion_trigger_events();
    assert!(entered.iter().any(|e| e.trigger.id == "hidden_target_collision" && e.positive), "{entered:?}");
}

#[test]
fn independent_nested_collision_can_target_nested_sibling_and_root() {
    let mut state = LayoutState::default();
    nested_collision_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition_on_children("motion", "nudge", &["nested_target"]));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 200.0, height: 100.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |f| { nested_collision_fixture::LAYOUT.render(f, bounds, &mut state); });
    let initial = state.take_motion_trigger_events();
    for id in ["nested_sibling_collision", "nested_root_collision"] {
        assert!(initial.iter().any(|e| e.trigger.id == id && e.positive), "{id}: {initial:?}");
    }
    state.view_translation.insert("nested_target".into(), [130.0, 0.0]);
    ui.frame(Input { time: 1.01, ..Input::default() }, bounds, 0.0, |f| { nested_collision_fixture::LAYOUT.render(f, bounds, &mut state); });
    let exited = state.take_motion_trigger_events();
    assert!(exited.iter().any(|e| e.trigger.id == "nested_sibling_collision" && e.negative), "{exited:?}");
    state.view_translation.insert("nested_target".into(), [300.0, 0.0]);
    ui.frame(Input { time: 1.02, ..Input::default() }, bounds, 0.0, |f| { nested_collision_fixture::LAYOUT.render(f, bounds, &mut state); });
    let exited = state.take_motion_trigger_events();
    assert!(exited.iter().any(|e| e.trigger.id == "nested_root_collision" && e.negative), "{exited:?}");
}

#[test]
fn independent_nested_collision_follows_animated_transform() {
    let mut state = LayoutState::default();
    nested_collision_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition_on_children("motion", "nudge", &["nested_target"]));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 80.0, height: 100.0 };
    for (time, positive) in [(1.0, false), (1.5, true), (2.0, false)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { nested_collision_fixture::LAYOUT.render(f, bounds, &mut state); });
        let events: Vec<_> = state.take_motion_trigger_events().into_iter().filter(|e| e.trigger.id == "nested_controller_collision").collect();
        if positive { assert!(events.iter().any(|e| e.positive), "time {time}: {events:?}"); }
        else { assert!(events.iter().any(|e| e.negative), "time {time}: {events:?}"); }
    }
}

#[test]
fn independent_collision_can_animate_root_target() {
    let mut state = LayoutState::default();
    nested_collision_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition_on_children("motion", "root_nudge", &["motion"]));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 200.0, height: 100.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |f| { nested_collision_fixture::LAYOUT.render(f, bounds, &mut state); });
    let initial = state.take_motion_trigger_events();
    assert!(initial.iter().any(|e| e.trigger.id == "root_controller_collision" && e.positive), "{initial:?}");
    state.view_translation.insert("motion".into(), [300.0, 0.0]);
    ui.frame(Input { time: 1.01, ..Input::default() }, bounds, 0.0, |f| { nested_collision_fixture::LAYOUT.render(f, bounds, &mut state); });
    let exited = state.take_motion_trigger_events();
    assert!(exited.iter().any(|e| e.trigger.id == "root_controller_collision" && e.negative), "{exited:?}");
    state.view_translation.remove("motion");
    ui.frame(Input { time: 2.0, ..Input::default() }, bounds, 0.0, |f| { nested_collision_fixture::LAYOUT.render(f, bounds, &mut state); });
    let completed = state.take_motion_trigger_events();
    assert!(completed.iter().any(|e| e.trigger.id == "root_controller_collision" && e.positive), "{completed:?}");
}

#[test]
fn independent_collision_can_animate_nested_target() {
    let mut state = LayoutState::default();
    nested_collision_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition_on_children("motion", "nudge", &["nested_target"]));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 200.0, height: 100.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |f| { nested_collision_fixture::LAYOUT.render(f, bounds, &mut state); });
    let initial = state.take_motion_trigger_events();
    assert!(initial.iter().any(|e| e.trigger.id == "nested_controller_collision" && e.negative), "{initial:?}");
    state.view_translation.insert("nested_target".into(), [130.0, 0.0]);
    ui.frame(Input { time: 1.01, ..Input::default() }, bounds, 0.0, |f| { nested_collision_fixture::LAYOUT.render(f, bounds, &mut state); });
    let entered = state.take_motion_trigger_events();
    assert!(entered.iter().any(|e| e.trigger.id == "nested_controller_collision" && e.positive), "{entered:?}");
    state.view_translation.remove("nested_target");
    ui.frame(Input { time: 1.02, ..Input::default() }, bounds, 0.0, |f| { nested_collision_fixture::LAYOUT.render(f, bounds, &mut state); });
    assert!(state.take_motion_trigger_events().iter().any(|e| e.trigger.id == "nested_controller_collision" && e.negative));
    state.view_translation.insert("nested_target".into(), [130.0, 0.0]);
    ui.frame(Input { time: 2.0, ..Input::default() }, bounds, 0.0, |f| { nested_collision_fixture::LAYOUT.render(f, bounds, &mut state); });
    let completed = state.take_motion_trigger_events();
    assert!(completed.iter().any(|e| e.trigger.id == "nested_controller_collision" && e.positive), "{completed:?}");
}

#[test]
fn imported_stateful_collision_can_target_root_and_nested_view() {
    let mut state = LayoutState::default();
    view_trigger_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition("motion", "shrink"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, &mut state); });
    let initial = state.take_motion_trigger_events();
    for id in ["stateful_root_collision", "stateful_nested_collision"] {
        assert!(initial.iter().any(|e| e.trigger.id == id && e.positive), "{id}: {initial:?}");
    }
    state.view_translation.insert("moving".into(), [400.0, 0.0]);
    ui.frame(Input { time: 1.01, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, &mut state); });
    let exited = state.take_motion_trigger_events();
    for id in ["stateful_root_collision", "stateful_nested_collision"] {
        assert!(exited.iter().any(|e| e.trigger.id == id && e.negative), "{id}: {exited:?}");
    }
}

#[test]
fn imported_independent_collision_can_target_root_and_nested_view() {
    let mut state = LayoutState::default();
    view_trigger_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition("motion", "nudge"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, &mut state); });
    let initial = state.take_motion_trigger_events();
    assert!(initial.iter().any(|e| e.trigger.id == "view_root_collision" && e.positive), "{initial:?}");
    assert!(initial.iter().any(|e| e.trigger.id == "view_nested_collision" && e.negative), "{initial:?}");
    state.view_translation.insert("marker".into(), [0.0, -80.0]);
    ui.frame(Input { time: 1.01, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, &mut state); });
    let entered = state.take_motion_trigger_events();
    assert!(entered.iter().any(|e| e.trigger.id == "view_nested_collision" && e.positive), "{entered:?}");
}

#[test]
fn stateful_final_collision_samples_terminal_transform_key() {
    use bhoo::android_xml::{MotionCustomTrack, MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack, MotionViewTransition, MotionWave};
    for mode in 0..8 {
    let custom = mode % 2 == 1;
    let timed = (2..6).contains(&mode);
    let oscillating = (4..6).contains(&mode);
    let cycling = mode >= 6;
    for endpoint_override in [false, true] {
    if endpoint_override && (!custom || timed || cycling) { continue; }
    for reduced in [false, true] {
        let mut state = LayoutState::default();
        view_trigger_fixture::install_motion_scenes(&mut state);
        state.set_motion_auto_transition_enabled("motion", false);
        let track = MotionPropertyTrack { target: "", property: MotionProperty::TranslationY, linear: true, keys: &[(1.0, -80.0)] };
        let custom_track = MotionCustomTrack { target: "", name: "setTranslationY", start: None, end: None, linear: true,
            keys: &[(0.0, MotionCustomValue::Float(0.0)), (1.0, MotionCustomValue::Float(-80.0))] };
        let time_track = MotionCycleTrack { target: "", property: if custom { MotionProperty::Custom("setTranslationY") } else { MotionProperty::TranslationY },
            wave: if custom { MotionWave::Cos } else { MotionWave::Sin }, linear: true,
            keys: if oscillating { Box::leak(Box::new([MotionCycleKey { progress: 0.0, amplitude: MotionCustomValue::Float(if custom { 80.0 } else { -80.0 }), period: 0.25, offset: 0.0, phase: 0.0 }])) } else { &[
                MotionCycleKey { progress: 0.0, amplitude: MotionCustomValue::Float(0.0), period: 0.0, offset: 0.0, phase: 0.0 },
                MotionCycleKey { progress: 1.0, amplitude: MotionCustomValue::Float(0.0), period: 0.0, offset: -80.0, phase: 0.0 }] } };
        let view = MotionViewTransition { id: "stateful_final", target: "marker", targets: &["marker"],
            if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
            easing: MotionEasing::Linear, duration: 1.0, up_duration: None, touch: None,
            independent: false, all_states: false, disabled: false, position_tracks: &[], time_cycles: if timed { Box::leak(Box::new([time_track])) } else { &[] },
            cycles: if cycling { Box::leak(Box::new([time_track])) } else { &[] }, custom_tracks: if custom && !timed && !cycling { Box::leak(Box::new([custom_track])) } else { &[] },
            keys: if !custom && !timed && !cycling { Box::leak(Box::new([track])) } else { &[] }, path_arc: MotionPathArc::Unspecified,
            margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let next_track = MotionPropertyTrack { target: "", property: MotionProperty::TranslationX, linear: true, keys: &[(0.5, 20.0)] };
        let next = MotionViewTransition { id: "independent_after", independent: true, keys: Box::leak(Box::new([next_track])),
            custom_tracks: &[], cycles: &[], time_cycles: &[], ..view };
        let next_y_track = MotionPropertyTrack { target: "", property: MotionProperty::TranslationY, linear: true, keys: &[(0.5, -20.0)] };
        let next_y_custom = MotionCustomTrack { target: "", name: "setTranslationY", start: None, end: None, linear: true,
            keys: &[(0.0, MotionCustomValue::Float(0.0)), (0.5, MotionCustomValue::Float(-20.0)), (1.0, MotionCustomValue::Float(0.0))] };
        let next_y = MotionViewTransition { id: "independent_same_property",
            keys: if mode == 1 || mode == 5 || mode == 7 { &[] } else { Box::leak(Box::new([next_y_track])) },
            custom_tracks: if mode == 1 || mode == 5 || mode == 7 { Box::leak(Box::new([next_y_custom])) } else { &[] }, ..next };
        state.install_motion_view_transitions("motion", Box::leak(Box::new([view, next, next_y])));
        if endpoint_override {
            state.install_motion_constraint_set_custom("motion", "compact", &[("marker", "setTranslationY", MotionCustomValue::Float(0.0))]);
            state.install_motion_view_custom_delta("motion", "stateful_final", &[("setTranslationY", MotionCustomValue::Float(0.0))]);
        }
        let mut trigger = *fixture::first_transition().scene.key_triggers.iter().find(|t| t.id == "marker_collision").unwrap();
        trigger.id = "stateful_terminal"; trigger.receiver = ""; trigger.collision = Some("moving");
        trigger.post_layout = true; trigger.view_transitions = [None; 3];
        assert!(state.install_motion_view_key_triggers("motion", "stateful_final", Box::leak(Box::new([trigger]))));
        assert!(state.run_motion_view_transition("motion", "stateful_final"));
        let mut ui = Ui::default();
        if reduced { ui.motion_preference = MotionPreference::Reduced; }
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for time in if reduced { vec![1.0] } else { vec![1.0, 2.0] } {
            let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, &mut state); });
            let events = state.take_motion_trigger_events();
            if reduced || time == 2.0 {
                let expected_collision = !endpoint_override && !(oscillating && reduced);
                assert_eq!(events.iter().any(|e| e.trigger.id == "stateful_terminal" && e.positive), expected_collision, "mode {mode}, reduced {reduced}: {events:?}");
                if expected_collision { assert!(commands.iter().any(|c| matches!(c, DrawCommand::PushTransform { translate, .. } if (translate[1] + 80.0).abs() < 0.01))); }
                else if endpoint_override { assert!(matches!(state.motion_custom_value("motion", "marker", "setTranslationY"), Some(MotionCustomValue::Float(value)) if value == 0.0)); }
            }
        }
        if !reduced && !endpoint_override {
            let commands = ui.frame(Input { time: 2.5, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, &mut state); });
            let expected = if oscillating { -80.0 * std::f32::consts::FRAC_1_SQRT_2 } else { -80.0 };
            assert!(commands.iter().any(|c| matches!(c, DrawCommand::PushTransform { translate, .. } if (translate[1] - expected).abs() < 0.05)), "mode {mode}, expected {expected}");
            state.take_motion_trigger_events();
            if oscillating {
                ui.frame(Input { time: 3.0, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, &mut state); });
                assert!(state.take_motion_trigger_events().iter().any(|e| e.trigger.id == "stateful_terminal" && e.negative), "mode {mode}: collision exit after completion");
            }
            if mode == 0 || mode == 1 || mode == 4 || mode == 5 || mode == 7 {
                assert!(state.run_motion_view_transition("motion", "independent_after"));
                let samples = if oscillating { [(3.1, 0.0), (3.6, 20.0)] } else { [(2.6, 0.0), (3.1, 20.0)] };
                for (time, x) in samples {
                    let commands = ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, &mut state); });
                    let y = if oscillating { -80.0 * (std::f32::consts::TAU * 0.25 * (time as f32 - 1.0)).sin() } else { -80.0 };
                    assert!(commands.iter().any(|c| matches!(c, DrawCommand::PushTransform { translate, .. }
                        if (translate[0] - x).abs() < 0.1 && (translate[1] - y).abs() < 0.1)), "mode {mode}, time {time}: expected ({x}, {y})");
                }
                if mode == 1 || mode == 4 || mode == 5 || mode == 7 {
                    ui.frame(Input { time: 4.2, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, &mut state); });
                    assert!(state.run_motion_view_transition("motion", "independent_same_property"));
                    ui.frame(Input { time: 4.3, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, &mut state); });
                    let commands = ui.frame(Input { time: 4.8, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, &mut state); });
                    assert!(commands.iter().any(|c| matches!(c, DrawCommand::PushTransform { translate, .. } if (translate[1] + 20.0).abs() < 0.1)), "independent key must override the stateful time cycle");
                }
            }
            state.set_motion_progress("motion", 0.0);
            let commands = ui.frame(Input { time: 5.0, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, &mut state); });
            if mode == 2 || mode == 3 || mode == 6 { assert!(!commands.iter().any(|c| matches!(c, DrawCommand::PushTransform { translate, .. } if (translate[1] - expected).abs() < 0.05)), "mode {mode} retained after seek"); }
        }
    }
    }
    }
}

#[test]
fn imported_stateful_view_transition_fires_collision_trigger() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    view_trigger_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition("motion", "shrink"));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, state); });
        state.take_motion_trigger_events().into_iter().filter(|e| e.trigger.id == "stateful_collision").collect::<Vec<_>>()
    };
    assert!(render(&mut ui, &mut state, 1.0).iter().any(|e| e.negative));
    state.view_translation.insert("marker".into(), [0.0, -80.0]);
    assert!(render(&mut ui, &mut state, 1.01).iter().any(|e| e.positive));
    state.view_translation.remove("marker");
    assert!(render(&mut ui, &mut state, 1.02).iter().any(|e| e.negative));
    state.view_translation.insert("marker".into(), [0.0, -80.0]);
    let completed = render(&mut ui, &mut state, 2.0);
    assert!(completed.iter().any(|e| e.positive && e.progress == 1.0), "{completed:?}");
    let mut reduced_state = LayoutState::default();
    view_trigger_fixture::install_motion_scenes(&mut reduced_state);
    reduced_state.set_motion_auto_transition_enabled("motion", false);
    reduced_state.view_translation.insert("marker".into(), [0.0, -80.0]);
    assert!(reduced_state.run_motion_view_transition("motion", "shrink"));
    let mut reduced_ui = Ui::default();
    reduced_ui.motion_preference = MotionPreference::Reduced;
    let reduced = render(&mut reduced_ui, &mut reduced_state, 1.0);
    assert!(reduced.iter().any(|e| e.positive && e.progress == 1.0), "{reduced:?}");
}

#[test]
fn imported_independent_view_transition_fires_collision_trigger() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    view_trigger_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "spring"));
    state.set_motion_progress("motion", 0.25);
    assert!(state.run_motion_view_transition("motion", "nudge"));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { view_trigger_fixture::LAYOUT.render(f, bounds, state); });
        state.take_motion_trigger_events().into_iter().filter(|e| e.trigger.id == "view_collision").collect::<Vec<_>>()
    };
    assert!(render(&mut ui, &mut state, 1.0).iter().any(|e| e.negative));
    state.view_translation.insert("moving".into(), [0.0, 80.0]);
    assert!(render(&mut ui, &mut state, 1.01).iter().any(|e| e.positive));
    state.view_translation.remove("moving");
    assert!(render(&mut ui, &mut state, 1.02).iter().any(|e| e.negative));
    state.view_translation.insert("moving".into(), [0.0, 80.0]);
    let completed = render(&mut ui, &mut state, 2.0);
    assert!(completed.iter().any(|e| e.positive && e.progress == 1.0), "{completed:?}");
}

#[test]
fn independent_view_transition_collision_uses_current_sibling_transform() {
    for post_layout in [false, true] {
        let mut ui = Ui::default();
        let mut state = LayoutState::default();
        fixture::install_motion_scenes(&mut state);
        state.set_motion_auto_transition_enabled("motion", false);
        assert!(state.select_motion_transition("motion", "spring"));
        state.set_motion_progress("motion", 0.25);
        let mut trigger = *fixture::first_transition().scene.key_triggers.iter().find(|t| t.id == "marker_collision").unwrap();
        trigger.id = "view_collision";
        trigger.receiver = "";
        trigger.collision = Some("moving");
        trigger.post_layout = post_layout;
        trigger.view_transitions = [None; 3];
        assert!(state.install_motion_view_key_triggers("motion", "independent_waypoint", Box::leak(Box::new([trigger]))));
        assert!(state.run_motion_view_transition("motion", "independent_waypoint"));
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let render = |ui: &mut Ui, state: &mut LayoutState, time| {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { fixture::LAYOUT.render(f, bounds, state); });
            state.take_motion_trigger_events().into_iter().filter(|e| e.trigger.id == "view_collision").collect::<Vec<_>>()
        };
        let first = render(&mut ui, &mut state, 1.0);
        assert!(first.iter().any(|e| e.negative), "{first:?}");
        state.view_translation.insert("moving".into(), [0.0, 80.0]);
        let entered = render(&mut ui, &mut state, 1.01);
        assert_eq!(entered.iter().any(|e| e.positive), post_layout, "{entered:?}");
        state.view_translation.remove("moving");
        let exited = render(&mut ui, &mut state, 1.02);
        assert_eq!(exited.iter().any(|e| e.negative), post_layout, "{exited:?}");
    }
}

#[test]
fn imported_stateful_view_transition_fires_threshold_trigger() {
    for (cross_time, finish_time) in [(1.9, 2.0), (2.0, 2.1)] {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    view_trigger_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition("motion", "shrink"));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, false), (1.6, false), (1.8, false), (cross_time, true), (finish_time, false)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { view_trigger_fixture::LAYOUT.render(frame, bounds, &mut state); });
        let events: Vec<_> = state.take_motion_trigger_events().into_iter().filter(|e| e.trigger.id == "stateful_halfway").collect();
        assert_eq!(!events.is_empty(), expected, "time {time}");
        if expected { assert!(events[0].positive && events[0].cross && events[0].trigger.target == "moving"); }
    }
    }
}

#[test]
fn imported_independent_view_transition_fires_threshold_trigger() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    view_trigger_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.run_motion_view_transition("motion", "nudge"));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, false), (1.55, false), (1.9, true), (2.0, false)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { view_trigger_fixture::LAYOUT.render(frame, bounds, &mut state); });
        let events: Vec<_> = state.take_motion_trigger_events().into_iter().filter(|e| e.trigger.id == "view_halfway").collect();
        assert_eq!(!events.is_empty(), expected, "time {time}");
        if expected {
            assert!(events[0].positive && events[0].cross && events[0].trigger.target == "marker");
            let Some(bhoo::android_xml::MotionCustomValue::Float(gain)) = state.motion_custom_value("motion", "marker", "gain") else {
                panic!("missing custom gain");
            };
            assert!((gain - 100.0 * events[0].progress).abs() < 0.02, "gain {gain}, event progress {}", events[0].progress);
        }
    }
}

#[test]
fn independent_view_transition_fires_registered_threshold_trigger() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    let mut trigger = *fixture::first_transition().scene.key_triggers.iter().find(|t| t.id == "caption_midpoint").unwrap();
    trigger.id = "view_halfway";
    trigger.receiver = "";
    trigger.threshold = 0.505;
    trigger.collision = None;
    trigger.view_transitions = [None; 3];
    assert!(state.install_motion_view_key_triggers("motion", "independent_waypoint", Box::leak(Box::new([trigger]))));
    assert!(!state.install_motion_view_key_triggers("motion", "missing", &[]));
    assert!(state.run_motion_view_transition("motion", "independent_waypoint"));
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, false), (1.4, false), (1.7, true), (2.0, false)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let events: Vec<_> = state.take_motion_trigger_events().into_iter().filter(|e| e.trigger.id == "view_halfway").collect();
        assert_eq!(!events.is_empty(), expected, "time {time}");
        if expected {
            assert!(events[0].positive && events[0].cross);
            assert_eq!(events[0].trigger.target, "marker");
            assert_eq!(events[0].trigger.receiver, "marker");
        }
    }
}

#[test]
fn independent_view_transition_captures_position_when_invoked() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "spring"));
    state.set_motion_progress("motion", 0.25);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| {
        fixture::LAYOUT.render(frame, bounds, &mut state);
    });
    assert!(state.run_motion_view_transition("motion", "independent_waypoint"));
    let resized = Rect { width: 448.0, ..bounds };
    for time in [1.1, 1.6] {
        let commands = ui.frame(Input { time, ..Input::default() }, resized, 0.0, |frame| {
            fixture::LAYOUT.render(frame, resized, &mut state);
        });
        if time == 1.6 {
            assert!(commands.iter().any(|command| matches!(command,
                DrawCommand::RoundedRect { bounds, color, .. }
                if *color == bhoo::Color(224, 135, 52, 255)
                    && (bounds.x - 161.0).abs() < 0.001 && (bounds.y - 98.0).abs() < 0.001)));
        }
    }
}

#[test]
fn independent_view_transition_moves_through_a_waypoint_at_fixed_scene_progress() {
    let mut ui = Ui::default();
    let mut state = LayoutState::default();
    fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.select_motion_transition("motion", "spring"));
    state.set_motion_progress("motion", 0.25);
    assert!(state.run_motion_view_transition("motion", "independent_waypoint"));
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 348.0,
        height: 220.0,
    };
    for (time, width, x, y) in [
        (1.0, 348.0, 52.0, 109.0),
        (1.5, 448.0, 161.0, 98.0),
        (2.0, 448.0, 52.0, 109.0),
    ] {
        let bounds = Rect { width, ..bounds };
        let commands = ui.frame(
            Input {
                time,
                ..Input::default()
            },
            bounds,
            0.0,
            |frame| {
                fixture::LAYOUT.render(frame, bounds, &mut state);
            },
        );
        assert!(commands.iter().any(|command| matches!(command,
            DrawCommand::RoundedRect { bounds, color, .. }
                if *color == bhoo::Color(224, 135, 52, 255)
                    && (bounds.x - x).abs() < 0.001 && (bounds.y - y).abs() < 0.001)));
        assert!(commands.iter().any(|command| matches!(command,
            DrawCommand::PushTransform { translate, .. } if (translate[0] - 8.0).abs() < 0.001 && (translate[1] - if time == 1.5 { 6.0 } else { 0.0 }).abs() < 0.001)));
        let point = [0.0; 2];
        let layout = state.motion_view_layout_velocity("motion", "marker", point, false);
        let post = state.motion_view_post_layout_velocity("motion", "marker", point, false);
        if time == 1.5 {
            assert_eq!(layout, Some([218.0, -22.0]));
            assert_eq!(post, Some([218.0, -10.0]));
        }
        use bhoo::android_xml::MotionCustomValue;
        let amount = match time {
            1.0 => Some(MotionCustomValue::Float(2.0)),
            1.5 => Some(MotionCustomValue::Float(8.0)),
            _ => Some(MotionCustomValue::Float(2.0)),
        };
        assert_eq!(
            state.motion_custom_value("motion", "marker", "waypointAmount"),
            amount
        );
        let scalar = state.motion_custom_value("motion", "marker", "waypointFloat");
        let tint = state.motion_custom_value("motion", "marker", "waypointTint");
        {
            assert!(
                matches!(scalar, Some(MotionCustomValue::Float(value)) if (value - 3.0).abs() < 0.001)
            );
            let expected = [0, 0, 0, 0];
            assert_eq!(tint, Some(MotionCustomValue::Color(expected)));
        }
        assert_eq!(state.motion_progress("motion"), 0.25);
    }
}

#[test]
fn stateful_view_transition_animates_match_constraint_limit() {
    use bhoo::android_xml::{MotionEasing, MotionNativeValue, MotionPathArc, MotionSizeBound, MotionSizeValue, MotionViewTransition, Node, RelativeRule, Size, RULE_CONSTRAINT_END_TO_END};
    let mut edge = fixture::first_transition();
    let mut children = edge.start.children.to_vec();
    let moving = children.iter_mut().find(|child| child.id == "moving").unwrap();
    moving.width = Size::Dp(0.0);
    let mut rules = moving.relative_rules.to_vec();
    rules.push(RelativeRule { kind: RULE_CONSTRAINT_END_TO_END, anchor: "parent" });
    moving.relative_rules = Box::leak(rules.into_boxed_slice());
    let root = Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*edge.start }));
    edge.start = root;
    edge.scene.end = root;
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[];
    edge.scene.path_rotations = &[];
    edge.scene.property_tracks = &[];
    edge.scene.pivot_targets = &[];
    let transition = MotionViewTransition {
        id: "limit", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
        sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
        duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
        position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
        path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None,
    };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.install_motion_view_size_delta("motion", "limit", &[(MotionSizeBound::WidthMax, MotionSizeValue::Dimension(MotionNativeValue::Dp(100.0)))]));
    assert!(state.run_motion_view_transition("motion", "limit"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 332.0), (1.5, 216.0), (2.1, 100.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let moving = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
        assert!((moving.bounds.width - expected).abs() < 0.01, "time {time}: {:?}", moving.bounds);
    }
    let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    assert!(!set.set_constraint_size_bound("moving", MotionSizeBound::WidthMax, Some(MotionSizeValue::Dimension(MotionNativeValue::Dp(-1.0)))));
    assert!(set.set_constraint_size_bound("moving", MotionSizeBound::WidthMax, Some(MotionSizeValue::Dimension(MotionNativeValue::Dp(150.0)))));
    assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
    ui.frame(Input { time: 3.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    let moving = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
    assert!((moving.bounds.width - 150.0).abs() < 0.01, "{:?}", moving.bounds);
    let mut all = LayoutState::default();
    all.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    all.install_motion_view_transitions("motion", Box::leak(Box::new([MotionViewTransition { all_states: true, ..transition }])));
    all.set_motion_auto_transition_enabled("motion", false);
    assert!(all.install_motion_view_size_delta("motion", "limit", &[(MotionSizeBound::WidthMax, MotionSizeValue::Dimension(MotionNativeValue::Dp(90.0)))]));
    assert!(all.run_motion_view_transition("motion", "limit"));
    assert!(all.set_motion_state("motion", edge.end_state));
    ui.frame(Input { time: 4.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut all); });
    let moving = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap();
    assert!((moving.bounds.width - 90.0).abs() < 0.01, "{:?}", moving.bounds);

    let mut intrinsic_children = root.children.to_vec();
    intrinsic_children.iter_mut().find(|child| child.id == "moving").unwrap().width = Size::Wrap;
    let intrinsic_root = Box::leak(Box::new(Node { children: Box::leak(intrinsic_children.into_boxed_slice()), ..*root }));
    let mut intrinsic_edge = edge;
    intrinsic_edge.start = intrinsic_root;
    intrinsic_edge.scene.end = intrinsic_root;
    let mut intrinsic_state = LayoutState::default();
    intrinsic_state.install_motion_transitions("motion", Box::leak(Box::new([intrinsic_edge])));
    intrinsic_state.set_motion_auto_transition_enabled("motion", false);
    ui.frame(Input { time: 5.0, ..Input::default() }, bounds, 0.0, |frame| { intrinsic_root.render(frame, bounds, &mut intrinsic_state); });
    let intrinsic = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
    assert!(intrinsic > 0.0 && intrinsic < 332.0, "{intrinsic}");
    let mut static_children = root.children.to_vec();
    let static_moving = static_children.iter_mut().find(|child| child.id == "moving").unwrap();
    let mut static_rules = static_moving.relative_rules.to_vec();
    static_rules.push(RelativeRule { kind: bhoo::android_xml::RULE_CONSTRAINT_SIZE_BOUNDS, anchor: "0,0|0,wrap,0,0" });
    static_moving.relative_rules = Box::leak(static_rules.into_boxed_slice());
    let static_root = Box::leak(Box::new(Node { children: Box::leak(static_children.into_boxed_slice()), ..*root }));
    let mut static_edge = edge;
    static_edge.start = static_root;
    static_edge.scene.end = static_root;
    let mut static_state = LayoutState::default();
    static_state.install_motion_transitions("motion", Box::leak(Box::new([static_edge])));
    static_state.set_motion_auto_transition_enabled("motion", false);
    ui.frame(Input { time: 5.5, ..Input::default() }, bounds, 0.0, |frame| { static_root.render(frame, bounds, &mut static_state); });
    let measured = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
    assert!((measured - intrinsic).abs() < 0.01, "static wrap {measured} vs {intrinsic}");
    let mut wrap = LayoutState::default();
    wrap.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    wrap.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    wrap.set_motion_auto_transition_enabled("motion", false);
    assert!(wrap.install_motion_view_size_delta("motion", "limit", &[(MotionSizeBound::WidthMax, MotionSizeValue::Wrap)]));
    assert!(wrap.run_motion_view_transition("motion", "limit"));
    for (time, expected) in [(6.0, 332.0), (6.5, (332.0 + intrinsic) / 2.0), (7.1, intrinsic)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut wrap); });
        let measured = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        assert!((measured - expected).abs() < 0.01, "time {time}: {measured} vs {expected}");
    }
}

#[test]
fn quantizer_linear_resource_moves_between_steps_but_linear_enum_snaps() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionQuantizer};
    let mut edge = fixture::first_transition();
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.path_arc = MotionPathArc::None;
    edge.scene.child_path_arcs = &[];
    edge.scene.position_tracks = &[];
    edge.scene.relative_targets = &[];
    edge.scene.quantizers = &[];
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut sample = |scene_edge, progress| {
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([scene_edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", progress);
        ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds
    };
    let start = sample(edge, 0.0);
    let continuous = sample(edge, 0.0625);
    let accelerated = sample(edge, 0.015625);
    assert_ne!(start, continuous);
    let quantizer = MotionQuantizer { target: "moving", steps: 4, phase: 0.0, easing: None };
    edge.scene.quantizers = Box::leak(Box::new([quantizer]));
    assert_eq!(sample(edge, 0.0625), start);
    edge.scene.quantizers = Box::leak(Box::new([MotionQuantizer { easing: Some(MotionEasing::Linear), ..quantizer }]));
    assert_eq!(sample(edge, 0.0625), continuous);
    edge.scene.quantizers = Box::leak(Box::new([MotionQuantizer { easing: Some(MotionEasing::AccelerateFactor(1.0)), ..quantizer }]));
    assert_eq!(sample(edge, 0.0625), accelerated);
}

#[test]
fn imported_time_cycle_patterns_follow_tag_rebuilds() {
    use bhoo::android_xml::MotionCustomValue;
    let mut state = LayoutState::default();
    position_pattern_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.5);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, time| ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
        |frame| { position_pattern_fixture::LAYOUT.render(frame, bounds, state); });
    render(&mut ui, &mut state, 1.0);
    assert_eq!(state.motion_custom_value("motion", "moving", "timePulse"), None);
    assert!(state.set_motion_constraint_tag("motion", "moving", Some("selected")));
    assert!(state.rebuild_motion_keyframe_targets("motion"));
    render(&mut ui, &mut state, 2.0);
    let commands = render(&mut ui, &mut state, 2.25);
    assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
        if (translate[1] - 12.0).abs() < 0.01)), "{commands:?}");
    assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { scale, .. }
        if (scale[1] - 1.2).abs() < 0.01)), "native duplicate: {commands:?}");
    assert!(matches!(state.motion_custom_value("motion", "moving", "timePulse"),
        Some(MotionCustomValue::Float(value)) if (value - 5.0).abs() < 0.01));
    assert!(matches!(state.motion_custom_value("motion", "moving", "duplicateTime"),
        Some(MotionCustomValue::Float(value)) if (value - 7.0).abs() < 0.01));
    assert!(state.set_motion_constraint_tag("motion", "moving", Some("other")));
    assert!(state.rebuild_motion_keyframe_targets("motion"));
    let commands = render(&mut ui, &mut state, 2.3);
    assert_eq!(state.motion_custom_value("motion", "moving", "timePulse"), None);
    assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
        if translate[1].abs() < 0.01)));
    assert!(state.set_motion_constraint_tag("motion", "moving", Some("selected")));
    assert!(state.rebuild_motion_keyframe_targets("motion"));
    let commands = render(&mut ui, &mut state, 10.125);
    assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { translate, .. }
        if (translate[1] - 12.0).abs() < 0.01)));
    assert!(matches!(state.motion_custom_value("motion", "moving", "timePulse"),
        Some(MotionCustomValue::Float(value)) if (value - 5.0 / 2.0_f32.sqrt()).abs() < 0.01));
}

#[test]
fn imported_attribute_pattern_rebuilds_duplicate_native_spline_keys() {
    let mut state = LayoutState::default();
    position_pattern_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.5);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState, wanted: f32, glow: f32, translation: f32| {
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { position_pattern_fixture::LAYOUT.render(frame, bounds, state); });
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { rotation_rad, translate, .. }
            if (rotation_rad.to_degrees() - wanted).abs() < 0.01 && (translate[0] - translation).abs() < 0.01)), "wanted {wanted}/{translation}: {commands:?}");
        assert_eq!(state.motion_custom_value("motion", "moving", "glow"), Some(bhoo::android_xml::MotionCustomValue::Float(glow)));
        let pulse = state.motion_custom_value("motion", "moving", "pulse");
        if translation == 0.0 { assert_eq!(pulse, None); }
        else { assert!(matches!(pulse, Some(bhoo::android_xml::MotionCustomValue::Float(value)) if (value - 7.0).abs() < 0.01)); }
    };
    render(&mut ui, &mut state, 20.0, 2.0, 0.0);
    assert!(state.set_motion_constraint_tag("motion", "moving", Some("selected")));
    render(&mut ui, &mut state, 20.0, 2.0, 0.0);
    assert!(state.rebuild_motion_keyframe_targets("motion"));
    render(&mut ui, &mut state, 90.0, 8.0, 20.0);
    assert!(state.set_motion_constraint_tag("motion", "moving", Some("other")));
    assert!(state.rebuild_motion_keyframe_targets("motion"));
    render(&mut ui, &mut state, 20.0, 2.0, 0.0);
}

#[test]
fn imported_position_pattern_rematches_after_tag_change() {
    let mut state = LayoutState::default();
    position_pattern_fixture::install_motion_scenes(&mut state);
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.375);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState| {
        ui.frame(Input::default(), bounds, 0.0, |frame| { position_pattern_fixture::LAYOUT.render(frame, bounds, state); });
        ui.semantics().iter().find(|node| &*node.label == "Dynamic position").unwrap().bounds.x
    };
    let before = render(&mut ui, &mut state);
    assert!(state.set_motion_constraint_tag("motion", "moving", Some("selected")));
    assert_eq!(render(&mut ui, &mut state), before);
    assert!(state.rebuild_motion_keyframe_targets("motion"));
    let after = render(&mut ui, &mut state);
    assert_eq!(after, 154.0, "linear selection at 153.5 rounds to a View edge");
    assert!(state.set_motion_constraint_tag("motion", "moving", Some("other")));
    assert!(state.rebuild_motion_keyframe_targets("motion"));
    assert!((render(&mut ui, &mut state) - before).abs() < 0.001);
}

#[test]
fn position_pattern_targets_rebuild_from_runtime_constraint_tags() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionPositionKey, MotionPositionMode, MotionPositionTrack};
    let mut edge = fixture::first_transition();
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.path_arc = MotionPathArc::None;
    edge.scene.child_path_arcs = &[];
    edge.scene.quantizers = &[];
    edge.scene.relative_targets = &[];
    edge.scene.position_tracks = &[MotionPositionTrack { target: "moving", start_easing: None, linear: true,
        keys: &[MotionPositionKey { time: 0.5, mode: MotionPositionMode::Parent, arc: MotionPathArc::Unspecified,
            easing: None, x: Some(0.9), y: Some(0.0), width: None, height: None }] }];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.install_motion_position_key_pattern("motion", 0, 0, 0, 0, "selected", false));
    state.set_motion_progress("motion", 0.5);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let render = |ui: &mut Ui, state: &mut LayoutState| {
        ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x
    };
    let before = render(&mut ui, &mut state);
    assert!(state.set_motion_constraint_tag("motion", "moving", Some("selected")));
    assert_eq!(render(&mut ui, &mut state), before);
    assert!(state.rebuild_motion_trigger_targets("motion"));
    let after = render(&mut ui, &mut state);
    assert!(after > before + 50.0, "before {before}, after {after}");
    assert!(state.set_motion_constraint_tag("motion", "moving", Some("other")));
    assert!(state.rebuild_motion_trigger_targets("motion"));
    assert!((render(&mut ui, &mut state) - before).abs() < 0.001);
}

#[test]
fn rotational_swipe_uses_nested_and_root_centers_in_parent_coordinates() {
    use bhoo::android_xml::{Kind, MotionEasing, MotionPathArc, MotionSwipeDirection, MotionSwipeRelease, Node, Size, Visibility};
    for root_center in [false, true] {
    for invisible_wrapper in [false, true] {
    for anchor_kind in 0..3 {
    let nested_anchor = anchor_kind != 0;
    for rotating in [false, true] {
    if !rotating && !nested_anchor { continue; }
    let mut edge = fixture::first_transition();
    let original = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
    let center = Node { id: "nested_center", kind: Kind::View, text: "", width: Size::Dp(10.0), height: Size::Dp(10.0),
        margin: [10.0, 10.0, 0.0, 0.0], margin_relative: [None; 2], relative_rules: &[], children: &[], ..original };
    let wrapper = Node { id: "wrapper", kind: Kind::Frame, text: "", width: Size::Dp(100.0), height: Size::Dp(100.0),
        margin: [50.0, 40.0, 0.0, 0.0], margin_relative: [None; 2], children: Box::leak(Box::new([center])), ..original };
    let root = Box::leak(Box::new(Node { children: Box::leak(Box::new([wrapper])), ..*edge.start }));
    edge.start = root; edge.scene.end = root;
    edge.scene.easing = MotionEasing::Linear; edge.scene.path_arc = MotionPathArc::None;
    edge.scene.relative_targets = &[]; edge.scene.position_tracks = &[]; edge.scene.quantizers = &[];
    let mut swipe = edge.scene.swipe.unwrap();
    swipe.anchor = match anchor_kind { 1 => Some("nested_center"), 2 => Some("motion"), _ => None };
    swipe.rotation_center = Some(if root_center { "motion" } else { "nested_center" }); swipe.region = None; swipe.bounds = None;
    swipe.direction = if rotating { MotionSwipeDirection::Clockwise } else { MotionSwipeDirection::Right };
    swipe.threshold = 0.0; swipe.release = MotionSwipeRelease::Stop;
    edge.scene.swipe = Some(swipe);
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    if invisible_wrapper { state.visibility.insert("wrapper".into(), Visibility::Invisible); }
    let mut ui = Ui::default();
    let bounds = Rect { x: if root_center { 20.0 } else { 0.0 }, y: if root_center { 10.0 } else { 0.0 }, width: 348.0, height: 220.0 };
    let viewport = Rect { x: 0.0, y: 0.0, width: 400.0, height: 250.0 };
    let center = if root_center { [214.0, 130.0] } else { [15.0, 15.0] };
    let press = [center[0] + 30.0, center[1]];
    let moved = if rotating { [center[0], center[1] + 30.0] } else { [press[0] + 1.0, press[1]] };
    for (time, pointer, pressed) in [(1.0, None, false), (1.1, Some(press), true), (1.2, Some(moved), false)] {
        ui.frame(Input { time, pointer, pressed, ..Input::default() }, viewport, 0.0,
            |frame| { root.render(frame, bounds, &mut state); });
        if time == 1.0 && nested_anchor { state.set_motion_progress("motion", 0.25); }
    }
    let progress = state.motion_progress("motion");
    let expected = if nested_anchor { 1.0 } else { 0.25 };
    assert!((progress - expected).abs() < 0.01, "progress {progress}, nested anchor {nested_anchor}");
    }
    }
    }
    }
}

#[test]
fn wrap_content_parent_tracks_rotational_drag() {
    check_wrap_content_rotational_drag(false);
}

#[test]
fn wrap_content_parent_tracks_large_eased_rotational_drag() {
    check_wrap_content_rotational_drag(true);
}

fn check_wrap_content_rotational_drag(include_eased_large: bool) {
    use bhoo::android_xml::{Kind, MotionEasing, MotionPathArc, MotionPositionTrack, MotionQuantizer, MotionSwipeDirection, MotionSwipeRelease, Node, Size};
    for clockwise in [true, false] {
    for center_kind in 0..10 {
    let custom_center = center_kind == 1 || center_kind == 3 || center_kind >= 5;
    for eased_center in [false, true] {
    for anchored in [false, true] {
    for eased_scene in [false, true] {
    for initial_progress in [0.001, 0.25] {
    for large_drag in [false, true] {
    for both_wrap in [false, true] {
    for vertical_host in [false, true] {
    for seek_during_drag in [false, true] {
    for anchor_kind in 0..3 {
    if anchor_kind != 0 && !anchored { continue; }
    if anchor_kind == 1 && center_kind < 5 { continue; }
    if seek_during_drag && !include_eased_large { continue; }
    if include_eased_large && !(anchored && eased_scene && initial_progress == 0.001 && large_drag) { continue; }
    if eased_center && !custom_center { continue; }
    if center_kind >= 5 && eased_center { continue; }
    if center_kind == 3 && !anchored { continue; }
    if large_drag && (!anchored || initial_progress != 0.001) { continue; }
    if large_drag && eased_scene && !include_eased_large { continue; }
    let mut edge = fixture::first_transition();
    let child = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
    let endpoint = |width| {
        let mut children = vec![Node { width: Size::Dp(width), height: if both_wrap { Size::Dp(184.0 + (width - 50.0) * 0.4) } else { child.height }, ..child }];
        if custom_center {
            let center = Node { id: "center", kind: Kind::View, text: "", width: Size::Dp(10.0), height: Size::Dp(10.0),
                margin: [30.0 + if center_kind >= 5 { 0.0 } else { (width - 50.0) * 0.2 }, 50.0, 0.0, 0.0],
                margin_relative: [None; 2], relative_rules: &[], ..child };
            if center_kind >= 5 {
                let kind = match center_kind { 6 => Kind::Linear, 7 => Kind::Relative, 8 => Kind::ConstraintLayout, _ => Kind::Frame };
                let inner = Node { id: "center_parent", kind, text: "", width: Size::Dp(40.0), height: Size::Dp(80.0),
                    children: Box::leak(Box::new([center])), ..child };
                let parent = if center_kind == 9 { Node { id: "outer_center_parent", kind: Kind::Frame, text: "", width: Size::Dp(40.0), height: Size::Dp(80.0),
                    children: Box::leak(Box::new([inner])), ..child } } else { inner };
                children.push(parent);
            } else { children.push(center); }
        }
        Box::leak(Box::new(Node { width: Size::Wrap, height: if both_wrap { Size::Wrap } else { Size::Dp(200.0) },
            children: Box::leak(children.into_boxed_slice()), ..*edge.start })) as &'static Node
    };
    let start = endpoint(50.0);
    let end = endpoint(150.0);
    edge.start = start; edge.scene.end = end;
    edge.scene.easing = if eased_scene { MotionEasing::EaseIn } else { MotionEasing::Linear };
    edge.scene.path_arc = MotionPathArc::None;
    edge.scene.relative_targets = if center_kind == 3 { &[("moving", "center")] } else { &[] };
    edge.scene.stagger = if eased_center { 0.25 } else { 0.0 };
    edge.scene.position_tracks = if eased_center { &[MotionPositionTrack { target: "center", start_easing: Some(MotionEasing::EaseIn), linear: true, keys: &[] }] } else { &[] };
    edge.scene.quantizers = if eased_center { &[MotionQuantizer { target: "center", steps: 4, phase: 0.0, easing: None }] } else { &[] };
    let mut swipe = edge.scene.swipe.unwrap();
    swipe.anchor = match anchor_kind { 1 => Some("center"), 2 => Some("motion"), _ => anchored.then_some("moving") };
    swipe.rotation_center = match center_kind { 1 | 5..=9 => Some("center"), 2 => Some("missing"), 4 => Some("motion"), _ => None };
    if anchored { swipe.drag_scale = if initial_progress < 0.01 && !large_drag { 0.00001 } else { 0.02 }; }
    swipe.region = None; swipe.bounds = None;
    swipe.direction = if clockwise { MotionSwipeDirection::Clockwise } else { MotionSwipeDirection::Anticlockwise }; swipe.release = MotionSwipeRelease::Stop;
    edge.scene.swipe = Some(swipe);
    let observer = Node { id: "observer", text: "After", width: Size::Dp(20.0), height: Size::Dp(40.0),
        margin: [0.0; 4], margin_relative: [None; 2], relative_rules: &[], ..child };
    let parent = Box::leak(Box::new(Node { id: "host", kind: Kind::Linear, horizontal: !vertical_host,
        width: Size::Match, height: Size::Match, children: Box::leak(Box::new([*start, observer])), ..*start }));
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 240.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| { parent.render(frame, bounds, &mut state); });
    let baseline_rect = ui.semantics().iter().find(|node| &*node.label == "After").unwrap().bounds;
    let baseline = if vertical_host { baseline_rect.y } else { baseline_rect.x };
    state.set_motion_progress("motion", initial_progress);
    let (press, moved) = if custom_center { ([65.0, 55.0], [40.0, if clockwise { 90.0 } else { 20.0 }]) }
        else { ([65.0, 100.0], [40.0, if clockwise { 135.0 } else { 65.0 }]) };
    for (time, pointer, pressed) in [(1.1, press, true), (1.2, moved, false)] {
        ui.frame(Input { time, pointer: Some(pointer), pressed, ..Input::default() }, bounds, 0.0,
            |frame| { parent.render(frame, bounds, &mut state); });
        if pressed && seek_during_drag { state.set_motion_progress("motion", 0.02); }
    }
    let progress = state.motion_progress("motion");
    let actual_rect = ui.semantics().iter().find(|node| &*node.label == "After").unwrap().bounds;
    let actual = if vertical_host { actual_rect.y } else { actual_rect.x };
    let before_drag = if seek_during_drag { 0.02 } else { initial_progress };
    assert!((progress - before_drag).abs() > 0.000001, "progress {progress}, initial {before_drag}, anchored {anchored}, custom {custom_center}, eased {eased_center}");
    let position = if eased_scene { progress * progress } else { progress };
    let span = if vertical_host { if both_wrap { 40.0 } else { 0.0 } } else { 100.0 };
    assert!((actual - (baseline + span * position)).abs() < 0.1, "actual {actual}, progress {progress}, anchored {anchored}, custom {custom_center}, eased {eased_center}, scene {eased_scene}, vertical {vertical_host}, both {both_wrap}");
    ui.frame(Input { time: 1.3, pointer: Some(moved), released: true, ..Input::default() }, bounds, 0.0,
        |frame| { parent.render(frame, bounds, &mut state); });
    assert!((state.motion_progress("motion") - progress).abs() < 0.0001, "release changed stopped progress");
    let released_rect = ui.semantics().iter().find(|node| &*node.label == "After").unwrap().bounds;
    let released = if vertical_host { released_rect.y } else { released_rect.x };
    assert!((released - (baseline + span * position)).abs() < 0.1, "release size {released}, previous {actual}");
    }
    }
    }
    }
    }
    }
    }
    }
    }
    }
    }
}

#[test]
fn wrap_content_parent_tracks_linear_drag_with_nested_anchor() {
    use bhoo::android_xml::{Kind, MotionEasing, MotionPathArc, MotionSwipeDirection, MotionSwipeRelease, Node, Size};
    for anchor in ["nested_anchor", "motion"] {
    let mut edge = fixture::first_transition();
    let child = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
    let nested = Node { id: "nested_anchor", kind: Kind::View, width: Size::Dp(10.0), height: Size::Dp(10.0),
        text: "", relative_rules: &[], children: &[], ..child };
    let frame = Node { id: "anchor_parent", kind: Kind::Frame, width: Size::Dp(30.0), height: Size::Dp(30.0),
        text: "", children: Box::leak(Box::new([nested])), ..child };
    let endpoint = |width| Box::leak(Box::new(Node { width: Size::Wrap, height: Size::Dp(200.0),
        children: Box::leak(Box::new([Node { width: Size::Dp(width), ..child }, frame])), ..*edge.start })) as &'static Node;
    let start = endpoint(50.0); edge.start = start; edge.scene.end = endpoint(150.0);
    edge.scene.easing = MotionEasing::Linear; edge.scene.path_arc = MotionPathArc::None;
    edge.scene.stagger = 0.0; edge.scene.position_tracks = &[]; edge.scene.quantizers = &[];
    let mut swipe = edge.scene.swipe.unwrap();
    swipe.anchor = Some(anchor); swipe.direction = MotionSwipeDirection::Right; swipe.threshold = 0.0;
    swipe.region = None; swipe.bounds = None; swipe.release = MotionSwipeRelease::Stop;
    edge.scene.swipe = Some(swipe);
    let observer = Node { id: "observer", text: "After", width: Size::Dp(20.0), height: Size::Dp(40.0),
        margin: [0.0; 4], margin_relative: [None; 2], relative_rules: &[], ..child };
    let parent = Box::leak(Box::new(Node { id: "host", kind: Kind::Linear, horizontal: true,
        width: Size::Match, height: Size::Match, children: Box::leak(Box::new([*start, observer])), ..*start }));
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 240.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| { parent.render(frame, bounds, &mut state); });
    let baseline = ui.semantics().iter().find(|node| &*node.label == "After").unwrap().bounds.x;
    state.set_motion_progress("motion", 0.25);
    for (time, x, pressed) in [(1.1, 20.0, true), (1.2, 20.0025, false)] {
        ui.frame(Input { time, pointer: Some([x, 30.0]), pressed, ..Input::default() }, bounds, 0.0,
            |frame| { parent.render(frame, bounds, &mut state); });
    }
    let progress = state.motion_progress("motion");
    let actual = ui.semantics().iter().find(|node| &*node.label == "After").unwrap().bounds.x;
    assert!((progress - 0.5).abs() < 0.001, "progress {progress}");
    assert!((actual - (baseline + 100.0 * progress)).abs() < 0.1, "actual {actual}, progress {progress}");
    }
}

#[test]
fn wrap_content_parent_uses_displayed_position_when_deceleration_crosses_goal() {
    use bhoo::android_xml::{Kind, MotionEasing, MotionPathArc, MotionSwipeRelease, Node, Size};
    for vertical in [false, true] {
        let mut edge = fixture::first_transition();
        let child = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
        let endpoint = |length| Box::leak(Box::new(Node {
            width: if vertical { Size::Dp(60.0) } else { Size::Wrap },
            height: if vertical { Size::Wrap } else { Size::Dp(60.0) },
            children: Box::leak(Box::new([Node {
                width: if vertical { child.width } else { Size::Dp(length) },
                height: if vertical { Size::Dp(length) } else { child.height }, ..child
            }])), ..*edge.start
        })) as &'static Node;
        let start = endpoint(50.0);
        edge.start = start; edge.scene.end = endpoint(150.0);
        edge.scene.easing = MotionEasing::Linear; edge.scene.path_arc = MotionPathArc::None;
        edge.scene.stagger = 0.0; edge.scene.position_tracks = &[]; edge.scene.quantizers = &[];
        edge.scene.cycles = &[]; edge.scene.time_cycles = &[];
        let swipe = edge.scene.swipe.as_mut().unwrap();
        swipe.spring = None; swipe.max_acceleration = 1.0;
        let observer = Node { id: "observer", text: "After", width: Size::Dp(20.0), height: Size::Dp(40.0),
            margin: [0.0; 4], margin_relative: [None; 2], relative_rules: &[], ..child };
        let parent = Box::leak(Box::new(Node { id: "host", kind: Kind::Linear, horizontal: !vertical,
            width: Size::Match, height: Size::Match, children: Box::leak(Box::new([*start, observer])), ..*start }));
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 348.0 };
        ui.frame(Input { time: 0.0, ..Input::default() }, bounds, 0.0,
            |f| { parent.render(f, bounds, &mut state); });
        let baseline = ui.semantics().iter().find(|n| &*n.label == "After").unwrap().bounds;
        let baseline = if vertical { baseline.y } else { baseline.x };
        state.set_motion_progress("motion", 0.4);
        assert!(state.touch_animate_motion_to("motion", MotionSwipeRelease::Decelerate, 0.75, 1.0, 0.0));
        for time in [0.5, 1.0] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0,
                |f| { parent.render(f, bounds, &mut state); });
            assert!((state.motion_progress("motion") - 0.775).abs() < 0.0001);
            let actual = ui.semantics().iter().find(|n| &*n.label == "After").unwrap().bounds;
            let actual = if vertical { actual.y } else { actual.x };
            assert!((actual - baseline - 75.0).abs() < 0.1, "vertical {vertical}, time {time}: {actual}, baseline {baseline}");
        }
    }
}

#[test]
fn wrap_content_parent_tracks_spring_release_without_a_frame_lag() {
    use bhoo::android_xml::{Kind, MotionEasing, MotionPathArc, MotionPositionTrack, MotionQuantizer, MotionSpringConfig, MotionSwipeDirection, MotionSwipeRelease, MotionSwipeSide, Node, Size};
    for vertical in [false, true] {
    for both_wrap in [false, true] {
    for height in [60.0, 200.0] {
    for anchored in [false, true] {
    for eased_anchor in [false, true] {
    if eased_anchor && !anchored { continue; }
    let mut edge = fixture::first_transition();
    let child = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
    let endpoint = |length| Box::leak(Box::new(Node { width: if vertical && !both_wrap { Size::Dp(height) } else { Size::Wrap },
        height: if vertical || both_wrap { Size::Wrap } else { Size::Dp(height) },
        children: Box::leak(Box::new([Node { width: if vertical && !both_wrap { child.width } else { Size::Dp(length) },
            height: if vertical || both_wrap { Size::Dp(if both_wrap { length * 1.3 } else { length }) } else { child.height }, ..child }])), ..*edge.start })) as &'static Node;
    let start = endpoint(50.0);
    let end = endpoint(150.0);
    edge.start = start;
    edge.scene.end = end;
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.path_arc = MotionPathArc::None;
    edge.scene.stagger = 0.0;
    edge.scene.position_tracks = if eased_anchor { &[MotionPositionTrack { target: "moving", start_easing: Some(MotionEasing::EaseIn), linear: true, keys: &[] }] } else { &[] };
    edge.scene.quantizers = if eased_anchor { &[MotionQuantizer { target: "moving", steps: 4, phase: 0.0, easing: None }] } else { &[] };
    let mut swipe = edge.scene.swipe.unwrap();
    swipe.anchor = if anchored { Some("moving") } else { None };
    swipe.side = if vertical { MotionSwipeSide::Bottom } else { MotionSwipeSide::Right };
    swipe.direction = if vertical { MotionSwipeDirection::Down } else { MotionSwipeDirection::Right };
    swipe.region = None; swipe.bounds = None; swipe.release = MotionSwipeRelease::End;
    swipe.spring = Some(MotionSpringConfig { mass: 1.0, stiffness: 100.0, damping: 1.0, threshold: 0.001,
        bounce_start: false, bounce_end: false });
    edge.scene.swipe = Some(swipe);
    let observer = Node { id: "observer", text: "After", width: Size::Dp(20.0), height: Size::Dp(40.0),
        margin: [0.0; 4], margin_relative: [None; 2], relative_rules: &[], ..child };
    let parent = Box::leak(Box::new(Node { id: "host", kind: Kind::Linear, horizontal: !vertical,
        width: Size::Match, height: Size::Match, children: Box::leak(Box::new([*start, observer])), ..*start }));
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 348.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| { parent.render(frame, bounds, &mut state); });
    let baseline_rect = ui.semantics().iter().find(|node| &*node.label == "After").unwrap().bounds;
    let baseline = if vertical { baseline_rect.y } else { baseline_rect.x };
    let span = if vertical && both_wrap { 130.0 } else { 100.0 };
    state.set_motion_progress("motion", 0.25);
    for (time, x, pressed, released) in [(1.1, 5.0, true, false), (1.2, 40.0, false, false), (1.3, 45.0, false, true)] {
        ui.frame(Input { time, pointer: Some(if vertical { [30.0, x] } else { [x, 30.0] }), pressed, released, ..Input::default() }, bounds, 0.0,
            |frame| { parent.render(frame, bounds, &mut state); });
        if time == 1.2 {
            let rect = ui.semantics().iter().find(|node| &*node.label == "After").unwrap().bounds;
            let actual = if vertical { rect.y } else { rect.x };
            let expected = baseline + span * state.motion_progress("motion");
            assert!((actual - expected).abs() < 0.1, "vertical {vertical} both {both_wrap} fixed {height} anchored {anchored} eased {eased_anchor}: drag {actual}, expected {expected}");
        }
    }
    let released = state.motion_progress("motion");
    for time in [1.35, 1.4, 1.5] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { parent.render(frame, bounds, &mut state); });
        let progress = state.motion_progress("motion");
        let rect = ui.semantics().iter().find(|node| &*node.label == "After").unwrap().bounds;
        let x = if vertical { rect.y } else { rect.x };
        assert!((x - (baseline + span * progress)).abs() < 0.1, "time {time}: {x}, progress {progress}");
        if time == 1.35 { assert!((progress-released).abs() > 0.001 && progress < 1.0); }
    }
    }
    }
    }
    }
    }
}

#[test]
fn wrap_content_parent_respects_ignored_child_layout_requests() {
    use bhoo::android_xml::{Kind, MotionEasing, MotionLayoutPolicy, MotionPathArc, Node, Size};
    for (parent_direction, direction) in [(1, 0), (1, 2), (2, 1)] {
    for policy in [MotionLayoutPolicy::IgnoreRequest, MotionLayoutPolicy::HonorRequest] {
        let mut edge = fixture::first_transition();
        let child = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
        let root = Box::leak(Box::new(Node { width: Size::Wrap, height: Size::Dp(60.0), layout_direction: direction,
            children: Box::leak(Box::new([Node { width: Size::Wrap, text: "Short", ..child }])), ..*edge.start }));
        edge.start = root;
        edge.scene.end = root;
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.path_arc = MotionPathArc::None;
        edge.scene.position_tracks = &[];
        edge.scene.quantizers = &[];
        let observer = Node { id: "observer", text: "After", width: Size::Dp(20.0), height: Size::Dp(40.0),
            margin: [0.0; 4], margin_relative: [None; 2], relative_rules: &[], ..child };
        let parent = Box::leak(Box::new(Node { id: "host", kind: Kind::Linear, horizontal: true,
            width: Size::Match, height: Size::Match, layout_direction: parent_direction, children: Box::leak(Box::new([*root, observer])), ..*root }));
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        assert!(state.set_motion_layout_policy("motion", None, policy));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| { parent.render(frame, bounds, &mut state); });
        let before = ui.semantics().iter().find(|node| &*node.label == "After").unwrap().bounds.x;
        state.set_motion_progress("motion", 0.5);
        state.text.insert("moving".into(), "A substantially longer button label".into());
        ui.frame(Input { time: 1.1, ..Input::default() }, bounds, 0.0, |frame| { parent.render(frame, bounds, &mut state); });
        let during = ui.semantics().iter().find(|node| &*node.label == "After").unwrap().bounds.x;
        if policy == MotionLayoutPolicy::HonorRequest { assert!((during - before).abs() > 1.0); }
        else { assert!((during - before).abs() < 0.01, "before {before}, during {during}"); }
        let resized = Rect { width: 400.0, ..bounds };
        ui.frame(Input { time: 1.15, ..Input::default() }, resized, 0.0, |frame| { parent.render(frame, resized, &mut state); });
        let resized_x = ui.semantics().iter().find(|node| &*node.label == "After").unwrap().bounds.x;
        assert!((resized_x - before).abs() > 1.0, "{policy:?}: before {before}, resized {resized_x}");
        state.set_motion_progress("motion", 1.0);
        ui.frame(Input { time: 1.2, ..Input::default() }, bounds, 0.0, |frame| { parent.render(frame, bounds, &mut state); });
        let after = ui.semantics().iter().find(|node| &*node.label == "After").unwrap().bounds.x;
        assert!((after - before).abs() > 1.0);
    }
    }
}

#[test]
fn temporary_transition_wrap_parent_respects_layout_request_policy() {
    use bhoo::android_xml::{Kind, MotionLayoutPolicy, Node, Size};
    for (parent_direction, direction) in [(1, 0), (1, 2), (2, 1)] {
    for policy in [MotionLayoutPolicy::IgnoreRequest, MotionLayoutPolicy::CallMeasure, MotionLayoutPolicy::HonorRequest] {
        let mut edge = fixture::first_transition();
        let child = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
        let root = Box::leak(Box::new(Node { width: Size::Wrap, height: Size::Dp(60.0), layout_direction: direction,
            children: Box::leak(Box::new([Node { width: Size::Wrap, text: "Short", ..child }])), ..*edge.start }));
        edge.start = root;
        edge.scene.end = root;
        let observer = Node { id: "observer", text: "After", width: Size::Dp(20.0), height: Size::Dp(40.0),
            margin: [0.0; 4], margin_relative: [None; 2], relative_rules: &[], ..child };
        let parent = Box::leak(Box::new(Node { id: "host", kind: Kind::Linear, horizontal: true,
            width: Size::Match, height: Size::Match, layout_direction: parent_direction, children: Box::leak(Box::new([*root, observer])), ..*root }));
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        assert!(state.set_motion_layout_policy("motion", None, policy));
        state.set_motion_auto_transition_enabled("motion", false);
        let replacement = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(state.animate_motion_constraint_set("motion", edge.start_state, replacement, 1.0));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |f| { parent.render(f, bounds, &mut state); });
        let before = ui.semantics().iter().find(|n| &*n.label == "After").unwrap().bounds.x;
        state.text.insert("moving".into(), "A substantially longer button label".into());
        ui.frame(Input { time: 1.5, ..Input::default() }, bounds, 0.0, |f| { parent.render(f, bounds, &mut state); });
        let during = ui.semantics().iter().find(|n| &*n.label == "After").unwrap().bounds.x;
        if policy == MotionLayoutPolicy::HonorRequest { assert!((during - before).abs() > 1.0, "{policy:?} {direction}: {before} {during}"); }
        else { assert!((during - before).abs() < 0.01, "{policy:?} {direction}: {before} {during}"); }
        let resized = Rect { width: 400.0, ..bounds };
        ui.frame(Input { time: 1.6, ..Input::default() }, resized, 0.0, |f| { parent.render(f, resized, &mut state); });
        let refreshed = ui.semantics().iter().find(|n| &*n.label == "After").unwrap().bounds.x;
        assert!((refreshed - before).abs() > 1.0, "{policy:?} {direction}: {before} {refreshed}");
        ui.frame(Input { time: 2.0, ..Input::default() }, bounds, 0.0, |f| { parent.render(f, bounds, &mut state); });
        let after = ui.semantics().iter().find(|n| &*n.label == "After").unwrap().bounds.x;
        assert!((after - before).abs() > 1.0, "{policy:?} {direction}: {before} {after}");
    }
    }
}

#[test]
fn wrap_content_motionlayout_keeps_parent_size_when_retargeted_mid_transition() {
    use bhoo::android_xml::{Kind, MotionEasing, MotionPathArc, Node, Size};
    let mut first = fixture::first_transition();
    let child = *first.start.children.iter().find(|child| child.id == "moving").unwrap();
    let endpoint = |width| Box::leak(Box::new(Node { width: Size::Wrap, height: Size::Dp(60.0),
        children: Box::leak(Box::new([Node { width: Size::Dp(width), ..child }])), ..*first.start })) as &'static Node;
    let start = endpoint(50.0);
    let middle = endpoint(150.0);
    let end = endpoint(250.0);
    first.start = start;
    first.scene.end = middle;
    first.scene.easing = MotionEasing::Linear;
    first.scene.path_arc = MotionPathArc::None;
    first.scene.stagger = 0.0;
    first.scene.position_tracks = &[];
    first.scene.quantizers = &[];
    let mut second = first;
    second.id = "";
    second.end_state = "retargeted";
    second.scene.end = end;
    second.scene.duration = 1.0;
    let observer = Node { id: "observer", text: "After", width: Size::Dp(20.0), height: Size::Dp(40.0),
        margin: [0.0; 4], margin_relative: [None; 2], relative_rules: &[], ..child };
    let parent = Box::leak(Box::new(Node { id: "host", kind: Kind::Linear, horizontal: true,
        width: Size::Match, height: Size::Match, children: Box::leak(Box::new([*start, observer])), ..*start }));
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([first, second])));
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.5);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| { parent.render(frame, bounds, &mut state); });
    let original = ui.semantics().iter().find(|node| &*node.label == "After").unwrap().bounds.x;
    assert!(state.transition_motion_to_state("motion", "retargeted"));
    for (time, delta) in [(2.0, 0.0), (2.5, 75.0), (3.1, 150.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { parent.render(frame, bounds, &mut state); });
        let x = ui.semantics().iter().find(|node| &*node.label == "After").unwrap().bounds.x;
        assert!((x - original - delta).abs() < 0.1, "time {time}: {x}, original {original}");
    }
}

#[test]
fn wrap_content_motionlayout_interpolates_its_height_in_parent_layout() {
    use bhoo::android_xml::{Kind, MotionEasing, MotionPathArc, Node, Size};
    let mut edge = fixture::first_transition();
    let child = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
    let start = Box::leak(Box::new(Node { width: Size::Dp(200.0), height: Size::Wrap,
        children: Box::leak(Box::new([Node { height: Size::Dp(50.0), ..child }])), ..*edge.start }));
    let end = Box::leak(Box::new(Node { width: Size::Dp(200.0), height: Size::Wrap,
        children: Box::leak(Box::new([Node { height: Size::Dp(150.0), ..child }])), ..*edge.start }));
    edge.start = start;
    edge.scene.end = end;
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.path_arc = MotionPathArc::None;
    edge.scene.stagger = 0.0;
    edge.scene.position_tracks = &[];
    edge.scene.quantizers = &[];
    let observer = Node { id: "observer", text: "After", width: Size::Dp(20.0), height: Size::Dp(40.0),
        margin: [0.0; 4], margin_relative: [None; 2], relative_rules: &[], ..child };
    let parent = Box::leak(Box::new(Node { id: "host", kind: Kind::Linear, horizontal: false,
        width: Size::Match, height: Size::Match, children: Box::leak(Box::new([*start, observer])), ..*start }));
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 300.0 };
    let mut positions = Vec::new();
    for (time, progress) in [(1.0, 0.0), (2.0, 0.5), (3.0, 1.0)] {
        state.set_motion_progress("motion", progress);
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { parent.render(frame, bounds, &mut state); });
        positions.push(ui.semantics().iter().find(|node| &*node.label == "After").unwrap().bounds.y);
    }
    assert!((positions[1] - positions[0] - 50.0).abs() < 0.1, "{positions:?}");
    assert!((positions[2] - positions[1] - 50.0).abs() < 0.1, "{positions:?}");
}

#[test]
fn wrap_content_motionlayout_interpolates_its_width_in_parent_layout() {
    use bhoo::android_xml::{Kind, MotionEasing, MotionPathArc, Node, Size};
    let mut edge = fixture::first_transition();
    let child = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
    let start = Box::leak(Box::new(Node { width: Size::Wrap, height: Size::Dp(60.0),
        children: Box::leak(Box::new([Node { width: Size::Dp(50.0), ..child }])), ..*edge.start }));
    let end = Box::leak(Box::new(Node { width: Size::Wrap, height: Size::Dp(60.0),
        children: Box::leak(Box::new([Node { width: Size::Dp(150.0), ..child }])), ..*edge.start }));
    edge.start = start;
    edge.scene.end = end;
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.path_arc = MotionPathArc::None;
    edge.scene.stagger = 0.0;
    edge.scene.position_tracks = &[];
    edge.scene.quantizers = &[];
    let observer = Node { id: "observer", text: "After", width: Size::Dp(20.0), height: Size::Dp(40.0),
        margin: [0.0; 4], margin_relative: [None; 2], relative_rules: &[], ..child };
    let parent = Box::leak(Box::new(Node { id: "host", kind: Kind::Linear, horizontal: true,
        width: Size::Match, height: Size::Match, children: Box::leak(Box::new([*start, observer])), ..*start }));
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut positions = Vec::new();
    for (time, progress) in [(1.0, 0.0), (2.0, 0.5), (3.0, 1.0)] {
        state.set_motion_progress("motion", progress);
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { parent.render(frame, bounds, &mut state); });
        positions.push(ui.semantics().iter().find(|node| &*node.label == "After").unwrap().bounds.x);
    }
    assert!((positions[1] - positions[0] - 50.0).abs() < 0.1, "{positions:?}");
    assert!((positions[2] - positions[1] - 50.0).abs() < 0.1, "{positions:?}");
    state.set_motion_progress("motion", 0.0);
    state.play_motion("motion", true);
    for (time, progress, x) in [(4.0, 0.0, positions[0]), (4.35, 0.5, positions[1]), (4.7, 1.0, positions[2])] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { parent.render(frame, bounds, &mut state); });
        let actual = ui.semantics().iter().find(|node| &*node.label == "After").unwrap().bounds.x;
        assert!((state.motion_progress("motion") - progress).abs() < 0.001, "time {time}");
        assert!((actual - x).abs() < 0.1, "time {time}: {actual}, expected {x}");
    }
    state.set_motion_progress("motion", 0.25);
    for (time, x, pressed, released) in [(4.8, 5.0, false, false), (4.9, 5.0, true, false),
        (5.0, 40.0, false, false), (5.1, 45.0, false, true)] {
        ui.frame(Input { time, pointer: Some([x, 30.0]), pressed, released, ..Input::default() }, bounds, 0.0,
            |frame| { parent.render(frame, bounds, &mut state); });
    }
    assert!(state.motion_progress("motion") > 0.25);
    let released_progress = state.motion_progress("motion");
    for time in [5.2, 5.35, 5.5] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { parent.render(frame, bounds, &mut state); });
        let actual = ui.semantics().iter().find(|node| &*node.label == "After").unwrap().bounds.x;
        let expected = positions[0] + 100.0 * state.motion_progress("motion");
        if time == 5.2 { assert!(state.motion_progress("motion") < 1.0 && (state.motion_progress("motion") - released_progress).abs() > 0.001, "release did not advance gradually"); }
        assert!((actual - expected).abs() < 0.1, "release time {time}: {actual}, expected {expected}");
    }
    state.set_motion_progress("motion", 0.0);
    let mut replacement = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    replacement.child_mut("moving").unwrap().width = Size::Dp(150.0);
    assert!(state.animate_motion_constraint_set("motion", edge.start_state, replacement, 1.0));
    for (time, x) in [(6.0, positions[0]), (6.5, positions[1]), (7.1, positions[2])] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { parent.render(frame, bounds, &mut state); });
        let actual = ui.semantics().iter().find(|node| &*node.label == "After").unwrap().bounds.x;
        assert!((actual - x).abs() < 0.1, "replacement time {time}: {actual}, expected {x}");
    }
    assert!(state.reset_motion_constraint_set("motion", edge.start_state));
    state.set_motion_progress("motion", 0.0);
    let view = bhoo::android_xml::MotionViewTransition {
        id: "resize", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
        sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
        duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
        position_tracks: &[], time_cycles: &[], cycles: &[], custom_tracks: &[], keys: &[],
        path_arc: MotionPathArc::Unspecified, margins: [None; 6], width: Some(Size::Dp(150.0)),
        height: None, alpha: None, visibility: None,
    };
    state.install_motion_view_transitions("motion", Box::leak(Box::new([view])));
    assert!(state.run_motion_view_transition("motion", "resize"));
    for (time, x) in [(8.0, positions[0]), (8.5, positions[1]), (9.1, positions[2])] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { parent.render(frame, bounds, &mut state); });
        let actual = ui.semantics().iter().find(|node| &*node.label == "After").unwrap().bounds.x;
        assert!((actual - x).abs() < 0.1, "view transition time {time}: {actual}, expected {x}");
    }
    assert!(state.reset_motion_constraint_set("motion", edge.start_state));
    state.set_motion_progress("motion", 0.0);
    assert!(state.run_motion_view_transition("motion", "resize"));
    for time in [10.0, 10.5] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { parent.render(frame, bounds, &mut state); });
    }
    assert!(state.transition_motion_to_state("motion", edge.end_state));
    for (time, x) in [(11.0, positions[1]), (11.35, positions[1] + 25.0), (11.8, positions[2])] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { parent.render(frame, bounds, &mut state); });
        let actual = ui.semantics().iter().find(|node| &*node.label == "After").unwrap().bounds.x;
        assert!((actual - x).abs() < 0.1, "retarget time {time}: {actual}, expected {x}");
    }
}

#[test]
fn wrap_content_motionlayout_remeasures_when_endpoint_sizes_differ() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, Node, Size};
    for different in [false, true] {
        let mut edge = fixture::first_transition();
        let child = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
        let root = Box::leak(Box::new(Node { width: Size::Wrap,
            children: Box::leak(Box::new([Node { width: Size::Wrap, text: "Short", ..child }])), ..*edge.start }));
        let end = Box::leak(Box::new(Node { width: Size::Wrap,
            children: Box::leak(Box::new([Node { width: if different { Size::Dp(200.0) } else { Size::Wrap }, text: "Short", ..child }])), ..*edge.start }));
        edge.start = root;
        edge.scene.end = end;
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.path_arc = MotionPathArc::None;
        edge.scene.stagger = 0.0;
        edge.scene.position_tracks = &[];
        edge.scene.quantizers = &[];
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", 0.5);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let before = ui.semantics().iter().find(|node| &*node.label == "Short").unwrap().bounds.width;
        state.text.insert("moving".into(), "A substantially longer button label".into());
        ui.frame(Input { time: 1.1, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let after = ui.semantics().iter().find(|node| &*node.label == "A substantially longer button label").unwrap().bounds.width;
        if different { assert!(after > before + 1.0, "{before} {after}"); }
        else { assert!((after-before).abs() < 0.01, "{before} {after}"); }
    }
}

#[test]
fn temporary_transition_remeasures_wrap_parent_when_endpoint_sizes_differ() {
    use bhoo::android_xml::{Kind, MotionLayoutPolicy, Node, Size};
    for policy in [MotionLayoutPolicy::IgnoreRequest, MotionLayoutPolicy::CallMeasure, MotionLayoutPolicy::HonorRequest] {
        let mut edge = fixture::first_transition();
        let child = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
        let root = Box::leak(Box::new(Node { width: Size::Wrap, height: Size::Dp(60.0),
            children: Box::leak(Box::new([Node { width: Size::Wrap, text: "Short", ..child }])), ..*edge.start }));
        edge.start = root;
        edge.scene.end = root;
        let observer = Node { id: "observer", text: "After", width: Size::Dp(20.0), height: Size::Dp(40.0),
            margin: [0.0; 4], margin_relative: [None; 2], relative_rules: &[], ..child };
        let parent = Box::leak(Box::new(Node { id: "host", kind: Kind::Linear, horizontal: true,
            width: Size::Match, height: Size::Match, children: Box::leak(Box::new([*root, observer])), ..*root }));
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        assert!(state.set_motion_layout_policy("motion", None, policy));
        let mut replacement = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        replacement.child_mut("moving").unwrap().width = Size::Dp(200.0);
        assert!(state.animate_motion_constraint_set("motion", edge.start_state, replacement, 1.0));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for time in [1.0, 1.5] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { parent.render(f, bounds, &mut state); });
        }
        let before = ui.semantics().iter().find(|n| &*n.label == "After").unwrap().bounds.x;
        state.text.insert("moving".into(), "A substantially longer button label".into());
        ui.frame(Input { time: 1.5, ..Input::default() }, bounds, 0.0, |f| { parent.render(f, bounds, &mut state); });
        let after = ui.semantics().iter().find(|n| &*n.label == "After").unwrap().bounds.x;
        assert!(after > before + 1.0, "{policy:?}: {before} {after}");
    }
}

#[test]
fn temporary_transition_interpolates_initial_spline_value_in_wrap_parent() {
    use bhoo::android_xml::{Kind, MotionEasing, MotionPathArc, MotionViewTransition, Node, Size};
    let mut edge = fixture::first_transition();
    let child = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
    let root = Box::leak(Box::new(Node { width: Size::Wrap, height: Size::Dp(60.0),
        children: Box::leak(Box::new([Node { width: Size::Dp(100.0), text: "Moving", ..child }])), ..*edge.start }));
    edge.start = root;
    edge.scene.end = root;
    edge.scene.position_tracks = &[];
    edge.scene.quantizers = &[];
    edge.scene.child_path_arcs = &[];
    edge.scene.path_arc = MotionPathArc::None;
    let observer = Node { id: "observer", text: "After", width: Size::Dp(20.0), height: Size::Dp(40.0),
        margin: [0.0; 4], margin_relative: [None; 2], relative_rules: &[], ..child };
    let parent = Box::leak(Box::new(Node { id: "host", kind: Kind::Linear, horizontal: true,
        width: Size::Match, height: Size::Match, children: Box::leak(Box::new([*root, observer])), ..*root }));
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let view = MotionViewTransition { id: "resize_spline", target: "moving", targets: &["moving"],
        if_tag_set: None, if_tag_not_set: None, sets_tag: None, clears_tag: None, shared_value: None,
        easing: MotionEasing::Spline(&[0.2, 0.8]), duration: 1.0, up_duration: None, touch: None,
        independent: false, all_states: false, disabled: false, position_tracks: &[], time_cycles: &[],
        cycles: &[], custom_tracks: &[], keys: &[], path_arc: MotionPathArc::Unspecified,
        margins: [None; 6], width: Some(Size::Dp(200.0)), height: None, alpha: None, visibility: None };
    state.install_motion_view_transitions("motion", Box::leak(Box::new([view])));
    let mut trigger = *fixture::first_transition().scene.key_triggers.iter().find(|t| t.id == "marker_collision").unwrap();
    trigger.id = "spline_initial";
    trigger.threshold = 0.1;
    trigger.receiver = "";
    trigger.collision = None;
    trigger.view_transitions = [None; 3];
    let terminal = bhoo::android_xml::MotionKeyTrigger { id: "spline_terminal", threshold: 0.9, ..trigger };
    assert!(state.install_motion_view_key_triggers("motion", "resize_spline", Box::leak(Box::new([trigger, terminal]))));
    assert!(state.run_motion_view_transition("motion", "resize_spline"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 120.0), (1.5, 152.5), (2.0, 200.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| { parent.render(f, bounds, &mut state); });
        let moving = ui.semantics().iter().find(|n| &*n.label == "Moving").unwrap().bounds.width;
        let after = ui.semantics().iter().find(|n| &*n.label == "After").unwrap().bounds.x;
        assert!((moving - expected).abs() < 0.1 && (after - expected - 16.0).abs() < 0.1,
            "time {time}: moving {moving}, after {after}, expected {expected}");
        let events = state.take_motion_trigger_events();
        if time == 1.0 { assert!(events.iter().any(|e| e.trigger.id == "spline_initial" && e.positive), "{events:?}"); }
        if time == 2.0 { assert!(events.iter().any(|e| e.trigger.id == "spline_terminal" && e.positive), "{events:?}"); }
        if time == 1.0 {
            let velocity = state.motion_view_layout_velocity("motion", "moving", [1.0, 0.0], false).unwrap()[0];
            ui.frame(Input { time: 1.001, ..Input::default() }, bounds, 0.0, |f| { parent.render(f, bounds, &mut state); });
            let next_width = ui.semantics().iter().find(|n| &*n.label == "Moving").unwrap().bounds.width;
            let measured_velocity = (next_width - moving) / 0.001;
            assert!((velocity - measured_velocity).abs() < 1.0, "velocity {velocity}, measured {measured_velocity}");
        }
    }
    assert!(state.run_motion_view_transition("motion", "resize_spline"));
    ui.motion_preference = MotionPreference::Reduced;
    ui.frame(Input { time: 3.0, ..Input::default() }, bounds, 0.0, |f| { parent.render(f, bounds, &mut state); });
    assert!(state.take_motion_trigger_events().iter().any(|e| e.trigger.id == "spline_terminal" && e.positive));
}

#[test]
fn temporary_transition_respects_scene_layout_request_policy() {
    use bhoo::android_xml::{MotionLayoutPolicy, Node, Size};
    for policy in [MotionLayoutPolicy::IgnoreRequest, MotionLayoutPolicy::CallMeasure, MotionLayoutPolicy::HonorRequest] {
        let mut edge = fixture::first_transition();
        let child = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
        let root = Box::leak(Box::new(Node { children: Box::leak(Box::new([Node { width: Size::Wrap, text: "Short", ..child }])), ..*edge.start }));
        edge.start = root;
        edge.scene.end = root;
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        assert!(state.set_motion_layout_policy("motion", None, policy));
        // The temporary transition inherits the scene setting, not this edge.
        let edge_policy = if policy == MotionLayoutPolicy::HonorRequest { MotionLayoutPolicy::IgnoreRequest } else { MotionLayoutPolicy::HonorRequest };
        assert!(state.set_motion_layout_policy("motion", Some(0), edge_policy));
        let replacement = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(state.animate_motion_constraint_set("motion", edge.start_state, replacement, 1.0));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |f| { root.render(f, bounds, &mut state); });
        let before = ui.semantics().iter().find(|n| &*n.label == "Short").unwrap().bounds.width;
        state.text.insert("moving".into(), "A substantially longer button label".into());
        ui.frame(Input { time: 1.5, ..Input::default() }, bounds, 0.0, |f| { root.render(f, bounds, &mut state); });
        let during = ui.semantics().iter().find(|n| &*n.label == "A substantially longer button label").unwrap().bounds.width;
        if policy == MotionLayoutPolicy::HonorRequest { assert!(during > before + 1.0, "{policy:?}: {before} {during}"); }
        else { assert!((during - before).abs() < 0.01, "{policy:?}: {before} {during}"); }
        let resized = Rect { width: 400.0, ..bounds };
        ui.frame(Input { time: 1.6, ..Input::default() }, resized, 0.0, |f| { root.render(f, resized, &mut state); });
        let refreshed = ui.semantics().iter().find(|n| &*n.label == "A substantially longer button label").unwrap().bounds.width;
        assert!(refreshed > before + 1.0, "{policy:?}: resized {refreshed}, before {before}");
        ui.frame(Input { time: 2.0, ..Input::default() }, bounds, 0.0, |f| { root.render(f, bounds, &mut state); });
        let after = ui.semantics().iter().find(|n| &*n.label == "A substantially longer button label").unwrap().bounds.width;
        assert!(after > before + 1.0, "{policy:?}: {before} {after}");
    }
}

#[test]
fn swipe_anchor_uses_cached_geometry_when_layout_requests_are_ignored() {
    use bhoo::android_xml::{MotionEasing, MotionLayoutPolicy, MotionPathArc, MotionSwipeDirection, MotionSwipeRelease, MotionSwipeSide, Node, Size};
    let sample = |policy, change_text: bool| {
        let mut edge = fixture::first_transition();
        let child = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
        let start = Box::leak(Box::new(Node { children: Box::leak(Box::new([Node { width: Size::Wrap, text: "Short", ..child }])), ..*edge.start }));
        let end = Box::leak(Box::new(Node { children: Box::leak(Box::new([Node { width: Size::Dp(200.0), text: "Short", ..child }])), ..*edge.start }));
        edge.start = start;
        edge.scene.end = end;
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.path_arc = MotionPathArc::None;
        edge.scene.child_path_arcs = &[];
        edge.scene.position_tracks = &[];
        edge.scene.quantizers = &[];
        edge.scene.stagger = 0.0;
        let mut swipe = edge.scene.swipe.unwrap();
        swipe.anchor = Some("moving");
        swipe.side = MotionSwipeSide::Right;
        swipe.direction = MotionSwipeDirection::Right;
        swipe.threshold = 0.0;
        swipe.region = None;
        swipe.release = MotionSwipeRelease::Stop;
        edge.scene.swipe = Some(swipe);
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        assert!(state.set_motion_layout_policy("motion", None, policy));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", 0.3);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| { start.render(frame, bounds, &mut state); });
        if change_text { state.text.insert("moving".into(), "A substantially longer button label".into()); }
        for (time, x, pressed) in [(1.1, 30.0, true), (1.2, 60.0, false)] {
            ui.frame(Input { time, pointer: Some([x, 100.0]), pressed, ..Input::default() }, bounds, 0.0,
                |frame| { start.render(frame, bounds, &mut state); });
        }
        state.motion_progress("motion")
    };
    let baseline = sample(MotionLayoutPolicy::IgnoreRequest, false);
    let ignored = sample(MotionLayoutPolicy::IgnoreRequest, true);
    let honored = sample(MotionLayoutPolicy::HonorRequest, true);
    assert!((ignored-baseline).abs() < 0.001, "baseline {baseline}, ignored {ignored}");
    assert!((honored-baseline).abs() > 0.01, "baseline {baseline}, honored {honored}");
}

#[test]
fn inserted_transition_inherits_template_layout_request_policy() {
    use bhoo::android_xml::{MotionEasing, MotionLayoutPolicy, Node, Size};
    for template_policy in [Some(MotionLayoutPolicy::IgnoreRequest), Some(MotionLayoutPolicy::HonorRequest), None] {
        let mut edge = fixture::first_transition();
        let child = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
        let root = Box::leak(Box::new(Node { children: Box::leak(Box::new([Node { width: Size::Wrap, text: "Short", ..child }])), ..*edge.start }));
        edge.start = root;
        edge.scene.end = root;
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.stagger = 0.0;
        edge.scene.position_tracks = &[];
        edge.scene.quantizers = &[];
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        if let Some(policy) = template_policy {
            assert!(state.set_motion_layout_policy("motion", Some(0), policy));
            assert!(state.install_motion_transition_template("motion", None, 0));
        } else {
            assert!(state.set_motion_layout_policy("motion", None, MotionLayoutPolicy::HonorRequest));
        }
        let set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(state.insert_motion_constraint_set("motion", "runtime", edge.start_state, set));
        assert!(state.set_motion_transition_between("motion", "runtime", edge.end_state));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", 0.5);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let before = ui.semantics().iter().find(|node| &*node.label == "Short").unwrap().bounds.width;
        state.text.insert("moving".into(), "A substantially longer button label".into());
        ui.frame(Input { time: 1.1, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let after = ui.semantics().iter().find(|node| &*node.label == "A substantially longer button label").unwrap().bounds.width;
        if template_policy == Some(MotionLayoutPolicy::HonorRequest) { assert!(after > before); }
        else { assert!((after-before).abs() < 0.01); }
    }
}

#[test]
fn motion_layout_request_policies_control_endpoint_remeasurement() {
    use bhoo::android_xml::{MotionEasing, MotionLayoutPolicy, Node, Size};
    for policy in [Some(MotionLayoutPolicy::IgnoreRequest), Some(MotionLayoutPolicy::CallMeasure), Some(MotionLayoutPolicy::HonorRequest), None] {
        let mut edge = fixture::first_transition();
        let child = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
        let child = Node { width: Size::Wrap, text: "Short", ..child };
        let root = Box::leak(Box::new(Node { children: Box::leak(Box::new([child])), ..*edge.start }));
        edge.start = root;
        edge.scene.end = root;
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.stagger = 0.0;
        edge.scene.position_tracks = &[];
        edge.scene.quantizers = &[];
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        if let Some(policy) = policy { assert!(state.set_motion_layout_policy("motion", None, policy)); }
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", 0.5);
        state.play_motion("motion", true);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let before = ui.semantics().iter().find(|node| &*node.label == "Short").unwrap().bounds.width;
        state.text.insert("moving".into(), "A substantially longer button label".into());
        ui.frame(Input { time: 1.1, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let during = ui.semantics().iter().find(|node| &*node.label == "A substantially longer button label").unwrap().bounds.width;
        if policy == Some(MotionLayoutPolicy::HonorRequest) { assert!(during > before); }
        else { assert!((during - before).abs() < 0.01, "{policy:?}: {before} {during}"); }
        ui.text_metrics.normal = [0.8; 95];
        ui.text_metrics.medium = [0.8; 95];
        ui.frame(Input { time: 1.15, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let metrics_width = ui.semantics().iter().find(|node| &*node.label == "A substantially longer button label").unwrap().bounds.width;
        assert!(metrics_width > before, "{policy:?}: {before} {metrics_width}");
        let resized = Rect { width: 360.0, ..bounds };
        ui.frame(Input { time: 1.2, ..Input::default() }, resized, 0.0, |frame| { root.render(frame, resized, &mut state); });
        let resized_width = ui.semantics().iter().find(|node| &*node.label == "A substantially longer button label").unwrap().bounds.width;
        assert!(resized_width > before, "{policy:?}: {before} {resized_width}");
        ui.frame(Input { time: 2.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let after = ui.semantics().iter().find(|node| &*node.label == "A substantially longer button label").unwrap().bounds.width;
        assert!(after > before, "{policy:?}: {before} {after}");
    }
}

#[test]
fn motion_remeasures_wrap_content_after_text_change() {
    use bhoo::android_xml::{MotionEasing, MotionLayoutPolicy, Node, Size};
    let mut edge = fixture::first_transition();
    let child = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
    let child = Node { width: Size::Wrap, text: "Short", ..child };
    let root = Box::leak(Box::new(Node { children: Box::leak(Box::new([child])), ..*edge.start }));
    edge.start = root;
    edge.scene.end = root;
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.position_tracks = &[];
    edge.scene.quantizers = &[];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    assert!(state.set_motion_layout_policy("motion", None, MotionLayoutPolicy::HonorRequest));
    state.set_motion_auto_transition_enabled("motion", false);
    state.set_motion_progress("motion", 0.5);
    state.play_motion("motion", true);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    let before = ui.semantics().iter().find(|node| &*node.label == "Short").unwrap().bounds.width;
    state.text.insert("moving".into(), "A substantially longer button label".into());
    ui.frame(Input { time: 1.1, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    let after = ui.semantics().iter().find(|node| &*node.label == "A substantially longer button label").unwrap().bounds.width;
    assert!(after > before, "before {before}, after {after}");
    assert!(state.motion_progress("motion") > 0.5);
}

#[test]
fn quantizer_phase_applies_to_resting_endpoint_geometry() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionPositionTrack, MotionQuantizer};
    let mut edge = fixture::first_transition();
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.path_arc = MotionPathArc::None;
    edge.scene.child_path_arcs = &[];
    edge.scene.position_tracks = &[];
    edge.scene.relative_targets = &[];
    edge.scene.quantizers = &[];
    edge.scene.property_tracks = &[];
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut sample = |scene_edge, progress| {
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([scene_edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", progress);
        ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds
    };
    let start = sample(edge, 0.0);
    let end = sample(edge, 1.0);
    let phase_start = sample(edge, 0.125);
    let spline_start = sample(edge, 0.05);
    let eased_start = sample(edge, 0.2);
    let eased_end = sample(edge, 0.8);
    edge.scene.quantizers = &[MotionQuantizer { target: "moving", steps: 4, phase: 0.5, easing: Some(MotionEasing::Linear) }];
    let actual_start = sample(edge, 0.0);
    let actual_end = sample(edge, 1.0);
    assert!((actual_start.x - phase_start.x).abs() < 0.001, "{actual_start:?} != {phase_start:?}");
    assert!((actual_end.x - (end.x + (end.x - start.x) * 0.125)).abs() < 0.001, "{actual_end:?} start {start:?} end {end:?}");
    edge.scene.quantizers = &[MotionQuantizer { target: "moving", steps: 4, phase: 0.0, easing: Some(MotionEasing::Spline(&[0.2, 0.8])) }];
    let actual_start = sample(edge, 0.0);
    let actual_end = sample(edge, 1.0);
    assert!((actual_start.x - spline_start.x).abs() < 0.001, "{actual_start:?} != {spline_start:?}");
    assert!((actual_end.x - (end.x + (end.x - start.x) * 0.05)).abs() < 0.001, "{actual_end:?} start {start:?} end {end:?}");
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[MotionPositionTrack { target: "moving", start_easing: Some(MotionEasing::Spline(&[0.2, 0.8])), linear: true, keys: &[] }];
    let actual_start = sample(edge, 0.0);
    let actual_end = sample(edge, 1.0);
    assert!((actual_start.x - eased_start.x).abs() < 0.001, "{actual_start:?} != {eased_start:?}");
    assert!((actual_end.x - eased_end.x).abs() < 0.001, "{actual_end:?} != {eased_end:?}");
}

#[test]
fn nested_swipe_root_region_handles_scrolled_parent() {
    use bhoo::android_xml::{Kind, MotionSwipeDirection, MotionSwipeRelease, Size};
    let mut child = nested_fixture::LAYOUT.children[0].clone();
    child.height = Size::Dp(400.0);
    let mut outer = nested_fixture::LAYOUT.clone();
    outer.id = "outer_scroll";
    outer.kind = Kind::Scroll;
    outer.children = Box::leak(Box::new([child]));
    let outer = Box::leak(Box::new(outer));
    for region in [true, false] {
        let mut edge = fixture::first_transition();
        let mut swipe = edge.scene.swipe.unwrap();
        swipe.direction = MotionSwipeDirection::Up;
        swipe.anchor = None;
        swipe.threshold = 0.0;
        swipe.release = MotionSwipeRelease::Stop;
        swipe.region = region.then_some("motion");
        swipe.bounds = (!region).then_some("motion");
        edge.scene.swipe = Some(swipe);
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let commands = ui.frame(Input { pointer: Some([330.0, 100.0]), scroll: [0.0, 100.0], time: 1.0, ..Input::default() }, bounds, 0.0,
            |frame| { outer.render(frame, bounds, &mut state); });
        assert!(commands.iter().any(|command| matches!(command,
            DrawCommand::RoundedRect { bounds, color, .. } if *color == bhoo::Color(224, 135, 52, 255) && bounds.y < 20.0)),
            "parent did not scroll: {commands:?}");
        for (time, y, pressed) in [(2.0, 215.0, true), (2.1, 175.0, false)] {
            ui.frame(Input { pointer: Some([50.0, y]), time, pressed, ..Input::default() }, bounds, 0.0,
                |frame| { outer.render(frame, bounds, &mut state); });
        }
        assert!(state.motion_progress("motion") > 0.0, "region {region}");
    }
}

#[test]
fn nested_swipe_root_region_handles_transformed_parent() {
    use bhoo::android_xml::{MotionSwipeDirection, MotionSwipeRelease, RelativeRule, RULE_VIEW_TRANSFORM};
    for (transform, points) in [
        ("0,0,1,1,30,center,center", [[90.6311, 35.6795], [75.6311, 61.6603]]),
        ("0,0,0.5,0.5,0,center,center", [[137.0, 120.0], [137.0, 135.0]]),
    ] {
        let mut outer = nested_fixture::LAYOUT.clone();
        outer.id = "outer";
        outer.relative_rules = Box::leak(Box::new([RelativeRule { kind: RULE_VIEW_TRANSFORM, anchor: transform }]));
        let outer = Box::leak(Box::new(outer));
        for region in [true, false] {
            let mut edge = fixture::first_transition();
            let mut swipe = edge.scene.swipe.unwrap();
            swipe.direction = MotionSwipeDirection::Down;
            swipe.anchor = None;
            swipe.threshold = 0.0;
            swipe.release = MotionSwipeRelease::Stop;
            swipe.region = region.then_some("motion");
            swipe.bounds = (!region).then_some("motion");
            edge.scene.swipe = Some(swipe);
            let mut state = LayoutState::default();
            state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
            state.set_motion_auto_transition_enabled("motion", false);
            let mut ui = Ui::default();
            let viewport = Rect { x: 0.0, y: 0.0, width: 500.0, height: 300.0 };
            let parent = Rect { x: 40.0, y: 20.0, width: 348.0, height: 220.0 };
            for (index, point) in points.into_iter().enumerate() {
                ui.frame(Input { pointer: Some(point), time: 1.0 + index as f64 * 0.1, pressed: index == 0, ..Input::default() }, viewport, 0.0,
                    |frame| { outer.render(frame, parent, &mut state); });
            }
            assert!(state.motion_progress("motion") > 0.0, "transform {transform}, region {region}");
        }
    }
}

#[test]
fn nested_swipe_root_region_uses_immediate_parent_origin() {
    use bhoo::android_xml::{MotionSwipeDirection, MotionSwipeRelease};
    for region in [true, false] {
        let mut edge = fixture::first_transition();
        let mut swipe = edge.scene.swipe.unwrap();
        swipe.direction = MotionSwipeDirection::Down;
        swipe.anchor = None;
        swipe.threshold = 0.0;
        swipe.release = MotionSwipeRelease::Stop;
        swipe.region = region.then_some("motion");
        swipe.bounds = (!region).then_some("motion");
        edge.scene.swipe = Some(swipe);
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut ui = Ui::default();
        let viewport = Rect { x: 0.0, y: 0.0, width: 500.0, height: 300.0 };
        let parent = Rect { x: 40.0, y: 20.0, width: 348.0, height: 220.0 };
        for (time, y, pressed) in [(1.0, 60.0, true), (1.1, 100.0, false)] {
            ui.frame(Input { pointer: Some([50.0, y]), time, pressed, ..Input::default() }, viewport, 0.0,
                |frame| { nested_fixture::LAYOUT.render(frame, parent, &mut state); });
        }
        assert!(state.motion_progress("motion") > 0.0, "region {region}");
    }
}

#[test]
fn swipe_root_region_and_bounds_use_parent_relative_coordinates() {
    use bhoo::android_xml::{MotionSwipeDirection, MotionSwipeRelease};
    for (region, point_x, expected) in [(true, 50.0, false), (true, 100.0, true),
        (false, 50.0, false), (false, 100.0, true)] {
        let mut edge = fixture::first_transition();
        let mut swipe = edge.scene.swipe.unwrap();
        swipe.direction = MotionSwipeDirection::Down;
        swipe.anchor = None;
        swipe.threshold = 0.0;
        swipe.release = MotionSwipeRelease::Stop;
        swipe.region = region.then_some("motion");
        swipe.bounds = (!region).then_some("motion");
        edge.scene.swipe = Some(swipe);
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut ui = Ui::default();
        let viewport = Rect { x: 0.0, y: 0.0, width: 500.0, height: 300.0 };
        let bounds = Rect { x: 40.0, y: 20.0, width: 348.0, height: 220.0 };
        for (time, y, pressed) in [(1.0, 60.0, true), (1.1, 100.0, false)] {
            ui.frame(Input { pointer: Some([point_x, y]), time, pressed, ..Input::default() }, viewport, 0.0,
                |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        }
        assert_eq!(state.motion_progress("motion") > 0.0, expected, "region {region}, x {point_x}");
    }
}

#[test]
fn swipe_edge_selection_uses_key_eased_resting_region() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionPositionTrack, MotionQuantizer, MotionSwipeDirection};
    let mut horizontal = fixture::first_transition();
    horizontal.scene.easing = MotionEasing::Linear;
    horizontal.scene.stagger = 0.0;
    horizontal.scene.path_arc = MotionPathArc::None;
    horizontal.scene.child_path_arcs = &[];
    horizontal.scene.position_tracks = &[MotionPositionTrack { target: "moving", start_easing: Some(MotionEasing::Spline(&[0.8, 0.8])), linear: true, keys: &[] }];
    horizontal.scene.relative_targets = &[];
    horizontal.scene.quantizers = &[];
    let mut swipe = horizontal.scene.swipe.unwrap();
    swipe.direction = MotionSwipeDirection::Right;
    swipe.region = Some("moving");
    swipe.threshold = 1.0;
    horizontal.scene.swipe = Some(swipe);
    let mut vertical = horizontal;
    vertical.id = "vertical_eased";
    swipe.direction = MotionSwipeDirection::Down;
    vertical.scene.swipe = Some(swipe);
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (quantized, resize) in [(false, false), (false, true), (true, false), (true, true)] {
        if quantized {
            let quantizer = &[MotionQuantizer { target: "moving", steps: 1, phase: 0.0, easing: Some(MotionEasing::Spline(&[0.8, 0.8])) }];
            horizontal.scene.position_tracks = &[];
            horizontal.scene.quantizers = quantizer;
            vertical.scene.position_tracks = &[];
            vertical.scene.quantizers = quantizer;
        }
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([horizontal, vertical])));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut ui = Ui::default();
        for (time, y, pressed) in [(1.0, 110.0, true), (1.1, 135.0, false)] {
            let viewport = if resize && !pressed { Rect { width: 448.0, ..bounds } } else { bounds };
            ui.frame(Input { pointer: Some([280.0, y]), time, pressed, ..Input::default() }, viewport, 0.0,
                |frame| { fixture::LAYOUT.render(frame, viewport, &mut state); });
        }
        let events = state.take_motion_transition_events();
        assert!(events.iter().any(|event| event.transition == "vertical_eased"), "quantized {quantized}, resize {resize}: {events:?}");
    }
}

#[test]
fn swipe_edge_selection_uses_displayed_phased_region() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionQuantizer, MotionSwipeDirection};
    let mut horizontal = fixture::first_transition();
    horizontal.scene.easing = MotionEasing::Linear;
    horizontal.scene.stagger = 0.0;
    horizontal.scene.path_arc = MotionPathArc::None;
    horizontal.scene.child_path_arcs = &[];
    horizontal.scene.position_tracks = &[];
    horizontal.scene.relative_targets = &[];
    horizontal.scene.quantizers = &[MotionQuantizer { target: "moving", steps: 1, phase: 0.75, easing: None }];
    let mut swipe = horizontal.scene.swipe.unwrap();
    swipe.direction = MotionSwipeDirection::Right;
    swipe.region = Some("moving");
    swipe.threshold = 1.0;
    horizontal.scene.swipe = Some(swipe);
    let mut vertical = horizontal;
    vertical.id = "vertical_phased";
    swipe.direction = MotionSwipeDirection::Down;
    vertical.scene.swipe = Some(swipe);
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([horizontal, vertical])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, y, pressed) in [(1.0, 110.0, true), (1.1, 135.0, false)] {
        ui.frame(Input { pointer: Some([300.0, y]), time, pressed, ..Input::default() }, bounds, 0.0,
            |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
    }
    let events = state.take_motion_transition_events();
    assert!(events.iter().any(|event| event.transition == "vertical_phased"), "{events:?}");
    assert!(state.motion_progress("motion") > 0.0);
}

#[test]
fn swipe_edge_selection_resolves_phased_region_after_resize() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionQuantizer, MotionSwipeDirection};
    let mut horizontal = fixture::first_transition();
    horizontal.scene.easing = MotionEasing::Linear;
    horizontal.scene.stagger = 0.0;
    horizontal.scene.path_arc = MotionPathArc::None;
    horizontal.scene.child_path_arcs = &[];
    horizontal.scene.position_tracks = &[];
    horizontal.scene.relative_targets = &[];
    horizontal.scene.quantizers = &[MotionQuantizer { target: "moving", steps: 1, phase: 0.75, easing: None }];
    let mut swipe = horizontal.scene.swipe.unwrap();
    swipe.direction = MotionSwipeDirection::Right;
    swipe.region = Some("moving");
    swipe.threshold = 1.0;
    horizontal.scene.swipe = Some(swipe);
    let mut vertical = horizontal;
    vertical.id = "vertical_phased";
    swipe.direction = MotionSwipeDirection::Down;
    vertical.scene.swipe = Some(swipe);
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([horizontal, vertical])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, y, pressed) in [(1.0, 110.0, true), (1.1, 135.0, false)] {
        let viewport = if pressed { bounds } else { Rect { width: 448.0, ..bounds } };
        ui.frame(Input { pointer: Some([300.0, y]), time, pressed, ..Input::default() }, viewport, 0.0,
            |frame| { fixture::LAYOUT.render(frame, viewport, &mut state); });
    }
    let events = state.take_motion_transition_events();
    assert!(events.iter().any(|event| event.transition == "vertical_phased"), "{events:?}");
    assert!(state.motion_progress("motion") > 0.0);
}

#[test]
fn responsive_variant_negative_and_reversed_limits_select_expected_layout() {
    use bhoo::android_xml::MotionStateVariant;
    for (limits, expected) in [([Some(-10.0), None, None, None], 64.0),
        ([Some(500.0), None, Some(300.0), None], 16.0)] {
        let mut edge = fixture::transition("responsive_expand");
        edge.start_variants = Box::leak(Box::new([MotionStateVariant { limits }]));
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
        assert!((x - expected).abs() < 0.01, "limits {limits:?}: {x}");
    }
}

#[test]
fn responsive_variant_thresholds_preserve_px_and_sp_units() {
    use bhoo::android_xml::MotionDimensionUnit;
    for (unit, threshold) in [(MotionDimensionUnit::Px, 400.0), (MotionDimensionUnit::Sp, 1200.0)] {
        let mut state = LayoutState::default();
        state.density = 2.0;
        state.font_scale = 1.5;
        fixture::install_motion_scenes(&mut state);
        state.set_motion_auto_transition_enabled("motion", false);
        state.install_motion_variant_units("motion", "responsive", &[[unit, MotionDimensionUnit::Dp, MotionDimensionUnit::Dp, MotionDimensionUnit::Dp]]);
        assert!(state.select_motion_transition("motion", "responsive_expand"));
        let mut ui = Ui::default();
        for (width, expected) in [(threshold - 1.0, 32.0), (threshold, 128.0)] {
            let bounds = Rect { x: 0.0, y: 0.0, width, height: 440.0 };
            ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
            let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
            assert!((x - expected).abs() < 0.01, "{unit:?} width {width}: {x}");
        }
    }
}

#[test]
fn static_constraint_limits_keep_pixel_and_font_units_during_motion() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, Node, RelativeRule, Size, RULE_CONSTRAINT_END_TO_END, RULE_CONSTRAINT_SIZE_BOUNDS};
    for (limit, expected_initial, expected_rescaled) in [("120px", 120.0, 120.0), ("40sp", 120.0, 320.0)] {
        let mut edge = fixture::first_transition();
        let mut children = edge.start.children.to_vec();
        let moving = children.iter_mut().find(|child| child.id == "moving").unwrap();
        moving.width = Size::Dp(0.0);
        let mut rules = moving.relative_rules.to_vec();
        rules.push(RelativeRule { kind: RULE_CONSTRAINT_END_TO_END, anchor: "parent" });
        let encoded = Box::leak(format!("0,0|0,{limit},0,0").into_boxed_str());
        rules.push(RelativeRule { kind: RULE_CONSTRAINT_SIZE_BOUNDS, anchor: encoded });
        moving.relative_rules = Box::leak(rules.into_boxed_slice());
        let root = Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*edge.start }));
        edge.start = root;
        edge.scene.end = root;
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.path_arc = MotionPathArc::None;
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.position_tracks = &[];
        let mut state = LayoutState::default();
        state.density = 2.0;
        state.font_scale = 1.5;
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 800.0, height: 440.0 };
        for (density, font_scale, expected) in [(2.0, 1.5, expected_initial), (4.0, 2.0, expected_rescaled)] {
            state.density = density;
            state.font_scale = font_scale;
            state.set_motion_progress("motion", 0.5);
            ui.frame(Input::default(), bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
            let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
            assert!((width - expected).abs() < 0.01, "{limit} at density {density}: {width} vs {expected}");
        }
    }
}

#[test]
fn endpoint_and_cycle_path_rotation_use_androidx_tangent_for_resizing() {
    use bhoo::android_xml::{MotionCustomValue, MotionCycleKey, MotionCycleTrack, MotionEasing, MotionPathArc, MotionProperty, MotionPropertyTrack, MotionWave};
    let mut edge = fixture::first_transition();
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.path_arc = MotionPathArc::None;
    edge.scene.child_path_arcs = &[];
    edge.scene.position_tracks = &[];
    edge.scene.quantizers = &[];
    edge.scene.relative_targets = &[];
    edge.scene.path_rotations = &[("moving", 0.0, 0.0)];
    edge.scene.property_tracks = &[];
    edge.scene.time_cycles = &[];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut endpoints = Vec::new();
    for progress in [0.0, 1.0] {
        state.set_motion_progress("motion", progress);
        ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        endpoints.push(ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds);
    }
    let (a, b) = (endpoints[0], endpoints[1]);
    let center_angle = (b.y + b.height * 0.5 - a.y - a.height * 0.5)
        .atan2(b.x + b.width * 0.5 - a.x - a.width * 0.5);
    let corner_angle = (b.y - a.y).atan2(b.x - a.x);
    assert!((center_angle - corner_angle).abs() > 0.01);
    for (mode, expected) in [(0, center_angle), (1, corner_angle), (2, corner_angle), (3, corner_angle)] {
        let cycle = MotionCycleTrack { target: "moving", property: MotionProperty::PathRotate,
            wave: MotionWave::Sin, linear: true, keys: &[MotionCycleKey { progress: 0.5,
                amplitude: MotionCustomValue::Float(0.0), period: 1.0, offset: 0.0, phase: 0.0 }] };
        edge.scene.cycles = if mode == 2 { Box::leak(Box::new([cycle])) } else { &[] };
        edge.scene.time_cycles = if mode == 3 { Box::leak(Box::new([cycle])) } else { &[] };
        edge.scene.property_tracks = if mode == 1 { &[MotionPropertyTrack { target: "moving", property: MotionProperty::PathRotate,
            linear: true, keys: &[(0.0, 0.0), (1.0, 0.0)] }] } else { &[] };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        state.set_motion_progress("motion", 0.5);
        let commands = ui.frame(Input::default(), bounds, 0.0, |frame| { fixture::LAYOUT.render(frame, bounds, &mut state); });
        assert!(commands.iter().any(|command| matches!(command, DrawCommand::PushTransform { rotation_rad, .. }
            if (*rotation_rad - expected).abs() < 0.002)), "mode {mode}: expected {expected}");
    }
}

#[test]
fn stateful_view_transition_animates_constrained_wrap_override() {
    use bhoo::android_xml::{Kind, MotionEasing, MotionPathArc, MotionSizeBound, MotionSizeValue, MotionViewTransition, Node, RelativeRule, Size, RULE_CONSTRAINT_END_TO_END};
    const LABEL: &str = "A deliberately long line that naturally extends far beyond the available width of this layout, to test constrained wrapping during a transition.";
    let mut edge = fixture::first_transition();
    let mut children = edge.start.children.to_vec();
    let moving = children.iter_mut().find(|child| child.id == "moving").unwrap();
    moving.kind = Kind::Text;
    moving.text = LABEL;
    moving.width = Size::Wrap;
    moving.clickable = true;
    let mut rules = moving.relative_rules.to_vec();
    rules.push(RelativeRule { kind: RULE_CONSTRAINT_END_TO_END, anchor: "parent" });
    moving.relative_rules = Box::leak(rules.into_boxed_slice());
    let root = Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*edge.start }));
    edge.start = root;
    edge.scene.end = root;
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[];
    edge.scene.path_rotations = &[];
    edge.scene.property_tracks = &[];
    edge.scene.pivot_targets = &[];
    let transition = MotionViewTransition {
        id: "constrain", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
        sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
        duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
        position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
        path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None,
    };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.install_motion_view_size_delta("motion", "constrain", &[(MotionSizeBound::ConstrainedWidth, MotionSizeValue::Constrained(true))]));
    assert!(!state.install_motion_view_size_delta("motion", "invalid", &[(MotionSizeBound::WidthMax, MotionSizeValue::Constrained(true))]));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input { time: 0.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    let natural = ui.semantics().iter().find(|node| &*node.label == LABEL).unwrap().bounds.width;
    assert!(natural > 332.0, "{natural}");
    assert!(state.run_motion_view_transition("motion", "constrain"));
    for time in [1.0, 1.5, 2.1] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let width = ui.semantics().iter().find(|node| &*node.label == LABEL).unwrap().bounds.width;
        if time == 1.0 { assert_eq!(width, natural); }
        if time == 1.5 {
            // Semantics are clipped to the viewport; the two point velocities
            // reveal the changing, potentially wider-than-viewport layout rect.
            let left = state.motion_view_layout_velocity("motion", "moving", [0.0, 0.0], true).unwrap()[0];
            let right = state.motion_view_layout_velocity("motion", "moving", [1.0, 0.0], true).unwrap()[0];
            assert!(right - left < -100.0, "width derivative {}", right - left);
        }
        if time == 2.1 { assert!((width - 332.0).abs() < 0.05, "final width {width}"); }
    }
    let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    assert!(!set.set_constraint_size_bound("moving", MotionSizeBound::ConstrainedWidth, Some(MotionSizeValue::Wrap)));
    assert!(set.set_constraint_size_bound("moving", MotionSizeBound::ConstrainedWidth, Some(MotionSizeValue::Constrained(false))));
    assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
    ui.frame(Input { time: 3.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    let width = ui.semantics().iter().find(|node| &*node.label == LABEL).unwrap().bounds.width;
    assert_eq!(width, natural);
    let mut all = LayoutState::default();
    all.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    all.install_motion_view_transitions("motion", Box::leak(Box::new([MotionViewTransition { all_states: true, ..transition }])));
    all.set_motion_auto_transition_enabled("motion", false);
    assert!(all.install_motion_view_size_delta("motion", "constrain", &[(MotionSizeBound::ConstrainedWidth, MotionSizeValue::Constrained(true))]));
    assert!(all.run_motion_view_transition("motion", "constrain"));
    assert!(all.set_motion_state("motion", edge.end_state));
    ui.frame(Input { time: 4.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut all); });
    let width = ui.semantics().iter().find(|node| &*node.label == LABEL).unwrap().bounds.width;
    assert!((width - 332.0).abs() < 0.05, "all-states width {width}");
}

#[test]
fn stateful_view_transition_animates_match_constraint_default_mode() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionSizeBound, MotionSizeMode, MotionSizeValue, MotionViewTransition, Node, RelativeRule, Size, RULE_CONSTRAINT_DEFAULT_SIZE, RULE_CONSTRAINT_END_TO_END, RULE_CONSTRAINT_WIDTH_PERCENT};
    let mut edge = fixture::first_transition();
    let mut children = edge.start.children.to_vec();
    let moving = children.iter_mut().find(|child| child.id == "moving").unwrap();
    moving.width = Size::Dp(0.0);
    let mut rules = moving.relative_rules.to_vec();
    rules.extend([
        RelativeRule { kind: RULE_CONSTRAINT_END_TO_END, anchor: "parent" },
        RelativeRule { kind: RULE_CONSTRAINT_WIDTH_PERCENT, anchor: "0.25" },
        RelativeRule { kind: RULE_CONSTRAINT_DEFAULT_SIZE, anchor: "spread,spread" },
    ]);
    moving.relative_rules = Box::leak(rules.into_boxed_slice());
    let root = Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*edge.start }));
    edge.start = root;
    edge.scene.end = root;
    edge.scene.easing = MotionEasing::Linear;
    edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[];
    edge.scene.position_tracks = &[];
    edge.scene.path_rotations = &[];
    edge.scene.property_tracks = &[];
    edge.scene.pivot_targets = &[];
    let transition = MotionViewTransition {
        id: "mode", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
        sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
        duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
        position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
        path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None,
    };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.install_motion_view_size_delta("motion", "mode", &[(MotionSizeBound::WidthDefault, MotionSizeValue::Default(MotionSizeMode::Percent))]));
    assert!(!state.install_motion_view_size_delta("motion", "invalid", &[(MotionSizeBound::WidthDefault, MotionSizeValue::Constrained(true))]));
    assert!(state.run_motion_view_transition("motion", "mode"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 332.0), (1.5, 209.5), (2.1, 87.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        assert!((width - expected).abs() < 0.01, "time {time}: {width} vs {expected}");
    }
    let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    assert!(set.set_constraint_size_bound("moving", MotionSizeBound::WidthDefault, Some(MotionSizeValue::Default(MotionSizeMode::Spread))));
    assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
    ui.frame(Input { time: 3.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
    assert!((width - 332.0).abs() < 0.01);
    let mut all = LayoutState::default();
    all.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    all.install_motion_view_transitions("motion", Box::leak(Box::new([MotionViewTransition { all_states: true, ..transition }])));
    all.set_motion_auto_transition_enabled("motion", false);
    assert!(all.install_motion_view_size_delta("motion", "mode", &[(MotionSizeBound::WidthDefault, MotionSizeValue::Default(MotionSizeMode::Percent))]));
    assert!(all.run_motion_view_transition("motion", "mode"));
    assert!(all.set_motion_state("motion", edge.end_state));
    ui.frame(Input { time: 4.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut all); });
    let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
    assert!((width - 87.0).abs() < 0.01);
}

#[test]
fn stateful_view_transition_animates_chain_weight_and_style() {
    use bhoo::android_xml::{MotionChainStyle, MotionEasing, MotionPathArc, MotionSizeBound, MotionSizeValue, MotionViewTransition, Node, RelativeRule, Size,
        RULE_CONSTRAINT_START_TO_START, RULE_CONSTRAINT_START_TO_END, RULE_CONSTRAINT_END_TO_START, RULE_CONSTRAINT_END_TO_END, RULE_CONSTRAINT_H_WEIGHT};
    for weighted in [true, false] {
        let mut edge = fixture::first_transition();
        let mut moving = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
        let mut marker = *edge.start.children.iter().find(|child| child.id == "marker").unwrap();
        moving.margin = [0.0; 4]; moving.margin_relative = [None; 2];
        marker.margin = [0.0; 4]; marker.margin_relative = [None; 2];
        if weighted { moving.width = Size::Dp(0.0); marker.width = Size::Dp(0.0); }
        moving.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" },
            RelativeRule { kind: RULE_CONSTRAINT_END_TO_START, anchor: "marker" },
            RelativeRule { kind: RULE_CONSTRAINT_H_WEIGHT, anchor: "1" }];
        marker.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_END, anchor: "moving" },
            RelativeRule { kind: RULE_CONSTRAINT_END_TO_END, anchor: "parent" },
            RelativeRule { kind: RULE_CONSTRAINT_H_WEIGHT, anchor: "1" }];
        let root = Box::leak(Box::new(Node { children: Box::leak(vec![moving, marker].into_boxed_slice()), ..*edge.start }));
        edge.start = root;
        edge.scene.end = root;
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.position_tracks = &[];
        edge.scene.path_rotations = &[];
        edge.scene.property_tracks = &[];
        edge.scene.pivot_targets = &[];
        let transition = MotionViewTransition { id: "chain", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
            sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
            duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
            position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
            path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let (bound, value) = if weighted { (MotionSizeBound::HorizontalWeight, MotionSizeValue::Weight(3.0)) }
            else { (MotionSizeBound::HorizontalChainStyle, MotionSizeValue::ChainStyle(MotionChainStyle::Packed)) };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
        state.set_motion_auto_transition_enabled("motion", false);
        assert!(state.install_motion_view_size_delta("motion", "chain", &[(bound, value)]));
        assert!(state.run_motion_view_transition("motion", "chain"));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for (time, weight_width, style_x) in [(1.0,174.0,206.0/3.0),(1.5,217.5,(206.0/3.0+103.0)/2.0),(2.1,261.0,103.0)] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
            let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
            let (actual, expected) = if weighted { (rect.width, weight_width) } else { (rect.x, style_x) };
            assert!((actual - expected).abs() < 0.02, "weighted {weighted} time {time}: {rect:?} vs {expected}");
        }
        let mut all = LayoutState::default();
        all.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        all.install_motion_view_transitions("motion", Box::leak(Box::new([MotionViewTransition { all_states: true, ..transition }])));
        all.set_motion_auto_transition_enabled("motion", false);
        assert!(all.install_motion_view_size_delta("motion", "chain", &[(bound, value)]));
        assert!(all.run_motion_view_transition("motion", "chain"));
        assert!(all.set_motion_state("motion", edge.end_state));
        ui.frame(Input { time: 2.5, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut all); });
        let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
        let (actual, expected) = if weighted { (rect.width, 261.0) } else { (rect.x, 103.0) };
        assert!((actual - expected).abs() < 0.02, "all-states {weighted}: {rect:?}");
        if weighted {
            let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
            assert!(!set.set_constraint_size_bound("moving", bound, Some(MotionSizeValue::Weight(f32::NAN))));
            assert!(set.set_constraint_size_bound("moving", bound, Some(MotionSizeValue::Weight(0.0))));
            assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
            ui.frame(Input { time: 3.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
            let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
            assert_eq!(width, 0.0);
        }
    }
}

#[test]
fn weighted_physical_chain_with_gone_members_matches_androidx() {
    use bhoo::android_xml::{MotionEasing, Node, RelativeRule, Size, Visibility, RULE_CHAIN_STYLE_H,
        RULE_CONSTRAINT_PHYS_FLAGS, RULE_CONSTRAINT_H_WEIGHT, RULE_CONSTRAINT_GONE_MARGINS,
        RULE_CONSTRAINT_START_TO_START, RULE_CONSTRAINT_START_TO_END, RULE_CONSTRAINT_END_TO_START, RULE_CONSTRAINT_END_TO_END};
    for rtl in [false, true] {
        for style in ["spread", "spread_inside", "packed"] {
            for gone in [-1, 0, 1] {
                let mut edge = fixture::first_transition();
                let base = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
                let make = |id, label, index, rules: Vec<RelativeRule>| {
                    let mut rules = rules;
                    rules.extend([RelativeRule { kind: RULE_CONSTRAINT_PHYS_FLAGS, anchor: "11" },
                        RelativeRule { kind: RULE_CHAIN_STYLE_H, anchor: style },
                        RelativeRule { kind: RULE_CONSTRAINT_H_WEIGHT, anchor: if index == 0 { "1" } else { "3" } },
                        RelativeRule { kind: RULE_CONSTRAINT_GONE_MARGINS, anchor: if index == 0 { "-1,-1,13,-1,-1,-1" } else { "14,-1,-1,-1,-1,-1" } }]);
                    Node { id, text: label, width: Size::Dp(0.0), margin: if index == 0 { [11.0,0.0,10.0,0.0] } else { [20.0,0.0,12.0,0.0] },
                        margin_relative: [None;2], visibility: if gone == index { Visibility::Gone } else { Visibility::Visible },
                        relative_rules: Box::leak(rules.into_boxed_slice()), ..base }
                };
                let a = make("a", "Weighted A", 0, vec![RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" }, RelativeRule { kind: RULE_CONSTRAINT_END_TO_START, anchor: "b" }]);
                let b = make("b", "Weighted B", 1, vec![RelativeRule { kind: RULE_CONSTRAINT_START_TO_END, anchor: "a" }, RelativeRule { kind: RULE_CONSTRAINT_END_TO_END, anchor: "parent" }]);
                let root = Box::leak(Box::new(Node { children: Box::leak(vec![a,b].into_boxed_slice()), ..*edge.start }));
                edge.start = root; edge.scene.end = root; edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0;
                edge.scene.quantizers = &[]; edge.scene.position_tracks = &[]; edge.scene.path_rotations = &[]; edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
                let mut state = LayoutState::default(); state.rtl = rtl;
                state.install_motion_transitions("motion", Box::leak(Box::new([edge]))); state.set_motion_auto_transition_enabled("motion", false);
                let mut ui = Ui::default(); let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
                ui.frame(Input::default(), bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
                let expected = match gone { -1 => [(11.0,74.0),(115.0,221.0)], 0 => [(0.0,0.0),(14.0,322.0)], _ => [(11.0,324.0),(348.0,0.0)] };
                for (i,label) in ["Weighted A", "Weighted B"].into_iter().enumerate() {
                    if gone == i as i32 { continue; }
                    let rect = ui.semantics().iter().find(|node| &*node.label == label).unwrap().bounds;
                    assert!((rect.x-expected[i].0).abs()<0.51 && (rect.width-expected[i].1).abs()<0.51,
                        "rtl {rtl} style {style} gone {gone}: {rect:?}, expected {:?}", expected[i]);
                }
                if gone == 0 {
                    let mut end = state.clone_motion_constraint_set("motion", edge.end_state).unwrap();
                    end.child_mut("a").unwrap().visibility = Visibility::Visible;
                    assert!(state.update_motion_constraint_set("motion", edge.end_state, end));
                    state.set_motion_progress("motion", 0.5);
                    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
                    let rect = ui.semantics().iter().find(|node| &*node.label == "Weighted B").unwrap().bounds;
                    assert!((rect.x - 64.375).abs() < 0.02 && (rect.width - 271.625).abs() < 0.02,
                        "rtl {rtl} style {style} midpoint: {rect:?}");
                }
            }
        }
    }
}

#[test]
fn weighted_chain_handles_undefined_and_mixed_weights() {
    use bhoo::android_xml::{MotionChainStyle, MotionEasing, MotionSizeBound, MotionSizeValue, Node, RelativeRule, Size,
        RULE_CONSTRAINT_START_TO_START, RULE_CONSTRAINT_START_TO_END, RULE_CONSTRAINT_END_TO_START, RULE_CONSTRAINT_END_TO_END};
    let mut edge = fixture::first_transition();
    let mut moving = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
    let mut marker = *edge.start.children.iter().find(|child| child.id == "marker").unwrap();
    moving.margin = [0.0; 4]; moving.margin_relative = [None; 2]; moving.width = Size::Dp(0.0);
    marker.margin = [0.0; 4]; marker.margin_relative = [None; 2]; marker.width = Size::Dp(0.0);
    moving.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" },
        RelativeRule { kind: RULE_CONSTRAINT_END_TO_START, anchor: "marker" }];
    marker.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_END, anchor: "moving" },
        RelativeRule { kind: RULE_CONSTRAINT_END_TO_END, anchor: "parent" }];
    let root = Box::leak(Box::new(Node { children: Box::leak(vec![moving, marker].into_boxed_slice()), ..*edge.start }));
    edge.start = root; edge.scene.end = root;
    edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[]; edge.scene.position_tracks = &[]; edge.scene.path_rotations = &[];
    edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (first, second, expected) in [(None,None,174.0), (Some(3.0),None,348.0), (Some(-1.0),None,174.0),
        (Some(-1.0),Some(3.0),0.0), (Some(-1.0),Some(-1.0),174.0), (Some(1.0),Some(3.0),87.0)] {
        let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(set.set_constraint_size_bound("moving", MotionSizeBound::HorizontalWeight, first.map(MotionSizeValue::Weight)));
        assert!(set.set_constraint_size_bound("marker", MotionSizeBound::HorizontalWeight, second.map(MotionSizeValue::Weight)));
        assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
        ui.frame(Input::default(), bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        assert!((width - expected).abs() < 0.02, "weights {first:?}, {second:?}: {width} vs {expected}");
    }
    // AndroidX core 1.1.1 leaves an undefined member free to fill spread
    // chains when the only defined weight is zero; packed collapses both.
    for (style, expected_x) in [(MotionChainStyle::Spread, 0.0), (MotionChainStyle::SpreadInside, 0.0), (MotionChainStyle::Packed, 174.0)] {
        let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(set.set_constraint_size_bound("moving", MotionSizeBound::HorizontalWeight, Some(MotionSizeValue::Weight(0.0))));
        assert!(set.set_constraint_size_bound("marker", MotionSizeBound::HorizontalWeight, Some(MotionSizeValue::Weight(-1.0))));
        assert!(set.set_constraint_size_bound("moving", MotionSizeBound::HorizontalChainStyle, Some(MotionSizeValue::ChainStyle(style))));
        assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
        ui.frame(Input::default(), bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
        assert!((rect.x - expected_x).abs() < 0.02 && rect.width == 0.0, "{style:?}: {rect:?}");
    }
}

#[test]
fn stateful_view_transition_keeps_weight_ratios_when_chain_member_is_bounded() {
    use bhoo::android_xml::{MotionEasing, MotionNativeValue, MotionPathArc, MotionSizeBound, MotionSizeValue, MotionViewTransition, Node, RelativeRule, Size,
        RULE_CHAIN_STYLE_H, RULE_CONSTRAINT_H_WEIGHT, RULE_CONSTRAINT_START_TO_START, RULE_CONSTRAINT_START_TO_END, RULE_CONSTRAINT_END_TO_START, RULE_CONSTRAINT_END_TO_END};
    // AndroidX core 1.1.1 probe at width 348: widths 100,100 and left positions
    // 49, 0, and 74 for spread, spread-inside, and packed respectively.
    for (style, target_x) in [("spread", 148.0/3.0), ("spread_inside", 0.0), ("packed", 74.0)] {
        let mut edge = fixture::first_transition();
        let mut moving = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
        let mut marker = *edge.start.children.iter().find(|child| child.id == "marker").unwrap();
        moving.margin = [0.0; 4]; moving.margin_relative = [None; 2]; moving.width = Size::Dp(0.0);
        marker.margin = [0.0; 4]; marker.margin_relative = [None; 2]; marker.width = Size::Dp(0.0);
        moving.relative_rules = Box::leak(vec![RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" },
            RelativeRule { kind: RULE_CONSTRAINT_END_TO_START, anchor: "marker" },
            RelativeRule { kind: RULE_CONSTRAINT_H_WEIGHT, anchor: "1" }, RelativeRule { kind: RULE_CHAIN_STYLE_H, anchor: style }].into_boxed_slice());
        marker.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_END, anchor: "moving" },
            RelativeRule { kind: RULE_CONSTRAINT_END_TO_END, anchor: "parent" }, RelativeRule { kind: RULE_CONSTRAINT_H_WEIGHT, anchor: "1" }];
        let root = Box::leak(Box::new(Node { children: Box::leak(vec![moving, marker].into_boxed_slice()), ..*edge.start }));
        edge.start = root; edge.scene.end = root;
        edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[]; edge.scene.position_tracks = &[]; edge.scene.path_rotations = &[];
        edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
        let transition = MotionViewTransition { id: "cap", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
            sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
            duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
            position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
            path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
        state.set_motion_auto_transition_enabled("motion", false);
        assert!(state.install_motion_view_size_delta("motion", "cap", &[(MotionSizeBound::WidthMax, MotionSizeValue::Dimension(MotionNativeValue::Dp(100.0)))]));
        assert!(state.run_motion_view_transition("motion", "cap"));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for (time, width, x) in [(1.0, 174.0, 0.0), (1.5, 137.0, target_x/2.0), (2.1, 100.0, target_x)] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
            let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
            assert!((rect.width - width).abs() < 0.02 && (rect.x - x).abs() < 0.02, "{style} time {time}: {rect:?}");
        }
        let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(set.set_constraint_size_bound("moving", MotionSizeBound::WidthMax, Some(MotionSizeValue::Dimension(MotionNativeValue::Dp(60.0)))));
        assert!(set.set_constraint_size_bound("marker", MotionSizeBound::HorizontalWeight, Some(MotionSizeValue::Weight(3.0))));
        assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
        ui.frame(Input { time: 3.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
        let expected_x = match style { "spread" => 36.0, "spread_inside" => 0.0, _ => 54.0 };
        assert!((rect.width - 60.0).abs() < 0.02 && (rect.x - expected_x).abs() < 0.02, "1:3 {style}: {rect:?}");
    }
}

#[test]
fn stateful_view_transition_keeps_authored_margin_units() {
    use bhoo::android_xml::{MotionEasing, MotionNativeValue, MotionPathArc, MotionSizeBound, MotionSizeValue, MotionViewTransition};
    for (value, target, rescaled) in [(MotionNativeValue::Px(120.0), 120.0, 120.0), (MotionNativeValue::Sp(30.0), 90.0, 180.0)] {
        let mut edge = fixture::first_transition();
        edge.scene.end = edge.start;
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.position_tracks = &[];
        edge.scene.path_rotations = &[];
        edge.scene.property_tracks = &[];
        edge.scene.pivot_targets = &[];
        let transition = MotionViewTransition { id: "margin", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
            sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
            duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
            position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
            path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let replace = MotionViewTransition { id: "replace_margin", duration: 0.0, margins: [None, None, None, None, Some(20.0), None], ..transition };
        let mut state = LayoutState::default();
        state.density = 2.0; state.font_scale = 1.5;
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition, replace])));
        state.set_motion_auto_transition_enabled("motion", false);
        assert!(state.install_motion_view_size_delta("motion", "margin", &[(MotionSizeBound::MarginStart, MotionSizeValue::Margin(value))]));
        assert!(state.run_motion_view_transition("motion", "margin"));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 500.0, height: 440.0 };
        for (time, expected) in [(1.0, 32.0), (1.5, (32.0 + target)/2.0), (2.1, target)] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { edge.start.render(frame, bounds, &mut state); });
            let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
            assert!((x - expected).abs() < 0.02, "{value:?} time {time}: {x} vs {expected}");
        }
        state.density = 3.0; state.font_scale = 2.0;
        ui.frame(Input { time: 3.0, ..Input::default() }, bounds, 0.0, |frame| { edge.start.render(frame, bounds, &mut state); });
        let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
        assert!((x - rescaled).abs() < 0.02, "{value:?} rescaled {x}");
        let mut edited = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        edited.child_mut("moving").unwrap().margin_relative[0] = Some(18.0);
        assert!(state.update_motion_constraint_set("motion", edge.start_state, edited));
        ui.frame(Input { time: 3.1, ..Input::default() }, bounds, 0.0, |frame| { edge.start.render(frame, bounds, &mut state); });
        let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
        assert!((x - 54.0).abs() < 0.02, "direct margin {value:?}: {x}");
        let mut restored = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(restored.set_constraint_size_bound("moving", MotionSizeBound::MarginStart, Some(MotionSizeValue::Margin(value))));
        assert!(state.update_motion_constraint_set("motion", edge.start_state, restored));
        assert!(state.run_motion_view_transition("motion", "replace_margin"));
        ui.frame(Input { time: 3.5, ..Input::default() }, bounds, 0.0, |frame| { edge.start.render(frame, bounds, &mut state); });
        ui.frame(Input { time: 3.51, ..Input::default() }, bounds, 0.0, |frame| { edge.start.render(frame, bounds, &mut state); });
        let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
        assert!((x - 60.0).abs() < 0.02, "{value:?} replaced margin {x}");
        let mut rtl = LayoutState::default();
        rtl.density = 2.0; rtl.font_scale = 1.5; rtl.rtl = true;
        rtl.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        rtl.install_motion_view_transitions("motion", Box::leak(Box::new([MotionViewTransition { all_states: true, ..transition }])));
        rtl.set_motion_auto_transition_enabled("motion", false);
        assert!(rtl.install_motion_view_size_delta("motion", "margin", &[(MotionSizeBound::MarginStart, MotionSizeValue::Margin(value))]));
        assert!(rtl.run_motion_view_transition("motion", "margin"));
        assert!(rtl.set_motion_state("motion", edge.end_state));
        ui.frame(Input { time: 4.0, ..Input::default() }, bounds, 0.0, |frame| { edge.start.render(frame, bounds, &mut rtl); });
        let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
        let expected = 500.0 - 232.0 - target;
        assert!((x - expected).abs() < 0.02, "{value:?} RTL all-states {x} vs {expected}");
    }
}

#[test]
fn stateful_view_transition_keeps_authored_dimension_units_and_replaces_overrides() {
    use bhoo::android_xml::{MotionEasing, MotionNativeValue, MotionPathArc, MotionSizeBound, MotionSizeValue, MotionViewTransition, Size};
    for (value, target, rescaled) in [(MotionNativeValue::Px(120.0), 120.0, 120.0), (MotionNativeValue::Sp(30.0), 90.0, 180.0)] {
        let mut edge = fixture::first_transition();
        edge.scene.end = edge.start;
        edge.scene.easing = MotionEasing::Linear;
        edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[];
        edge.scene.position_tracks = &[];
        edge.scene.path_rotations = &[];
        edge.scene.property_tracks = &[];
        edge.scene.pivot_targets = &[];
        let transition = MotionViewTransition { id: "dimension", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
            sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
            duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
            position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
            path_arc: MotionPathArc::None, margins: [None; 6], width: Some(Size::Dp(120.0)), height: None, alpha: None, visibility: None };
        let replace = MotionViewTransition { id: "replace", width: Some(Size::Dp(50.0)), duration: 0.0, ..transition };
        let mut state = LayoutState::default();
        state.density = 2.0; state.font_scale = 1.5;
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition, replace])));
        state.set_motion_auto_transition_enabled("motion", false);
        assert!(state.install_motion_view_size_delta("motion", "dimension", &[(MotionSizeBound::Width, MotionSizeValue::LayoutDimension(value))]));
        assert!(state.run_motion_view_transition("motion", "dimension"));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 600.0, height: 440.0 };
        for (time, expected) in [(1.0, 232.0), (1.5, (232.0 + target)/2.0), (2.1, target)] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { edge.start.render(frame, bounds, &mut state); });
            let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
            assert!((width - expected).abs() < 0.02, "{value:?} time {time}: {width} vs {expected}");
        }
        state.density = 3.0; state.font_scale = 2.0;
        ui.frame(Input { time: 3.0, ..Input::default() }, bounds, 0.0, |frame| { edge.start.render(frame, bounds, &mut state); });
        let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        assert!((width - rescaled).abs() < 0.02, "{value:?} rescaled {width}");
        let mut read = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        let _ = read.child_mut("moving").unwrap().width;
        assert!(state.update_motion_constraint_set("motion", edge.start_state, read));
        ui.frame(Input { time: 3.1, ..Input::default() }, bounds, 0.0, |frame| { edge.start.render(frame, bounds, &mut state); });
        let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        assert!((width - rescaled).abs() < 0.02, "read-only edit changed {value:?}: {width}");
        let mut edited = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        edited.child_mut("moving").unwrap().width = Size::Dp(40.0);
        assert!(state.animate_motion_constraint_set("motion", edge.start_state, edited, 1.0));
        for (time, expected) in [(3.2, rescaled), (3.7, (rescaled + 120.0)/2.0), (4.3, 120.0)] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { edge.start.render(frame, bounds, &mut state); });
            let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
            assert!((width - expected).abs() < 0.02, "direct edit {value:?} time {time}: {width}");
        }
        let mut explicit = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        explicit.child_mut("moving").unwrap().width = Size::Dp(70.0);
        assert!(explicit.set_constraint_size_bound("moving", MotionSizeBound::Width, Some(MotionSizeValue::LayoutDimension(value))));
        assert!(state.update_motion_constraint_set("motion", edge.start_state, explicit));
        ui.frame(Input { time: 4.4, ..Input::default() }, bounds, 0.0, |frame| { edge.start.render(frame, bounds, &mut state); });
        let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        assert!((width - rescaled).abs() < 0.02, "explicit {value:?}: {width}");
        assert!(state.run_motion_view_transition("motion", "replace"));
        ui.frame(Input { time: 4.5, ..Input::default() }, bounds, 0.0, |frame| { edge.start.render(frame, bounds, &mut state); });
        ui.frame(Input { time: 4.51, ..Input::default() }, bounds, 0.0, |frame| { edge.start.render(frame, bounds, &mut state); });
        let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        assert!((width - 150.0).abs() < 0.02, "{value:?} replaced {width}");
        let mut all = LayoutState::default();
        all.density = 2.0; all.font_scale = 1.5;
        all.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        all.install_motion_view_transitions("motion", Box::leak(Box::new([MotionViewTransition { all_states: true, ..transition }, MotionViewTransition { all_states: true, ..replace }])));
        all.set_motion_auto_transition_enabled("motion", false);
        assert!(all.install_motion_view_size_delta("motion", "dimension", &[(MotionSizeBound::Width, MotionSizeValue::LayoutDimension(value))]));
        assert!(all.run_motion_view_transition("motion", "dimension"));
        assert!(all.set_motion_state("motion", edge.end_state));
        ui.frame(Input { time: 5.0, ..Input::default() }, bounds, 0.0, |frame| { edge.start.render(frame, bounds, &mut all); });
        let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        assert!((width - target).abs() < 0.02, "{value:?} all-states {width}");
        assert!(all.run_motion_view_transition("motion", "replace"));
        assert!(all.set_motion_state("motion", edge.start_state));
        ui.frame(Input { time: 6.0, ..Input::default() }, bounds, 0.0, |frame| { edge.start.render(frame, bounds, &mut all); });
        let width = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        assert!((width - 100.0).abs() < 0.02, "{value:?} all-states replacement {width}");
    }
}

#[test]
fn typed_runtime_width_participates_in_ratio_axis_selection() {
    use bhoo::android_xml::{MotionEasing, MotionNativeValue, MotionSizeBound, MotionSizeValue, Node, RelativeRule, Size, RULE_CONSTRAINT_DIMENSION_RATIO};
    let mut edge = fixture::first_transition();
    let mut children = edge.start.children.to_vec();
    let moving = children.iter_mut().find(|child| child.id == "moving").unwrap();
    moving.width = Size::Dp(0.0);
    let mut rules = moving.relative_rules.to_vec();
    rules.push(RelativeRule { kind: RULE_CONSTRAINT_DIMENSION_RATIO, anchor: "W,2:1" });
    moving.relative_rules = Box::leak(rules.into_boxed_slice());
    let root = Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*edge.start }));
    edge.start = root; edge.scene.end = root;
    edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[]; edge.scene.position_tracks = &[]; edge.scene.path_rotations = &[];
    edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
    let mut state = LayoutState::default();
    state.density = 2.0;
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 600.0, height: 440.0 };
    for (width, expected) in [(None, 208.0), (Some(120.0), 120.0), (None, 208.0)] {
        let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(set.set_constraint_size_bound("moving", MotionSizeBound::Width, width.map(|value| MotionSizeValue::LayoutDimension(MotionNativeValue::Px(value)))));
        assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
        ui.frame(Input::default(), bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let actual = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.width;
        assert!((actual - expected).abs() < 0.02, "{width:?}: {actual} vs {expected}");
    }
}

#[test]
fn stateful_view_transition_animates_typed_gone_margin() {
    use bhoo::android_xml::{MotionEasing, MotionNativeValue, MotionPathArc, MotionSizeBound, MotionSizeValue, MotionViewTransition, Node, RelativeRule, Visibility,
        RULE_CONSTRAINT_GONE_MARGINS, RULE_CONSTRAINT_START_TO_END, RULE_CONSTRAINT_START_TO_START};
    let mut edge = fixture::first_transition();
    let mut moving = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
    let mut marker = *edge.start.children.iter().find(|child| child.id == "marker").unwrap();
    marker.visibility = Visibility::Gone;
    marker.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" }];
    moving.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_END, anchor: "marker" },
        RelativeRule { kind: RULE_CONSTRAINT_GONE_MARGINS, anchor: "-1,-1,-1,-1,12,-1" }];
    let root = Box::leak(Box::new(Node { children: Box::leak(vec![moving, marker].into_boxed_slice()), ..*edge.start }));
    edge.start = root; edge.scene.end = root;
    edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[]; edge.scene.position_tracks = &[]; edge.scene.path_rotations = &[];
    edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
    let transition = MotionViewTransition { id: "gone_margin", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
        sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
        duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
        position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
        path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
    let mut state = LayoutState::default();
    state.density = 2.0;
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.install_motion_view_size_delta("motion", "gone_margin", &[(MotionSizeBound::GoneMarginStart, MotionSizeValue::Margin(MotionNativeValue::Px(120.0)))]));
    assert!(state.run_motion_view_transition("motion", "gone_margin"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 600.0, height: 440.0 };
    for (time, expected) in [(1.0, 24.0), (1.5, 72.0), (2.1, 120.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
        assert!((x - expected).abs() < 0.02, "time {time}: {x} vs {expected}");
    }
    state.density = 3.0;
    ui.frame(Input { time: 3.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
    assert!((x - 120.0).abs() < 0.02);
    let mut all = LayoutState::default();
    all.density = 2.0;
    all.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    all.install_motion_view_transitions("motion", Box::leak(Box::new([MotionViewTransition { all_states: true, ..transition }])));
    all.set_motion_auto_transition_enabled("motion", false);
    assert!(all.install_motion_view_size_delta("motion", "gone_margin", &[(MotionSizeBound::GoneMarginStart, MotionSizeValue::Margin(MotionNativeValue::Px(120.0)))]));
    assert!(all.run_motion_view_transition("motion", "gone_margin"));
    assert!(all.set_motion_state("motion", edge.end_state));
    ui.frame(Input { time: 4.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut all); });
    let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
    assert!((x - 120.0).abs() < 0.02);
    let mut rtl = LayoutState::default();
    rtl.density = 2.0; rtl.rtl = true;
    rtl.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    rtl.install_motion_view_transitions("motion", Box::leak(Box::new([MotionViewTransition { all_states: true, ..transition }])));
    rtl.set_motion_auto_transition_enabled("motion", false);
    assert!(rtl.install_motion_view_size_delta("motion", "gone_margin", &[(MotionSizeBound::GoneMarginStart, MotionSizeValue::Margin(MotionNativeValue::Px(120.0)))]));
    assert!(rtl.run_motion_view_transition("motion", "gone_margin"));
    assert!(rtl.set_motion_state("motion", edge.end_state));
    ui.frame(Input { time: 5.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut rtl); });
    let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
    assert!((x - 248.0).abs() < 0.02, "RTL x {x}");
    for (encoded, expected) in [("-1,-1,-1,-1,120px,-1", 120.0), ("-1,-1,-1,-1,30sp,-1", 90.0)] {
        let mut static_moving = moving;
        static_moving.relative_rules = Box::leak(vec![RelativeRule { kind: RULE_CONSTRAINT_START_TO_END, anchor: "marker" },
            RelativeRule { kind: RULE_CONSTRAINT_GONE_MARGINS, anchor: encoded }].into_boxed_slice());
        let static_root = Box::leak(Box::new(Node { children: Box::leak(vec![static_moving, marker].into_boxed_slice()), ..*root }));
        let mut static_edge = edge; static_edge.start = static_root; static_edge.scene.end = static_root;
        let mut static_state = LayoutState::default(); static_state.density = 2.0; static_state.font_scale = 1.5;
        static_state.install_motion_transitions("motion", Box::leak(Box::new([static_edge])));
        static_state.set_motion_auto_transition_enabled("motion", false);
        ui.frame(Input { time: 6.0, ..Input::default() }, bounds, 0.0, |frame| { static_root.render(frame, bounds, &mut static_state); });
        let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
        assert!((x - expected).abs() < 0.02, "{encoded}: {x}");
    }
}

#[test]
fn negative_gone_margin_animates_without_colliding_with_legacy_unset() {
    use bhoo::android_xml::{MotionEasing, MotionNativeValue, MotionPathArc, MotionSizeBound, MotionSizeValue, MotionViewTransition, Node, RelativeRule, Visibility,
        RULE_CONSTRAINT_GONE_MARGINS, RULE_CONSTRAINT_START_TO_END, RULE_CONSTRAINT_START_TO_START, RULE_GUIDE_BEGIN, RULE_GUIDE_ORIENTATION};
    let mut edge = fixture::first_transition();
    let mut moving = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
    let mut marker = *edge.start.children.iter().find(|child| child.id == "marker").unwrap();
    let mut guide = marker;
    guide.id = "guide"; guide.visibility = Visibility::Gone;
    guide.relative_rules = &[RelativeRule { kind: RULE_GUIDE_ORIENTATION, anchor: "vertical" }, RelativeRule { kind: RULE_GUIDE_BEGIN, anchor: "100" }];
    marker.visibility = Visibility::Gone;
    marker.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "guide" }];
    moving.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_END, anchor: "marker" },
        RelativeRule { kind: RULE_CONSTRAINT_GONE_MARGINS, anchor: "-1,-1,-1,-1,12,-1" }];
    let root = Box::leak(Box::new(Node { children: Box::leak(vec![moving, marker, guide].into_boxed_slice()), ..*edge.start }));
    edge.start = root; edge.scene.end = root;
    edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[]; edge.scene.position_tracks = &[]; edge.scene.path_rotations = &[];
    edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
    let transition = MotionViewTransition { id: "negative", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
        sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
        duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
        position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
        path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
    let mut state = LayoutState::default(); state.density = 2.0;
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.install_motion_view_size_delta("motion", "negative", &[(MotionSizeBound::GoneMarginStart, MotionSizeValue::Margin(MotionNativeValue::Px(-20.0)))]));
    assert!(state.run_motion_view_transition("motion", "negative"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 600.0, height: 440.0 };
    for (time, expected) in [(1.0, 224.0), (1.5, 202.0), (2.1, 180.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
        assert!((x - expected).abs() < 0.02, "time {time}: {x} vs {expected}");
    }
    let mut static_moving = moving;
    static_moving.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_END, anchor: "marker" },
        RelativeRule { kind: RULE_CONSTRAINT_GONE_MARGINS, anchor: "-1,-1,-1,-1,-10dp,-1" }];
    let static_root = Box::leak(Box::new(Node { children: Box::leak(vec![static_moving, marker, guide].into_boxed_slice()), ..*root }));
    let mut static_edge = edge; static_edge.start = static_root; static_edge.scene.end = static_root;
    let mut static_state = LayoutState::default(); static_state.density = 2.0;
    static_state.install_motion_transitions("motion", Box::leak(Box::new([static_edge])));
    static_state.set_motion_auto_transition_enabled("motion", false);
    ui.frame(Input { time: 3.0, ..Input::default() }, bounds, 0.0, |frame| { static_root.render(frame, bounds, &mut static_state); });
    let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
    assert!((x - 180.0).abs() < 0.02, "static negative gone margin: {x}");
}

#[test]
fn stateful_view_transition_animates_logical_anchor_changes() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionSizeBound, MotionSizeValue, MotionViewTransition, RelativeRule,
        RULE_CONSTRAINT_START_TO_START, RULE_CONSTRAINT_START_TO_END};
    let mut edge = fixture::first_transition(); edge.scene.end = edge.start;
    edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[]; edge.scene.position_tracks = &[]; edge.scene.path_rotations = &[];
    edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
    let transition = MotionViewTransition { id: "anchor", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
        sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
        duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
        position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
        path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(!state.install_motion_view_size_delta("motion", "invalid", &[(MotionSizeBound::Anchor(RULE_CONSTRAINT_START_TO_START), MotionSizeValue::Anchor(Some("missing")))]));
    assert!(state.install_motion_view_size_delta("motion", "anchor", &[(MotionSizeBound::Anchor(RULE_CONSTRAINT_START_TO_START), MotionSizeValue::Anchor(Some("marker")))]));
    assert!(state.run_motion_view_transition("motion", "anchor"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, expected) in [(1.0, 16.0), (1.5, 42.0), (2.1, 68.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { edge.start.render(frame, bounds, &mut state); });
        let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
        assert!((x - expected).abs() < 0.02, "time {time}: {x} vs {expected}");
    }
    let mut direct = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    direct.child_mut("moving").unwrap().relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_END, anchor: "marker" }];
    assert!(state.update_motion_constraint_set("motion", edge.start_state, direct));
    ui.frame(Input { time: 2.5, ..Input::default() }, bounds, 0.0, |frame| { edge.start.render(frame, bounds, &mut state); });
    let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
    assert!((x - 94.0).abs() < 0.02, "direct rule edit x {x}");
    let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    assert!(!set.set_constraint_anchor("moving", RULE_CONSTRAINT_START_TO_START, Some("missing")));
    assert!(!set.set_constraint_anchor("moving", 9999, Some("parent")));
    assert!(set.set_constraint_anchor("moving", RULE_CONSTRAINT_START_TO_START, None));
    assert!(set.set_constraint_anchor("moving", RULE_CONSTRAINT_START_TO_END, Some("marker")));
    assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
    ui.frame(Input { time: 3.0, ..Input::default() }, bounds, 0.0, |frame| { edge.start.render(frame, bounds, &mut state); });
    let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
    assert!((x - 94.0).abs() < 0.02, "reconnected x {x}");
    let mut all = LayoutState::default();
    all.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    all.install_motion_view_transitions("motion", Box::leak(Box::new([MotionViewTransition { all_states: true, ..transition }])));
    all.set_motion_auto_transition_enabled("motion", false);
    assert!(all.install_motion_view_size_delta("motion", "anchor", &[(MotionSizeBound::Anchor(RULE_CONSTRAINT_START_TO_START), MotionSizeValue::Anchor(Some("marker")))]));
    assert!(all.run_motion_view_transition("motion", "anchor"));
    assert!(all.set_motion_state("motion", edge.end_state));
    ui.frame(Input { time: 4.0, ..Input::default() }, bounds, 0.0, |frame| { edge.start.render(frame, bounds, &mut all); });
    let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
    assert!((x - 68.0).abs() < 0.02, "all-states x {x}");
    let mut rtl = LayoutState::default(); rtl.rtl = true;
    rtl.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    rtl.install_motion_view_transitions("motion", Box::leak(Box::new([MotionViewTransition { all_states: true, ..transition }])));
    rtl.set_motion_auto_transition_enabled("motion", false);
    assert!(rtl.install_motion_view_size_delta("motion", "anchor", &[(MotionSizeBound::Anchor(RULE_CONSTRAINT_START_TO_START), MotionSizeValue::Anchor(Some("marker")))]));
    assert!(rtl.run_motion_view_transition("motion", "anchor"));
    assert!(rtl.set_motion_state("motion", edge.end_state));
    ui.frame(Input { time: 5.0, ..Input::default() }, bounds, 0.0, |frame| { edge.start.render(frame, bounds, &mut rtl); });
    let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
    assert!((x - 164.0).abs() < 0.02, "RTL all-states x {x}");
}

#[test]
fn runtime_anchor_changes_rebuild_constraint_chains() {
    use bhoo::android_xml::{MotionEasing, Node, RelativeRule, RULE_CONSTRAINT_START_TO_START, RULE_CONSTRAINT_START_TO_END,
        RULE_CONSTRAINT_END_TO_START, RULE_CONSTRAINT_END_TO_END};
    let mut edge = fixture::first_transition();
    let mut moving = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
    let mut marker = *edge.start.children.iter().find(|child| child.id == "marker").unwrap();
    moving.margin = [0.0; 4]; moving.margin_relative = [None; 2];
    marker.margin = [0.0; 4]; marker.margin_relative = [None; 2];
    moving.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" },
        RelativeRule { kind: RULE_CONSTRAINT_END_TO_START, anchor: "marker" }];
    marker.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_END_TO_END, anchor: "parent" }];
    let root = Box::leak(Box::new(Node { children: Box::leak(vec![moving, marker].into_boxed_slice()), ..*edge.start }));
    edge.start = root; edge.scene.end = root;
    edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[]; edge.scene.position_tracks = &[]; edge.scene.path_rotations = &[];
    edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
    assert!(set.set_constraint_anchor("marker", RULE_CONSTRAINT_START_TO_END, Some("moving")));
    assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    ui.frame(Input::default(), bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
    assert!((x - 206.0/3.0).abs() < 0.02, "chain x {x}");
}

#[test]
fn physical_anchor_transition_keeps_bias_and_resolves_relative_margins_in_rtl() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionSizeBound, MotionSizeValue, MotionViewTransition, Node, RelativeRule,
        RULE_CONSTRAINT_PHYS_FLAGS, RULE_CONSTRAINT_HORIZONTAL_BIAS, RULE_CONSTRAINT_START_TO_START, RULE_CONSTRAINT_END_TO_END};
    for rtl in [false, true] {
        let mut edge = fixture::first_transition();
        let mut moving = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
        moving.margin = [0.0; 4]; moving.margin_relative = [Some(20.0), Some(40.0)];
        moving.relative_rules = &[
            RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" },
            RelativeRule { kind: RULE_CONSTRAINT_HORIZONTAL_BIAS, anchor: "0.25" },
            RelativeRule { kind: RULE_CONSTRAINT_PHYS_FLAGS, anchor: "1" },
        ];
        let root = Box::leak(Box::new(Node { children: Box::leak(vec![moving].into_boxed_slice()), ..*edge.start }));
        edge.start = root; edge.scene.end = root;
        edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[]; edge.scene.position_tracks = &[]; edge.scene.path_rotations = &[];
        edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
        let transition = MotionViewTransition { id: "pin_right", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
            sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
            duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
            position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
            path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let mut state = LayoutState::default(); state.rtl = rtl;
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
        state.set_motion_auto_transition_enabled("motion", false);
        assert!(state.install_motion_view_size_delta("motion", "pin_right", &[(MotionSizeBound::PhysicalAnchor(RULE_CONSTRAINT_END_TO_END), MotionSizeValue::Anchor(Some("parent")))]));
        assert!(state.run_motion_view_transition("motion", "pin_right"));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let start = if rtl { 40.0 } else { 20.0 };
        let end = if rtl { 83.0 } else { 63.0 };
        for (time, expected) in [(1.0,start),(1.5,(start+end)/2.0),(2.1,end)] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
            let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
            assert!((x - expected).abs() < 0.02, "rtl {rtl} time {time}: {x} expected {expected}");
        }
    }
}

#[test]
fn mixed_static_horizontal_anchors_survive_logical_disconnect() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionSizeBound, MotionSizeValue, MotionViewTransition, Node, RelativeRule,
        RULE_CONSTRAINT_ANCHOR_SOURCES, RULE_CONSTRAINT_PHYS_FLAGS, RULE_CONSTRAINT_START_TO_START};
    for rtl in [false, true] {
        let mut edge = fixture::first_transition();
        let mut moving = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
        let mut marker = *edge.start.children.iter().find(|child| child.id == "marker").unwrap();
        moving.margin = [16.0, 0.0, 0.0, 0.0]; moving.margin_relative = [None; 2];
        marker.margin = [52.0, 0.0, 0.0, 0.0]; marker.margin_relative = [None; 2];
        moving.relative_rules = &[
            RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" },
            RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "marker" },
            RelativeRule { kind: RULE_CONSTRAINT_ANCHOR_SOURCES, anchor: "parent,~,~,~,marker,~,~,~" },
        ];
        marker.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" }, RelativeRule { kind: RULE_CONSTRAINT_PHYS_FLAGS, anchor: "1" }];
        let root = Box::leak(Box::new(Node { children: Box::leak(vec![moving, marker].into_boxed_slice()), ..*edge.start }));
        edge.start = root; edge.scene.end = root;
        edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[]; edge.scene.position_tracks = &[]; edge.scene.path_rotations = &[];
        edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
        let transition = MotionViewTransition { id: "disconnect", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
            sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
            duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
            position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
            path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let mut state = LayoutState::default(); state.rtl = rtl;
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
        state.set_motion_auto_transition_enabled("motion", false);
        assert!(state.install_motion_view_size_delta("motion", "disconnect", &[(MotionSizeBound::Anchor(RULE_CONSTRAINT_START_TO_START), MotionSizeValue::Anchor(None))]));
        assert!(state.run_motion_view_transition("motion", "disconnect"));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let start = if rtl { 232.0 } else { 16.0 };
        for (time, expected) in [(1.0,start),(1.5,(start+68.0)/2.0),(2.1,68.0)] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
            let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
            assert!((x - expected).abs() < 0.02, "rtl {rtl} time {time}: {x} expected {expected}");
        }
        let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(set.set_constraint_size_bound("moving", MotionSizeBound::Anchor(RULE_CONSTRAINT_START_TO_START), None));
        assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
        ui.frame(Input { time: 3.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
        assert!((x - start).abs() < 0.02, "rtl {rtl} restored {x}");
    }
}

#[test]
fn physical_anchor_overrides_respect_direction_and_logical_precedence() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, MotionSizeBound, MotionSizeValue, MotionViewTransition, Node, RelativeRule,
        RULE_CONSTRAINT_PHYS_FLAGS, RULE_CONSTRAINT_START_TO_START, RULE_CONSTRAINT_END_TO_END};
    for rtl in [false, true] {
        let mut edge = fixture::first_transition();
        let mut moving = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
        let mut marker = *edge.start.children.iter().find(|child| child.id == "marker").unwrap();
        moving.margin = [16.0, 0.0, 0.0, 0.0]; moving.margin_relative = [None; 2];
        marker.margin = [52.0, 0.0, 0.0, 0.0]; marker.margin_relative = [None; 2];
        moving.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" }, RelativeRule { kind: RULE_CONSTRAINT_PHYS_FLAGS, anchor: "1" }];
        marker.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" }, RelativeRule { kind: RULE_CONSTRAINT_PHYS_FLAGS, anchor: "1" }];
        let root = Box::leak(Box::new(Node { children: Box::leak(vec![moving, marker].into_boxed_slice()), ..*edge.start }));
        edge.start = root; edge.scene.end = root;
        edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[]; edge.scene.position_tracks = &[]; edge.scene.path_rotations = &[];
        edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
        let transition = MotionViewTransition { id: "physical", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
            sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
            duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
            position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
            path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let mut state = LayoutState::default(); state.rtl = rtl;
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
        state.set_motion_auto_transition_enabled("motion", false);
        assert!(state.install_motion_view_size_delta("motion", "physical", &[(MotionSizeBound::PhysicalAnchor(RULE_CONSTRAINT_START_TO_START), MotionSizeValue::Anchor(Some("marker")))]));
        assert!(state.run_motion_view_transition("motion", "physical"));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for (time, expected) in [(1.0,16.0),(1.5,42.0),(2.1,68.0)] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
            let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
            assert!((x - expected).abs() < 0.02, "rtl {rtl} time {time}: {x}");
        }
        let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(set.set_constraint_anchor("moving", RULE_CONSTRAINT_START_TO_START, Some("parent")));
        assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
        ui.frame(Input { time: 3.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
        let logical_x = if rtl { 232.0 } else { 16.0 };
        assert!((x - logical_x).abs() < 0.02, "rtl {rtl} logical precedence {x}");
        let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(set.set_constraint_anchor("moving", RULE_CONSTRAINT_START_TO_START, None));
        assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
        ui.frame(Input { time: 4.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
        assert!((x - 68.0).abs() < 0.02, "rtl {rtl} physical fallback {x}");
        let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(set.set_constraint_anchor("moving", RULE_CONSTRAINT_END_TO_END, Some("parent")));
        assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
        ui.frame(Input { time: 5.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
        let expected = if rtl { 16.0 } else { 232.0 };
        assert!((x - expected).abs() < 0.02, "rtl {rtl} opposite logical precedence {x} vs {expected}");
        let mut all = LayoutState::default(); all.rtl = rtl;
        all.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        all.install_motion_view_transitions("motion", Box::leak(Box::new([MotionViewTransition { all_states: true, ..transition }])));
        all.set_motion_auto_transition_enabled("motion", false);
        assert!(all.install_motion_view_size_delta("motion", "physical", &[(MotionSizeBound::PhysicalAnchor(RULE_CONSTRAINT_START_TO_START), MotionSizeValue::Anchor(Some("marker")))]));
        assert!(all.run_motion_view_transition("motion", "physical"));
        assert!(all.set_motion_state("motion", edge.end_state));
        ui.frame(Input { time: 6.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut all); });
        let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
        assert!((x - 68.0).abs() < 0.02, "rtl {rtl} physical all-states {x}");
    }
}

#[test]
fn baseline_to_helper_edge_tracks_guidelines_and_barriers() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, Node, RelativeRule, Visibility,
        RULE_BARRIER, RULE_GUIDE_BEGIN, RULE_GUIDE_ORIENTATION, RULE_CONSTRAINT_BASELINE_MARGIN,
        RULE_CONSTRAINT_BASELINE_TO_TOP, RULE_CONSTRAINT_START_TO_START, RULE_CONSTRAINT_TOP_TO_TOP};
    for barrier in [false, true] {
        let mut edge = fixture::first_transition();
        let mut moving = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
        let mut marker = *edge.start.children.iter().find(|child| child.id == "marker").unwrap();
        moving.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" },
            RelativeRule { kind: RULE_CONSTRAINT_BASELINE_TO_TOP, anchor: "marker" },
            RelativeRule { kind: RULE_CONSTRAINT_BASELINE_MARGIN, anchor: "5" }];
        moving.margin = [0.0; 4]; moving.margin_relative = [None; 2];
        let mut source = Node { id: "source", ..marker };
        source.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" },
            RelativeRule { kind: RULE_CONSTRAINT_TOP_TO_TOP, anchor: "parent" }];
        source.margin = [0.0,100.0,0.0,0.0]; source.margin_relative = [None; 2];
        marker.visibility = Visibility::Gone;
        marker.relative_rules = if barrier { &[RelativeRule { kind: RULE_BARRIER, anchor: "bottom|source|8|1" }] }
            else { &[RelativeRule { kind: RULE_GUIDE_ORIENTATION, anchor: "horizontal" }, RelativeRule { kind: RULE_GUIDE_BEGIN, anchor: "100" }] };
        let start = Box::leak(Box::new(Node { children: Box::leak(vec![moving,marker,source].into_boxed_slice()), ..*edge.start }));
        if barrier { source.margin[1] = 150.0; }
        else { marker.relative_rules = &[RelativeRule { kind: RULE_GUIDE_ORIENTATION, anchor: "horizontal" }, RelativeRule { kind: RULE_GUIDE_BEGIN, anchor: "150" }]; }
        let end = Box::leak(Box::new(Node { children: Box::leak(vec![moving,marker,source].into_boxed_slice()), ..*edge.start }));
        edge.start = start; edge.scene.end = end;
        edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0; edge.scene.path_arc = MotionPathArc::None;
        edge.scene.relative_targets = &[]; edge.scene.quantizers = &[]; edge.scene.position_tracks = &[];
        edge.scene.path_rotations = &[]; edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for (progress, expected) in [(0.0, if barrier { 136.0 } else { 105.0 }),
            (0.5, if barrier { 161.0 } else { 130.0 }), (1.0, if barrier { 186.0 } else { 155.0 })] {
            state.set_motion_progress("motion", progress);
            let commands = ui.frame(Input { time: progress as f64, ..Input::default() }, bounds, 0.0, |frame| { start.render(frame, bounds, &mut state); });
            let baseline = commands.iter().find_map(|command| match command {
                DrawCommand::Text { bounds, text, style, .. } if text.as_ref() == "Tap me" =>
                    Some(bounds.y + bounds.height * 0.5 + style.size * ui.text_metrics.normal_baseline_offset),
                _ => None,
            }).unwrap();
            assert!((baseline-expected).abs() < 0.05, "barrier {barrier} progress {progress}: {baseline} expected {expected}");
        }
    }
}

#[test]
fn baseline_to_top_and_bottom_animate_and_accept_runtime_edits() {
    use bhoo::android_xml::{MotionEasing, MotionNativeValue, MotionPathArc, MotionSizeBound, MotionSizeValue, Node, RelativeRule, Visibility,
        RULE_CONSTRAINT_BASELINE_MARGIN, RULE_CONSTRAINT_BASELINE_TO_TOP, RULE_CONSTRAINT_BASELINE_TO_BOTTOM, RULE_CONSTRAINT_START_TO_START, RULE_CONSTRAINT_TOP_TO_TOP, RULE_CONSTRAINT_TOP_TO_BOTTOM};
    let mut edge = fixture::first_transition();
    let mut moving = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
    let mut marker = *edge.start.children.iter().find(|child| child.id == "marker").unwrap();
    moving.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" },
        RelativeRule { kind: RULE_CONSTRAINT_BASELINE_TO_TOP, anchor: "marker" },
        RelativeRule { kind: RULE_CONSTRAINT_BASELINE_MARGIN, anchor: "10px" }];
    moving.margin = [0.0; 4]; moving.margin_relative = [None; 2];
    marker.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" },
        RelativeRule { kind: RULE_CONSTRAINT_TOP_TO_TOP, anchor: "parent" }];
    marker.margin = [100.0,100.0,0.0,0.0]; marker.margin_relative = [None; 2];
    let anchor = Node { id: "baseline_anchor", ..marker };
    marker.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" },
        RelativeRule { kind: RULE_CONSTRAINT_TOP_TO_BOTTOM, anchor: "baseline_anchor" }];
    marker.margin = [100.0,0.0,0.0,0.0];
    let start = Box::leak(Box::new(Node { children: Box::leak(vec![moving,marker,anchor].into_boxed_slice()), ..*edge.start }));
    moving.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" },
        RelativeRule { kind: RULE_CONSTRAINT_BASELINE_TO_BOTTOM, anchor: "marker" },
        RelativeRule { kind: RULE_CONSTRAINT_BASELINE_MARGIN, anchor: "10px" }];
    let end = Box::leak(Box::new(Node { children: Box::leak(vec![moving,marker,anchor].into_boxed_slice()), ..*edge.start }));
    edge.start = start; edge.scene.end = end;
    edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0; edge.scene.path_arc = MotionPathArc::None;
    edge.scene.relative_targets = &[]; edge.scene.quantizers = &[]; edge.scene.position_tracks = &[];
    edge.scene.path_rotations = &[]; edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    let mut ys = Vec::new();
    for progress in [0.0,0.5,1.0] {
        state.set_motion_progress("motion", progress);
        let commands = ui.frame(Input { time: progress as f64, ..Input::default() }, bounds, 0.0, |frame| { start.render(frame, bounds, &mut state); });
        if progress == 0.0 {
            let baseline = commands.iter().find_map(|command| match command {
                DrawCommand::Text { bounds, text, style, .. } if text.as_ref() == "Tap me" =>
                    Some(bounds.y + bounds.height * 0.5 + style.size * ui.text_metrics.normal_baseline_offset),
                _ => None,
            }).unwrap();
            assert!((baseline - 133.0).abs() < 0.05, "visible baseline margin {baseline}");
        }
        ys.push(ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.y);
    }
    assert!((ys[1]-ys[0]-11.5).abs() < 0.02 && (ys[2]-ys[0]-23.0).abs() < 0.02, "baseline interpolation {ys:?}");
    let mut set = state.clone_motion_constraint_set("motion", edge.end_state).unwrap();
    assert!(set.set_constraint_anchor("moving", RULE_CONSTRAINT_BASELINE_TO_BOTTOM, None));
    assert!(set.set_constraint_anchor("moving", RULE_CONSTRAINT_BASELINE_TO_TOP, Some("marker")));
    assert!(state.update_motion_constraint_set("motion", edge.end_state, set));
    ui.frame(Input { time: 2.0, ..Input::default() }, bounds, 0.0, |frame| { start.render(frame, bounds, &mut state); });
    let y = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.y;
    assert!((y-ys[0]).abs() < 0.02, "runtime edit {y} expected {}", ys[0]);
    let mut set = state.clone_motion_constraint_set("motion", edge.end_state).unwrap();
    set.child_mut("marker").unwrap().visibility = Visibility::Gone;
    assert!(set.set_constraint_size_bound("moving", MotionSizeBound::MarginBaseline, Some(MotionSizeValue::Margin(MotionNativeValue::Px(5.0)))));
    assert!(state.update_motion_constraint_set("motion", edge.end_state, set));
    ui.frame(Input { time: 3.0, ..Input::default() }, bounds, 0.0, |frame| { start.render(frame, bounds, &mut state); });
    let before = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.y;
    let mut set = state.clone_motion_constraint_set("motion", edge.end_state).unwrap();
    assert!(set.set_constraint_size_bound("moving", MotionSizeBound::MarginBaseline, Some(MotionSizeValue::Margin(MotionNativeValue::Px(15.0)))));
    assert!(state.update_motion_constraint_set("motion", edge.end_state, set));
    ui.frame(Input { time: 4.0, ..Input::default() }, bounds, 0.0, |frame| { start.render(frame, bounds, &mut state); });
    let after = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.y;
    assert!((after-before-10.0).abs() < 0.02, "gone target uses normal margin {before} {after}");
    let mut set = state.clone_motion_constraint_set("motion", edge.end_state).unwrap();
    assert!(set.set_constraint_size_bound("moving", MotionSizeBound::GoneMarginBaseline, Some(MotionSizeValue::Margin(MotionNativeValue::Px(7.0)))));
    assert!(state.update_motion_constraint_set("motion", edge.end_state, set));
    ui.frame(Input { time: 5.0, ..Input::default() }, bounds, 0.0, |frame| { start.render(frame, bounds, &mut state); });
    let gone = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.y;
    assert!((gone-after+8.0).abs() < 0.02, "gone margin replaces normal margin {gone} {after}");
}

#[test]
fn circular_constraint_endpoint_units_follow_density_and_font_scale() {
    use bhoo::android_xml::{MotionEasing, MotionPathArc, Node, RelativeRule, RULE_CONSTRAINT_CIRCLE};
    let mut edge = fixture::first_transition();
    let mut moving = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
    moving.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_CIRCLE, anchor: "parent,40px,90" }];
    moving.margin = [0.0; 4]; moving.margin_relative = [None; 2];
    let start = Box::leak(Box::new(Node { children: Box::leak(vec![moving].into_boxed_slice()), ..*edge.start }));
    moving.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_CIRCLE, anchor: "parent,10sp,90" }];
    let end = Box::leak(Box::new(Node { children: Box::leak(vec![moving].into_boxed_slice()), ..*edge.start }));
    edge.start = start; edge.scene.end = end;
    edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0; edge.scene.path_arc = MotionPathArc::None;
    edge.scene.relative_targets = &[]; edge.scene.quantizers = &[]; edge.scene.position_tracks = &[];
    edge.scene.path_rotations = &[]; edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
    let mut state = LayoutState::default(); state.density = 2.0; state.font_scale = 1.5;
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (progress, expected) in [(0.0,98.0), (0.5,93.0), (1.0,88.0)] {
        state.set_motion_progress("motion", progress);
        ui.frame(Input { time: progress as f64, ..Input::default() }, bounds, 0.0, |frame| { start.render(frame, bounds, &mut state); });
        let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
        assert!((rect.x-expected).abs() < 0.02 && (rect.y-58.0).abs() < 0.02, "progress {progress}: {rect:?}");
    }
    state.density = 3.0; state.font_scale = 2.0;
    ui.frame(Input { time: 2.0, ..Input::default() }, bounds, 0.0, |frame| { start.render(frame, bounds, &mut state); });
    let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
    assert!((rect.x-60.0).abs() < 0.02 && (rect.y-32.0).abs() < 0.02, "scaled {rect:?}");
}

#[test]
fn runtime_constraint_set_creates_retargets_and_clears_circular_constraints() {
    use bhoo::android_xml::{MotionEasing, MotionNativeValue, MotionPathArc, MotionSizeBound, MotionSizeValue, Node, RelativeRule,
        RULE_CONSTRAINT_START_TO_START, RULE_CONSTRAINT_TOP_TO_TOP};
    let mut edge = fixture::first_transition();
    let mut moving = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
    let mut marker = *edge.start.children.iter().find(|child| child.id == "marker").unwrap();
    moving.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" },
        RelativeRule { kind: RULE_CONSTRAINT_TOP_TO_TOP, anchor: "parent" }];
    moving.margin = [0.0; 4]; moving.margin_relative = [None; 2];
    marker.relative_rules = moving.relative_rules;
    marker.margin = [100.0,100.0,0.0,0.0]; marker.margin_relative = [None; 2];
    let root = Box::leak(Box::new(Node { children: Box::leak(vec![moving,marker].into_boxed_slice()), ..*edge.start }));
    edge.start = root; edge.scene.end = root;
    edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0;
    edge.scene.path_arc = MotionPathArc::None;
    edge.scene.relative_targets = &[]; edge.scene.quantizers = &[]; edge.scene.position_tracks = &[];
    edge.scene.path_rotations = &[]; edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.set_motion_auto_transition_enabled("motion", false);
    let mut set = state.clone_motion_constraint_set("motion", edge.end_state).unwrap();
    assert!(!set.set_constraint_circle("moving", "missing", MotionNativeValue::Dp(40.0), 90.0));
    assert!(!set.set_constraint_circle("moving", "moving", MotionNativeValue::Dp(40.0), 90.0));
    assert!(!set.set_constraint_circle("moving", "parent", MotionNativeValue::Dp(f32::NAN), 90.0));
    assert!(set.set_constraint_circle("moving", "parent", MotionNativeValue::Px(40.0), 90.0));
    assert!(state.update_motion_constraint_set("motion", edge.end_state, set));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (progress, expected) in [(0.0,(0.0,0.0)), (0.5,(78.0,42.0)), (1.0,(156.0,84.0))] {
        state.set_motion_progress("motion", progress);
        ui.frame(Input { time: progress as f64, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
        assert!((rect.x-expected.0).abs() < 0.02 && (rect.y-expected.1).abs() < 0.02, "progress {progress}: {rect:?}");
    }
    let mut set = state.clone_motion_constraint_set("motion", edge.end_state).unwrap();
    assert!(set.set_constraint_circle("moving", "marker", MotionNativeValue::Dp(40.0), 90.0));
    assert!(state.update_motion_constraint_set("motion", edge.end_state, set));
    ui.frame(Input { time: 2.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
    assert!((rect.x-95.0).abs() < 0.02 && (rect.y-85.5).abs() < 0.02, "retarget {rect:?}");
    let mut set = state.clone_motion_constraint_set("motion", edge.end_state).unwrap();
    assert!(set.clear_constraint_circle("moving"));
    assert!(state.update_motion_constraint_set("motion", edge.end_state, set));
    ui.frame(Input { time: 3.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
    assert!((rect.x).abs() < 0.02 && (rect.y).abs() < 0.02, "cleared {rect:?}");
    let mut set = state.clone_motion_constraint_set("motion", edge.end_state).unwrap();
    assert!(!set.set_constraint_size_bound("moving", MotionSizeBound::CircleTarget, Some(MotionSizeValue::Anchor(Some("moving")))));
}

#[test]
fn runtime_circle_angles_drive_relative_motion_sweep() {
    use bhoo::android_xml::{MotionEasing, MotionSizeBound, MotionSizeValue, Node, RelativeRule,
        RULE_CONSTRAINT_CIRCLE, RULE_CONSTRAINT_START_TO_START, RULE_CONSTRAINT_TOP_TO_TOP};
    for direct_edit in [false, true] {
        let mut edge = fixture::first_transition();
        let mut moving = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
        let mut marker = *edge.start.children.iter().find(|child| child.id == "marker").unwrap();
        moving.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_CIRCLE, anchor: "marker,40,0" }];
        moving.margin = [0.0; 4]; moving.margin_relative = [None; 2];
        marker.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" },
            RelativeRule { kind: RULE_CONSTRAINT_TOP_TO_TOP, anchor: "parent" }];
        marker.margin = [100.0,100.0,0.0,0.0]; marker.margin_relative = [None; 2];
        let root = Box::leak(Box::new(Node { children: Box::leak(vec![moving,marker].into_boxed_slice()), ..*edge.start }));
        edge.start = root; edge.scene.end = root;
        edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0;
        edge.scene.relative_targets = &[("moving", "marker")];
        edge.scene.quantizers = &[]; edge.scene.position_tracks = &[]; edge.scene.path_rotations = &[];
        edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
        let mut state = LayoutState::default();
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut set = state.clone_motion_constraint_set("motion", edge.end_state).unwrap();
        if direct_edit {
            set.child_mut("moving").unwrap().relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_CIRCLE, anchor: "marker,40,270" }];
        } else {
            assert!(set.set_constraint_size_bound("moving", MotionSizeBound::CircleAngle, Some(MotionSizeValue::Angle(270.0))));
        }
        assert!(state.update_motion_constraint_set("motion", edge.end_state, set));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        for (progress, x_expected, y_expected) in [(0.0,55.0,45.5), (0.5,83.28427,113.78427), (1.0,15.0,85.5)] {
            state.set_motion_progress("motion", progress);
            ui.frame(Input { time: progress as f64, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
            let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
            assert!((rect.x - x_expected).abs() < 0.03 && (rect.y - y_expected).abs() < 0.03,
                "direct {direct_edit} progress {progress}: {rect:?} expected {x_expected},{y_expected}");
        }
    }
}

#[test]
fn stateful_view_transition_animates_circular_constraint_radius_and_angle() {
    use bhoo::android_xml::{MotionEasing, MotionNativeValue, MotionPathArc, MotionSizeBound, MotionSizeValue, MotionViewTransition, Node, RelativeRule, RULE_CONSTRAINT_CIRCLE};
    let mut edge = fixture::first_transition();
    let mut moving = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
    moving.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_CIRCLE, anchor: "parent,20,0" }];
    moving.margin = [0.0; 4]; moving.margin_relative = [None; 2];
    let root = Box::leak(Box::new(Node { children: Box::leak(vec![moving].into_boxed_slice()), ..*edge.start }));
    edge.start = root; edge.scene.end = root;
    edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0;
    edge.scene.quantizers = &[]; edge.scene.position_tracks = &[]; edge.scene.path_rotations = &[];
    edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
    let transition = MotionViewTransition { id: "orbit", target: "moving", targets: &["moving"], if_tag_set: None, if_tag_not_set: None,
        sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
        duration: 1.0, up_duration: None, touch: None, independent: false, all_states: true, disabled: false,
        position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
        path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
    let mut state = LayoutState::default();
    state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
    state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
    state.set_motion_auto_transition_enabled("motion", false);
    assert!(state.install_motion_view_size_delta("motion", "orbit", &[
        (MotionSizeBound::CircleRadius, MotionSizeValue::Dimension(MotionNativeValue::Px(40.0))),
        (MotionSizeBound::CircleAngle, MotionSizeValue::Angle(90.0)),
    ]));
    assert!(state.run_motion_view_transition("motion", "orbit"));
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
    for (time, x_expected, y_expected) in [(1.0,116.0,64.0),(1.5,136.0,74.0),(2.1,156.0,84.0)] {
        ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
        assert!((rect.x - x_expected).abs() < 0.02 && (rect.y - y_expected).abs() < 0.02, "time {time}: {rect:?}");
    }
    assert!(state.set_motion_state("motion", edge.end_state));
    ui.frame(Input { time: 3.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
    assert!((rect.x - 156.0).abs() < 0.02 && (rect.y - 84.0).abs() < 0.02, "all states {rect:?}");
    state.density = 2.0;
    ui.frame(Input { time: 4.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
    assert!((rect.x - 98.0).abs() < 0.02 && (rect.y - 58.0).abs() < 0.02, "pixel radius {rect:?}");
    let mut set = state.clone_motion_constraint_set("motion", edge.end_state).unwrap();
    assert!(!set.set_constraint_size_bound("moving", MotionSizeBound::CircleAngle, Some(MotionSizeValue::Angle(f32::NAN))));
    assert!(set.set_constraint_size_bound("moving", MotionSizeBound::CircleAngle, Some(MotionSizeValue::Angle(-90.0))));
    assert!(state.update_motion_constraint_set("motion", edge.end_state, set));
    ui.frame(Input { time: 5.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
    assert!((rect.x - 18.0).abs() < 0.02 && (rect.y - 58.0).abs() < 0.02, "snapshot angle {rect:?}");
    let mut set = state.clone_motion_constraint_set("motion", edge.end_state).unwrap();
    set.child_mut("moving").unwrap().relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_CIRCLE, anchor: "parent,10,180" }];
    assert!(state.update_motion_constraint_set("motion", edge.end_state, set));
    ui.frame(Input { time: 6.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
    assert!((rect.x - 58.0).abs() < 0.02 && (rect.y - 78.0).abs() < 0.02, "direct circle edit {rect:?}");
    let mut set = state.clone_motion_constraint_set("motion", edge.end_state).unwrap();
    assert!(set.clear_constraint_circle("moving"));
    assert!(state.update_motion_constraint_set("motion", edge.end_state, set));
    ui.frame(Input { time: 7.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
    assert!(rect.x.abs() < 0.02 && rect.y.abs() < 0.02, "clear static circle {rect:?}");
    let mut set = state.clone_motion_constraint_set("motion", edge.end_state).unwrap();
    assert!(set.set_constraint_size_bound("moving", MotionSizeBound::CircleTarget, None));
    assert!(state.update_motion_constraint_set("motion", edge.end_state, set));
    ui.frame(Input { time: 8.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
    let rect = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds;
    assert!((rect.x - 58.0).abs() < 0.02 && (rect.y - 78.0).abs() < 0.02, "restore static circle {rect:?}");
}

#[test]
fn multiple_gone_chain_members_keep_androidx_anchors() {
    use bhoo::android_xml::{MotionEasing, Node, RelativeRule, Size, Visibility, RULE_CHAIN_STYLE_H,
        RULE_CONSTRAINT_PHYS_FLAGS, RULE_CONSTRAINT_START_TO_START, RULE_CONSTRAINT_START_TO_END,
        RULE_CONSTRAINT_END_TO_START, RULE_CONSTRAINT_END_TO_END};
    for rtl in [false, true] {
      for with_margins in [false, true] {
        for style in ["spread", "spread_inside", "packed"] {
            let cases = if with_margins { [(3, [65.0,65.0,142.0]), (5, [65.0,139.0,154.0]),
                (6, [137.0,150.0,150.0]), (7, [0.0,0.0,0.0])] } else {
                [(3, [72.0,72.0,132.0]), (5, [72.0,132.0,132.0]),
                 (6, [132.0,132.0,132.0]), (7, [0.0,0.0,0.0])] };
            for (mask, expected) in cases {
                let mut edge = fixture::first_transition();
                let base = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
                let ids = ["a", "b", "c"];
                let rules = [
                    vec![RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" }, RelativeRule { kind: RULE_CONSTRAINT_END_TO_START, anchor: "b" }],
                    vec![RelativeRule { kind: RULE_CONSTRAINT_START_TO_END, anchor: "a" }, RelativeRule { kind: RULE_CONSTRAINT_END_TO_START, anchor: "c" }],
                    vec![RelativeRule { kind: RULE_CONSTRAINT_START_TO_END, anchor: "b" }, RelativeRule { kind: RULE_CONSTRAINT_END_TO_END, anchor: "parent" }],
                ];
                let mut children = Vec::new();
                for (i, mut anchor_rules) in rules.into_iter().enumerate() {
                    anchor_rules.push(RelativeRule { kind: RULE_CHAIN_STYLE_H, anchor: style });
                    anchor_rules.push(RelativeRule { kind: bhoo::android_xml::RULE_CONSTRAINT_HORIZONTAL_BIAS, anchor: "0.25" });
                    anchor_rules.push(RelativeRule { kind: RULE_CONSTRAINT_PHYS_FLAGS, anchor: "11" });
                    if with_margins {
                        anchor_rules.push(RelativeRule { kind: bhoo::android_xml::RULE_CONSTRAINT_GONE_MARGINS,
                            anchor: ["-1,-1,13,-1,-1,-1", "14,-1,15,-1,-1,-1", "17,-1,-1,-1,-1,-1"][i] });
                    }
                    let margin = if with_margins { [[11.0,0.0,10.0,0.0], [20.0,0.0,30.0,0.0], [40.0,0.0,12.0,0.0]][i] } else { [0.0; 4] };
                    children.push(Node { id: ids[i], width: Size::Dp(60.0), text: "Chain", margin, margin_relative: [None; 2],
                        visibility: if mask & (1 << i) != 0 { Visibility::Gone } else { Visibility::Visible },
                        relative_rules: Box::leak(anchor_rules.into_boxed_slice()), ..base });
                }
                let labels = ["Observe A", "Observe B", "Observe C"];
                let observer_ids = ["obs_a", "obs_b", "obs_c"];
                for i in 0..3 {
                    children.push(Node { id: observer_ids[i], width: Size::Dp(10.0), text: labels[i], margin: [0.0; 4], margin_relative: [None; 2],
                        relative_rules: Box::leak(vec![RelativeRule { kind: RULE_CONSTRAINT_START_TO_END, anchor: ids[i] },
                            RelativeRule { kind: RULE_CONSTRAINT_PHYS_FLAGS, anchor: "1" }].into_boxed_slice()), ..base });
                }
                let root = Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*edge.start }));
                edge.start = root; edge.scene.end = root;
                edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0;
                edge.scene.quantizers = &[]; edge.scene.position_tracks = &[]; edge.scene.path_rotations = &[];
                edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
                let mut state = LayoutState::default(); state.rtl = rtl;
                state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
                state.set_motion_auto_transition_enabled("motion", false);
                let mut ui = Ui::default();
                let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
                ui.frame(Input::default(), bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
                for i in 0..3 {
                    let x = ui.semantics().iter().find(|node| &*node.label == labels[i]).unwrap().bounds.x;
                    assert!((x - expected[i]).abs() < 0.51, "rtl {rtl} margins {with_margins} style {style} mask {mask} observer {i}: {x} expected {}", expected[i]);
                }
                if !with_margins && style == "spread" && mask == 3 {
                    let mut end = state.clone_motion_constraint_set("motion", edge.end_state).unwrap();
                    end.child_mut("a").unwrap().visibility = Visibility::Visible;
                    end.child_mut("b").unwrap().visibility = Visibility::Visible;
                    assert!(state.update_motion_constraint_set("motion", edge.end_state, end));
                    state.set_motion_progress("motion", 0.5);
                    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
                    for (label, wanted) in labels.into_iter().zip([87.0,138.0,219.0]) {
                        let x = ui.semantics().iter().find(|node| &*node.label == label).unwrap().bounds.x;
                        assert!((x - wanted).abs() < 0.02, "rtl {rtl} midpoint {label}: {x} expected {wanted}");
                    }
                }
            }
        }
      }
    }
}

#[test]
fn gone_chain_member_keeps_androidx_anchor_position() {
    use bhoo::android_xml::{MotionEasing, Node, RelativeRule, Size, Visibility, RULE_CHAIN_STYLE_H,
        RULE_CONSTRAINT_PHYS_FLAGS, RULE_CONSTRAINT_START_TO_START, RULE_CONSTRAINT_START_TO_END,
        RULE_CONSTRAINT_END_TO_START, RULE_CONSTRAINT_END_TO_END};
    for rtl in [false, true] {
      for with_margins in [false, true] {
        let expected = if with_margins { [[0.0,201.0,291.0], [0.0,259.0,348.0], [33.0,128.0,219.0]] }
            else { [[0.0,212.0,272.0], [0.0,288.0,348.0], [57.0,117.0,177.0]] };
        for (style, positions) in ["spread", "spread_inside", "packed"].into_iter().zip(expected) {
            for (gone, wanted) in positions.into_iter().enumerate() {
                let mut edge = fixture::first_transition();
                let base = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
                let ids = ["a", "b", "c"];
                let rules = [
                    vec![RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" }, RelativeRule { kind: RULE_CONSTRAINT_END_TO_START, anchor: "b" }],
                    vec![RelativeRule { kind: RULE_CONSTRAINT_START_TO_END, anchor: "a" }, RelativeRule { kind: RULE_CONSTRAINT_END_TO_START, anchor: "c" }],
                    vec![RelativeRule { kind: RULE_CONSTRAINT_START_TO_END, anchor: "b" }, RelativeRule { kind: RULE_CONSTRAINT_END_TO_END, anchor: "parent" }],
                ];
                let mut children = Vec::new();
                for (i, mut anchor_rules) in rules.into_iter().enumerate() {
                    anchor_rules.push(RelativeRule { kind: RULE_CHAIN_STYLE_H, anchor: style });
                    anchor_rules.push(RelativeRule { kind: bhoo::android_xml::RULE_CONSTRAINT_HORIZONTAL_BIAS, anchor: "0.25" });
                    anchor_rules.push(RelativeRule { kind: RULE_CONSTRAINT_PHYS_FLAGS, anchor: "11" });
                    if with_margins {
                        anchor_rules.push(RelativeRule { kind: bhoo::android_xml::RULE_CONSTRAINT_GONE_MARGINS,
                            anchor: ["-1,-1,13,-1,-1,-1", "14,-1,15,-1,-1,-1", "17,-1,-1,-1,-1,-1"][i] });
                    }
                    let margin = if with_margins { [[11.0,0.0,10.0,0.0], [20.0,0.0,30.0,0.0], [40.0,0.0,12.0,0.0]][i] } else { [0.0; 4] };
                    children.push(Node { id: ids[i], width: Size::Dp(60.0), text: "Chain", margin, margin_relative: [None; 2],
                        visibility: if i == gone { Visibility::Gone } else { Visibility::Visible },
                        relative_rules: Box::leak(anchor_rules.into_boxed_slice()), ..base });
                }
                children.push(Node { id: "observer", width: Size::Dp(10.0), text: "Observer", margin: [0.0; 4], margin_relative: [None; 2],
                    relative_rules: Box::leak(vec![RelativeRule { kind: RULE_CONSTRAINT_START_TO_END, anchor: ids[gone] },
                        RelativeRule { kind: RULE_CONSTRAINT_PHYS_FLAGS, anchor: "1" }].into_boxed_slice()), ..base });
                let root = Box::leak(Box::new(Node { children: Box::leak(children.into_boxed_slice()), ..*edge.start }));
                edge.start = root; edge.scene.end = root;
                edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0;
                edge.scene.quantizers = &[]; edge.scene.position_tracks = &[]; edge.scene.path_rotations = &[];
                edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
                let mut state = LayoutState::default(); state.rtl = rtl;
                state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
                state.set_motion_auto_transition_enabled("motion", false);
                let mut ui = Ui::default();
                let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
                ui.frame(Input::default(), bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
                let x = ui.semantics().iter().find(|node| &*node.label == "Observer").unwrap().bounds.x;
                assert!((x - wanted).abs() < 0.51, "rtl {rtl} margins {with_margins} style {style} gone {gone}: {x} expected {wanted}");
                if !with_margins && style == "spread" && gone == 1 {
                    let mut end = state.clone_motion_constraint_set("motion", edge.end_state).unwrap();
                    end.child_mut("b").unwrap().visibility = Visibility::Visible;
                    assert!(state.update_motion_constraint_set("motion", edge.end_state, end));
                    state.set_motion_progress("motion", 0.5);
                    ui.frame(Input { time: 1.0, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
                    let x = ui.semantics().iter().find(|node| &*node.label == "Observer").unwrap().bounds.x;
                    assert!((x - 208.0).abs() < 0.02, "rtl {rtl} midpoint observer {x}");
                }
            }
        }
      }
    }
}

#[test]
fn physical_rtl_chain_uses_rightmost_members_style_and_bias() {
    use bhoo::android_xml::{MotionChainStyle, MotionEasing, MotionPathArc, MotionSizeBound, MotionSizeValue, MotionViewTransition, Node, RelativeRule, Size,
        RULE_CHAIN_STYLE_H, RULE_CONSTRAINT_HORIZONTAL_BIAS, RULE_CONSTRAINT_PHYS_FLAGS,
        RULE_CONSTRAINT_START_TO_START, RULE_CONSTRAINT_START_TO_END, RULE_CONSTRAINT_END_TO_START, RULE_CONSTRAINT_END_TO_END};
    for rtl in [false, true] {
        let mut edge = fixture::first_transition();
        let mut moving = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
        let mut marker = *edge.start.children.iter().find(|child| child.id == "marker").unwrap();
        moving.width = Size::Dp(60.0); marker.width = Size::Dp(60.0);
        moving.margin = [0.0; 4]; moving.margin_relative = [None; 2];
        marker.margin = [0.0; 4]; marker.margin_relative = [None; 2];
        moving.relative_rules = &[
            RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" },
            RelativeRule { kind: RULE_CONSTRAINT_END_TO_START, anchor: "marker" },
            RelativeRule { kind: RULE_CHAIN_STYLE_H, anchor: "packed" },
            RelativeRule { kind: RULE_CONSTRAINT_HORIZONTAL_BIAS, anchor: "0.2" },
            RelativeRule { kind: RULE_CONSTRAINT_PHYS_FLAGS, anchor: "11" },
        ];
        marker.relative_rules = &[
            RelativeRule { kind: RULE_CONSTRAINT_START_TO_END, anchor: "moving" },
            RelativeRule { kind: RULE_CONSTRAINT_END_TO_END, anchor: "parent" },
            RelativeRule { kind: RULE_CHAIN_STYLE_H, anchor: "spread" },
            RelativeRule { kind: RULE_CONSTRAINT_HORIZONTAL_BIAS, anchor: "0.8" },
            RelativeRule { kind: RULE_CONSTRAINT_PHYS_FLAGS, anchor: "11" },
        ];
        let root = Box::leak(Box::new(Node { children: Box::leak(vec![moving, marker].into_boxed_slice()), ..*edge.start }));
        edge.start = root; edge.scene.end = root;
        edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[]; edge.scene.position_tracks = &[]; edge.scene.path_rotations = &[];
        edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
        let transition = MotionViewTransition { id: "pack", target: "marker", targets: &["marker"], if_tag_set: None, if_tag_not_set: None,
            sets_tag: None, clears_tag: None, shared_value: None, easing: MotionEasing::Linear,
            duration: 1.0, up_duration: None, touch: None, independent: false, all_states: false, disabled: false,
            position_tracks: &[], cycles: &[], time_cycles: &[], keys: &[], custom_tracks: &[],
            path_arc: MotionPathArc::None, margins: [None; 6], width: None, height: None, alpha: None, visibility: None };
        let mut state = LayoutState::default(); state.rtl = rtl;
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.install_motion_view_transitions("motion", Box::leak(Box::new([transition])));
        state.set_motion_auto_transition_enabled("motion", false);
        assert!(state.install_motion_view_size_delta("motion", "pack", &[(MotionSizeBound::HorizontalChainStyle, MotionSizeValue::ChainStyle(MotionChainStyle::Packed))]));
        assert!(state.run_motion_view_transition("motion", "pack"));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        let start = if rtl { 76.0 } else { 45.6 };
        let end = if rtl { 182.4 } else { 45.6 };
        for (time, expected) in [(1.0,start),(1.5,(start+end)/2.0),(2.1,end)] {
            ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
            let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
            assert!((x - expected).abs() < 0.02, "rtl {rtl} time {time}: {x} expected {expected}");
        }
    }
}

#[test]
fn physical_anchor_overrides_form_chains_without_rtl_mirroring() {
    use bhoo::android_xml::{MotionEasing, Node, RelativeRule, RULE_CONSTRAINT_PHYS_FLAGS,
        RULE_CONSTRAINT_START_TO_START, RULE_CONSTRAINT_START_TO_END, RULE_CONSTRAINT_END_TO_START, RULE_CONSTRAINT_END_TO_END};
    for rtl in [false, true] {
        let mut edge = fixture::first_transition();
        let mut moving = *edge.start.children.iter().find(|child| child.id == "moving").unwrap();
        let mut marker = *edge.start.children.iter().find(|child| child.id == "marker").unwrap();
        moving.margin = [0.0; 4]; moving.margin_relative = [None; 2];
        marker.margin = [0.0; 4]; marker.margin_relative = [None; 2];
        moving.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_START_TO_START, anchor: "parent" },
            RelativeRule { kind: RULE_CONSTRAINT_END_TO_START, anchor: "marker" }, RelativeRule { kind: RULE_CONSTRAINT_PHYS_FLAGS, anchor: "3" }];
        marker.relative_rules = &[RelativeRule { kind: RULE_CONSTRAINT_END_TO_END, anchor: "parent" }, RelativeRule { kind: RULE_CONSTRAINT_PHYS_FLAGS, anchor: "2" }];
        let root = Box::leak(Box::new(Node { children: Box::leak(vec![moving, marker].into_boxed_slice()), ..*edge.start }));
        edge.start = root; edge.scene.end = root;
        edge.scene.easing = MotionEasing::Linear; edge.scene.stagger = 0.0;
        edge.scene.quantizers = &[]; edge.scene.position_tracks = &[]; edge.scene.path_rotations = &[];
        edge.scene.property_tracks = &[]; edge.scene.pivot_targets = &[];
        let mut state = LayoutState::default(); state.rtl = rtl;
        state.install_motion_transitions("motion", Box::leak(Box::new([edge])));
        state.set_motion_auto_transition_enabled("motion", false);
        let mut set = state.clone_motion_constraint_set("motion", edge.start_state).unwrap();
        assert!(!set.set_constraint_physical_anchor("marker", 9999, Some("moving")));
        assert!(!set.set_constraint_physical_anchor("marker", RULE_CONSTRAINT_START_TO_END, Some("missing")));
        assert!(set.set_constraint_physical_anchor("marker", RULE_CONSTRAINT_START_TO_END, Some("moving")));
        assert!(state.update_motion_constraint_set("motion", edge.start_state, set));
        let mut ui = Ui::default();
        let bounds = Rect { x: 0.0, y: 0.0, width: 348.0, height: 220.0 };
        ui.frame(Input::default(), bounds, 0.0, |frame| { root.render(frame, bounds, &mut state); });
        let x = ui.semantics().iter().find(|node| &*node.label == "Tap me").unwrap().bounds.x;
        assert!((x - 206.0/3.0).abs() < 0.02, "rtl {rtl} physical chain x {x}");
    }
}
