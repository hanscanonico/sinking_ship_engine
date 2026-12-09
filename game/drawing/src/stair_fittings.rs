//! Her stairs, each put together for one ramp of her layout to its own rise, run and width
//! (Unity's `StairFittings`): treads as wide as the stair between two stringers, each tread's
//! top at the height the ramp has under its middle — what a body walks is the ramp, and the
//! treads keep to it within half a step —; a stringer down each side, leant to the stair's
//! pitch and cut off at the floor it stands on and the deck it reaches; and a handrail on
//! stanchions up each side. Where people live it is joinery — wooden treads over closed
//! risers, wooden stringers, brass rails —, in the open air planks on white iron, and in her
//! working spaces a ladder-way of chequer plate on dark iron. Two ramps of one flight side by
//! side share no stringer and no rail between them. All of it stands inside the ramp's own
//! rectangle. The sizes are the models' (tools/models/stairs.py).
//!
//! Her body's side of it: which ramps share a side (`shared`) and which of her blockers are a
//! flight's side rails her body leaves out where her stairs are dressed (`is_side_rail`,
//! ShipDrawing::body), and draws as rails where it draws her stairs itself (`SideRail`); and
//! `dress`, which places the models through `Fittings`.

use crate::axes;
use crate::fittings::{stand, stand_scaled, Coats, Fittings};
use crate::mesh_builder::MeshBuilder;
use crate::paint::Finish;
use glam::Vec3;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::CellKind;
use sim::vec3::Vec3 as SimVec3;

pub(crate) const TREAD: &str = "stair_tread";
pub(crate) const PLATE_TREAD: &str = "stair_plate_tread";

/// The highest step, and the going a shallow stair is given steps for.
pub(crate) const STEP_RISE: f64 = 0.2;
pub const GOING: f64 = 0.28;

/// A tread model's depth with its nosing, how much of a tread lies under the next, and how
/// thick it is.
pub const TREAD_DEEP: f32 = 0.28;
pub const LAP: f32 = 0.025;
pub const TREAD_THICK: f32 = 0.04;

/// How deep a stringer model is, plumb, from over the treads' nosings to under them: a plate
/// of a ship's stair, not a wall down its side.
pub const STRINGER_DEEP: f32 = 0.25;

/// How far in from the stair's edge its treads start, and its stanchions and rails stand.
pub(crate) const WEB: f32 = 0.06;
pub(crate) const POST: f32 = 0.028;

/// How high over the pitch line the two rails run, how far from each end of the run the first
/// and last stanchions stand, and how far apart at the most.
pub(crate) const MID_RAIL: f32 = 0.45;
pub(crate) const TOP_RAIL: f32 = 0.90;
pub(crate) const END_POST: f32 = 0.12;
pub(crate) const POST_SPACING: f32 = 1.1;

