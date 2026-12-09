//! Her water's looks inside (ADR 0028, 0055): the water her rooms hold, the sheet a pour falls
//! in and the froth over both, and the flow a pour's corners carry for the water's shader. Kept
//! apart from `water` so `examples/water_shots.rs` draws its water as the game does.

use glam::{Vec3, Vec4};
use shoal_render::{Flow, MaterialDesc, Surface, Water};

/// Her water inside: the sea come in through her plating, murky North-Atlantic green-blue
/// (`Water::MURKY`), its still face as smooth as Unity's (smoothness 0.96); where it flows,
/// half covered in whitewater at `INNER_FOAM` m/s.
pub const INNER_FOAM: f32 = 3.0;
pub const INNER_WATER: Water = Water {
    flow: Flow::Body { foam: INNER_FOAM },
    ..Water::MURKY
};
pub const INNER_WATER_ROUGHNESS: f32 = 0.04;
/// How bright her water glows under a pocket, in nits of the sea's light (Unity's
/// InnerWaterPocket).
pub const POCKET_GLOW: f32 = 1.5;

/// A pour's falling sheet: her water `POUR_THICK` metres thick, half whitewater at `POUR_FOAM`
/// m/s: a fall is streaked white down it as it gathers speed.
pub const POUR_THICK: f32 = 0.05;
pub const POUR_FOAM: f32 = 2.5;
pub const POUR_WATER: Water = Water {
    flow: Flow::Sheet {
        thick: POUR_THICK,
        foam: POUR_FOAM,
    },
    ..Water::MURKY
};

/// How fast froth spreads out from the middle of its patch, m/s: a pour's at its weakest and at
/// its strongest.
pub const FROTH_SPEED: [f32; 2] = [0.4, 1.6];

/// A room's water, shallow or deep alike (how deep it is shows through it), glowing so much
/// besides (under a pocket).
pub fn sheet_look(emissive: Vec3) -> MaterialDesc {
    MaterialDesc {
        roughness: INNER_WATER_ROUGHNESS,
        emissive,
        casts_shadow: false,
        surface: Surface::Water(INNER_WATER),
        ..Default::default()
    }
}

/// Whitewater over her water, broken up and carried as it flows: a spreading front's lip, or a
/// pour's froth where it lands, fading out short of its round (`round`).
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

/// A pour's falling sheet.
pub fn fall_look() -> MaterialDesc {
    MaterialDesc {
        roughness: INNER_WATER_ROUGHNESS,
        casts_shadow: false,
        surface: Surface::Water(POUR_WATER),
        ..Default::default()
    }
}

/// The flow down a fall at `down` of the way down it (0 its top, 1 its foot), its unit sheet
/// placed along `right`, `up`, `forward` and scaled by `size`, its foot thrown out by `thrown`
/// (its sheet's own axes): its way down the sheet as bent by its throw (the throw's share there
/// going as the square root of `down`), as fast as water falls so far.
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
    let speed = drawing::inner_pours::falling_speed((down.clamp(0.0, 1.0) * size.y) as f64) as f32;
    way.extend(speed)
}

/// The flow at a corner of a patch of froth (`local`, its unit square's), placed along `right`
/// and `forward` and scaled by `size`: out from its middle, none at the middle itself (where the
/// pour comes down), as fast as `FROTH_SPEED` has it for its pour's `strength` a third of the
/// way out and slowing to none at its round.
pub fn froth_flow(local: Vec3, right: Vec3, forward: Vec3, size: Vec3, strength: f32) -> Vec4 {
    let out = right * (local.x * size.x) + forward * (local.z * size.z);
    let round = (Vec3::new(local.x, 0.0, local.z).length() * 2.0).min(1.0);
    let fastest = FROTH_SPEED[0] + (FROTH_SPEED[1] - FROTH_SPEED[0]) * strength.clamp(0.0, 1.0);
    let rising = (round / FROTH_FASTEST_OUT).min(1.0);
    let falling = ((1.0 - round) / (1.0 - FROTH_FASTEST_OUT)).min(1.0);
    out.normalize_or(right).extend(fastest * rising * falling)
}

/// How far out from its middle to its round froth spreads fastest.
pub const FROTH_FASTEST_OUT: f32 = 0.35;
