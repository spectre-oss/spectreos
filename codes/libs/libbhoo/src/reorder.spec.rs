use super::*;
use crate::{Input, Ui};

#[test]
fn reordering_preserves_identity_and_retargets_from_the_presented_position() {
    let slot = |x| Rect {
        x,
        y: 0.0,
        width: 44.0,
        height: 44.0,
    };
    let view = Rect {
        width: 200.0,
        height: 100.0,
        ..Rect::default()
    };
    let mut order = [10, 20, 30];
    let mut motion = ReorderMotion::default();
    let mut ui = Ui::default();
    let mut sample = |time, order: [u64; 3]| {
        let mut positions = Vec::new();
        ui.frame(
            Input {
                time,
                ..Input::default()
            },
            view,
            0.0,
            |f| {
                positions = motion.layout(
                    f,
                    view,
                    0.15,
                    order
                        .into_iter()
                        .enumerate()
                        .map(|(i, item)| (item, slot(i as f32 * 50.0))),
                );
            },
        );
        positions
    };
    sample(0.0, order);
    assert!(move_reorder_item(&mut order, 0, 2));
    assert_eq!(order, [20, 30, 10]);
    assert_eq!(sample(0.1, order)[0].x, 50.0);
    let midway = sample(0.175, order)[0].x;
    assert!((midway - 25.0).abs() < 0.01);
    assert!(move_reorder_item(&mut order, 2, 0));
    assert_eq!(sample(0.175, order)[1].x, midway);
    assert_eq!(sample(0.33, order)[1].x, 50.0);
}
