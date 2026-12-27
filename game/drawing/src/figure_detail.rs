//! A seat's figure's level of detail by its height on screen, held either side of a line.

use crate::seat_figure::FAR_AT;
use glam::Vec3;

/// Shares of its own scale (`LODGroup.size`, `LODGroup.localReferencePoint`).
pub const SIZE: f32 = 1.7;
pub const MIDDLE: f32 = 0.85;

/// Whatever way it lies, swimming or crawling (Unity's bounds, a cube of 2.6 m).
pub const REACH: f32 = 1.3;

/// Shares of the window's height: GONE_AT a few pixels.
pub(crate) const GONE_AT: f32 = 0.005;

pub(crate) const DISTANT_AT: f32 = 0.06;

/// A share of the line either side of it, so the detail does not flicker there.
pub const HOLD: f32 = 0.1;

/// Metres within which a figure out of the view is still drawn, thinned, for its shadow.
pub(crate) const SHADOW_KEEP: f32 = 6.0;

pub(crate) const FAR_EVERY: u64 = 2;
pub(crate) const DISTANT_EVERY: u64 = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Detail {
    /// Nothing, and it is not posed.
    #[default]
    Gone,

    Shadow,

    Distant,

    /// Thinned (PART_LOD1).
    Far,

    Near,
}

impl Detail {
    pub fn drawn(self) -> bool {
        self != Detail::Gone
    }

    pub fn thinned(self) -> bool {
        matches!(self, Detail::Shadow | Detail::Distant | Detail::Far)
    }

    /// 0 for never.
    pub fn every(self) -> u64 {
        match self {
            Detail::Gone => 0,
            Detail::Near => 1,
            Detail::Far => FAR_EVERY,
            Detail::Distant | Detail::Shadow => DISTANT_EVERY,
        }
    }

    /// Seats take turns on different frames, so as many are posed on each.
    pub fn poses(self, seat: usize, frame: u64, was: Detail) -> bool {
        let every = self.every();
        every != 0 && (!was.drawn() || (frame + seat as u64).is_multiple_of(every))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub position: Vec3,
    pub forward: Vec3,
    tan_half: f32,
    cone_cos: f32,
    cone_sin: f32,
}

impl Eye {
    /// `fov_y` in radians; `aspect` width over height.
    pub fn new(position: Vec3, forward: Vec3, fov_y: f32, aspect: f32) -> Eye {
        let tan_half = (fov_y * 0.5).tan().max(1e-4);
        let corner = tan_half * (1.0 + (aspect.max(1e-3) * aspect.max(1e-3))).sqrt();
        let half = corner.atan();
        Eye {
            position,
            forward: forward.normalize_or(Vec3::NEG_Z),
            tan_half,
            cone_cos: half.cos(),
            cone_sin: half.sin(),
        }
    }

    /// Unity's LOD screen-relative height.
    pub fn share(&self, middle: Vec3, scale: f32) -> f32 {
        let distance = (middle - self.position).length().max(1e-3);
        (SIZE * scale) / (2.0 * distance * self.tan_half)
    }

