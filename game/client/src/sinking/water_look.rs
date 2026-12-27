//! Her inside water's looks (ADR 0028, 0055), apart so `examples/water_shots.rs` draws the same.

use glam::{Vec3, Vec4};
use shoal_render::{Flow, MaterialDesc, OceanSettings, Surface, Water};

/// m/s at which her flowing water is half whitewater.
pub const INNER_FOAM: f32 = 3.0;
pub const INNER_WATER: Water = Water {
    // Half `Water::MURKY`'s: under her lamps its murk lay as a pale veil over what was drowned.
    scatter: Vec3::new(0.018, 0.029, 0.026),
    flow: Flow::Body { foam: INNER_FOAM },
    ..Water::MURKY
};
/// Brown: a floor under 30 cm of it is lost.
pub const FOULED_ABSORB: Vec3 = Vec3::new(2.4, 2.85, 3.9);
pub const FOULED_SCATTER: Vec3 = Vec3::new(0.03, 0.025, 0.015);
/// Shipped water's share of the sea's scatter: what `ocean.wgsl` keeps of it where it is churned.
pub const SHIPPED_PALE: f32 = 0.6;
/// Unity's smoothness 0.96.
pub const INNER_WATER_ROUGHNESS: f32 = 0.04;
/// Nits of the sea's light.
pub const POCKET_GLOW: f32 = 0.16;
/// Its ripples' steepness, still water's being 0.06.
pub const POCKET_LAP: f32 = 0.45;

/// Metres.
pub const POUR_THICK: f32 = 0.05;
/// m/s at which a fall is half whitewater.
pub const POUR_FOAM: f32 = 2.5;
pub const POUR_WATER: Water = Water {
    flow: Flow::Sheet {
        thick: POUR_THICK,
        foam: POUR_FOAM,
    },
    ..Water::MURKY
};

/// m/s out from the patch's middle: a pour's at its weakest and at its strongest.
pub const FROTH_SPEED: [f32; 2] = [0.4, 1.6];

pub fn sheet_look() -> MaterialDesc {
    MaterialDesc {
        roughness: INNER_WATER_ROUGHNESS,
        casts_shadow: false,
        surface: Surface::Water(INNER_WATER),
        ..Default::default()
    }
}

/// The water running over her decks: its corners carry its foam and how broken it is.
pub fn flood_look() -> MaterialDesc {
    MaterialDesc {
        surface: Surface::Water(Water {
            flow: Flow::Field,
            ..INNER_WATER
        }),
        ..sheet_look()
    }
}

/// `look` in her machinery spaces: her bilges' oil and rust are in it, and it hides the floor.
pub fn fouled(look: MaterialDesc) -> MaterialDesc {
    let Surface::Water(water) = look.surface else {
        unreachable!("what is fouled is water");
    };
    MaterialDesc {
        surface: Surface::Water(Water {
            absorb: FOULED_ABSORB,
            scatter: FOULED_SCATTER,
            ..water
        }),
        ..look
    }
}

/// `look` on a deck under the sky: the sea's own, by its hue where it is beaten full of air.
pub fn shipped(look: MaterialDesc) -> MaterialDesc {
    let Surface::Water(water) = look.surface else {
        unreachable!("what is shipped is water");
    };
    MaterialDesc {
        surface: Surface::Water(Water {
            scatter: OceanSettings::default().scatter_color * SHIPPED_PALE,
            ..water
        }),
        ..look
    }
}

/// `look` in an air pocket: it laps, shut in with her, and the sea's light comes up through it.
pub fn pocketed(look: MaterialDesc) -> MaterialDesc {
    let Surface::Water(water) = look.surface else {
        unreachable!("a pocket's is water");
    };
    MaterialDesc {
        emissive: Vec3::from(drawing::inner_pours::POCKET_COLOUR) * POCKET_GLOW,
        surface: Surface::Water(Water {
            ripple: POCKET_LAP,
            ..water
        }),
        ..look
    }
}

pub fn froth_look(round: bool) -> MaterialDesc {
    MaterialDesc {
        roughness: 0.9,
        casts_shadow: false,
        surface: Surface::Water(Water {
            flow: Flow::Froth { round },
            ..INNER_WATER
        }),
        ..Default::default()
    }
}

pub fn fall_look() -> MaterialDesc {
    MaterialDesc {
        roughness: INNER_WATER_ROUGHNESS,
        casts_shadow: false,
        surface: Surface::Water(POUR_WATER),
        ..Default::default()
    }
}

/// The sheets a body throws up round itself (`drawing::crown`).
pub fn crown_look() -> MaterialDesc {
    MaterialDesc {
        surface: Surface::Water(Water {
            flow: Flow::Thrown {
                tears: drawing::crown::TEARS,
            },
            ..POUR_WATER
        }),
        ..fall_look()
    }
}

/// `down` 0 at the fall's top, 1 at its foot; as fast as it is thrown and falls.
pub fn fall_flow(
    down: f32,
    right: Vec3,
    up: Vec3,
    forward: Vec3,
    size: Vec3,
    thrown: Vec3,
) -> Vec4 {
    let bend = 0.5 / down.max(0.02).sqrt();
    let way = -up * size.y + (right * (thrown.x * size.x) + forward * (thrown.z * size.z)) * bend;
    let way = way.normalize_or(-up);
    let falls = drawing::inner_pours::falling_speed((down.clamp(0.0, 1.0) * size.y) as f64) as f32;
    let across = drawing::inner_pours::thrown_speed((thrown.z * size.z) as f64, size.y as f64);
    way.extend(falls.hypot(across as f32))
}

/// `local` in the patch's unit square; none at its middle and round, fastest between.
pub fn froth_flow(local: Vec3, right: Vec3, forward: Vec3, size: Vec3, strength: f32) -> Vec4 {
    let out = right * (local.x * size.x) + forward * (local.z * size.z);
    let round = (Vec3::new(local.x, 0.0, local.z).length() * 2.0).min(1.0);
    let fastest = FROTH_SPEED[0] + (FROTH_SPEED[1] - FROTH_SPEED[0]) * strength.clamp(0.0, 1.0);
    let rising = (round / FROTH_FASTEST_OUT).min(1.0);
    let falling = ((1.0 - round) / (1.0 - FROTH_FASTEST_OUT)).min(1.0);
    out.normalize_or(right).extend(fastest * rising * falling)
}

/// Of the way out from its middle to its round.
pub const FROTH_FASTEST_OUT: f32 = 0.35;
