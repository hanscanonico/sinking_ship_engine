//! A ship's meshes from her ShipLayout alone; inward faces go to a builder's `indoor` (ADR 0004).

use crate::axes::{self, BOW, STARBOARD};
use crate::body_run::{self, BodyRun};
use crate::drawn_apart::DrawnApart;
use crate::grand_stair::{Grand, SUNK};
use crate::her_measures::DECK_THICKNESS;
use crate::house_windows::PortLights;
use crate::hull_shape::HullShape;
use crate::mesh_builder::MeshBuilder;
use crate::neighbourhood::Neighbourhood;
use crate::on_top::{bears, gear, rim, top_of, RIM_PROUD};
use crate::paint::ShipPaint;
use crate::rails::{self, Rails};
use crate::sorting::{has_cells, BodyFrame, Sorting};
use crate::stair_steps::is_deck;
use crate::wall_ends::{self, Sides};
use crate::{
    bulwark, cornices, deckhead_beams, funnel_dressing, head_knee, her_walls, house_trim,
    hull_drawing, masts, open_beams, railing_remains, screens, spars, stair_fittings,
};
use glam::Vec3;
use sim::fallen_funnels::FallenFunnels;
use sim::funnel_rest::FunnelRest;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_ladder::ShipLadder;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::sinking::ship_fitting::FittingKind;
use sim::vec2::Vec2;
use std::collections::HashSet;
use std::sync::Arc;

pub const PAINTS: usize = ShipPaint::COUNT;

/// Metres: slabs whose edges are this near are butted.
const BUTTED: f64 = 0.001;
/// Of the strip behind a joint, to either side of it: a flat look goes this far in before it.
const JOINT_WIDE: f64 = 0.02;
const JOINT_DEEP: f64 = 0.0002;

pub const LIFEBUOY: &str = "lifebuoy";
/// A post under a bridge or a roof, by its name in her data: white, not dark as her gear is.
const STANCHION: &str = "stanchion";

pub(crate) const STEP_RISE: f32 = 0.2;
pub(crate) const TREAD_THICKNESS: f32 = 0.04;
pub(crate) const STRINGER_DEPTH: f32 = sim::ship_ramp::STAIR_DEPTH as f32;

/// Share of a funnel's height, from its top, that is black.
pub const FUNNEL_TOP: f32 = 0.2;
/// What of a funnel stands under a roof is its casing: white-painted plate, not her funnel's paint.
pub const FUNNEL_CASING: ShipPaint = ShipPaint::Ceiling;

pub const LADDER_THICKNESS: f32 = 0.05;
pub(crate) const RUNG_SPACING: f32 = 0.35;

/// How far a ladder hangs under its deck when her freeboard does not say.
pub const LADDER_DRAFT: f32 = 2.0;

pub(crate) fn paint(paint: ShipPaint) -> usize {
    paint.index()
}

/// What of her a body draws: what is drawn apart, modelled or furnished is left out.
#[derive(Clone, Copy)]
pub struct BodyScope<'a> {
    pub apart: Option<&'a DrawnApart>,
    /// False: the kit's models draw her stairs and their flights' side rails.
    pub stairs: bool,
    pub boats: bool,
    pub vents: bool,
    pub furnished: Option<&'a HashSet<usize>>,
}

impl BodyScope<'static> {
    pub const NO_KIT: BodyScope<'static> = BodyScope {
        apart: None,
        stairs: true,
        boats: false,
        vents: false,
        furnished: None,
    };
}

/// Her body but her railings; faces looking into a cell go to the indoor builder (ADR 0004).
pub fn body(
    layout: &Arc<ShipLayout>,
    open: &mut MeshBuilder,
    scope: BodyScope,
    took: Option<&mut dyn FnMut(&str)>,
    run: Option<&BodyRun>,
    frame: Option<&BodyFrame>,
    sorting: Option<&mut Sorting>,
) {
    open.keeping_modes(|open| {
        body_sorted(layout, open, scope, took, run, frame, sorting);
    });
}