/// Her stairs dressed (Unity's `StairFittings.Dress`): for each ramp of her layout, its treads
/// (closed by risers where people live), a stringer up each side not shared with another ramp
/// of its flight, cut at the floor it stands on and the deck it reaches, stanchions and two
/// rails.
pub fn dress(fittings: &mut Fittings) {
    let layout = fittings.layout();
    if !fittings.kit().has(TREAD) || !fittings.kit().has(PLATE_TREAD) {
        return;
    }
    let cells = layout
        .structure
        .as_ref()
        .map(|structure| CellMap::new(std::sync::Arc::clone(structure)));
    for ramp in &layout.ramps {
        let along_x = ramp.axis == RampAxis::X;
        let area = ramp.area;
        let run = (if along_x { area.size.x } else { area.size.y }) as f32;
        let wide = (if along_x { area.size.y } else { area.size.x }) as f32;
        let rise = (ramp.end_height - ramp.start_height).abs() as f32;
        if run < 0.3 || rise < 0.05 || wide < 2.0 * WEB + 0.3 {
            continue;
        }
        let climbs = ramp.end_height > ramp.start_height;
        let low = ramp.start_height.min(ramp.end_height);
        let foot = match (along_x, climbs) {
            (true, true) => area.position.x,
            (true, false) => area.end().x,
            (false, true) => area.position.y,
            (false, false) => area.end().y,
        };
        let edge = if along_x {
            area.position.y
        } else {
            area.position.x
        };
        let corner = if along_x {
            axes::point_of(foot, low, edge)
        } else {
            axes::point_of(edge, low, foot)
        };
        let up = Vec3::Y;
        let uphill = if along_x {
            axes::point_of(1.0, 0.0, 0.0)
        } else {
            axes::point_of(0.0, 0.0, 1.0)
        } * if climbs { 1.0 } else { -1.0 };
        let across = if along_x {
            axes::point_of(0.0, 0.0, 1.0)
        } else {
            axes::point_of(1.0, 0.0, 0.0)
        };

        // What it is made of, by where its middle is.
        let middle = area.get_center();
        let probe = SimVec3::new(middle.x, low + rise as f64 * 0.5 + 1.0, middle.y);
        let cell = cells
            .as_ref()
            .map_or(CellMap::NONE, |cells| cells.cell_at(probe));
        let inside = fittings.inside(axes::point(probe));
        let lived = cell != CellMap::NONE
            && layout.structure.as_ref().is_some_and(|structure| {
                structure.cells[cell as usize].kind == CellKind::Accommodation
            });
        let plate = cell != CellMap::NONE && !lived;
        let wood = lived.then_some(Finish::Wood);
        let iron = if lived {
            Some(Finish::Brass)
        } else {
            plate.then_some(Finish::Iron)
        };
        let side = if lived {
            Some(Finish::Wood)
        } else {
            plate.then_some(Finish::Iron)
        };
        let painted = |finish: Option<Finish>| Coats {
            painted: finish,
            ..Coats::default()
        };

        let steps = 2
            .max((rise / STEP_RISE as f32).ceil() as i32)
            .max((run / GOING as f32).round_ties_even() as i32);
        let going = run / steps as f32;
        let step = rise / steps as f32;
        let inner = wide - 2.0 * WEB;
        let treads = corner + across * WEB;
        let deep = Vec3::new(inner, (going + LAP) / TREAD_DEEP, 1.0);
        for index in 0..steps {
            let top = step * (index as f32 + 0.5);
            let at = treads + uphill * (going * index as f32) + up * top;
            fittings.add_coated(
                if plate { PLATE_TREAD } else { TREAD },
                stand_scaled(at, across, -uphill, up, deep),
                inside,
                painted(wood),
            );
            let under = if index == 0 { 0.0 } else { top - step };
            let closes = top - TREAD_THICK - under;
            if lived && closes > 0.01 {
                fittings.add_coated(
                    "stair_riser",
                    stand_scaled(
                        treads + uphill * (going * index as f32 + 0.012) + up * under,
                        across,
                        -uphill,
                        up,
                        Vec3::new(inner, 1.0, closes),
                    ),
                    inside,
                    painted(wood),
                );
            }
        }

        let pitch = uphill * run + up * rise;
        let length = pitch.length();
        let square = (up * run - uphill * rise).normalize();
        let posts = 2.max(((run - 2.0 * END_POST) / POST_SPACING).ceil() as i32 + 1);
        for which in 0..2 {
            if shared(layout, ramp, which == 1) {
                continue;
            }
            let inward = if which == 0 { across } else { -across };
            let edge_foot = corner + across * if which == 0 { 0.0 } else { wide };
            fittings.keeping_cuts(|fittings| {
                fittings.cut_under = low as f32;
                fittings.cut_over = low as f32 + rise;
                fittings.add_coated(
                    "stair_stringer",
                    stand_scaled(
                        edge_foot,
                        pitch / length,
                        inward,
                        up,
                        Vec3::new(length, 1.0, 1.0),
                    ),
                    inside,
                    painted(side),
                );
                // Its posts stand on the flight, cut under it only.
                fittings.cut_over = f32::NAN;
                for post in 0..posts {
                    let along =
                        END_POST + (run - 2.0 * END_POST) * post as f32 / (posts - 1) as f32;
                    fittings.add_coated(
                        "stair_stanchion",
                        stand(
                            edge_foot + uphill * along + up * (rise * along / run),
                            uphill,
                            inward,
                            up,
                        ),
                        inside,
                        painted(iron),
                    );
                }
            });
            let span = length * (run - 2.0 * END_POST) / run;
            let start =
                edge_foot + inward * POST + uphill * END_POST + up * (rise * END_POST / run);
            for (height, thick) in [(TOP_RAIL, 1.0), (MID_RAIL, 0.7)] {
                fittings.add_coated(
                    "stair_rail",
                    stand_scaled(
                        start + up * height,
                        pitch / length,
                        inward,
                        square,
                        Vec3::new(span, thick, thick),
                    ),
                    inside,
                    painted(iron),
                );
            }
        }
    }
}

