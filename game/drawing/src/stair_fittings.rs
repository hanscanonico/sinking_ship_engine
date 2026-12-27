//! Her stairs, each built inside its ramp, treads within half a step of the slope a body walks.

use crate::axes;
use crate::fittings::{stand, stand_scaled, Coats, Fittings, Kit};
use crate::grand_stair::{self, Grand};
use crate::mesh_builder::MeshBuilder;
use crate::paint::Finish;
use crate::public_fittings::{self, Style};
use crate::stair_steps::StairSteps;
use glam::Vec3;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::CellKind;
use sim::vec3::Vec3 as SimVec3;

pub(crate) const TREAD: &str = "stair_tread";
pub(crate) const PLATE_TREAD: &str = "stair_plate_tread";
pub(crate) const RISER: &str = "stair_riser";
pub(crate) const STRINGER: &str = "stair_stringer";
pub(crate) const CASTING: &[&str] = &[TREAD, PLATE_TREAD, RISER, STRINGER];

pub(crate) fn has(kit: &dyn Kit) -> bool {
    kit.has(TREAD)
}

/// The highest step, and the going a shallow stair is given steps for.
pub(crate) const STEP_RISE: f64 = 0.2;
pub const GOING: f64 = 0.28;
/// Of a short stair, a body on its middle stands out over the deck it comes up through.
const UNDER_ITS_HEAD: f64 = 0.15;

/// With its nosing; LAP of it lies under the next.
pub const TREAD_DEEP: f32 = 0.28;
pub const LAP: f32 = 0.025;
pub const TREAD_THICK: f32 = 0.04;

/// Plumb, over the nosings to under them: a ship's stair plate, not a wall down its side.
pub const STRINGER_DEEP: f32 = 0.25;

/// In from the stair's edge: where its treads start, and its stanchions and rails stand.
pub(crate) const WEB: f32 = 0.06;
pub(crate) const POST: f32 = 0.028;

/// Rails over the pitch line; end stanchions in from each end of the run, at most so far apart.
pub(crate) const MID_RAIL: f32 = 0.45;
pub(crate) const TOP_RAIL: f32 = 0.90;
pub(crate) const END_POST: f32 = 0.12;
pub(crate) const POST_SPACING: f32 = 1.1;

/// In an oak-lined hall (ADR 0208): iron balusters this far apart, one oak rail this much thicker.
pub(crate) const BALUSTER_SPACING: f32 = 0.14;
pub const OAK_RAIL: f32 = 2.2;

/// Risers only where people live; no stringer on a side shared with another ramp of its flight.
pub fn dress(fittings: &mut Fittings) {
    let layout = fittings.layout();
    if !fittings.kit().has(TREAD) || !fittings.kit().has(PLATE_TREAD) {
        return;
    }
    let cells = layout
        .structure
        .as_ref()
        .map(|structure| CellMap::new(std::sync::Arc::clone(structure)));
    let grand = Grand::of(layout);
    for (index, ramp) in layout.ramps.iter().enumerate() {
        if grand.ramp(index) && grand_stair::has(fittings.kit()) {
            continue;
        }
        let Some(steps) = StairSteps::of(ramp) else {
            continue;
        };
        let stuff = Stuff::of(fittings, cells.as_ref(), ramp, steps.rise);
        lay_treads(fittings, ramp, &steps, &stuff);
        for far in [false, true] {
            if !shared(layout, ramp, far) {
                rail_side(fittings, ramp, &steps, &stuff, far);
            }
        }
    }
}

/// What a stair is made of.
struct Stuff {
    inside: bool,
    /// Among her cabins and saloons.
    lived: bool,
    /// In her working spaces.
    plate: bool,
    hall: bool,
}