fn body_sorted(
    layout: &Arc<ShipLayout>,
    open: &mut MeshBuilder,
    scope: BodyScope,
    mut took: Option<&mut dyn FnMut(&str)>,
    run: Option<&BodyRun>,
    frame: Option<&BodyFrame>,
    sorting: Option<&mut Sorting>,
) {
    let whole = BodyRun::whole();
    let run = run.unwrap_or(&whole);
    let made_frame;
    let frame = match frame {
        Some(frame) => Some(frame),
        None => {
            made_frame = BodyFrame::of(layout);
            made_frame.as_ref()
        }
    };
    let mut tell = |step: &str| {
        if let Some(took) = took.as_mut() {
            took(step);
        }
    };
    tell("shell, cells and seams");
    let mut made_sorting;
    let mut sorting = match sorting {
        Some(sorting) => Some(sorting),
        None => {
            made_sorting = frame.and_then(|frame| Sorting::of(layout, frame));
            made_sorting.as_mut()
        }
    };
    if let Some(sorting) = &sorting {
        sorting.set(open);
    }
    let mesh = open;

    mesh.seams = frame.and_then(|frame| frame.seams.clone());
    tell("rooms' linings");
    let grand = if scope.stairs {
        Grand::default()
    } else {
        Grand::of(layout)
    };
    decks(mesh, layout, run, scope.apart, &grand);

    tell("decks");
    if let Some(sorting) = sorting.as_deref_mut() {
        under_decks(mesh, layout, run, scope.apart, sorting, &mut tell);
    }

    if run.stairs {
        for ramp in &layout.ramps {
            if is_deck(ramp) {
                climbing_deck(mesh, ramp);
            } else if scope.stairs {
                stair(mesh, ramp);
            }
        }
    }

    tell("stairs");

    let lights = frame.and_then(|frame| frame.lights.as_ref());
    let near = sorting.map(|sorting| &*sorting.parts().2);
    walls(mesh, layout, run, &scope, &grand, near, lights);

    tell("walls and blocks");
    if !run.ladders && run.lofts_from >= run.lofts_to && !run.stern {
        return;
    }

    // Her ladders hang outside her shell, and her shell is where it is.
    mesh.seams = None;
    mesh.fit = None;
    if run.ladders {
        ladders(mesh, layout, scope.apart);
    }

    tell("ladders");
    if let Some(frame) = frame {
        hull(mesh, layout, &frame.shell, run);
        tell("hull");
    }
}

pub(crate) fn decks(
    mesh: &mut MeshBuilder,
    layout: &ShipLayout,
    run: &BodyRun,
    apart: Option<&DrawnApart>,
    grand: &Grand,
) {
    let here = |index: usize| {
        apart.is_none_or(|apart| !apart.platforms.contains(&index)) && !grand.platform(index)
    };
    for index in run.platforms_from..run.platforms_to.min(layout.platforms.len()) {
        if !here(index) {
            continue;
        }
        let slab = &layout.platforms[index];
        platform(mesh, slab);
        let after = layout.platforms.iter().enumerate().skip(index + 1);
        for (_, next) in after.filter(|(next, _)| here(*next)) {
            joined(mesh, slab, next);
        }
    }
}

/// The beams under them and the cornices round their rooms.
fn under_decks(
    mesh: &mut MeshBuilder,
    layout: &Arc<ShipLayout>,
    run: &BodyRun,
    apart: Option<&DrawnApart>,
    sorting: &mut Sorting,
    tell: &mut dyn FnMut(&str),
) {
    let rooms = layout.rooms.len();
    if run.beams_from < run.beams_to.min(rooms) {
        let (linings, cells, neighbourhood) = sorting.parts();
        let beams = deckhead_beams::of(
            layout,
            &mut linings.lock().expect("linings"),
            cells,
            apart,
            run.beams_from..run.beams_to,
            Some(neighbourhood),
            None,
        );
        deckhead_beams::draw(mesh, &beams);
        tell("beams");
    }

    if run.cornices_from < run.cornices_to.min(rooms) {
        let indoors = mesh.indoors.clone();
        let (linings, cells, neighbourhood) = sorting.parts();
        let runs = cornices::of(
            layout,
            &mut linings.lock().expect("linings"),
            cells,
            indoors.as_deref().map(|f| f as &dyn Fn(Vec3) -> bool),
            apart,
            run.cornices_from..run.cornices_to,
            Some(neighbourhood),
        );
        cornices::draw(mesh, &runs);
        tell("cornices");
    }
}

