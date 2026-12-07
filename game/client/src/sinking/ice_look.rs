//! The berg's and its growlers' paint (ADR 0031, 0049): Shoal's ice over its fresh snow's
//! white, its strengths `ice_carving`'s. Their meshes carry their curves and lay it out in
//! metres. Kept apart from `gpu` so `examples/ice_shots.rs` paints its ice as the game does.

use glam::{Vec3, Vec4};
use shoal_render::{Ice, MaterialDesc};

/// The ice's material: the berg's, or a growler's (`growler`), whose wet band is its own.
pub fn ice_look(growler: bool) -> MaterialDesc {
    use drawing::ice_carving::*;
    let [red, green, blue] = ICE_WHITE;
    MaterialDesc {
        base_color: Vec4::new(red, green, blue, 1.0),
        roughness: ICE_ROUGHNESS,
        normal_scale: 0.0,
        ice: Some(Ice {
            grain: ICE_GRAIN,
            relief: ICE_RELIEF,
            blue: ICE_BLUE,
            glaze: ICE_GLAZE,
            band: if growler { GROWLER_BAND } else { ICE_BAND },
            wet: ICE_WET,
            through: ICE_THROUGH,
            snow: if growler { GROWLER_SNOW } else { ICE_SNOW },
            deep: Vec3::from(ICE_DEEP),
            sparkle: ICE_SPARKLE,
        }),
        ..Default::default()
    }
}
