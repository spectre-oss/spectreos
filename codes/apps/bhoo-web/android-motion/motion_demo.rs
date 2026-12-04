use crate::android_motion_layout::{LAYOUT, install_motion_scenes};
use bhoo::{Frame, Rect, android_xml::LayoutState};

pub struct MotionDemo {
    pub state: LayoutState,
    pub trigger_counts: [u32; 2],
}

impl Default for MotionDemo {
    fn default() -> Self {
        let mut state = LayoutState::default();
        install_motion_scenes(&mut state);
        state.set_motion_auto_transition_enabled("motion", false);
        Self {
            state,
            trigger_counts: [0; 2],
        }
    }
}

impl MotionDemo {
    pub fn show(&mut self, frame: &mut Frame<'_>, width: f32, height: f32) {
        let bounds = Rect {
            x: 0.0,
            y: 0.0,
            width,
            height,
        };
        LAYOUT.render(frame, bounds, &mut self.state);
        for event in self.state.take_motion_trigger_events() {
            if event.cross && event.positive && event.trigger.on_positive == "markerEnter" {
                self.trigger_counts[0] += 1;
            }
            if event.cross && event.negative && event.trigger.on_negative == "markerExit" {
                self.trigger_counts[1] += 1;
            }
        }
    }

    pub fn seek(&mut self, progress: f32) {
        self.state.set_motion_progress("motion", progress);
    }

    pub fn play(&mut self, toward_end: bool) {
        self.state.play_motion("motion", toward_end);
    }
}