fn walls(
    mesh: &mut MeshBuilder,
    layout: &ShipLayout,
    run: &BodyRun,
    scope: &BodyScope,
    grand: &Grand,
    near: Option<&Neighbourhood>,
    lights: Option<&PortLights>,
) {
    let BodyScope {
        apart,
        stairs,
        boats,
        vents,
        furnished,
    } = *scope;
    let cars = layout.cars();
    let drawn = |index: usize| {
        let blocker = &layout.blockers[index];
        !cars.contains(&index)
            && apart.is_none_or(|apart| !apart.blockers.contains(&index))
            && !(boats && crate::boat_boxes::is_boat(layout, blocker))
            && !(vents && masts::is_vent(layout, blocker))
            && furnished.is_none_or(|furnished| !furnished.contains(&index))
    };
    let plain = |index: usize| {
        let blocker = &layout.blockers[index];
        drawn(index)
            && stair_fittings::SideRail::of(layout, blocker).is_none()
            && !screens::is_one(blocker)
            && !rails::on_a_roof(blocker)
            && !rim(layout, blocker)
    };
    let trim = house_trim::TrimPaints::of(layout);
    for index in run.blockers_from..run.blockers_to.min(layout.blockers.len()) {
        let blocker = &layout.blockers[index];
        if drawn(index) {
            if let Some(rail) = stair_fittings::SideRail::of(layout, blocker) {
                if stairs {
                    rail.draw(mesh, paint(ShipPaint::Rail));
                }
                continue;
            }
            if screens::is_one(blocker) {
                screens::draw(mesh, layout, blocker);
                continue;
            }
            if rails::on_a_roof(blocker) {
                rails::draw_on_a_roof(mesh, blocker);
                continue;
            }

            let sides = near.map_or(Sides::ALL, |near| {
                wall_ends::shown(layout, near, index, &plain)
            });
            if grand.sunk(index) {
                let mut under = blocker.clone();
                under.top -= SUNK;
                blocker_sides(mesh, layout, &under, sides);
                continue;
            }
            blocker_sides(mesh, layout, blocker, sides);
            house_trim::trim(mesh, layout, blocker, trim, lights);
        }
    }
}

fn ladders(mesh: &mut MeshBuilder, layout: &ShipLayout, apart: Option<&DrawnApart>) {
    let indoors = mesh.indoors.clone();
    let beams = indoors.map_or_else(Vec::new, |indoors| {
        open_beams::of(layout, indoors.as_ref(), apart)
    });
    mesh.with_outdoors(true, |mesh| {
        for ladder in &layout.ladders {
            self::ladder(mesh, layout, ladder);
        }
        bulwark::bands(mesh, layout);
        deckhead_beams::draw(mesh, &beams);
    });
}

fn hull(mesh: &mut MeshBuilder, layout: &ShipLayout, shape: &HullShape, run: &BodyRun) {
    hull_drawing::into(
        mesh,
        layout,
        shape,
        run.lofts_from,
        run.lofts_to,
        body_run::LOFT_SHARES,
        run.stern,
    );
    if run.stern {
        mesh.with_outdoors(true, |mesh| {
            if let Some(gear) = crate::stern_gear::SternGear::of(layout, Some(shape)) {
                gear.draw(mesh);
            }
            if let Some(frame) = crate::stern_frame::SternFrame::of(layout, Some(shape)) {
                frame.draw(mesh);
            }
            if let Some(gear) = crate::hull_gear::HullGear::of(layout, Some(shape)) {
                gear.draw(mesh);
            }
            let waterline = layout
                .structure
                .as_ref()
                .map_or(0.0, |structure| structure.waterline_y);
            head_knee::draw(mesh, shape, waterline);
        });
    }
}