impl Stuff {
    /// By where a body on its middle is, or its head's underside if that is in the open.
    fn of(fittings: &Fittings, cells: Option<&CellMap>, ramp: &ShipRamp, rise: f32) -> Stuff {
        let layout = fittings.layout();
        let middle = ramp.area.get_center();
        let low = ramp.start_height.min(ramp.end_height);
        let over_foot = |y: f64| SimVec3::new(middle.x, low + y, middle.y);
        let on_it = over_foot(rise as f64 * 0.5 + 1.0);
        let under_head = over_foot(rise as f64 - UNDER_ITS_HEAD);
        let probe = if fittings.inside(axes::point(on_it)) || on_it.y < under_head.y {
            on_it
        } else {
            under_head
        };
        let cell = cells.map_or(CellMap::NONE, |cells| cells.cell_at(probe));
        let lived = cell != CellMap::NONE
            && layout.structure.as_ref().is_some_and(|structure| {
                structure.cells[cell as usize].kind == CellKind::Accommodation
            });
        Stuff {
            inside: fittings.inside(axes::point(probe)),
            lived,
            plate: cell != CellMap::NONE && !lived,
            hall: lived && in_a_hall(layout, ramp),
        }
    }

    /// `lived` where people live, iron in her working spaces, else the part's own.
    fn finish(&self, lived: Finish) -> Option<Finish> {
        match self.lived {
            true => Some(lived),
            false => self.plate.then_some(Finish::Iron),
        }
    }
}

fn painted(finish: Option<Finish>) -> Coats {
    Coats {
        painted: finish,
        ..Coats::default()
    }
}

fn lay_treads(fittings: &mut Fittings, ramp: &ShipRamp, steps: &StairSteps, stuff: &Stuff) {
    let layout = fittings.layout();
    let (uphill, across, going, up) = (steps.uphill, steps.across, steps.going, Vec3::Y);
    // Two flights side by side meet tread to tread: no stringer stands between them.
    let webs = [false, true].map(|far| if shared(layout, ramp, far) { 0.0 } else { WEB });
    let inner = steps.wide - webs[0] - webs[1];
    let foot = steps.corner + across * webs[0];
    let deep = Vec3::new(inner, (going + LAP) / TREAD_DEEP, 1.0);
    let wood = stuff.lived.then_some(Finish::Wood);
    for index in 0..steps.count {
        let top = steps.top(index);
        let at = foot + uphill * (going * index as f32) + up * top;
        fittings.add_coated(
            if stuff.plate { PLATE_TREAD } else { TREAD },
            stand_scaled(at, across, -uphill, up, deep),
            stuff.inside,
            painted(wood),
        );
        let under = if index == 0 { 0.0 } else { top - steps.step };
        let closes = top - TREAD_THICK - under;
        if stuff.lived && closes > 0.01 {
            let at = foot + uphill * (going * index as f32 + 0.012) + up * under;
            let size = Vec3::new(inner, 1.0, closes);
            fittings.add_coated(
                RISER,
                stand_scaled(at, across, -uphill, up, size),
                stuff.inside,
                painted(wood),
            );
        }
    }
}

