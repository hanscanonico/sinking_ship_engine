//! Whether she is still in one piece at a pose. A hull that will break keeps a pose per piece
//! all match long, so ask which pieces she stands in at the tick (`ShipPose::standing`), never
//! whether she has pieces.

use sim::ship_pose::ShipPose;

pub fn whole(pose: &ShipPose) -> bool {
    pose.standing.len() == 1 && pose.standing[0] == 0
}