pub fn platform(mesh: &mut MeshBuilder, platform: &ShipPlatform) {
    let area = platform.area;
    mesh.box_topped(
        paint(ShipPaint::Ceiling),
        paint(ShipPaint::Deck),
        axes::point_of(
            area.position.x,
            platform.height - DECK_THICKNESS as f64,
            area.position.y,
        ),
        axes::point_of(area.end().x, platform.height, area.end().y),
    );
}

/// A strip behind a slab's joint with the next, above and below: butted, light pricks between.
fn joined(mesh: &mut MeshBuilder, slab: &ShipPlatform, next: &ShipPlatform) {
    if (next.height - slab.height).abs() > BUTTED {
        return;
    }
    let Some(strip) = joint(slab.area, next.area) else {
        return;
    };
    let foot = slab.height - DECK_THICKNESS as f64;
    let (low, high) = (strip.position, strip.end());
    for (painted, height, facing) in [
        (ShipPaint::Deck, slab.height - JOINT_DEEP, Vec3::Y),
        (ShipPaint::Ceiling, foot + JOINT_DEEP, -Vec3::Y),
    ] {
        let [a, b, c, d] = [
            (low.x, low.y),
            (high.x, low.y),
            (high.x, high.y),
            (low.x, high.y),
        ]
        .map(|(x, z)| axes::point_of(x, height, z));
        mesh.quad(paint(painted), a, b, c, d, facing);
    }
}

/// Where two slabs butt: `JOINT_WIDE` to either side of the line they share.
fn joint(one: Rect2, other: Rect2) -> Option<Rect2> {
    let low = Vec2::new(
        one.position.x.max(other.position.x),
        one.position.y.max(other.position.y),
    );
    let high = Vec2::new(
        one.end().x.min(other.end().x),
        one.end().y.min(other.end().y),
    );
    let shared = high - low;
    let wide = if shared.x.abs() < BUTTED && shared.y > BUTTED {
        Vec2::new(JOINT_WIDE, 0.0)
    } else if shared.y.abs() < BUTTED && shared.x > BUTTED {
        Vec2::new(0.0, JOINT_WIDE)
    } else {
        return None;
    };
    Some(Rect2::new(low - wide, shared + wide * 2.0))
}

/// Sets a part drawn apart to sort its faces as `body` does and fit its corners onto her shell.
pub fn inside(layout: &Arc<ShipLayout>, open: &mut MeshBuilder, frame: Option<&BodyFrame>) {
    let Some(frame) = frame else {
        return;
    };
    if !has_cells(layout) {
        return;
    }
    if let Some(sorting) = Sorting::of(layout, frame) {
        sorting.set(open);
    }
    open.seams = frame.seams.clone();
}

pub fn railings(
    mesh: &mut MeshBuilder,
    layout: &ShipLayout,
    railing_height: f64,
    gone: &HashSet<usize>,
) {
    let rails = Rails::of(layout);
    for index in 0..layout.railings.len() {
        if gone.contains(&index) {
            let held = railing_remains::held(layout, index, gone);
            rails.remains(mesh, layout, index, held, railing_height);
        } else {
            rails.standing(mesh, layout, index, railing_height);
        }
    }
}

/// Planked over and plated under as `platform` is, a deck at either end of it.
fn climbing_deck(mesh: &mut MeshBuilder, ramp: &ShipRamp) {
    let (low, high) = (ramp.area.position, ramp.area.end());
    let corner =
        |x: f64, z: f64, down: f32| axes::point_of(x, ramp.height_at(x, z), z) + Vec3::NEG_Y * down;
    let slab = |down: f32| {
        [
            corner(low.x, low.y, down),
            corner(high.x, low.y, down),
            corner(high.x, high.y, down),
            corner(low.x, high.y, down),
        ]
    };
    let (top, under) = (slab(0.0), slab(DECK_THICKNESS));
    let across = (top[1] - top[0]).cross(top[3] - top[0]);
    let up = across * across.y.signum();
    let middle = (top[0] + top[2]) * 0.5;
    let ceiling = paint(ShipPaint::Ceiling);
    let [a, b, c, d] = top;
    mesh.quad(paint(ShipPaint::Deck), a, b, c, d, up);
    let [e, f, g, h] = under;
    mesh.quad(ceiling, e, f, g, h, -up);
    let beside = usize::from(ramp.axis == RampAxis::Z);
    for side in [beside, beside + 2] {
        let next = (side + 1) % 4;
        let out = (top[side] + top[next]) * 0.5 - middle;
        mesh.quad(
            ceiling,
            top[side],
            top[next],
            under[next],
            under[side],
            Vec3::new(out.x, 0.0, out.z),
        );
    }
}

