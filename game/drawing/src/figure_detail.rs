//! How much of a seat's figure is drawn this frame, and whether it is posed anew (Unity's
//! `LODGroup` on `SeatFigure`: its whole meshes while it stands taller than `FAR_AT` of the
//! window's height, its thinned ones (PART_LOD1) under that). A crowd of 128 seats asks more:
//! a figure out of the eye's view is neither posed nor drawn — unless it stands near enough
//! that its shadow may fall into the view, when it is drawn thinned for its shadow —, nor is
//! one so far off that it stands a few pixels tall; and a thinned figure is posed anew only
//! every few frames, its last pose drawn where it stands now in between.
//!
//! The choice holds a little either side of each line (HOLD), so a figure standing on one does
//! not flicker between its meshes.
//!
//! Engine-free: the client hands it the eye (its place, the way it looks, its field of view
//! and the window's shape), each figure's middle in the world and its height, and the detail
//! the figure was drawn at last; it says what to draw it at now.

use crate::seat_figure::FAR_AT;
use glam::Vec3;

/// How tall a figure is taken to stand, as a share of its own scale (`LODGroup.size`), and
/// how high its middle is over its feet (`LODGroup.localReferencePoint`).
pub const SIZE: f32 = 1.7;
pub const MIDDLE: f32 = 0.85;

/// How far a figure reaches from its middle, whatever way it lies: a swimmer lies along the
/// sea, a crawler along the floor (Unity's bounds, a cube of 2.6 m).
pub const REACH: f32 = 1.3;

/// The share of the window's height under which a figure is not drawn at all: a few pixels.
pub(crate) const GONE_AT: f32 = 0.005;

/// The share of the window's height under which a thinned figure is posed only every
/// `DISTANT_EVERY` frames rather than `FAR_EVERY`.
pub(crate) const DISTANT_AT: f32 = 0.06;

/// How far either side of a line a figure's detail holds: a share of the line.
pub const HOLD: f32 = 0.1;

/// Metres within which a figure out of the view is still drawn, thinned, for its shadow.
pub(crate) const SHADOW_KEEP: f32 = 6.0;

/// Every how many frames a figure drawn thinned is posed anew: in the view, far, and further.
pub(crate) const FAR_EVERY: u64 = 2;
pub(crate) const DISTANT_EVERY: u64 = 4;

/// What of a figure is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Detail {
    /// Nothing, and it is not posed.
    #[default]
    Gone,

    /// Out of the view but near: thinned, for its shadow.
    Shadow,

    /// In the view, thinned, posed every DISTANT_EVERY frames.
    Distant,

    /// In the view, thinned (PART_LOD1).
    Far,

    /// In the view, whole.
    Near,
}

impl Detail {
    /// Whether it is drawn at all.
    pub fn drawn(self) -> bool {
        self != Detail::Gone
    }

    /// Whether it is drawn in its thinned meshes.
    pub fn thinned(self) -> bool {
        matches!(self, Detail::Shadow | Detail::Distant | Detail::Far)
    }

    /// Every how many frames it is posed anew: 0 for never.
    pub fn every(self) -> u64 {
        match self {
            Detail::Gone => 0,
            Detail::Near => 1,
            Detail::Far => FAR_EVERY,
            Detail::Distant | Detail::Shadow => DISTANT_EVERY,
        }
    }

    /// Whether a seat's figure drawn at this detail is posed anew on a frame: every frame near,
    /// else every so many, the seats taking their turns on different frames so as many are
    /// posed on each. One that was not drawn the frame before is posed whatever the frame.
    pub fn poses(self, seat: usize, frame: u64, was: Detail) -> bool {
        let every = self.every();
        every != 0 && (!was.drawn() || (frame + seat as u64).is_multiple_of(every))
    }
}

/// The eye a crowd is drawn for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub position: Vec3,
    pub forward: Vec3,
    /// `tan` of half the vertical field of view.
    tan_half: f32,
    /// The cosine and sine of the half-angle of a cone round `forward` holding the whole view.
    cone_cos: f32,
    cone_sin: f32,
}

impl Eye {
    /// The eye at a place, looking a way, with a vertical field of view (radians) through a
    /// window so wide over its height.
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

    /// The share of the window's height a figure so tall (its scale), its middle at a place,
    /// stands (Unity's LOD screen-relative height).
    pub fn share(&self, middle: Vec3, scale: f32) -> f32 {
        let distance = (middle - self.position).length().max(1e-3);
        (SIZE * scale) / (2.0 * distance * self.tan_half)
    }

    /// Whether any of a ball (its middle, its radius) can be in the view: a cone round the way
    /// the eye looks wide enough to hold the window's corners, widened by the ball.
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

/// A share of the window's height compared with a line, held a little either side of it: above
/// it the higher detail when it was at it, else only above the line raised by HOLD.
fn over(share: f32, line: f32, was_over: bool) -> bool {
    if was_over {
        share > line * (1.0 - HOLD)
    } else {
        share > line * (1.0 + HOLD)
    }
}

/// What a figure is drawn at now, its middle at a place, so tall (its scale), drawn at `was`
/// the frame before.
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

/// How far off a figure of the sim's height stands at a share of the window's height, through
/// a vertical field of view (radians): where each line falls, for the eye of a reader.
pub fn distance_at(share: f32, fov_y: f32) -> f32 {
    SIZE / (2.0 * share * (fov_y * 0.5).tan())
}

#[cfg(test)]
mod tests {
    use super::*;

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
        // Just past the line: a whole figure stays whole, a thinned one stays thinned.
        let past = ahead(line * 1.05);
        assert_eq!(detail(&eye, past, 1.0, Detail::Near), Detail::Near);
        assert_eq!(detail(&eye, past, 1.0, Detail::Far), Detail::Far);
        let short = ahead(line * 0.95);
        assert_eq!(detail(&eye, short, 1.0, Detail::Near), Detail::Near);
        assert_eq!(detail(&eye, short, 1.0, Detail::Far), Detail::Far);
        // Well past either side, it changes.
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
        // Beside the view's edge, its reach still in it: drawn.
        let edge = Vec3::new(10.0 * 1.3, 0.0, -10.0);
        assert!(eye.sees(edge, REACH));
        assert!(!eye.sees(Vec3::new(10.0 * 3.0, 0.0, -10.0), REACH));
        // Standing in it, whatever way the eye looks.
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