/// Whether a ramp's side — its far one across, or its near one — lies along another ramp of
/// the same flight: one that runs beside it between the same two heights.
pub fn shared(layout: &ShipLayout, ramp: &ShipRamp, far: bool) -> bool {
    let along_x = ramp.axis == RampAxis::X;
    let edge = match (along_x, far) {
        (true, true) => ramp.area.end().y,
        (true, false) => ramp.area.position.y,
        (false, true) => ramp.area.end().x,
        (false, false) => ramp.area.position.x,
    };
    for other in &layout.ramps {
        if std::ptr::eq(other, ramp)
            || other.axis != ramp.axis
            || (other.start_height - ramp.start_height).abs() > 0.01
            || (other.end_height - ramp.end_height).abs() > 0.01
        {
            continue;
        }

        let theirs = match (along_x, far) {
            (true, true) => other.area.position.y,
            (true, false) => other.area.end().y,
            (false, true) => other.area.position.x,
            (false, false) => other.area.end().x,
        };
        let (from, mine, length, own) = if along_x {
            (
                other.area.position.x,
                ramp.area.position.x,
                other.area.size.x,
                ramp.area.size.x,
            )
        } else {
            (
                other.area.position.y,
                ramp.area.position.y,
                other.area.size.y,
                ramp.area.size.y,
            )
        };
        if (theirs - edge).abs() < 0.02 && (from - mine).abs() < 0.02 && (length - own).abs() < 0.02
        {
            return true;
        }
    }

    false
}

/// A flight's side rail is no thicker than this, lies this near its ramp's side, and stands
/// this far over the ramp's slope at its middle at the least and the most.
pub(crate) const RAIL_THICK: f64 = 0.15;
pub(crate) const RAIL_NEAR: f64 = 0.15;
pub(crate) const RAIL_OVER_LEAST: f64 = 0.6;
pub(crate) const RAIL_OVER_MOST: f64 = 1.6;

/// Whether a blocker is one of a flight's side rails (the Godot game's
/// ShipArt.FLIGHT_SIDE_RAIL, which its data names and this port's does not): a thin box along
/// a ramp's long side, within its run, its top a rail's height over the ramp's slope there —
/// the stepped boxes that hold a body on a stair, a step of them to each stretch of it. The
/// stair's own handrail stands at that side (Dress), so they are not drawn where her stairs
/// are: a saw of black and white steps over every deck stair. Where her body draws her stairs
/// itself (no kit), it draws each as the rail it stands for (`SideRail`).
pub fn is_side_rail(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    rail_ramp(layout, blocker).is_some()
}