fn stair(mesh: &mut MeshBuilder, ramp: &ShipRamp) {
    let along_x = ramp.axis == RampAxis::X;
    let area = ramp.area;
    let run = if along_x { area.size.x } else { area.size.y };
    let rise = (ramp.end_height - ramp.start_height).abs();
    let steps = ((rise as f32 / STEP_RISE).ceil() as i32).max(2);
    let paint = paint(ShipPaint::Tread);
    for step in 0..steps {
        let from = run * step as f64 / steps as f64;
        let to = run * (step + 1) as f64 / steps as f64;
        let height = ramp.start_height
            + (ramp.end_height - ramp.start_height) * ((step as f64 + 0.5) / steps as f64);
        let tread = TREAD_THICKNESS as f64;
        let low = if along_x {
            axes::point_of(area.position.x + from, height - tread, area.position.y)
        } else {
            axes::point_of(area.position.x, height - tread, area.position.y + from)
        };
        let high = if along_x {
            axes::point_of(area.position.x + to, height, area.end().y)
        } else {
            axes::point_of(area.end().x, height, area.position.y + to)
        };
        mesh.cuboid(paint, low.min(high), low.max(high));
    }

    for side in 0..2 {
        let across = match (side == 0, along_x) {
            (true, true) => area.position.y,
            (true, false) => area.position.x,
            (false, true) => area.end().y,
            (false, false) => area.end().x,
        };
        let foot = if along_x {
            axes::point_of(area.position.x, ramp.start_height, across)
        } else {
            axes::point_of(across, ramp.start_height, area.position.y)
        };
        let head = if along_x {
            axes::point_of(area.end().x, ramp.end_height, across)
        } else {
            axes::point_of(across, ramp.end_height, area.end().y)
        };
        let drop = Vec3::NEG_Y * STRINGER_DEPTH;
        // Unity's Cross(head - foot, up), in mirrored axes: a cross product changes sign.
        let facing = Vec3::Y.cross(head - foot);
        let steel = self::paint(ShipPaint::Steel);
        mesh.sheet(steel, steel, [foot, head, head + drop, foot + drop], facing);
    }
}

/// Underside cut at the outermost wall, so the lip is sorted as the open air it overhangs.
fn rim_box(
    mesh: &mut MeshBuilder,
    layout: &ShipLayout,
    blocker: &ShipBlocker,
    bottom: f32,
    top: f32,
) {
    let paint = paint(ShipPaint::House);
    let top_paint = if her_walls::is_wall(blocker) {
        paint
    } else {
        self::paint(ShipPaint::Deck)
    };
    let area = blocker.area.grow(RIM_PROUD as f64);
    let top = top + RIM_PROUD;
    let along_x = rim_cuts(layout, blocker, area.position.x, area.end().x, true);
    let along_z = rim_cuts(layout, blocker, area.position.y, area.end().y, false);
    let x0 = area.position.x as f32;
    let x1 = area.end().x as f32;
    let z0 = area.position.y as f32;
    let z1 = area.end().y as f32;
    let at = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    let up = Vec3::Y;
    mesh.quad(
        top_paint,
        at(x0, top, z0),
        at(x1, top, z0),
        at(x1, top, z1),
        at(x0, top, z1),
        up,
    );
    mesh.quad(
        paint,
        at(x0, bottom, z0),
        at(x0, top, z0),
        at(x0, top, z1),
        at(x0, bottom, z1),
        -BOW,
    );
    mesh.quad(
        paint,
        at(x1, bottom, z0),
        at(x1, bottom, z1),
        at(x1, top, z1),
        at(x1, top, z0),
        BOW,
    );
    mesh.quad(
        paint,
        at(x0, bottom, z0),
        at(x1, bottom, z0),
        at(x1, top, z0),
        at(x0, top, z0),
        -STARBOARD,
    );
    mesh.quad(
        paint,
        at(x0, bottom, z1),
        at(x0, top, z1),
        at(x1, top, z1),
        at(x1, bottom, z1),
        STARBOARD,
    );
    for i in 1..along_x.len() {
        for j in 1..along_z.len() {
            let (xa, xb) = (along_x[i - 1], along_x[i]);
            let (za, zb) = (along_z[j - 1], along_z[j]);
            mesh.quad(
                paint,
                at(xa, bottom, za),
                at(xa, bottom, zb),
                at(xb, bottom, zb),
                at(xb, bottom, za),
                -up,
            );
        }
    }
}

