//! Lifeboats hung from davits, swinging plumb as she lists till her side stops them.

use crate::axes;
use crate::boat_fittings;
use crate::fittings::{stand_scaled, Coats, Fittings, Kit};
use crate::hinge_swing::{self, Hinge};
use crate::paint::Finish;
use glam::{Mat4, Vec3 as GVec3};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_fitting::FittingKind;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// Over the deck beneath.
pub const HEADROOM: f64 = 2.4;

/// Over its stems; a deck takes boats only if half a metre longer.
pub(crate) const LENGTH: f64 = 4.0;
pub const SPACING: f64 = 5.0;

/// The model is 9 m long.
pub(crate) const BOAT_SCALE: f32 = (LENGTH / 9.0) as f32;

/// Davit foot and head out of the deck's edge; tall enough a boat's cover clears a jump.
pub(crate) const DAVIT_OUT: f64 = 0.065;
pub(crate) const HEAD_OUT: f64 = 0.785;
pub(crate) const DAVIT_UP: f32 = 0.6;
pub(crate) const HEAD_UP: f64 = 3.4 * DAVIT_UP as f64;

/// Along the mesh's across, up and reach (Unity's x, y, z).
pub(crate) const DAVIT_SCALE: GVec3 = GVec3::new(0.5, DAVIT_UP, (HEAD_OUT / 1.8) as f32);

/// Open air past a boat's side, room to swing in.
pub(crate) const CLEARANCE: f64 = 0.14;

pub(crate) const DAVIT_IN: f64 = 0.35;

/// At the model's size: gunwale over its pivot amidships, and half beam.
pub(crate) const GUNWALE: f64 = 1.24;
pub(crate) const HALF_BEAM: f64 = 1.35;

/// Gunwale over the deck at its falls' hooks.
pub(crate) const HOOKED: f64 = 1.5 * DAVIT_UP as f64 - 0.02;

pub const SLIVER: f64 = 1e-4;

/// Pendulum rate and damping per second (BoatSwing).
pub const RATE: f64 = 3.0;
pub const DAMPING: f64 = 2.2;

/// Seconds: a frame that stalls does not fling it.
pub const LONGEST_STEP: f64 = 0.05;

/// Radians off her own down: past any list she floats at.
pub(crate) const OUT_MOST: f32 = 1.05;

#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    /// 1 starboard, -1 port.
    pub side: i32,
    pub deck: f64,
    pub edge: f64,
    /// Boats' middles along her.
    pub boats: Vec<f64>,
    /// A point of the line through its davits' heads, in her ship space.
    pub pivot: Vec3,
    /// Radians in before it lies against her: her boats' list limit (ShipFitting), else 0.
    pub limit: f64,
}

impl Run {
    pub fn middle(&self) -> f64 {
        self.edge + self.side as f64 * (DAVIT_OUT + HEAD_OUT)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub part: &'static str,
    /// Only the part's meshes of that finish: "boat", "cover", "davit", "blocks", "fall".
    pub named: &'static str,
    pub place: Mat4,
    pub finish: Finish,
    pub swings: bool,
}

pub fn runs(layout: &ShipLayout) -> Vec<Run> {
    let mut runs = Vec::new();
    let cells = layout
        .structure
        .as_ref()
        .map(|structure| CellMap::new(Arc::clone(structure)));
    for (index, platform) in layout.platforms.iter().enumerate() {
        let area = platform.area;
        if area.size.x < LENGTH + 0.5 {
            continue;
        }
        for side in [-1, 1] {
            let way = side as f64;
            let edge = if side < 0 {
                area.position.y
            } else {
                area.end().y
            };
            if railed(layout, index, edge) {
                continue;
            }
            let middle = edge + way * (DAVIT_OUT + HEAD_OUT);
            let outer = middle + way * (HALF_BEAM * BOAT_SCALE as f64 + CLEARANCE);
            let x = area.get_center().x;

            let below = deck_under(layout, Vec2::new(x, outer), platform.height - SLIVER);
            if below.is_nan()
                || platform.height - below < HEADROOM
                || deck_under(layout, Vec2::new(x, middle), below).is_nan()
            {
                continue;
            }
            let keel = platform.height + HOOKED - GUNWALE * BOAT_SCALE as f64;
            let reach = Rect2::from_xywh(
                area.position.x,
                edge.min(outer),
                area.size.x,
                (outer - edge).abs(),
            );
            if !open(layout, cells.as_ref(), reach, platform.height, keel) {
                continue;
            }
            let count = (area.size.x / SPACING).floor() as i32;
            let run = Run {
                side,
                deck: platform.height,
                edge,
                boats: (0..count)
                    .map(|boat| area.position.x + area.size.x * (boat as f64 + 0.5) / count as f64)
                    .collect(),
                pivot: Vec3::new(x, platform.height + HEAD_UP, middle),
                limit: limit(layout, side),
            };
            if !run.boats.is_empty() {
                runs.push(run);
            }
        }
    }
    runs
}

/// Unity's `Hang`.
pub fn hang(kit: &dyn Kit, layout: &ShipLayout) -> Vec<(Run, Vec<Piece>)> {
    if !kit.has(boat_fittings::BOAT) || !kit.has(boat_fittings::DAVIT) {
        return Vec::new();
    }
    runs(layout)
        .into_iter()
        .map(|run| {
            // Blender's -Y, the way a davit reaches, out over her side.
            let outward = axes::point(Vec3::new(0.0, 0.0, run.side as f64));
            let up = GVec3::Y;
            let across = (-outward).cross(up);
            let place = |at: GVec3, scale: GVec3| stand_scaled(at, across, outward, up, scale);
            // Unity's scales are along the mesh's across, up and reach; ours across, reach, up.
            let davit = GVec3::new(DAVIT_SCALE.x, DAVIT_SCALE.z, DAVIT_SCALE.y);
            let hangs = run.deck + HOOKED - GUNWALE * BOAT_SCALE as f64;
            let mut pieces = Vec::new();
            for &at in &run.boats {
                let boat = axes::point(Vec3::new(at, hangs, run.middle()));
                for (named, finish) in [("boat", Finish::White), ("cover", Finish::Canvas)] {
                    pieces.push(Piece {
                        part: boat_fittings::BOAT,
                        named,
                        place: place(boat, GVec3::ONE * BOAT_SCALE),
                        finish,
                        swings: true,
                    });
                }
                for end in [-1.0, 1.0] {
                    let x = at + end * (LENGTH * 0.5 - DAVIT_IN);
                    let foot = axes::point(Vec3::new(
                        x,
                        run.deck,
                        run.edge + run.side as f64 * DAVIT_OUT,
                    ));
                    for (named, finish, swings) in [
                        ("davit", Finish::White, false),
                        ("blocks", Finish::Iron, true),
                        ("fall", Finish::Canvas, true),
                    ] {
                        pieces.push(Piece {
                            part: boat_fittings::DAVIT,
                            named,
                            place: place(foot, davit),
                            finish,
                            swings,
                        });
                    }
                }
            }
            (run, pieces)
        })
        .collect()
}

pub fn dress(fittings: &mut Fittings) {
    let layout = fittings.layout();
    for (run, pieces) in hang(fittings.kit(), layout) {
        for piece in pieces {
            let coats = Coats::only(piece.finish);
            if !piece.swings {
                fittings.add_coated(piece.part, piece.place, false, coats);
                continue;
            }
            // The boat it hangs with: the nearest along her.
            let x = piece.place.w_axis.x as f64;
            let at = run
                .boats
                .iter()
                .copied()
                .min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs()))
                .unwrap_or(x);
            fittings.add_hinged(piece.part, piece.place, false, coats, hinge(&run, at));
        }
    }
}

