//! A funnel's rim, pipes and clamps, drawn into her standing part's mesh so they fall with her.

use crate::axes;
use crate::mesh_builder::{MeshBuilder, Ring};
use crate::paint::ShipPaint;
use crate::spars::Funnel;
use glam::Vec3 as GVec3;
use sim::ship_blocker::ShipBlocker;
use sim::vec3::Vec3;

pub(crate) const RIM_OUT: f32 = 0.04;
pub(crate) const RIM_DEEP: f32 = 0.12;

/// PIPE_OUT is its axis's distance out of her side.
pub const PIPE: f32 = 0.06;
pub(crate) const PIPE_OUT: f32 = 0.16;
pub(crate) const WHISTLE_AT: f32 = 0.7;
pub(crate) const WASTE_RISE: f32 = 0.5;
pub(crate) const CLAMP_SPACING: f32 = 2.5;

/// A funnel this round or more has her fittings at twice the size.
pub(crate) const BIG_FROM: f64 = 3.3;

const PIPE_SIDES: usize = 10;

/// In her ship space.
pub fn dress(mesh: &mut MeshBuilder, blocker: &ShipBlocker, foot: f64, top: f32) {
    let scale = if blocker.radius >= BIG_FROM { 2.0 } else { 1.0 };
    let radius = blocker.radius as f32;
    let bottom = foot as f32;
    let centre = blocker.centre;
    let out = PIPE_OUT * scale;
    let pipe = PIPE * scale;

    mesh.cylinder(
        ShipPaint::FunnelTop.index(),
        axes::point_of(centre.x, (top - RIM_DEEP) as f64, centre.y),
        radius + RIM_OUT,
        RIM_DEEP,
        48,
        false,
    );

    // The whistle's steam pipe up her fore face, the waste pipe up her after face over her top.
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

const SIDES: usize = 56;
/// The hoop her stays are made fast to, close under her black: metres under it, deep and proud.
pub const HOOP_UNDER: f64 = 0.2;
const HOOP: f64 = 0.24;
const HOOP_PROUD: f64 = 0.07;
const LIP: f64 = 0.33;
const LIP_PROUD: f64 = 0.09;
/// Her plate's thickness at her rim, and how far down her bore is drawn.
const PLATE: f64 = 0.12;
const BORE: f64 = 2.5;
/// Where she comes through her casing.
const COAMING: f64 = 0.3;
const COAMING_PROUD: f64 = 0.12;

/// A pipe up her: how far out of her plate, its radius, and its head as a share of her height.
struct Pipe {
    fore: bool,
    out: f64,
    radius: f64,
    head: f64,
}

/// As Plate III has them: two up her fore face, her whistle on the outer, one up her after face.
const PIPES: [Pipe; 3] = [
    Pipe {
        fore: true,
        out: 0.34,
        radius: 0.2,
        head: 0.9,
    },
    Pipe {
        fore: true,
        out: 0.86,
        radius: 0.14,
        head: 0.76,
    },
    Pipe {
        fore: false,
        out: 0.4,
        radius: 0.2,
        head: 0.84,
    },
];
const PIPE_CLAMPS: f64 = 4.35;
const CLAMP_HALF: f64 = 0.06;

/// The bent steam pipe on each of her sides: aft of her middle, over her casing, across, thick.
const HAIRPIN_AT: f64 = 0.7;
const HAIRPIN_HIGH: f64 = 4.4;
const HAIRPIN_WIDE: f64 = 0.95;
const HAIRPIN: f64 = 0.17;

/// A raked funnel over `foot`, whole: her plate, hoops, bore and pipes, in her ship space.
pub fn raked(mesh: &mut MeshBuilder, funnel: &Funnel, foot: f64) {
    let (buff, black) = (ShipPaint::Funnel.index(), ShipPaint::FunnelTop.index());
    let axis = &funnel.axis;
    let ring = |y: f64, out: f64| axis.ring(y, funnel.long + out, funnel.wide + out);
    let level = |out: f64| axis.level(foot, funnel.long + out, funnel.wide + out);
    // Over the slope of its foot, whose rings lie level where the rest lie square to it.
    let squared = foot + funnel.long * axis.rake + COAMING * 2.0;
    if squared < funnel.black {
        mesh.skin(buff, level(0.0), ring(squared, 0.0), SIDES);
        mesh.skin(buff, ring(squared, 0.0), ring(funnel.black, 0.0), SIDES);
        let collar = axis.level(
            foot + COAMING,
            funnel.long + COAMING_PROUD,
            funnel.wide + COAMING_PROUD,
        );
        let house = ShipPaint::House.index();
        mesh.skin(house, level(COAMING_PROUD), collar, SIDES);
        mesh.skin(
            house,
            collar,
            axis.level(foot + COAMING + 0.04, funnel.long, funnel.wide),
            SIDES,
        );
        hoop(
            mesh,
            buff,
            &ring,
            funnel.black - HOOP_UNDER,
            HOOP,
            HOOP_PROUD,
        );
    }
    let under = funnel.black.max(foot);
    mesh.skin(black, ring(under, 0.0), ring(funnel.top, 0.0), SIDES);
    hoop(mesh, black, &ring, funnel.top - LIP * 0.5, LIP, LIP_PROUD);
    let mouth = ring(funnel.top, -PLATE);
    mesh.skin(
        black,
        ring(funnel.top, 0.0),
        ring(funnel.top + 0.02, -PLATE),
        SIDES,
    );
    let deep = ring(funnel.top - BORE, -PLATE);
    mesh.bore(black, deep, mouth, SIDES);
    mesh.disc(black, deep, SIDES, true);

    for pipe in &PIPES {
        up_her(mesh, funnel, foot, pipe);
    }
    for side in [-1.0, 1.0] {
        hairpin(mesh, funnel, foot, side);
    }
}

fn hoop(
    mesh: &mut MeshBuilder,
    paint: usize,
    ring: &dyn Fn(f64, f64) -> Ring,
    middle: f64,
    deep: f64,
    proud: f64,
) {
    let (low, high) = (middle - deep * 0.5, middle + deep * 0.5);
    let eased = 0.03;
    mesh.skin(paint, ring(low - eased, 0.0), ring(low, proud), SIDES);
    mesh.skin(paint, ring(low, proud), ring(high, proud), SIDES);
    mesh.skin(paint, ring(high, proud), ring(high + eased, 0.0), SIDES);
}

fn up_her(mesh: &mut MeshBuilder, funnel: &Funnel, foot: f64, pipe: &Pipe) {
    let way = if pipe.fore { 1.0 } else { -1.0 };
    let axis = funnel.axis.beside(way * (funnel.long + pipe.out), 0.0);
    let height = |share: f64| funnel.axis.foot.y + (funnel.top - funnel.axis.foot.y) * share;
    let head = height(pipe.head);
    if head <= foot {
        return;
    }
    let ring = |y: f64| axis.ring(y, pipe.radius, pipe.radius);
    let split = funnel.black.clamp(foot, head);
    for (paint, low, high) in [
        (ShipPaint::Funnel, foot, split),
        (ShipPaint::FunnelTop, split, head),
    ] {
        if high > low {
            mesh.skin(paint.index(), ring(low), ring(high), PIPE_SIDES);
        }
    }
    mesh.disc(ShipPaint::FunnelTop.index(), ring(head), PIPE_SIDES, true);
    let (up, fore) = (axis.up(), axis.fore());
    let mut y = foot + PIPE_CLAMPS * 0.5;
    while y < head {
        let reach = (pipe.out + pipe.radius) * 0.5;
        let middle = axes::point(axis.at(y)) - fore * (way * (pipe.out - reach)) as f32;
        let paint = if y > funnel.black {
            ShipPaint::FunnelTop
        } else {
            ShipPaint::Funnel
        };
        mesh.block(
            paint.index(),
            middle,
            axes::STARBOARD * (pipe.radius * 1.35) as f32,
            up * CLAMP_HALF as f32,
            fore * (reach + 0.04) as f32,
        );
        y += PIPE_CLAMPS;
    }
    if pipe.fore && pipe.radius < 0.2 {
        whistle_at(mesh, axis.at(head), 2.0);
    }
}

/// Up her side, over in a half round and down again, to let the pipe grow as it heats.
fn hairpin(mesh: &mut MeshBuilder, funnel: &Funnel, foot: f64, side: f64) {
    let legs = [
        -HAIRPIN_AT - HAIRPIN_WIDE * 0.5,
        -HAIRPIN_AT + HAIRPIN_WIDE * 0.5,
    ];
    let place = |along: f64, y: f64| -> GVec3 {
        let across = funnel.wide * (1.0 - (along / funnel.long).powi(2)).sqrt() + HAIRPIN;
        axes::point(funnel.axis.beside(along, side * across).at(y))
    };
    let shoulder = foot + HAIRPIN_HIGH - HAIRPIN_WIDE * 0.5;
    if shoulder >= funnel.black {
        return;
    }
    let mut run: Vec<GVec3> = vec![place(legs[0], foot)];
    const BENDS: usize = 8;
    for step in 0..=BENDS {
        let angle = std::f64::consts::PI * step as f64 / BENDS as f64;
        run.push(place(
            -HAIRPIN_AT - HAIRPIN_WIDE * 0.5 * angle.cos(),
            shoulder + HAIRPIN_WIDE * 0.5 * angle.sin(),
        ));
    }
    run.push(place(legs[1], foot));
    for pair in run.windows(2) {
        mesh.rod(
            ShipPaint::Funnel.index(),
            pair[0],
            pair[1],
            HAIRPIN as f32,
            PIPE_SIDES,
        );
    }
}