/// At its ends and at the outermost wall face toward each, where that stands in from it.
fn rim_cuts(layout: &ShipLayout, rim: &ShipBlocker, from: f64, to: f64, along_x: bool) -> Vec<f32> {
    let mut first = to;
    let mut last = from;
    for wall in layout.blockers.iter().filter(|wall| bears(rim, wall)) {
        let (start, end) = wall.area.span(along_x);
        first = first.min(start);
        last = last.max(end);
    }

    let mut cuts = vec![from as f32];
    if first > from + RIM_PROUD as f64 && first < to {
        cuts.push(first as f32);
    }

    if last < to - RIM_PROUD as f64 && last > *cuts.last().expect("a cut") as f64 {
        cuts.push(last as f32);
    }

    cuts.push(to as f32);
    cuts
}

/// How high its funnel rises out of the roof over its foot; its bottom where none is.
pub fn funnel_roof(layout: &ShipLayout, blocker: &ShipBlocker) -> f64 {
    let fittings = layout.structure.iter().flat_map(|s| &s.fittings);
    fittings
        .filter(|f| f.kind == FittingKind::Funnel && FallenFunnels::stands_on(f, blocker))
        .map(|f| FunnelRest::breaks_at(layout, f))
        .fold(blocker.bottom, f64::max)
}

pub fn blocker(mesh: &mut MeshBuilder, layout: &ShipLayout, blocker: &ShipBlocker) {
    blocker_sides(mesh, layout, blocker, Sides::ALL);
}

fn blocker_sides(mesh: &mut MeshBuilder, layout: &ShipLayout, blocker: &ShipBlocker, sides: Sides) {
    let top = top_of(layout, blocker);
    let bottom = blocker.bottom as f32;
    if top <= bottom {
        return;
    }

    if blocker.shape == BlockerShape::Box {
        if rim(layout, blocker) {
            rim_box(mesh, layout, blocker, bottom, top);
            return;
        }

        let paint = if gear(layout, blocker, bottom, top) {
            paint(ShipPaint::Steel)
        } else {
            paint(ShipPaint::House)
        };
        let area: Rect2 = blocker.area;
        let low = axes::point_of(area.position.x, bottom as f64, area.position.y);
        let high = axes::point_of(area.end().x, top as f64, area.end().y);
        mesh.walled(paint, low.min(high), low.max(high), sides);
        return;
    }

    if spars::draw_mast(mesh, layout, blocker) {
        return;
    }
    if let Some(funnel) = spars::funnel(layout, blocker) {
        funnel_dressing::raked(mesh, &funnel, funnel_roof(layout, blocker));
        return;
    }
    let foot = axes::point_of(blocker.centre.x, bottom as f64, blocker.centre.y);
    if !masts::is_funnel(layout, blocker) {
        let paint = if blocker.name == STANCHION {
            paint(ShipPaint::House)
        } else {
            paint(ShipPaint::Steel)
        };
        mesh.cylinder(paint, foot, blocker.radius as f32, top - bottom, 16, false);
        return;
    }

    // What of a funnel stands under a roof is lit by the room's lamps, not by the sun.
    let buff = (top - bottom) * (1.0 - FUNNEL_TOP);
    let (radius, funnel) = (blocker.radius as f32, paint(ShipPaint::Funnel));
    let roofed = (funnel_roof(layout, blocker) as f32 - bottom).clamp(0.0, buff);
    if roofed > 0.0 {
        mesh.cylinder_where_it_stands(paint(FUNNEL_CASING), foot, radius, roofed, 48);
    }
    if buff > roofed {
        let over = foot + (Vec3::Y * roofed);
        mesh.cylinder(funnel, over, radius, buff - roofed, 48, true);
    }
    mesh.cylinder(
        paint(ShipPaint::FunnelTop),
        foot + (Vec3::Y * buff),
        blocker.radius as f32,
        top - bottom - buff,
        48,
        false,
    );
}

