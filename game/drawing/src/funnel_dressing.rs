//! What a funnel of hers carries, drawn into the mesh of her standing part so it falls with her
//! (StructureView) (Unity's `FunnelDressing`): a black rim proud of her top; up her fore face
//! the steam pipe to her whistle, WHISTLE_AT of her standing height up; up her after face the
//! waste steam pipe to its mouth WASTE_RISE over her top; and a clamp holding each pipe every
//! CLAMP_SPACING — the Godot game's DeckWorks.funnel. A funnel of BIG_FROM round or more takes
//! them all twice the size. Drawn only (D6).
//!
//! The client calls `dress` for each funnel of her standing part (C# `StructureView`), into
//! that part's builder.

use crate::axes;
use crate::mesh_builder::MeshBuilder;
use crate::paint::ShipPaint;
use sim::ship_blocker::ShipBlocker;
use sim::vec3::Vec3;

/// How far proud of her side her rim stands, and how deep under her top it is.
pub(crate) const RIM_OUT: f32 = 0.04;
pub(crate) const RIM_DEEP: f32 = 0.12;

/// A pipe's radius, and how far its axis stands out of her side.
pub const PIPE: f32 = 0.06;
pub(crate) const PIPE_OUT: f32 = 0.16;
pub(crate) const WHISTLE_AT: f32 = 0.7;
pub(crate) const WASTE_RISE: f32 = 0.5;
pub(crate) const CLAMP_SPACING: f32 = 2.5;

/// A funnel this round or more has her fittings at twice the size.
pub(crate) const BIG_FROM: f64 = 3.3;

const PIPE_SIDES: usize = 10;

/// Her fittings on her standing part, from foot to top, in her ship space.
pub fn dress(mesh: &mut MeshBuilder, blocker: &ShipBlocker, foot: f64, top: f32) {
    let scale = if blocker.radius >= BIG_FROM { 2.0 } else { 1.0 };
    let radius = blocker.radius as f32;
    let bottom = foot as f32;
    let centre = blocker.centre;
    let out = PIPE_OUT * scale;
    let pipe = PIPE * scale;

    // The rim.
    mesh.cylinder(
        ShipPaint::FunnelTop.index(),
        axes::point_of(centre.x, (top - RIM_DEEP) as f64, centre.y),
        radius + RIM_OUT,
        RIM_DEEP,
        48,
        false,
    );

    // The steam pipe up her fore face to the whistle, the waste pipe up her after face over her
    // top.
    let whistle = bottom + (top - bottom) * WHISTLE_AT;
    let fore = centre.x + (radius + out) as f64;
    let aft = centre.x - (radius + out) as f64;
    if whistle > bottom {
        mesh.cylinder(
            ShipPaint::Steel.index(),
            axes::point_of(fore, bottom as f64, centre.y),
            pipe,
            whistle - bottom,
            PIPE_SIDES,
            false,
        );
        whistle_at(mesh, Vec3::new(fore, whistle as f64, centre.y), scale);
    }
    mesh.cylinder(
        ShipPaint::Funnel.index(),
        axes::point_of(aft, bottom as f64, centre.y),
        pipe,
        top + WASTE_RISE * scale - bottom,
        PIPE_SIDES,
        false,
    );
    mesh.cylinder(
        ShipPaint::FunnelTop.index(),
        axes::point_of(
            aft,
            (top + WASTE_RISE * scale - 0.06 * scale) as f64,
            centre.y,
        ),
        pipe * 1.35,
        0.06 * scale,
        PIPE_SIDES,
        false,
    );

    // The clamps, a band from her face round each pipe.
    let spacing = CLAMP_SPACING * scale;
    let mut height = bottom + spacing * 0.5;
    while height < top - RIM_DEEP - spacing * 0.25 {
        clamp(
            mesh,
            centre.x - radius as f64,
            -1.0,
            height,
            centre.y,
            out + pipe,
            scale,
        );
        if height < whistle - spacing * 0.25 {
            clamp(
                mesh,
                centre.x + radius as f64,
                1.0,
                height,
                centre.y,
                out + pipe,
                scale,
            );
        }
        height += spacing;
    }
}

fn clamp(mesh: &mut MeshBuilder, face: f64, way: f64, height: f32, z: f64, reach: f32, scale: f32) {
    let half = 0.035 * scale;
    let wide = (0.072 * scale) as f64;
    let a = axes::point_of(face - way * 0.01, (height - half) as f64, z - wide);
    let b = axes::point_of(
        face + way * (reach as f64 + 0.012 * scale as f64),
        (height + half) as f64,
        z + wide,
    );
    mesh.cuboid(ShipPaint::Steel.index(), a.min(b), a.max(b));
}

/// A steam whistle on top of its pipe: a valve body, and three bells of falling height.
fn whistle_at(mesh: &mut MeshBuilder, at: Vec3, scale: f32) {
    mesh.cylinder(
        ShipPaint::Steel.index(),
        axes::point_of(at.x, at.y, at.z),
        0.09 * scale,
        0.12 * scale,
        PIPE_SIDES,
        false,
    );
    for (bell, height) in [0.62f32, 0.46, 0.34].into_iter().enumerate() {
        let z = at.z + (bell as f64 - 1.0) * 0.1 * scale as f64;
        mesh.cylinder(
            ShipPaint::Steel.index(),
            axes::point_of(at.x, at.y + 0.12 * scale as f64, z),
            0.045 * scale,
            height * scale,
            PIPE_SIDES,
            false,
        );
    }
}
