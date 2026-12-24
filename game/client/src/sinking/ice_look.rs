//! Ice paint (ADR 0031, 0049), apart from `gpu` so `examples/ice_shots.rs` paints it the same.

use glam::{Vec3, Vec4};
use shoal_render::{Ice, MaterialDesc, TextureHandle};

/// Times as fine as the film's is the picture on a berg, whose faces are broad, and on a growler.
const BERG_FINER: f32 = 0.4;
const GROWLER_FINER: f32 = 1.5;

/// The match's ice under its picture (`broken_ice::pictures`, uploaded); without, its paint alone.
pub fn pictured(growler: bool, on: &[TextureHandle]) -> MaterialDesc {
    let finer = if growler { GROWLER_FINER } else { BERG_FINER };
    super::broken_ice::painted(ice_look(growler), on, finer)
}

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
