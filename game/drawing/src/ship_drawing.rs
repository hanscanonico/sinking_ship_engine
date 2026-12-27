//! A ship's meshes from her ShipLayout alone; inward faces go to a builder's `indoor` (ADR 0004).

use crate::axes::{self, BOW, STARBOARD};
use crate::body_run::{self, BodyRun};
use crate::bulwark;
use crate::cornices;
use crate::deckhead_beams;
use crate::drawn_apart::DrawnApart;
use crate::eaves::Eaves;
use crate::funnel_dressing;
use crate::grand_stair::{Grand, SUNK};
use crate::head_knee;
use crate::house_trim::{self, PortLights};
use crate::hull_drawing;
use crate::hull_shape::HullShape;
use crate::mesh_builder::{
    Bare, CoatFn, DadoFn, DadoRailFn, FitFn, IndoorsFn, MeshBuilder, SeamsFn,
};
use crate::neighbourhood::Neighbourhood;
use crate::open_beams;
use crate::paint::ShipPaint;
use crate::railing_remains;
use crate::rails::{self, Rails};
use crate::room_lining::RoomLining;
use crate::room_seams;
use crate::room_space::RoomSpace;
use crate::room_walls;
use crate::sail_rig;
use crate::screens;
use crate::set_out::SetOut;
use crate::spars;
use crate::stair_fittings;
use crate::stair_steps::is_deck;
use crate::wall_ends::{self, Sides};
use glam::Vec3;
use sim::fallen_funnels::FallenFunnels;
use sim::funnel_rest::FunnelRest;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_ladder::ShipLadder;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::CellKind;
use sim::sinking::ship_fitting::FittingKind;
use sim::sinking::ship_structure::ShipStructure;
use sim::vec2::Vec2;
use sim::vec3::Vec3 as SimVec3;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

pub const PAINTS: usize = ShipPaint::COUNT;

/// A deck's planks and the plating under them, together.
pub const DECK_THICKNESS: f32 = 0.1;

/// Metres: slabs whose edges are this near are butted.
const BUTTED: f64 = 0.001;
/// Of the strip behind a joint, to either side of it: a flat look goes this far in before it.
const JOINT_WIDE: f64 = 0.02;
const JOINT_DEEP: f64 = 0.0002;

/// A blocker with a deck standing on it stops this far short of its top, so the deck shows.
pub const BLOCKER_SHORT: f32 = 0.06;

/// A box lower than this is deck gear (a hatch, a coaming, a bench), not a wall.
pub const GEAR_HEIGHT: f32 = 1.2;

pub const LIFEBUOY: &str = "lifebuoy";
/// A post under a bridge or a roof, by its name in her data: white, not dark as her gear is.
const STANCHION: &str = "stanchion";

/// How far inside her shell a corner that stood past it is drawn.
pub(crate) const SHELL_INSET: f32 = 0.08;

pub(crate) const STEP_RISE: f32 = 0.2;
pub(crate) const TREAD_THICKNESS: f32 = 0.04;
pub(crate) const STRINGER_DEPTH: f32 = sim::eye_clearance::STAIR_DEPTH as f32;

/// Share of a funnel's height, from its top, that is black.
pub const FUNNEL_TOP: f32 = 0.2;
/// What of a funnel stands under a roof is its casing: white-painted plate, not her funnel's paint.
pub const FUNNEL_CASING: ShipPaint = ShipPaint::Ceiling;

/// The least a face looks up or down to be a floor or a deckhead.
pub const LEVEL: f32 = 0.7;
pub const LADDER_THICKNESS: f32 = 0.05;
pub(crate) const RUNG_SPACING: f32 = 0.35;

/// How far a ladder hangs under its deck when her freeboard does not say.
pub const LADDER_DRAFT: f32 = 2.0;

fn paint(paint: ShipPaint) -> usize {
    paint.index()
}