/// The ramp a flight's side rail (`is_side_rail`) stands beside, and how high its top stands
/// over the ramp's slope at its middle; None for any other blocker.
pub fn rail_ramp<'a>(layout: &'a ShipLayout, blocker: &ShipBlocker) -> Option<(&'a ShipRamp, f64)> {
    if blocker.shape != BlockerShape::Box {
        return None;
    }

    let area = blocker.area;
    for ramp in &layout.ramps {
        let along_x = ramp.axis == RampAxis::X;
        let flight = ramp.area;
        let pick = |x: f64, y: f64| if along_x { x } else { y };
        let thick = pick(area.size.y, area.size.x);
        let from = pick(area.position.x, area.position.y);
        let to = pick(area.end().x, area.end().y);
        let run_from = pick(flight.position.x, flight.position.y);
        let run_to = pick(flight.end().x, flight.end().y);
        let low = pick(area.position.y, area.position.x);
        let high = pick(area.end().y, area.end().x);
        let near = pick(flight.position.y, flight.position.x);
        let far = pick(flight.end().y, flight.end().x);
        if thick > RAIL_THICK
            || from < run_from - 0.05
            || to > run_to + 0.05
            || ((high - near).abs() > RAIL_NEAR && (low - far).abs() > RAIL_NEAR)
        {
            continue;
        }

        let middle = area.get_center();
        let over = blocker.top - ramp.height_at(middle.x, middle.y);
        if (RAIL_OVER_LEAST..=RAIL_OVER_MOST).contains(&over) {
            return Some((ramp, over));
        }
    }

    None
}

/// How thick a side rail's handrail and its stanchion are, and how far under the stair's slope
/// the stanchion is footed: on the stringer, not standing on air over the treads' line.
pub(crate) const SIDE_RAIL_BAR: f32 = 0.04;
pub(crate) const SIDE_STANCHION: f32 = 0.035;
pub(crate) const SIDE_FOOT: f32 = 0.1;

/// One step of a flight's side rail as a ship's stair has it, for her body drawn with no kit
/// of models (ShipDrawing::body drawing her stairs itself): a handrail at the step's top over
/// the stair's slope, run along that slope from one end of the step to the other — the steps
/// of a side together one straight rail up the flight —, a mid rail at half that, and a
/// stanchion at the step's middle from the stringer to the handrail. Not the solid box the sim
/// holds a body on the stair with: drawn so, each step was a white slab taller than a man down
/// the side of every open stair, and her decks seen from outboard a ziggurat of them.
#[derive(Clone, Copy, Debug)]
pub struct SideRail {
    /// The handrail's and the mid rail's ends, at the step's two ends along the ramp.
    pub top: [Vec3; 2],
    pub mid: [Vec3; 2],
    /// The stanchion's foot and head.
    pub post: [Vec3; 2],
}

impl SideRail {
    /// The rail a blocker stands for, if it is a flight's side rail (`rail_ramp`).
    pub fn of(layout: &ShipLayout, blocker: &ShipBlocker) -> Option<SideRail> {
        let (ramp, over) = rail_ramp(layout, blocker)?;
        let area = blocker.area;
        let middle = area.get_center();
        let along_x = ramp.axis == RampAxis::X;
        let at = |along: f64, up: f64| {
            let (x, z) = if along_x {
                (along, middle.y)
            } else {
                (middle.x, along)
            };
            axes::point_of(x, ramp.height_at(x, z) + up, z)
        };
        // Kept to the run: past its ends (a newel at its foot stands so) the rail would bend.
        let (run_from, run_to) = if along_x {
            (ramp.area.position.x, ramp.area.end().x)
        } else {
            (ramp.area.position.y, ramp.area.end().y)
        };
        let (from, to) = if along_x {
            (area.position.x, area.end().x)
        } else {
            (area.position.y, area.end().y)
        };
        let (from, to) = (from.max(run_from), to.min(run_to));
        let half = (from + to) * 0.5;
        Some(SideRail {
            top: [at(from, over), at(to, over)],
            mid: [at(from, over * 0.5), at(to, over * 0.5)],
            post: [at(half, -SIDE_FOOT as f64), at(half, over)],
        })
    }

    /// Its handrail, mid rail and stanchion as rods, in the paint given.
    pub fn draw(&self, mesh: &mut MeshBuilder, paint: usize) {
        mesh.rod(paint, self.top[0], self.top[1], SIDE_RAIL_BAR, 8);
        mesh.rod(paint, self.mid[0], self.mid[1], SIDE_RAIL_BAR * 0.75, 6);
        mesh.rod(paint, self.post[0], self.post[1], SIDE_STANCHION, 8);
    }
}
