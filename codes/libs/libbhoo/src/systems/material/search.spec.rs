use crate::*;

#[test]
fn focused_search_caret_blinks_and_uses_measured_query_width() {
    let mut ui = Ui::default();
    ui.text_metrics.set_family_advance(0, 'i' as u32, 0.2, 0.2);
    ui.text_metrics.set_family_advance(0, 'W' as u32, 0.9, 0.9);
    let bounds = Rect { x: 0.0, y: 0.0, width: 340.0, height: 56.0 };
    ui.frame(Input::default(), bounds, 0.0, |f| { f.inline_search_bar(2400, bounds, "Search apps", "", false, true); });
    ui.adapter_focus(Some(2400));
    let draw = |ui: &mut Ui, time, query| ui.frame(Input { time, ..Input::default() }, bounds, 0.0, |f| {
        f.inline_search_bar(2400, bounds, "Search apps", query, false, true);
    });
    let caret_x = |cmds: &[DrawCommand]| cmds.iter().find_map(|c| match c {
        DrawCommand::RoundedRect { bounds, .. } if bounds.width == 2.0 && bounds.height > 15.0 => Some(bounds.x),
        _ => None,
    });
    let empty = draw(&mut ui, 0.1, "");
    assert!(!empty.iter().any(|c| matches!(c, DrawCommand::Text { text, .. } if text.as_ref() == "Search apps")));
    assert_eq!(ui.next_wakeup(), Some(0.5));
    let narrow = caret_x(&draw(&mut ui, 0.1, "iii")).unwrap();
    let wide = caret_x(&draw(&mut ui, 0.1, "WWW")).unwrap();
    assert!(wide > narrow + 20.0);
    assert!(caret_x(&draw(&mut ui, 0.6, "WWW")).is_none());
}

#[test]
fn inline_search_bar_triggers_back_and_clear_actions() {
    let mut ui = Ui::default();
    let bounds = Rect { x: 0.0, y: 0.0, width: 340.0, height: 56.0 };
    ui.frame(Input::default(), bounds, 0.0, |f| {
        f.inline_search_bar(2400, bounds, "Search apps", "calc", true, true);
    });
    let clear = ui.semantics().iter().find(|n| n.id == 2402).unwrap().bounds;
    let mut cleared = false;
    for (p, r, t) in [(true, false, 0.1), (false, true, 0.2)] {
        ui.frame(Input { pointer: Some([clear.x + 8.0, clear.y + 8.0]), pressed: p, released: r, time: t, ..Input::default() }, bounds, 0.0, |f| {
            let (_, _, c) = f.inline_search_bar(2400, bounds, "Search apps", "calc", true, true);
            cleared |= c;
        });
    }
    assert!(cleared);
}
