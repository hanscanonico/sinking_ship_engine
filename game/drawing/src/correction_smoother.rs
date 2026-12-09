//! The local seat's share of a correction online: when the prediction of its body jumps, the
//! body and eyes are drawn where they were and close on it at a steady pace within the net
//! rules' correction_time. Presentation only: the sim and the prediction are never nudged.

use sim::vec3::Vec3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CorrectionSmoother {
    seconds: f64,
    speed: f64,

    /// How far the body is drawn from its prediction, in the space of the piece it stands on.
    pub offset: Vec3,
}

impl CorrectionSmoother {
    pub fn new(correction_time: f64) -> CorrectionSmoother {
        CorrectionSmoother {
            seconds: correction_time,
            speed: 0.0,
            offset: Vec3::ZERO,
        }
    }

    /// The prediction jumped by so much: drawn away from where the body is drawn now.
    pub fn absorb(&mut self, by: Vec3) {
        if self.seconds <= 0.0 || by == Vec3::ZERO {
            return;
        }

        self.offset = self.offset - by;
        self.speed = self.offset.length() / self.seconds;
    }

    /// So many seconds of drawing: the offset closed on nothing at a steady pace.
    pub fn advance(&mut self, delta: f64) {
        let length = self.offset.length();
        let step = self.speed * delta;
        self.offset = if length <= step || length == 0.0 {
            Vec3::ZERO
        } else {
            self.offset * ((length - step) / length)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jump_is_drawn_away_and_closed_within_the_correction_time() {
        let mut smoother = CorrectionSmoother::new(0.2);
        smoother.absorb(Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(
            smoother.offset,
            Vec3::new(-1.0, 0.0, 0.0),
            "drawn where it was"
        );
        smoother.advance(0.1);
        assert!(
            (smoother.offset.x + 0.5).abs() < 1e-9,
            "half closed at half the time"
        );
        smoother.advance(0.1);
        assert_eq!(smoother.offset, Vec3::ZERO, "closed");
        let mut off = CorrectionSmoother::new(0.0);
        off.absorb(Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(off.offset, Vec3::ZERO, "no correction time, no smoothing");
    }
}
