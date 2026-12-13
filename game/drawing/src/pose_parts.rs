//! A breaking hull keeps a pose per piece all match: ask `ShipPose::standing`, not for pieces.

use sim::ship_pose::ShipPose;

pub fn whole(pose: &ShipPose) -> bool {
    pose.standing.len() == 1 && pose.standing[0] == 0
}