    pub(crate) fn sees(&self, middle: Vec3, radius: f32) -> bool {
        let to = middle - self.position;
        let distance = to.length();
        if distance <= radius {
            return true;
        }

        // Within the cone widened by the ball's angle: cos(a) >= cos(half + spread).
        let cos_a = to.dot(self.forward) / distance;
        let sin_spread = (radius / distance).min(1.0);
        let cos_spread = (1.0 - (sin_spread * sin_spread)).sqrt();
        let cos_wide = (self.cone_cos * cos_spread) - (self.cone_sin * sin_spread);
        cos_a >= cos_wide
    }
}

/// Lowered by HOLD when it was over, else raised by it.
fn over(share: f32, line: f32, was_over: bool) -> bool {
    if was_over {
        share > line * (1.0 - HOLD)
    } else {
        share > line * (1.0 + HOLD)
    }
}

pub fn detail(eye: &Eye, middle: Vec3, scale: f32, was: Detail) -> Detail {
    if !eye.sees(middle, REACH * scale.max(0.01)) {
        let near = (middle - eye.position).length() <= SHADOW_KEEP;
        return if near { Detail::Shadow } else { Detail::Gone };
    }

    let share = eye.share(middle, scale);
    if !over(share, GONE_AT, was.drawn()) {
        return Detail::Gone;
    }

    if over(share, FAR_AT, was == Detail::Near) {
        Detail::Near
    } else if over(share, DISTANT_AT, matches!(was, Detail::Near | Detail::Far)) {
        Detail::Far
    } else {
        Detail::Distant
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn distance_at(share: f32, fov_y: f32) -> f32 {
        SIZE / (2.0 * share * (fov_y * 0.5).tan())
    }

    fn eye() -> Eye {
        Eye::new(Vec3::ZERO, Vec3::NEG_Z, 70f32.to_radians(), 16.0 / 9.0)
    }

    fn ahead(metres: f32) -> Vec3 {
        Vec3::new(0.0, 0.0, -metres)
    }

    #[test]
    fn unity_switches_to_the_thinned_meshes_some_metres_off() {
        let at = distance_at(FAR_AT, 60f32.to_radians());
        assert!((6.0..7.5).contains(&at), "{at}: about seven metres");
        let at = distance_at(FAR_AT, 70f32.to_radians());
        assert!((5.0..6.0).contains(&at), "{at}");
    }

    #[test]
    fn a_figure_is_whole_near_thinned_further_and_gone_far_off() {
        let eye = eye();
        assert_eq!(detail(&eye, ahead(2.0), 1.0, Detail::Gone), Detail::Near);
        assert_eq!(detail(&eye, ahead(12.0), 1.0, Detail::Gone), Detail::Far);
        assert_eq!(
            detail(&eye, ahead(40.0), 1.0, Detail::Gone),
            Detail::Distant
        );
        assert_eq!(detail(&eye, ahead(600.0), 1.0, Detail::Gone), Detail::Gone);
    }

    #[test]
    fn the_detail_holds_either_side_of_its_line() {
        let eye = eye();
        let line = distance_at(FAR_AT, 70f32.to_radians());
        let past = ahead(line * 1.05);
        assert_eq!(detail(&eye, past, 1.0, Detail::Near), Detail::Near);
        assert_eq!(detail(&eye, past, 1.0, Detail::Far), Detail::Far);
        let short = ahead(line * 0.95);
        assert_eq!(detail(&eye, short, 1.0, Detail::Near), Detail::Near);
        assert_eq!(detail(&eye, short, 1.0, Detail::Far), Detail::Far);
        assert_eq!(
            detail(&eye, ahead(line * 1.2), 1.0, Detail::Near),
            Detail::Far
        );
        assert_eq!(
            detail(&eye, ahead(line * 0.8), 1.0, Detail::Far),
            Detail::Near
        );

        // Walking slowly out and back across the line, it changes once each way.
        let mut was = Detail::Near;
        let mut changes = 0;
        for step in (0..200).chain((0..200).rev()) {
            let metres = line * (0.85 + 0.3 * step as f32 / 200.0);
            let now = detail(&eye, ahead(metres), 1.0, was);
            if now != was {
                changes += 1;
            }
            was = now;
        }
        assert_eq!(changes, 2);
    }

    #[test]
    fn behind_the_eye_it_is_gone_unless_its_shadow_may_show() {
        let eye = eye();
        assert_eq!(
            detail(&eye, Vec3::new(0.0, 0.0, 20.0), 1.0, Detail::Near),
            Detail::Gone
        );
        assert_eq!(
            detail(&eye, Vec3::new(0.0, 0.0, 3.0), 1.0, Detail::Near),
            Detail::Shadow
        );
        let edge = Vec3::new(10.0 * 1.3, 0.0, -10.0);
        assert!(eye.sees(edge, REACH));
        assert!(!eye.sees(Vec3::new(10.0 * 3.0, 0.0, -10.0), REACH));
        assert!(eye.sees(Vec3::new(0.5, 0.0, 0.5), REACH));
    }

    #[test]
    fn thinned_figures_are_posed_in_turns() {
        let mut posed = [0; 4];
        for frame in 0..8 {
            for (seat, count) in posed.iter_mut().enumerate() {
                if Detail::Far.poses(seat, frame, Detail::Far) {
                    *count += 1;
                }
            }
        }
        assert_eq!(posed, [4; 4]);
        assert!((0..8).all(|frame| Detail::Near.poses(3, frame, Detail::Near)));
        assert!((0..8).all(|frame| !Detail::Gone.poses(3, frame, Detail::Near)));
        assert!(
            Detail::Distant.poses(1, 0, Detail::Gone),
            "posed as it comes in"
        );
        let on_frame = |frame| {
            (0..8)
                .filter(|&seat| Detail::Distant.poses(seat, frame, Detail::Distant))
                .count()
        };
        assert!(
            (0..8).all(|frame| on_frame(frame) == 2),
            "as many each frame"
        );
    }
}
