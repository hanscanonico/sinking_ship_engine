use crate::grasp::Reach;
use glam::Vec3;

/// Metres either side of an edge that a climber's feet are lifted over it, and the most they are.
const LIFTS_BY: f32 = 0.45;
const LIFTS_MOST: f32 = 0.6;
const SOLE_OVER: f32 = 0.1;

/// What a climber goes up by and over.
#[derive(Clone, Debug)]
pub struct Climbs {
    /// In the world.
    pub(super) hands: [Reach; 2],
    /// The top of what it goes over, and its way over it, in its piece's space.
    pub(super) over: Vec3,
    pub(super) ahead: Vec3,
}

impl Climbs {
    /// An ankle's place, its foot lifted over the edge as it goes by.
    pub(super) fn lifted(&self, ankle: Vec3) -> Vec3 {
        let off = (ankle - self.over).dot(self.ahead).abs();
        let need = self.over.y + SOLE_OVER - ankle.y;
        if off >= LIFTS_BY || need <= 0.0 {
            return ankle;
        }
        let near = ((LIFTS_BY - off) / (LIFTS_BY * 0.6)).min(1.0);
        // Hung far under it, on the rungs still, a foot is not yet on its way over.
        let far = ((LIFTS_MOST * 1.5 - need) / (LIFTS_MOST * 0.5)).clamp(0.0, 1.0);
        ankle + (Vec3::Y * need.min(LIFTS_MOST) * near * far)
    }
}