/// A side's stringer, stanchions and rails.
fn rail_side(
    fittings: &mut Fittings,
    ramp: &ShipRamp,
    steps: &StairSteps,
    stuff: &Stuff,
    far: bool,
) {
    let layout = fittings.layout();
    let &StairSteps {
        corner,
        uphill,
        across,
        wide,
        run,
        rise,
        ..
    } = steps;
    let up = Vec3::Y;
    let low = ramp.start_height.min(ramp.end_height) as f32;
    let metal = stuff.finish(Finish::Brass);
    let (spacing, upright) = match stuff.hall {
        true => (BALUSTER_SPACING, Some(Finish::Iron)),
        false => (POST_SPACING, metal),
    };
    let rails: &[(f32, f32, Option<Finish>)] = match stuff.hall {
        true => &[(TOP_RAIL, OAK_RAIL, Some(Finish::Wood))],
        false => &[(TOP_RAIL, 1.0, metal), (MID_RAIL, 0.7, metal)],
    };

    let pitch = uphill * run + up * rise;
    let length = pitch.length();
    let square = (up * run - uphill * rise).normalize();
    // Its rail begins where her data's holds a body (ADR 0295): none walks through a post.
    let first = END_POST.max(unrailed(layout, ramp, far));
    let last = END_POST.max(unrailed_head(layout, ramp, far));
    let railed = run - first - last;
    let inward = if far { -across } else { across };
    let foot = corner + across * if far { wide } else { 0.0 };
    let over = |along: f32| uphill * along + up * (rise * along / run);
    fittings.keeping_cuts(|fittings| {
        fittings.cut_under = low;
        fittings.cut_over = low + rise;
        let size = Vec3::new(length, 1.0, 1.0);
        fittings.add_coated(
            STRINGER,
            stand_scaled(foot, pitch / length, inward, up, size),
            stuff.inside,
            painted(stuff.finish(Finish::Wood)),
        );
        if railed < RAIL_LEAST {
            return;
        }
        // Its posts stand on the flight, cut under it only.
        fittings.cut_over = f32::NAN;
        let posts = 2.max((railed / spacing).ceil() as i32 + 1);
        for post in 0..posts {
            let along = first + railed * post as f32 / (posts - 1) as f32;
            fittings.add_coated(
                "stair_stanchion",
                stand(foot + over(along), uphill, inward, up),
                stuff.inside,
                painted(upright),
            );
        }
    });
    if railed < RAIL_LEAST {
        return;
    }
    let span = length * railed / run;
    let start = foot + inward * POST + over(first);
    for &(height, thick, finish) in rails {
        let size = Vec3::new(span, thick, thick);
        fittings.add_coated(
            "stair_rail",
            stand_scaled(start + up * height, pitch / length, inward, square, size),
            stuff.inside,
            painted(finish),
        );
    }
}

/// Whether a stair stands in an oak-lined hall, by the room at its foot's floor or its head's.
fn in_a_hall(layout: &ShipLayout, ramp: &ShipRamp) -> bool {
    let middle = ramp.area.get_center();
    layout.rooms.iter().any(|room| {
        let floored = [ramp.start_height, ramp.end_height]
            .iter()
            .any(|height| (room.floor_height - height).abs() < 0.3);
        floored
            && room.area.has_point(middle)
            && matches!(
                public_fittings::style_named(&room.name),
                Style::Landing | Style::Entrance
            )
    })
}

/// Whether a ramp's side lies along another running beside it between the same two heights.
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

/// A side rail's thickness, nearness to its ramp's side, and height over the slope at its middle.
pub(crate) const RAIL_THICK: f64 = 0.15;
pub(crate) const RAIL_NEAR: f64 = 0.15;
pub(crate) const RAIL_OVER_LEAST: f64 = 0.6;
pub(crate) const RAIL_OVER_MOST: f64 = 1.6;

/// A side rail cut off by the deck over it: how far its foot and its top hang over the slope.
const HUNG_UNDER: std::ops::RangeInclusive<f64> = 0.3..=1.3;
const HUNG_OVER_MOST: f64 = 2.2;
/// Its rail stands as high as those beside it, which no deck cuts.
const HUNG_RAIL: f64 = 1.4;

/// Metres of rail under which a side is drawn none.
pub(crate) const RAIL_LEAST: f32 = 0.4;

/// Metres of a side's run from its foot that none of her data's side rails stands along.
pub fn unrailed(layout: &ShipLayout, ramp: &ShipRamp, far: bool) -> f32 {
    let along_x = ramp.axis == RampAxis::X;
    let pick = |x: f64, y: f64| if along_x { x } else { y };
    let flight = ramp.area;
    let (run_from, run_to) = (
        pick(flight.position.x, flight.position.y),
        pick(flight.end().x, flight.end().y),
    );
    let side = match far {
        true => pick(flight.end().y, flight.end().x),
        false => pick(flight.position.y, flight.position.x),
    };
    let climbs = ramp.end_height > ramp.start_height;
    let mut open = f64::INFINITY;
    for blocker in &layout.blockers {
        let area = blocker.area;
        let (low, high) = (
            pick(area.position.y, area.position.x),
            pick(area.end().y, area.end().x),
        );
        let here = match far {
            true => (low - side).abs() <= RAIL_NEAR,
            false => (high - side).abs() <= RAIL_NEAR,
        };
        if !here || !rail_ramp(layout, blocker).is_some_and(|(of, _)| std::ptr::eq(of, ramp)) {
            continue;
        }

        let (from, to) = (
            pick(area.position.x, area.position.y),
            pick(area.end().x, area.end().y),
        );
        open = open.min(if climbs { from - run_from } else { run_to - to });
    }

    match open.is_finite() {
        true => open.max(0.0) as f32,
        false => 0.0,
    }
}

