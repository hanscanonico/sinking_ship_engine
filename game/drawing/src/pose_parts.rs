//! Whether she is still in one piece at a pose (Unity's `PoseParts`). A hull that will break
//! keeps a pose for each of its pieces all match long (`ShipPose::pieces`, the first the whole
//! ship's own), so what tells she has parted is the pieces she stands in at that tick
//! (`ShipPose::standing`): the whole ship's alone until she breaks. Ask this, never whether she
//! has pieces.

use sim::ship_pose::ShipPose;

pub fn whole(pose: &ShipPose) -> bool {
    pose.standing.len() == 1 && pose.standing[0] == 0
}
