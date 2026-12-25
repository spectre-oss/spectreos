//! Resolve the frame budget separately from the measured presentation intervals.
//! Some headless and variable-refresh outputs advertise no fixed interval.

pub fn frame_period(feedback: impl Iterator<Item = u64>, output_mhz: i32) -> (u64, &'static str) {
    if let Some(ns) = feedback.into_iter().find(|&ns| ns > 0) {
        (ns, "wp_presentation")
    } else if output_mhz > 0 {
        (1_000_000_000_000 / output_mhz as u64, "wl_output")
    } else {
        (16_666_667, "assumed_60hz")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feedback_then_output_then_assumption() {
        assert_eq!(
            frame_period([0, 8_333_333].into_iter(), 60_000),
            (8_333_333, "wp_presentation")
        );
        assert_eq!(
            frame_period([0].into_iter(), 90_000),
            (11_111_111, "wl_output")
        );
        for unknown in [-1, 0] {
            assert_eq!(
                frame_period([0].into_iter(), unknown),
                (16_666_667, "assumed_60hz")
            );
            assert_eq!(
                frame_period(std::iter::empty(), unknown),
                (16_666_667, "assumed_60hz")
            );
        }
    }
}
