//! Her loose props drawn as the kit's models (Unity's `PropModels`, the Godot game's PropArt
//! and PropPlacing): a crate of cargo, a saloon's dining table and its chairs, each standing on
//! its underside where the sim has it between two snapshots, its box's size, facing as her
//! data says (`ShipProp::facing_deg`) and turning [`DRIFT_TURN`] for every metre it has been
//! pushed or carried from where it stood, one way or the other by its index, so a saloon's
//! chairs slid about the floor lie every which way. A prop of a kind no model has is
//! `ship_drawing::props`' box.
//!
//! Unity gathered a run of props into one mesh, made again when one moved. Here each prop is an
//! item of each of its part's shared meshes (`KitGpu::mesh`), placed afresh every frame for the
//! cost of a matrix: `ship_drawing::props` hands each modelled prop to [`items`].

// Ported and tested, not drawn yet: her props are `ship_drawing::props`' boxes till wired.
#![allow(dead_code)]

use crate::fitted::layers;
use crate::kit::{KitGpu, ModelKit, PieceKey};
use drawing::fittings::{stand_scaled, way, Kit};
use drawing::ship_drawing::CRATE_SIDE;
use glam::{Mat4, Vec3};
use shoal_render::{DrawItem, Renderer};
use sim::ship_prop::ShipProp;
use sim::vec3::Vec3 as SimVec3;

pub const CRATE: &str = "cargo_crate";
pub const TABLE: &str = "dining_table";
pub const CHAIR: &str = "dining_chair";

/// How far a piece turns for every metre it stands from where it stood, in radians
/// (PropPlacing.DRIFT_TURN).
pub const DRIFT_TURN: f64 = 0.3;

/// The part a prop of a kind is drawn as, or None for none.
pub fn part_of(kind: &str) -> Option<&'static str> {
    match kind {
        "cargo" => Some(CRATE),
        "dining_table" => Some(TABLE),
        "dining_chair" => Some(CHAIR),
        _ => None,
    }
}

/// Whether a prop is drawn as a model of the kit: what `ship_drawing::props` asks (`modelled`).
pub fn modelled(kit: &ModelKit, prop: &ShipProp) -> bool {
    part_of(&prop.kind).is_some_and(|part| kit.has(part))
}

/// The way a prop faces standing at a point, in her plan, as a turn from her +x toward her +z
/// in radians.
pub fn yaw(prop: &ShipProp, pos: SimVec3, index: usize) -> f64 {
    let moved = (pos.x - prop.pos.x).hypot(pos.z - prop.pos.z);
    let turn = moved * DRIFT_TURN * if index.is_multiple_of(2) { 1.0 } else { -1.0 };
    prop.facing_deg.to_radians() + turn
}

/// Where a prop's model is set down standing at a point of her ship space: its pivot at the
/// point, its front the way it faces, scaled from the model's own box to the prop's
/// (`CRATE_SIDE` of its radius either side, its height up). None for a prop no model draws.
pub fn place(kit: &ModelKit, prop: &ShipProp, pos: SimVec3, index: usize) -> Option<Mat4> {
    let part = kit.at(kit.part(part_of(&prop.kind)?)?);
    let size = part.max - part.min;
    let yaw = yaw(prop, pos, index);
    let front = sim::vec2::Vec2::new(yaw.cos(), yaw.sin());
    let across = sim::vec2::Vec2::new(front.y, -front.x);
    let side = (prop.radius * CRATE_SIDE * 2.0) as f32;
    let scale = Vec3::new(
        side / size.x.max(0.01),
        side / size.z.max(0.01),
        prop.height as f32 / size.y.max(0.01),
    );
    Some(stand_scaled(
        drawing::axes::point(pos),
        way(across),
        way(front),
        Vec3::Y,
        scale,
    ))
}

/// A modelled prop's draw items, in her ship space (the frame lays her pose on them): an item
/// of each of its part's pieces' shared meshes, inside her or in the open air as told, casting
/// a shadow.
#[allow(clippy::too_many_arguments)]
pub fn items(
    r: &mut Renderer,
    gpu: &mut KitGpu,
    kit: &ModelKit,
    prop: &ShipProp,
    pos: SimVec3,
    index: usize,
    inside: bool,
    out: &mut Vec<DrawItem>,
) {
    let (Some(place), Some(part)) = (
        place(kit, prop, pos, index),
        part_of(&prop.kind).and_then(|p| kit.part(p)),
    ) else {
        return;
    };
    for (piece, made) in kit.at(part).pieces.iter().enumerate() {
        let key = PieceKey {
            part: part as u32,
            piece: piece as u32,
            mirrored: false,
        };
        let mesh = gpu.mesh(r, kit, key);
        out.push(
            DrawItem::new(mesh, gpu.material(made.finish, true), place).with_layers(layers(inside)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::models_dir;

    fn prop(kind: &str) -> ShipProp {
        ShipProp {
            kind: kind.to_owned(),
            pos: SimVec3::new(10.0, 4.0, -2.0),
            facing_deg: 90.0,
            radius: 0.5,
            height: 0.75,
            ..ShipProp::default()
        }
    }

    #[test]
    fn a_prop_stands_its_box_where_it_is_and_faces_its_way() {
        let kit = ModelKit::read(&models_dir()).expect("the models");
        for kind in ["cargo", "dining_table", "dining_chair"] {
            let prop = prop(kind);
            assert!(modelled(&kit, &prop), "{kind}");
            let place = place(&kit, &prop, prop.pos, 0).expect("placed");
            let part = kit.at(kit.part(part_of(kind).unwrap()).unwrap());
            let lo = place.transform_point3(part.min);
            let hi = place.transform_point3(part.max);
            let size = (hi - lo).abs();
            let side = (prop.radius * CRATE_SIDE * 2.0) as f32;
            assert!(
                (size.y - 0.75).abs() < 1e-4,
                "{kind} as high as the prop: {size}"
            );
            assert!(
                (size.x - side).abs() < 1e-4 && (size.z - side).abs() < 1e-4,
                "{kind}: {size}"
            );
            assert!(place.determinant() > 0.0, "{kind} unmirrored");
            // Facing 90 degrees from her +x toward her +z: its front (the model's +Z) is her +z.
            let front = place.transform_vector3(Vec3::Z).normalize();
            assert!(front.distance(Vec3::Z) < 1e-5, "{kind} faces {front}");
        }
        assert!(!modelled(&kit, &prop("lifebuoy")));
        assert!(place(&kit, &prop("lifebuoy"), SimVec3::default(), 0).is_none());
    }

    #[test]
    fn a_pushed_prop_turns_one_way_or_the_other_by_its_index() {
        let prop = prop("dining_chair");
        let moved = SimVec3::new(prop.pos.x + 2.0, prop.pos.y, prop.pos.z);
        let still = yaw(&prop, prop.pos, 0);
        assert!((still - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        assert!((yaw(&prop, moved, 0) - still - 0.6).abs() < 1e-12);
        assert!((yaw(&prop, moved, 1) - still + 0.6).abs() < 1e-12);
    }
}