/// Metres of a stair's run its well's railing may leave open at the head, to turn in by.
pub const HEAD_OPEN_MOST: f64 = 0.5;

/// Metres of a side's run from its head that its well's railing leaves open (ADR 0507).
pub fn unrailed_head(layout: &ShipLayout, ramp: &ShipRamp, far: bool) -> f32 {
    let along_x = ramp.axis == RampAxis::X;
    let pick = |x: f64, y: f64| if along_x { (x, y) } else { (y, x) };
    let (run_from, near) = pick(ramp.area.position.x, ramp.area.position.y);
    let (run_to, other) = pick(ramp.area.end().x, ramp.area.end().y);
    let side = if far { other } else { near };
    let climbs = ramp.end_height > ramp.start_height;
    let top = ramp.start_height.max(ramp.end_height);
    for railing in &layout.railings {
        let deck = &layout.platforms[railing.platform as usize];
        let (from, from_side) = pick(railing.from.x, railing.from.y);
        let (to, to_side) = pick(railing.to.x, railing.to.y);
        let beside = |at: f64| (at - side).abs() <= RAIL_NEAR;
        if (deck.height - top).abs() > 0.05 || !beside(from_side) || !beside(to_side) {
            continue;
        }

        let open = if climbs {
            run_to - from.max(to)
        } else {
            from.min(to) - run_from
        };
        if (0.0..=HEAD_OPEN_MOST).contains(&open) {
            return open as f32;
        }
    }

    0.0
}

/// Left out where her stairs are dressed (their handrail stands there); kitless, a `SideRail`.
pub fn is_side_rail(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    rail_ramp(layout, blocker).is_some()
}

/// And its top's height over the slope at its middle.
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
        let slope = ramp.height_at(middle.x, middle.y);
        let over = blocker.top - slope;
        if (RAIL_OVER_LEAST..=RAIL_OVER_MOST).contains(&over) {
            return Some((ramp, over));
        }
        // What her data names is drawn as that: a grand staircase's rails and spandrels.
        let hung = over <= HUNG_OVER_MOST && HUNG_UNDER.contains(&(blocker.bottom - slope));
        if hung && blocker.name.is_empty() {
            return Some((ramp, HUNG_RAIL));
        }
    }

    None
}

/// The stanchion is footed SIDE_FOOT under the slope: on the stringer, not on air.
pub(crate) const SIDE_RAIL_BAR: f32 = 0.04;
pub(crate) const SIDE_STANCHION: f32 = 0.035;
pub(crate) const SIDE_FOOT: f32 = 0.1;

/// Kitless, not the sim's solid box: drawn so, every open stair had a white slab down its side.
#[derive(Clone, Copy, Debug)]
pub struct SideRail {
    pub top: [Vec3; 2],
    pub mid: [Vec3; 2],
    pub post: [Vec3; 2],
}

impl SideRail {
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

    pub fn draw(&self, mesh: &mut MeshBuilder, paint: usize) {
        mesh.rod(paint, self.top[0], self.top[1], SIDE_RAIL_BAR, 8);
        mesh.rod(paint, self.mid[0], self.mid[1], SIDE_RAIL_BAR * 0.75, 6);
        mesh.rod(paint, self.post[0], self.post[1], SIDE_STANCHION, 8);
    }
}
