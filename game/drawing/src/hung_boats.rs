//! Lifeboats hung from their davits' heads beside the open long edges of every deck that stands
//! high enough over the deck beneath, where the air beyond the edge is open — not a railed
//! edge, nor the seam where a deck cut round an opening meets another piece of itself (the
//! Godot game's ShipFittings._lifeboats and Lifeboat) (Unity's `HungBoats` and `BoatSwing`):
//! the steamer's boat deck carries hers so. A run of them on a side hangs from the line through
//! its davits' heads (`swing_step`): plumb in the world as she lists, so on her low side they
//! swing out clear of her and on her high side in, lying against her past her boats' list
//! limit; a lurch sets them swinging. The boat is the stowed boat's model (`boat_fittings::BOAT`)
//! drawn at a lifeboat's length, without its chocks or its varnished wood; its davits are the
//! boat davit's model turned out over the side, its bar standing on her and its blocks and fall
//! swinging with the boat. A boat stowed on chocks where her data has a box stays
//! BoatFittings'. Drawn only: no rule reads where a boat hangs (D6).
//!
//! Unity hung them as GameObjects under her node, each run's under a node swung by its
//! BoatSwing. Here `hang` hands each run with its pieces, each placed in her ship space and
//! marked whether it swings with the run (about `Run::pivot`) or stands on her; every piece is
//! drawn out in the open air. `dress` sets them down among her fittings, what swings on the
//! hinge of its boat (`hinge`: a pendulum about the line through its davits' heads, its weight
//! at the boat's middle, stopped by her side as `plumb` is), which the client swings as her
//! motion pulls it (`hinge_swing`); `swing_step` is Unity's BoatSwing as it stepped a run.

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

/// A deck edge hangs boats only when it stands at least this high over the deck beneath.
pub const HEADROOM: f64 = 2.4;

/// A hung boat's length over its stems, and how far apart they hang; a deck takes boats only if
/// it is half a metre longer than one.
pub(crate) const LENGTH: f64 = 4.0;
pub const SPACING: f64 = 5.0;

/// A boat's model drawn at a lifeboat's length.
pub(crate) const BOAT_SCALE: f32 = (LENGTH / 9.0) as f32;

/// How far out of the deck's edge a davit's foot stands, and how far out from it its head
/// reaches, over the boat's middle, and how high over the deck it stands: the Godot game's
/// davit's reach, the boat davit's model (its head 1.8 m out and 3.4 m up) drawn to it, and up
/// as tall as keeps a boat's cover over a jump off the deck.
pub(crate) const DAVIT_OUT: f64 = 0.065;
pub(crate) const HEAD_OUT: f64 = 0.785;
pub(crate) const DAVIT_UP: f32 = 0.6;
pub(crate) const HEAD_UP: f64 = 3.4 * DAVIT_UP as f64;

/// The boat davit model's scale along its own across, up and reach (Unity's mesh x, y, z).
pub(crate) const DAVIT_SCALE: GVec3 = GVec3::new(0.5, DAVIT_UP, (HEAD_OUT / 1.8) as f32);

/// How far out past a boat's side the air must be open: a little room for it to swing in.
pub(crate) const CLEARANCE: f64 = 0.14;

/// How far in from each stem a davit stands.
pub(crate) const DAVIT_IN: f64 = 0.35;

/// Where the boat model's gunwale stands over its pivot amidships, and the boat's half beam, at
/// the model's size.
pub(crate) const GUNWALE: f64 = 1.24;
pub(crate) const HALF_BEAM: f64 = 1.35;

/// How high over the deck a hung boat's gunwale hangs, at its falls' hooks.
pub(crate) const HOOKED: f64 = 1.5 * DAVIT_UP as f64 - 0.02;

/// How near two heights are to be one.
pub const SLIVER: f64 = 1e-4;

/// How fast a hanging boat swings toward plumb, its pendulum's rate per second, and how much of
/// its swing dies away each second (BoatSwing).
pub const RATE: f64 = 3.0;
pub const DAMPING: f64 = 2.2;

/// The longest step it is swung by at once, in seconds: a frame that stalls does not fling it.
pub const LONGEST_STEP: f64 = 0.05;

