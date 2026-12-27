//! Where the sea stands on her before any match.

use sim::ship_layout::ShipLayout;

/// In her own space.
pub fn waterline(layout: &ShipLayout) -> f32 {
    layout
        .structure
        .as_ref()
        .map_or(layout.freeboard, |s| s.waterline_y) as f32
}

/// On her waterline before any match: lit throughout, dry.
pub fn resting(layout: &ShipLayout) -> sim::ship_pose::ShipPose {
    sim::ship_pose::ShipPose::new(
        0.0,
        0.0,
        0.0,
        sim::transform3d::Transform3D::new(
            sim::basis::Basis::IDENTITY,
            sim::Vec3::new(0.0, -waterline(layout) as f64, 0.0),
        ),
    )
}