/// Through its davits' heads, a positive turn toward starboard, its weight at the boat's middle.
pub fn hinge(run: &Run, at: f64) -> Hinge {
    let pin = axes::point(Vec3::new(at, run.pivot.y, run.pivot.z));
    let hangs = run.deck + HOOKED - GUNWALE * BOAT_SCALE as f64 * 0.5;
    let arm = GVec3::new(0.0, (hangs - run.pivot.y) as f32, 0.0);
    let limit = run.limit as f32;
    let (low, high) = if run.side > 0 {
        (-limit, OUT_MOST)
    } else {
        (-OUT_MOST, limit)
    };
    Hinge::pendulum(pin, GVec3::NEG_X, arm, low, high, hinge_swing::BOAT)
}

/// Radians about her length from her down toward starboard; `down` the world's, in sim axes.
pub fn plumb(down: Vec3, side: i32, limit: f64) -> f64 {
    let plumb = down.z.atan2(-down.y);
    if -plumb * side as f64 > limit {
        -limit * side as f64
    } else {
        plumb
    }
}

/// Stopped dead against her; the client turns the swinging pieces by -swing about the pivot.
pub fn swing_step(
    swing: &mut f64,
    swinging: &mut f64,
    plumb: f64,
    seconds: f64,
    side: i32,
    limit: f64,
) {
    *swinging += ((plumb - *swing) * RATE * RATE - *swinging * DAMPING) * seconds;
    *swing += *swinging * seconds;
    if *swing * -(side as f64) > limit {
        *swing = -limit * side as f64;
        *swinging = 0.0;
    }
}

/// Radians of list past which that side's boats could not be lowered.
fn limit(layout: &ShipLayout, side: i32) -> f64 {
    let mut limit = 0.0;
    if let Some(structure) = &layout.structure {
        for fitting in &structure.fittings {
            if fitting.kind == FittingKind::Lifeboat && fitting.side == side {
                limit = fitting.list_limit_deg * std::f64::consts::PI / 180.0;
            }
        }
    }
    limit
}

/// NaN for none.
pub fn deck_under(layout: &ShipLayout, point: Vec2, height: f64) -> f64 {
    let mut found = f64::NAN;
    for platform in &layout.platforms {
        if platform.height <= height + SLIVER
            && platform.contains(point.x, point.y)
            && (found.is_nan() || platform.height > found)
        {
            found = platform.height;
        }
    }
    found
}

/// No deck from `deck` up (another piece of it, as at a seam, counts) and no cell at its keel.
fn open(layout: &ShipLayout, cells: Option<&CellMap>, area: Rect2, deck: f64, keel: f64) -> bool {
    if layout
        .platforms
        .iter()
        .any(|platform| platform.height >= deck - SLIVER && platform.area.intersects(area, false))
    {
        return false;
    }
    let middle = area.get_center();
    cells.is_none_or(|cells| {
        cells.cell_at(Vec3::new(middle.x, keel + 0.4, middle.y)) == CellMap::NONE
    })
}

fn railed(layout: &ShipLayout, index: usize, edge: f64) -> bool {
    layout.railings.iter().any(|railing| {
        railing.platform as usize == index
            && (railing.from.y - edge).abs() < SLIVER
            && (railing.to.y - edge).abs() < SLIVER
    })
}
