//! A run's stride, the same for the arms and the head over it, so both dip on the same foot.

use crate::arm_poses::{PACE_EASE, RUN_PACE, STRIDE_LENGTH};
use crate::seat_figure::repeat;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stride {
    /// 0 to 1 through a step of each foot.
    pub at: f32,
    /// 0 standing to 1 at a run.
    pub pace: f32,
}

impl Stride {
    /// `pace` eased toward, so a stride starts and dies away rather than snapping; or taken whole.
    pub fn step(&mut self, pace: f32, eased: bool, seconds: f32) {
        self.pace = if eased {
            self.pace + (pace - self.pace) * (1.0 - (-seconds / PACE_EASE).exp())
        } else {
            pace
        };
        if self.pace > 0.01 {
            let cadence = (0.6 + 0.4 * self.pace) * RUN_PACE / STRIDE_LENGTH;
            self.at = repeat(self.at + cadence * seconds, 1.0);
        }
    }
}