/// How far out over her side a boat swings at the most, in radians off her own down: past
/// any list she floats at.
pub(crate) const OUT_MOST: f32 = 1.05;

/// A run of boats on one side of a deck.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    /// 1 for her starboard side, -1 for her port side.
    pub side: i32,
    /// The deck's height and the edge it hangs from, across her.
    pub deck: f64,
    pub edge: f64,
    /// Where each boat's middle stands along her.
    pub boats: Vec<f64>,
    /// The line it swings about, through its davits' heads: a point of it, in her ship space.
    pub pivot: Vec3,
    /// How far in toward her middle line it swings before it lies against her, in radians: her
    /// boats' list limit on that side (ShipFitting), none without one.
    pub limit: f64,
}

impl Run {
    /// Across her, where the boats' middles hang.
    pub fn middle(&self) -> f64 {
        self.edge + self.side as f64 * (DAVIT_OUT + HEAD_OUT)
    }
}

/// One piece of a hung run: the kit's part, what it is ("boat", "cover", "davit", "blocks",
/// "fall": the part's meshes of that finish only), its place in her ship space, its finish, and
/// whether it swings with the run or stands on her.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub part: &'static str,
    pub named: &'static str,
    pub place: Mat4,
    pub finish: Finish,
    pub swings: bool,
}

/// The runs of boats a layout hangs.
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

            // The deck beneath the boat's place, the nearest under it, HEADROOM or more down.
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

/// A layout's runs of boats, each with its pieces (Unity's `Hang`): what swings about its
/// davits' heads, and the davits' bars standing on her; none without the boat and the davit in
/// the kit.
pub fn hang(kit: &dyn Kit, layout: &ShipLayout) -> Vec<(Run, Vec<Piece>)> {
    if !kit.has(boat_fittings::BOAT) || !kit.has(boat_fittings::DAVIT) {
        return Vec::new();
    }
    runs(layout)
        .into_iter()
        .map(|run| {
            // Each part's own way out of its wall (Blender's -Y, the way a davit reaches) out
            // over her side, a turn of the model's own.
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

/// Every run of boats a layout hangs set down among her fittings, out in the open air: each
/// piece of the part's meshes of its finish only, what swings with its boat on that boat's
/// hinge (`hinge`).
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

/// The hinge a boat of a run hangs on, at so far along her: the line through its davits' heads,
/// along her, a positive turn swinging it toward her starboard side as `plumb` has it; its weight
/// at the boat's middle under it; in toward her middle line no further than her boats' list
/// limit, out as far as OUT_MOST.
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

/// The way a boat hanging free on a side points, as the angle (radians) about her length from
/// her down toward her starboard side, given the world's down in her axes (the sim's): no
/// further in toward her middle line than a limit, where it lies against her.
pub fn plumb(down: Vec3, side: i32, limit: f64) -> f64 {
    let plumb = down.z.atan2(-down.y);
    if -plumb * side as f64 > limit {
        -limit * side as f64
    } else {
        plumb
    }
}

/// One step of the pendulum toward plumb, so many seconds long, stopped dead where it lies
/// against her (BoatSwing.Step). The client keeps each run's swing and swinging, starts its
/// swing at plumb, steps it by at most LONGEST_STEP at a time, and turns the run's swinging
/// pieces by -swing about her length through its pivot.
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

/// The list past which a side's boats could not be lowered, in radians: her Lifeboat fittings'
/// on that side; none, never in.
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

/// The height of the highest deck no higher than a height (and a sliver) over a point of her
/// plane; NaN for none.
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

/// Whether nothing of her stands in an area from a deck's height up — no other piece of that
/// deck, as at a seam, and no deck over it — and no cell of hers holds a boat whose keel hangs
/// at a height there: open air for a boat to hang in.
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

/// Whether a deck carries a railing along its edge across her at so far.
fn railed(layout: &ShipLayout, index: usize, edge: f64) -> bool {
    layout.railings.iter().any(|railing| {
        railing.platform as usize == index
            && (railing.from.y - edge).abs() < SLIVER
            && (railing.to.y - edge).abs() < SLIVER
    })
}