/// Just outboard of where it hangs at each height (ShipLayout.ladder_at), to under her waterline.
fn ladder(mesh: &mut MeshBuilder, layout: &ShipLayout, ladder: &ShipLadder) {
    let top = layout.platforms[ladder.platform as usize].height;
    // Her freeboard is her main deck's, at 0, however high the deck it climbs to.
    let bottom = top.min(0.0) - layout.freeboard - LADDER_DRAFT as f64;
    let outward = layout.ladder_outward(ladder);
    let off = Vec2::new(
        outward.x * LADDER_THICKNESS as f64,
        outward.y * LADDER_THICKNESS as f64,
    );
    let paint = paint(ShipPaint::Steel);
    let mut lines: Vec<[Vec3; 2]> = Vec::new();
    let mut height = top;
    while height > bottom {
        let hangs = layout.ladder_at(ladder, height);
        lines.push([
            axes::point_of(hangs[0].x + off.x, height, hangs[0].y + off.y),
            axes::point_of(hangs[1].x + off.x, height, hangs[1].y + off.y),
        ]);
        height -= RUNG_SPACING as f64;
    }

    for index in 1..lines.len() {
        mesh.bar(
            paint,
            lines[index - 1][0],
            lines[index][0],
            LADDER_THICKNESS,
        );
        mesh.bar(
            paint,
            lines[index - 1][1],
            lines[index][1],
            LADDER_THICKNESS,
        );
        mesh.rod(
            paint,
            lines[index][0],
            lines[index][1],
            LADDER_THICKNESS * 0.6,
            8,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn butted_slabs_have_a_strip_behind_their_joint_and_nothing_past_a_free_edge() {
        let deck = |x: f64, z: f64, long: f64, wide: f64| ShipPlatform {
            height: 2.0,
            area: Rect2::from_xywh(x, z, long, wide),
            ..ShipPlatform::default()
        };
        // A well 1 m long opens off the first slab's edge, beside the second.
        let slab = deck(0.0, 0.0, 4.0, 3.0);
        let beside = deck(4.0, 1.0, 2.0, 5.0);
        let mut mesh = MeshBuilder::new(PAINTS);
        joined(&mut mesh, &slab, &beside);
        let strips = |mesh: MeshBuilder| {
            let chunks = mesh.to_chunks(100.0, 100.0);
            let corners = chunks.iter().flat_map(|chunk| &chunk.vertices);
            corners.map(|v| Vec3::from(v.pos)).collect::<Vec<_>>()
        };
        let corners = strips(mesh);
        assert_eq!(corners.len(), 8, "one above, one below");
        for at in corners {
            let (bow, starboard) = (at.dot(BOW), at.dot(STARBOARD));
            assert!((bow - 4.0).abs() < 0.021 && (0.999..3.001).contains(&starboard));
            let deep = (2.0 - at.y).min(at.y - (2.0 - DECK_THICKNESS));
            assert!((1e-4..1e-3).contains(&deep), "{deep} m behind the face");
        }
        let apart = [
            deck(4.1, 0.0, 2.0, 3.0),
            deck(4.0, 3.0, 2.0, 3.0),
            ShipPlatform {
                height: 2.5,
                ..beside
            },
        ];
        for next in &apart {
            let mut mesh = MeshBuilder::new(PAINTS);
            joined(&mut mesh, &slab, next);
            assert!(strips(mesh).is_empty(), "no joint with {next:?}");
        }
    }
}