fn has_cells(layout: &ShipLayout) -> bool {
    layout
        .structure
        .as_ref()
        .is_some_and(|structure| structure.sections.len() >= 2)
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

fn decks(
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
            && !(boats && crate::boat_fittings::is_boat(layout, blocker))
            && !(vents && sail_rig::is_vent(layout, blocker))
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

/// Shared by every run of one piece's body and never changed, so the runs' workers read it at once.
pub struct BodyFrame {
    pub shell: Arc<HullShape>,
    pub cells: Arc<CellMap>,
    pub rooms: Arc<RoomSpace>,
    pub seams: Option<SeamsFn>,

    /// Worked out once, where every face of her houses' walls split her portholes afresh.
    pub lights: Option<PortLights>,
}

impl BodyFrame {
    /// No seams: what her fittings' families share, each sorting over it with eaves of its own.
    pub fn bare(layout: &Arc<ShipLayout>) -> Option<BodyFrame> {
        if !has_cells(layout) {
            return None;
        }
        let structure = Arc::clone(layout.structure.as_ref()?);
        Some(BodyFrame {
            shell: Arc::new(HullShape::of(layout)),
            cells: Arc::new(CellMap::new_standing(structure, true)),
            rooms: Arc::new(RoomSpace::new(Arc::clone(layout))),
            seams: None,
            lights: None,
        })
    }

    pub fn of(layout: &Arc<ShipLayout>) -> Option<BodyFrame> {
        let mut frame = BodyFrame::bare(layout)?;

        // One sorting's eaves, the seams in her layout's order: as one sorting finds them.
        let indoors = indoors_over(layout, None, Some(&frame))?;
        let seams = all_seams(layout, &*indoors, &frame.cells);
        frame.seams = cutting(seams, levels_of(layout));
        frame.lights = Some(PortLights::new(layout));
        Some(frame)
    }
}

/// A worker's own: what it remembers sits behind mutexes for the builder's `Fn` closures.
pub struct Sorting {
    pub linings: Arc<Mutex<RoomLining>>,
    pub cells: Arc<CellMap>,

    layout: Arc<ShipLayout>,
    neighbourhood: Option<Neighbourhood>,

    indoors: IndoorsFn,
    coat: CoatFn,
    dado: DadoFn,
    dado_rail: DadoRailFn,
    fit: FitFn,
}

impl Sorting {
    pub fn of(layout: &Arc<ShipLayout>, frame: &BodyFrame) -> Option<Sorting> {
        if !has_cells(layout) {
            return None;
        }
        let shell = Arc::clone(&frame.shell);
        let last = Arc::new(Mutex::new(LastDrawn::default()));
        let indoors = indoors_over(layout, Some(Arc::clone(&last)), Some(frame))?;
        let lined = line_over(layout, Some(last), Some(frame))?;
        Some(Sorting {
            linings: lined.linings,
            cells: lined.cells,
            layout: Arc::clone(layout),
            neighbourhood: None,
            indoors,
            coat: lined.coat,
            dado: lined.dado,
            dado_rail: lined.dado_rail,
            fit: Arc::new(move |point| fitted(&shell, point)),
        })
    }

    fn parts(&mut self) -> (Arc<Mutex<RoomLining>>, &CellMap, &mut Neighbourhood) {
        let layout = &self.layout;
        let neighbourhood = self
            .neighbourhood
            .get_or_insert_with(|| Neighbourhood::new(Arc::clone(layout)));
        (Arc::clone(&self.linings), &self.cells, neighbourhood)
    }

    pub fn set(&self, open: &mut MeshBuilder) {
        open.indoors = Some(Arc::clone(&self.indoors));
        open.coat = Some(Arc::clone(&self.coat));
        open.dado = Some(Arc::clone(&self.dado));
        open.dado_rail = Some(Arc::clone(&self.dado_rail));
        if open.indoor.is_none() {
            open.indoor = Some(Box::new(MeshBuilder::new(open.paints())));
        }
        open.fit = Some(Arc::clone(&self.fit));
    }
}

/// A wall is a box this high; a face of it is a seam where probes either side sort apart.
pub(crate) const SEAM_HIGH: f64 = 1.0;
pub(crate) const SEAM_PROBE: f64 = 0.05;
pub(crate) const SEAM_EVERY: f64 = 2.0;

/// How far past a wall's top or foot faces are cut at its seam: the deck on it, the deckhead over.
pub(crate) const SEAM_REACH: f32 = DECK_THICKNESS + 0.05;

/// A plane where what a face looks into changes: indoors to the open air, a room to the next.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seam {
    /// The axis the plane stands across (0 x, 2 z).
    pub(crate) axis: usize,
    pub(crate) at: f32,

    /// Span along the other level axis.
    pub(crate) from: f32,
    pub(crate) to: f32,
    pub(crate) low: f32,
    pub(crate) high: f32,
}

/// Faces cut along each wall face parting a cell from the open air, and between her rooms.
pub fn seams(layout: &Arc<ShipLayout>, indoors: Option<&dyn Fn(Vec3) -> bool>) -> Option<SeamsFn> {
    let indoors = indoors?;
    let structure = Arc::clone(layout.structure.as_ref()?);
    let cells = CellMap::new_standing(structure, true);
    cutting(all_seams(layout, indoors, &cells), levels_of(layout))
}

fn all_seams(
    layout: &Arc<ShipLayout>,
    indoors: &dyn Fn(Vec3) -> bool,
    cells: &CellMap,
) -> Vec<Seam> {
    let mut seams = Vec::new();
    seams_of(layout, indoors, 0, layout.blockers.len(), &mut seams);
    let mut linings = RoomLining::new(Arc::clone(layout), None);
    seams.extend(room_seams::of(layout, &mut linings, cells));
    seams
}

fn seams_of(
    layout: &ShipLayout,
    indoors: &dyn Fn(Vec3) -> bool,
    from: usize,
    to: usize,
    seams: &mut Vec<Seam>,
) {
    for wall in &layout.blockers[from..to] {
        let area = wall.area;
        let high = wall.top - wall.bottom;
        if wall.shape != BlockerShape::Box || high < SEAM_HIGH {
            continue;
        }

        // Its four faces: two across her (constant x), two along her (constant z).
        let y = wall.bottom + (high * 0.5);
        for across_her in [true, false] {
            let thick = if across_her { area.size.x } else { area.size.y };
            let length = if across_her { area.size.y } else { area.size.x };
            let start = if across_her {
                area.position.y
            } else {
                area.position.x
            };
            let inner = SEAM_PROBE.min(thick * 0.5);
            let samples = ((length / SEAM_EVERY).ceil() as i64).max(1);
            for outward in [-1.0, 1.0] {
                let face = match (outward < 0.0, across_her) {
                    (true, true) => area.position.x,
                    (true, false) => area.position.y,
                    (false, true) => area.end().x,
                    (false, false) => area.end().y,
                };
                let mut parts = false;
                let mut sample = 0;
                while sample < samples && !parts {
                    let along = start + (length * (sample as f64 + 0.5) / samples as f64);
                    let (within, past) = if across_her {
                        (
                            SimVec3::new(face - (outward * inner), y, along),
                            SimVec3::new(face + (outward * SEAM_PROBE), y, along),
                        )
                    } else {
                        (
                            SimVec3::new(along, y, face - (outward * inner)),
                            SimVec3::new(along, y, face + (outward * SEAM_PROBE)),
                        )
                    };
                    parts = indoors(axes::point(within)) != indoors(axes::point(past));
                    sample += 1;
                }

                if !parts {
                    continue;
                }

                let one = axes::point(if across_her {
                    SimVec3::new(face, wall.bottom, area.position.y)
                } else {
                    SimVec3::new(area.position.x, wall.bottom, face)
                });
                let two = axes::point(if across_her {
                    SimVec3::new(face, wall.top, area.end().y)
                } else {
                    SimVec3::new(area.end().x, wall.top, face)
                });
                let axis = if (one.x - two.x).abs() < 1e-4 { 0 } else { 2 };
                let other = 2 - axis;
                seams.push(Seam {
                    axis,
                    at: one[axis],
                    from: one[other].min(two[other]),
                    to: one[other].max(two[other]),
                    low: one.y.min(two.y),
                    high: one.y.max(two.y),
                });
            }
        }
    }
}

/// A deck meeting a wall part of the way up: from there its face looks into another room.
#[derive(Clone, Copy, Debug)]
struct Level {
    /// In the deck's thickness, which hides the cut.
    at: f32,
    low: Vec2,
    high: Vec2,
}

/// Nearer a wall's foot or top than this, metres, a deck is the one it stands on or carries.
const LEVEL_OFF: f64 = 0.15;

fn levels_of(layout: &ShipLayout) -> Vec<Level> {
    let decks = layout.platforms.iter().map(|p| (p.height, p.area));
    let mut decks: Vec<(f64, Rect2)> = decks.collect();
    decks.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut levels: Vec<Level> = Vec::new();
    for wall in &layout.blockers {
        if wall.shape != BlockerShape::Box || wall.top - wall.bottom < SEAM_HIGH {
            continue;
        }
        let near = wall.area.grow(SEAM_PROBE);
        let from = decks.partition_point(|deck| deck.0 <= wall.bottom + LEVEL_OFF);
        let mut met = f64::NAN;
        for &(height, area) in &decks[from..] {
            if height >= wall.top - LEVEL_OFF {
                break;
            }
            if height == met || !area.intersects(near, false) {
                continue;
            }
            met = height;
            levels.push(Level {
                at: height as f32 - DECK_THICKNESS * 0.5,
                low: near.position,
                high: near.end(),
            });
        }
    }
    levels.sort_by(|a, b| a.at.total_cmp(&b.at));
    levels
}

/// Shares up an upright edge where decks meet the wall the face it spans with `side` is of.
fn level_cuts(levels: &[Level], corner: Vec3, edge: Vec3, side: Vec3, cuts: &mut Vec<f32>) {
    let run = edge.y;
    if run.abs() < 1e-4 || edge.x.abs().max(edge.z.abs()) > run.abs() * 0.01 {
        return;
    }
    let (low, high) = (corner.y.min(corner.y + run), corner.y.max(corner.y + run));
    let first = levels.partition_point(|level| level.at <= low);
    for level in levels[first..].iter().take_while(|level| level.at < high) {
        let holds = |p: Vec3| {
            let p = axes::to_sim(p);
            p.x >= level.low.x && p.x <= level.high.x && p.z >= level.low.y && p.z <= level.high.y
        };
        if holds(corner) && holds(corner + side) {
            cuts.push((level.at - corner.y) / run);
        }
    }
}

fn cutting(seams: Vec<Seam>, levels: Vec<Level>) -> Option<SeamsFn> {
    if seams.is_empty() && levels.is_empty() {
        return None;
    }

    let mut by_axis: [Vec<Seam>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    for axis in [0, 2] {
        let mut mine: Vec<Seam> = seams.iter().copied().filter(|s| s.axis == axis).collect();
        // A stable sort, as C#'s List.Sort is not: seams at one place keep her layout's order.
        mine.sort_by(|one, two| one.at.total_cmp(&two.at));
        by_axis[axis] = mine;
    }

    Some(Arc::new(move |corner, across, up, columns, rows| {
        cuts(&by_axis, corner, across, up, columns);
        cuts(&by_axis, corner, up, across, rows);
        level_cuts(&levels, corner, across, up, columns);
        level_cuts(&levels, corner, up, across, rows);
    }))
}

/// A seam stopping this short of a face still cuts it: walls meeting at a corner.
pub(crate) const SEAM_TOUCH: f32 = 0.01;

/// Shares along a level edge where seams cross the face it spans with `side`.
fn cuts(by_axis: &[Vec<Seam>; 3], corner: Vec3, edge: Vec3, side: Vec3, cuts: &mut Vec<f32>) {
    // Unity's x was her starboard (z here): on a tie it took that axis.
    let axis = if edge.z.abs() >= edge.x.abs() { 2 } else { 0 };
    let run = edge[axis];
    if run.abs() < 1e-4 || edge.y.abs() > run.abs() * 0.01 {
        return;
    }

    let seams = &by_axis[axis];
    let low = corner[axis].min(corner[axis] + run);
    let high = corner[axis].max(corner[axis] + run);
    let other = 2 - axis;
    let from = corner[other].min(corner[other] + side[other]);
    let to = corner[other].max(corner[other] + side[other]);
    let bottom = corner.y.min(corner.y + side.y);
    let top = corner.y.max(corner.y + side.y);

    let first = seams.partition_point(|seam| seam.at <= low);
    for seam in seams[first..].iter().take_while(|seam| seam.at < high) {
        if top < seam.low - SEAM_REACH
            || bottom > seam.high + SEAM_REACH
            || seam.from > to + SEAM_TOUCH
            || seam.to < from - SEAM_TOUCH
        {
            continue;
        }

        cuts.push((seam.at - corner[axis]) / run);
    }
}

/// 1 to starboard or on her centreline, -1 to port.
fn way_of(z: f64) -> i32 {
    if z >= 0.0 {
        1
    } else {
        -1
    }
}

/// Between her ends, over her keel and inside her side by an inset, or over her sheer.
pub fn within(shell: &HullShape, point: Vec3, inset: f32) -> bool {
    let keel = shell.keel(point.x as f64);
    if keel.is_nan() || (point.y as f64) < keel + inset as f64 {
        return false;
    }

    let breadth = shell.breadth(point.x as f64, point.y as f64, way_of(point.z as f64));
    breadth.is_nan() || (point.z.abs() as f64) <= breadth - inset as f64
}

/// A corner brought onto her shell, a plate's thickness inside it; one past her ends stays.
pub fn fitted(shell: &HullShape, mut point: Vec3) -> Vec3 {
    let keel = shell.keel(point.x as f64);
    if keel.is_nan() {
        return point;
    }

    point.y = point.y.max(keel as f32 + SHELL_INSET);
    let breadth = shell.breadth(point.x as f64, point.y as f64, way_of(point.z as f64));
    if !breadth.is_nan() && (point.z.abs() as f64) > breadth - SHELL_INSET as f64 {
        // Unity's Mathf.Sign: 1 for nought.
        let sign = if point.z >= 0.0 { 1.0 } else { -1.0 };
        point.z = sign * (breadth as f32 - SHELL_INSET).max(0.0);
    }

    point
}

/// A point in her drawn shell is in the cell whose box holds it, even past the sim's (tug's bow).
pub fn indoors(layout: &Arc<ShipLayout>) -> Option<IndoorsFn> {
    indoors_over(layout, None, None)
}

/// The last point found indoors and its drawn cell, for the coat, which asks of it next.
#[derive(Clone, Copy, Debug, Default)]
struct LastDrawn {
    known: bool,
    point: Vec3,
    cell: i32,
}

impl LastDrawn {
    fn of(
        last: &Mutex<LastDrawn>,
        layout: &ShipLayout,
        cells: &CellMap,
        shell: &HullShape,
        point: Vec3,
        at: SimVec3,
    ) -> i32 {
        let kept = *last.lock().expect("last drawn");
        if kept.known && point == kept.point {
            return kept.cell;
        }
        drawn_cell_at(layout, cells, shell, at)
    }
}

/// The frame's, or made here without one.
fn cells_and_shell(
    layout: &ShipLayout,
    structure: &Arc<ShipStructure>,
    frame: Option<&BodyFrame>,
) -> (Arc<CellMap>, Arc<HullShape>) {
    match frame {
        Some(frame) => (Arc::clone(&frame.cells), Arc::clone(&frame.shell)),
        None => (
            Arc::new(CellMap::new_standing(Arc::clone(structure), true)),
            Arc::new(HullShape::of(layout)),
        ),
    }
}

fn indoors_over(
    layout: &Arc<ShipLayout>,
    last: Option<Arc<Mutex<LastDrawn>>>,
    frame: Option<&BodyFrame>,
) -> Option<IndoorsFn> {
    if !has_cells(layout) {
        return None;
    }

    let structure = Arc::clone(layout.structure.as_ref()?);
    let (cells, shell) = cells_and_shell(layout, &structure, frame);
    let eaves = Mutex::new(Eaves::new(
        Arc::clone(layout),
        Arc::clone(&cells),
        Arc::clone(&shell),
        frame.map(|frame| Arc::clone(&frame.rooms)),
    ));
    let layout = Arc::clone(layout);
    Some(Arc::new(move |point: Vec3| {
        if !within(&shell, point, 0.0) {
            return false;
        }

        // The cell asked once, for the eaves and for the cell it is drawn in.
        let at = axes::to_sim(point);
        let found = cells.cell_at(at);
        if eaves.lock().expect("eaves").under_in(at, found) {
            return false;
        }

        let cell = drawn_cell_found(&layout, &shell, at, found);
        if let Some(last) = &last {
            *last.lock().expect("last drawn") = LastDrawn {
                known: true,
                point,
                cell,
            };
        }

        cell != CellMap::NONE && structure.cells[cell as usize].kind != CellKind::OpenWell
    }))
}

/// How far under a deck a point must lie to be under it: a hand, so a well's bulwark is not.
pub(crate) const DECK_OVER: f64 = 0.1;

/// The sim's cell, else under a deck within her drawn shell the first hull cell whose box holds it.
pub(crate) fn drawn_cell_at(
    layout: &ShipLayout,
    cells: &CellMap,
    shell: &HullShape,
    at: SimVec3,
) -> i32 {
    drawn_cell_found(layout, shell, at, cells.cell_at(at))
}

fn drawn_cell_found(layout: &ShipLayout, shell: &HullShape, at: SimVec3, found: i32) -> i32 {
    if found != CellMap::NONE {
        return found;
    }
    let Some(structure) = layout.structure.as_ref() else {
        return CellMap::NONE;
    };

    let keel = shell.keel(at.x);
    let sheer = shell.sheer(at.x);
    if keel.is_nan() || at.y < keel || sheer.is_nan() || at.y >= sheer {
        return CellMap::NONE;
    }
    // Before a step down in her side her sheer is the higher, but her shell comes no further.
    let breadth = shell.breadth(at.x, at.y, way_of(at.z));
    if breadth.is_nan() || at.z.abs() > breadth {
        return CellMap::NONE;
    }

    // Only under a deck of hers across her there: over an open deck, a well's, is the open air.
    let decked = layout.platforms.iter().any(|platform| {
        platform.height > at.y + DECK_OVER
            && at.x >= platform.area.position.x
            && at.x <= platform.area.end().x
    });
    if !decked {
        return CellMap::NONE;
    }

    for (index, cell) in structure.cells.iter().enumerate() {
        if cell.shape < 1.0
            && at.x >= cell.low.x
            && at.x < cell.high.x
            && at.y >= cell.low.y
            && at.y < cell.high.y
            && at.z >= cell.low.z
            && at.z < cell.high.z
        {
            return index as i32;
        }
    }

    CellMap::NONE
}

struct Lined {
    pub linings: Arc<Mutex<RoomLining>>,
    pub cells: Arc<CellMap>,
    pub coat: CoatFn,
    pub dado: DadoFn,
    pub dado_rail: DadoRailFn,
}

/// A deck's planks, a wall's or a deckhead's white: what a room's lining takes the place of.
fn lined_paint(paint: usize) -> bool {
    paint == ShipPaint::Deck.index()
        || paint == ShipPaint::Ceiling.index()
        || paint == ShipPaint::House.index()
}

fn line_over(
    layout: &Arc<ShipLayout>,
    last: Option<Arc<Mutex<LastDrawn>>>,
    frame: Option<&BodyFrame>,
) -> Option<Lined> {
    if !has_cells(layout) {
        return None;
    }

    let structure = Arc::clone(layout.structure.as_ref()?);
    let (cells, shell) = cells_and_shell(layout, &structure, frame);
    let linings = Arc::new(Mutex::new(RoomLining::new(Arc::clone(layout), None)));
    let hers = Arc::new(Indoors {
        layout: Arc::clone(layout),
        structure,
        cells: Arc::clone(&cells),
        shell,
        linings: Arc::clone(&linings),
    });
    let (coated, dadoed, railed) = (Arc::clone(&hers), Arc::clone(&hers), hers);
    Some(Lined {
        linings,
        cells,
        coat: Arc::new(move |face| coated.coat(&face, last.as_deref())),
        dado: Arc::new(move |point| dadoed.dado(point)),
        dado_rail: Arc::new(move |point, paint| railed.dado_rail(point, paint)),
    })
}

/// What tells the lining of a point of hers.
struct Indoors {
    layout: Arc<ShipLayout>,
    structure: Arc<ShipStructure>,
    cells: Arc<CellMap>,
    shell: Arc<HullShape>,
    linings: Arc<Mutex<RoomLining>>,
}

impl Indoors {
    fn coat(&self, face: &Bare, last: Option<&Mutex<LastDrawn>>) -> (usize, SetOut) {
        let hers = (face.paint, SetOut::HERS);
        if !lined_paint(face.paint) {
            return hers;
        }
        let at = axes::to_sim(face.looking);
        let (layout, cells, shell) = (&self.layout, &self.cells, &self.shell);
        let cell = match last {
            Some(last) => LastDrawn::of(last, layout, cells, shell, face.looking, at),
            None => drawn_cell_at(layout, cells, shell, at),
        };
        let Some(kind) = self.kind_of(cell) else {
            return hers;
        };

        let mut linings = self.linings.lock().expect("linings");
        let room = linings.room_at(at);
        let floor = face.normal.y > LEVEL;
        let overhead = face.normal.y < -LEVEL;
        let mut under = false;
        if !floor && !overhead {
            let rail = linings.dado_in(room, kind);
            under = !rail.is_nan() && face.top as f64 <= rail + 0.005;
        }

        let lined = linings.in_room(room, kind).of(floor, overhead, under);
        let lined = if face.slim { lined.unpanelled() } else { lined };
        (lined.index(), linings.set_out(room, lined))
    }

    /// NaN in the open.
    fn dado(&self, point: Vec3) -> f32 {
        let at = axes::to_sim(point);
        self.kind_at(at).map_or(f32::NAN, |kind| {
            self.linings.lock().expect("linings").dado_at(at, kind) as f32
        })
    }

    fn dado_rail(&self, point: Vec3, paint: usize) -> Option<usize> {
        if !lined_paint(paint) {
            return None;
        }
        let at = axes::to_sim(point);
        let kind = self.kind_at(at)?;
        let lining = self.linings.lock().expect("linings").at(at, kind);
        lining.dado.map(|dado| dado.unpanelled().index())
    }

    fn kind_at(&self, at: SimVec3) -> Option<CellKind> {
        self.kind_of(drawn_cell_at(&self.layout, &self.cells, &self.shell, at))
    }

    /// None in the open, a well's air among it.
    fn kind_of(&self, cell: i32) -> Option<CellKind> {
        let kind = (cell != CellMap::NONE).then(|| self.structure.cells[cell as usize].kind);
        kind.filter(|&kind| kind != CellKind::OpenWell)
    }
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

/// A deck on its top would fight it for the plane; a roof with no deck on it keeps its top.
pub fn decked(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    let area = blocker.area;
    layout.platforms.iter().any(|platform| {
        (platform.height - blocker.top).abs() < 0.01 && platform.area.intersects(area, false)
    })
}

/// Within a larger roof's rim at its own top (a doorway's head): the two rims would fight.
pub fn roofed(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    if blocker.shape != BlockerShape::Box {
        return false;
    }

    let area = blocker.area;
    layout.blockers.iter().any(|roof| {
        (roof.top - blocker.top).abs() < 0.01
            && !std::ptr::eq(roof, blocker)
            && roof.shape == BlockerShape::Box
            && roof.top - roof.bottom <= room_walls::WALL_MAX
            && roof.area.get_area() > area.get_area()
            && roof.area.grow(0.01).encloses(area)
            && rim(layout, roof)
    })
}

/// How far a roof's rim stands proud of its walls, in metres, so the two never share a plane.
pub(crate) const RIM_PROUD: f32 = 0.005;

fn bears(rim: &ShipBlocker, wall: &ShipBlocker) -> bool {
    !std::ptr::eq(wall, rim)
        && wall.shape == BlockerShape::Box
        && wall.bottom < rim.bottom - 0.01
        && wall.top > rim.bottom + 0.01
        && wall.area.intersects(rim.area, false)
}

/// A slab on no deck but on walls rising to it, flush with its sides: drawn RIM_PROUD proud.
pub fn rim(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    if blocker.shape != BlockerShape::Box || blocker.top - blocker.bottom > room_walls::WALL_MAX {
        return false;
    }

    let area = blocker.area;
    if layout.platforms.iter().any(|platform| {
        (platform.height - blocker.bottom).abs() < 0.01 && platform.area.intersects(area, false)
    }) {
        return false;
    }

    layout.blockers.iter().any(|wall| bears(blocker, wall))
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
    let top_paint = if room_walls::is_wall(blocker) {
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

/// Low and on a deck; one that hangs or bears a deck is a wall, white and lined.
pub fn gear(layout: &ShipLayout, blocker: &ShipBlocker, bottom: f32, top: f32) -> bool {
    if top - bottom >= GEAR_HEIGHT || bottom <= -0.01 {
        return false;
    }

    for platform in &layout.platforms {
        if (platform.height - bottom as f64).abs() < DECK_OVER
            && platform.area.intersects(blocker.area, false)
        {
            return !crate::deck_furniture::deck_on(layout, blocker);
        }
    }

    false
}

/// How high its funnel rises out of the roof over its foot; its bottom where none is.
pub fn funnel_roof(layout: &ShipLayout, blocker: &ShipBlocker) -> f64 {
    let fittings = layout.structure.iter().flat_map(|s| &s.fittings);
    fittings
        .filter(|f| f.kind == FittingKind::Funnel && FallenFunnels::stands_on(f, blocker))
        .map(|f| FunnelRest::breaks_at(layout, f))
        .fold(blocker.bottom, f64::max)
}

/// Where it is drawn up to: short of a deck or a roof on it.
pub(crate) fn top_of(layout: &ShipLayout, blocker: &ShipBlocker) -> f32 {
    let under =
        decked(layout, blocker) || roofed(layout, blocker) || screens::roofs_over(layout, blocker);
    let short = if under { BLOCKER_SHORT } else { 0.0 };
    blocker.top as f32 - short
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
    if !sail_rig::is_funnel(layout, blocker) {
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

    /// Under her well deck its bulkhead was lit by the open sky, as it is over it (ADR 0412).
    #[test]
    fn a_wall_is_cut_where_a_deck_meets_it_partway_up() {
        let deck = |height: f64, x: f64| ShipPlatform {
            height,
            area: Rect2::from_xywh(x, 0.0, 4.0, 3.0),
            ..ShipPlatform::default()
        };
        let layout = ShipLayout {
            platforms: vec![
                deck(0.0, 0.0),
                deck(1.5, 0.0),
                deck(2.0, 9.0),
                deck(3.0, 0.0),
            ],
            blockers: vec![ShipBlocker {
                shape: BlockerShape::Box,
                area: Rect2::from_xywh(0.0, -0.1, 4.0, 0.1),
                top: 3.0,
                ..ShipBlocker::default()
            }],
            ..ShipLayout::default()
        };
        let levels = levels_of(&layout);
        let along = axes::point_of(0.5, 0.0, 0.0);
        let cut = |starboard: f64| {
            let mut shares = Vec::new();
            let foot = axes::point_of(1.0, 0.0, starboard);
            level_cuts(&levels, foot, Vec3::Y * 3.0, along, &mut shares);
            shares
        };
        assert_eq!(
            cut(0.0),
            [(1.5 - DECK_THICKNESS * 0.5) / 3.0],
            "at the deck partway up"
        );
        assert!(cut(1.0).is_empty(), "a face a metre off the wall");
    }
}
