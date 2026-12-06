//! A ship's meshes, generated from her ShipLayout and nothing else (D6, Unity's `ShipDrawing`):
//! a plank top on every platform over a painted underside, treads up every ramp, a box or a
//! cylinder for every blocker — her walls among them, the gaps between them her doorways —, a
//! ladder down her side from every boarding ladder, and her shell (HullDrawing); each face in
//! the paint of what it is (ShipPaint), and inside her in the lining of the room it looks into
//! (Line). In her own space, in the sim's axes (`axes`). Drawn only: the sim never reads a
//! mesh, and no collider is made of one.
//!
//! Ported against Unity's:
//! - **No excluder.** Unity drew three builders, open, indoor and a copy of indoor for the
//!   sea's excluder; here a builder's `indoor` is its own (`MeshBuilder::indoor`), and the
//!   client draws the indoor builder's items with `LAYER_NO_SEA` (ADR 0004). `Sorting::set`
//!   gives a builder an indoor builder where it has none.
//! - **Indices for identity.** Unity held her blockers and platforms by reference (a set of
//!   blockers furnished, `DrawnApart`'s sets); here by index in her layout. Where Unity
//!   compared two blockers by reference (`Roofed`, `Rim`, `RimCuts`), `std::ptr::eq` does.
//! - **Caches behind mutexes.** What a sorting remembers (her eaves, the rooms' linings, the
//!   last drawn cell) is worked out through `&mut self`; the builder's closures are `Fn + Send
//!   + Sync`, so each sits in a `Mutex`, only ever taken by the one worker drawing with it.
//! - **Seams in order.** Unity found them on workers at once (`Shared`); here one after
//!   another, as one worker finds them: the same seams, in the same order.
//! - **Her stern's and her hull's gear** (`SternGear`, `HullGear`, package C2) are not drawn
//!   yet; `body` leaves a note where they go.
//! - `Props` takes the props' states as the sim gives them (`PropState`), and leaves the
//!   models of a kit (`ModelKit`, `PropModels`: the client's) to a callback.

use crate::axes::{self, BOW, STARBOARD};
use crate::body_run::{self, BodyRun};
use crate::cornices;
use crate::deckhead_beams;
use crate::drawn_apart::DrawnApart;
use crate::eaves::Eaves;
use crate::head_knee;
use crate::house_trim::{self, PortLights};
use crate::hull_drawing;
use crate::hull_shape::HullShape;
use crate::mesh_builder::{CoatFn, DadoFn, DadoRailFn, FitFn, IndoorsFn, MeshBuilder, SeamsFn};
use crate::neighbourhood::Neighbourhood;
use crate::paint::ShipPaint;
use crate::railing_remains;
use crate::room_lining::RoomLining;
use crate::room_space::RoomSpace;
use crate::room_walls;
use crate::sail_rig;
use crate::stair_fittings;
use glam::Vec3;
use sim::prop_state::{PropBody, PropState};
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_ladder::ShipLadder;
use sim::ship_layout::ShipLayout;
use sim::ship_prop::ShipProp;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::CellKind;
use sim::sinking::ship_fitting::FittingKind;
use sim::vec2::Vec2;
use sim::vec3::Vec3 as SimVec3;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

/// How many paints her body is drawn in (ShipPaint).
pub const PAINTS: usize = 24;

/// A deck's planks and the plating under them, together.
pub const DECK_THICKNESS: f32 = 0.1;

/// A blocker with a deck standing on it stops this far short of its top, so the deck shows (Decked).
pub const BLOCKER_SHORT: f32 = 0.06;

/// A blocker's box lower than this is deck gear — a hatch, a coaming, a bench — not a wall.
pub const GEAR_HEIGHT: f32 = 1.2;

/// A prop's box is this share of its radius to a side: a square within its circle.
pub const CRATE_SIDE: f64 = 0.85;
pub const LIFEBUOY: &str = "lifebuoy";

/// How far inside her shell a corner that stood past it is drawn.
pub const SHELL_INSET: f32 = 0.08;

pub const STEP_RISE: f32 = 0.2;
pub const TREAD_THICKNESS: f32 = 0.04;
pub const STRINGER_DEPTH: f32 = 0.25;
pub const RAIL_THICKNESS: f32 = 0.045;
pub const POST_SPACING: f32 = 1.5;

/// The share of a funnel's height, from its top, that is black.
pub const FUNNEL_TOP: f32 = 0.2;

/// A face looks this far up or down at the least to be a floor or a deckhead.
pub const LEVEL: f32 = 0.7;
pub const LADDER_THICKNESS: f32 = 0.05;
pub const RUNG_SPACING: f32 = 0.35;

/// How far a ladder hangs under its deck when her freeboard does not say.
pub const LADDER_DRAFT: f32 = 2.0;

/// A funnel is a cylinder at least this wide; a narrower one is a mast or a post.
pub const FUNNEL_RADIUS: f32 = 0.5;

/// A paint as a builder's number.
fn paint(paint: ShipPaint) -> usize {
    paint.index()
}

/// Whether a layout has the cells her body is sorted over: a structure of two sections or more.
fn has_cells(layout: &ShipLayout) -> bool {
    layout
        .structure
        .as_ref()
        .is_some_and(|structure| structure.sections.len() >= 2)
}

/// Her body — everything but her railings — into a builder and its indoor builder: open, the
/// faces that look at the open air; indoor, those that look into one of her cells, which the
/// sky does not light (and the client keeps the sea off, ADR 0004). A ship with no structure
/// has no cells, and is all open. What is drawn apart — a deck that collapses, a funnel — is
/// left out (StructureView draws it), and her stairs — and their flights' stepped side rails,
/// which the stairs' handrails stand for —, her boats and her ventilators too where their
/// models are drawn for them (StairFittings, BoatFittings, VentFittings), and the boxes
/// furnished given (FurnitureFittings, by index in her layout). Given a run, only that run of
/// her body is drawn (BodyRun, Bodywork), sorted as the sorting given sorts or as one made for
/// it; given took, each step's name is told it as the step is done (LoadClock).
#[allow(clippy::too_many_arguments)]
pub fn body(
    layout: &Arc<ShipLayout>,
    open: &mut MeshBuilder,
    apart: Option<&DrawnApart>,
    stairs: bool,
    boats: bool,
    vents: bool,
    furnished: Option<&HashSet<usize>>,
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
    let sorting = match sorting {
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

    // Her decks, deckheads and walls cut where a house's wall parts a room from the open air (Seams).
    mesh.seams = frame.and_then(|frame| frame.seams.clone());
    tell("rooms' linings");
    for index in run.platforms_from..run.platforms_to.min(layout.platforms.len()) {
        if apart.is_none_or(|apart| !apart.platforms.contains(&index)) {
            platform(mesh, &layout.platforms[index]);
        }
    }

    tell("decks");
    let rooms = layout.rooms.len();
    if let Some(sorting) = sorting {
        if run.beams_from < run.beams_to.min(rooms) {
            let (linings, cells, neighbourhood) = sorting.parts();
            let beams = deckhead_beams::of(
                layout,
                &mut linings.lock().expect("linings"),
                cells,
                apart,
                run.beams_from,
                run.beams_to,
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
                run.cornices_from,
                run.cornices_to,
                Some(neighbourhood),
            );
            cornices::draw(mesh, &runs);
            tell("cornices");
        }
    }

    if stairs && run.stairs {
        for ramp in &layout.ramps {
            stair(mesh, ramp);
        }
    }

    tell("stairs");

    let lights = frame.and_then(|frame| frame.lights.as_ref());
    for index in run.blockers_from..run.blockers_to.min(layout.blockers.len()) {
        let blocker = &layout.blockers[index];
        if apart.is_none_or(|apart| !apart.blockers.contains(&index))
            && !(boats && is_boat(layout, blocker))
            && !(vents && sail_rig::is_vent(blocker))
            && furnished.is_none_or(|furnished| !furnished.contains(&index))
            && (stairs || !stair_fittings::is_side_rail(layout, blocker))
        {
            self::blocker(mesh, layout, blocker);
            house_trim::trim(
                mesh,
                layout,
                blocker,
                paint(ShipPaint::Steel),
                paint(ShipPaint::Tread),
                paint(ShipPaint::House),
                lights,
            );
        }
    }

    tell("walls and blocks");
    if !run.ladders && run.lofts_from >= run.lofts_to && !run.stern {
        return;
    }

    // Her ladders hang outside her shell, and her shell is where it is.
    mesh.seams = None;
    mesh.fit = None;
    mesh.outdoors = true;
    if run.ladders {
        for ladder in &layout.ladders {
            self::ladder(mesh, layout, ladder);
        }
    }

    tell("ladders");
    mesh.outdoors = false;
    if let Some(frame) = frame {
        let shape = &frame.shell;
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
            mesh.outdoors = true;
            // Her stern's gear and her hull's (SternGear.Of(layout, shape)?.Draw(mesh),
            // HullGear.Of(layout, shape)?.Draw(mesh)) are package C2's, drawn here once ported.
            let waterline = layout
                .structure
                .as_ref()
                .map_or(0.0, |structure| structure.waterline_y);
            head_knee::draw(mesh, shape, waterline);
            mesh.outdoors = false;
        }

        tell("hull");
    }
}

/// Her whole body as the client draws it with no kit of models: her stairs, her boats and her
/// vents drawn as boxes, nothing apart and nothing furnished, into one builder whose `indoor`
/// builder holds the faces looking into her (drawn with `LAYER_NO_SEA` and `LAYER_INSIDE`,
/// ADR 0004). Shared out in runs (BodyRun) by the spreader given, as Bodywork does.
pub fn body_builder(layout: &Arc<ShipLayout>, spread: crate::bodywork::Spread) -> MeshBuilder {
    crate::bodywork::Bodywork::of(layout, None, true, false, false, None, None, spread).builder()
}

/// A deck: a plank top over a painted underside, DECK_THICKNESS deep under its height.
pub fn platform(mesh: &mut MeshBuilder, platform: &sim::ship_platform::ShipPlatform) {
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

/// Sets a builder of a part of her drawn apart to sort its faces as Body sorts hers — into
/// those looking into a cell, drawn in its indoor builder — and to bring its corners in onto
/// her shell, over her frame (BodyFrame::of, once for all her parts: it is most of a second of
/// a Titanic's). Nothing for a ship with no cells.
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

/// What every run of one piece's body shares (Body, BodyRun): her drawn shell, her cells, her
/// rooms' space and the seams her walls cut her faces at (Seams), worked out once — none of it
/// changed once made, so read by the runs' workers at once, where each worker keeps its own
/// sorting and linings (Sorting), which remember what they were asked. None for a ship with no
/// cells.
pub struct BodyFrame {
    pub shell: Arc<HullShape>,
    pub cells: Arc<CellMap>,
    pub rooms: Arc<RoomSpace>,
    pub seams: Option<SeamsFn>,

    /// Her port lights and windows, as the trim of her houses' walls keeps clear of them
    /// (HouseTrim.PortLights): worked out once, where every face of those walls split her
    /// portholes afresh (#312).
    pub lights: Option<PortLights>,
}

/// How many runs of her blockers her seams were found in, on workers at once, in Unity; here
/// one after another, in the same runs.
pub const SEAM_RUNS: usize = 64;

impl BodyFrame {
    /// Her drawn shell, her cells and her rooms' space, and no seams: what her fittings'
    /// families share, each sorting indoors or out over it with eaves of its own (Indoors,
    /// ShipFittings). None for a ship with no cells.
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

        // Her walls asked of with eaves of one sorting, the seams gathered in her layout's
        // order, as one sorting finds them (#312).
        let indoors = indoors_over(layout, None, Some(&frame))?;
        let mut all = Vec::new();
        seams_of(layout, &*indoors, 0, layout.blockers.len(), &mut all);
        frame.seams = cutting(all);
        frame.lights = Some(PortLights::new(layout.structure.as_deref()));
        Some(frame)
    }
}

/// How a worker's builders sort her faces indoors or out and coat those inside her, over her
/// frame (Indoors, Line), set on each builder it draws into (Set) as Body sets one: a worker's
/// own, since what it remembers of what it is asked — the walls round a cell under her eaves,
/// each room's lining and deckhead, the cell of the last point it found indoors — it keeps as
/// it goes, so each run a worker draws after its first finds it set up (Bodywork, #312). None
/// for a ship with no cells.
pub struct Sorting {
    /// Her rooms' linings and her cells, as her beams and cornices are worked out over them.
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

    /// What stands near each of her rooms, as her beams and cornices find it: this worker's,
    /// made when first asked for and kept for every run it draws (Neighbourhood, #312).
    pub fn neighbourhood(&mut self) -> &mut Neighbourhood {
        let layout = &self.layout;
        self.neighbourhood
            .get_or_insert_with(|| Neighbourhood::new(Arc::clone(layout)))
    }

    /// Its linings, cells and neighbourhood at once, as her beams and cornices are worked out.
    fn parts(&mut self) -> (Arc<Mutex<RoomLining>>, &CellMap, &mut Neighbourhood) {
        let layout = &self.layout;
        let neighbourhood = self
            .neighbourhood
            .get_or_insert_with(|| Neighbourhood::new(Arc::clone(layout)));
        (Arc::clone(&self.linings), &self.cells, neighbourhood)
    }

    /// Sets a builder to sort its faces into its indoor builder (made for it where it has
    /// none), coated by the rooms they look into, its corners brought in onto her shell.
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

/// A wall is a box at least this high — a house's plating, or a block of hers as the casing
/// aft of her verandah café —; a face of it parts indoors from out where points this far
/// either side of it are sorted apart, asked at most every SEAM_EVERY along it.
pub const SEAM_HIGH: f64 = 1.0;
pub const SEAM_PROBE: f64 = 0.05;
pub const SEAM_EVERY: f64 = 2.0;

/// How far over or under a wall's top or foot a face is cut at the wall's seam: a deck on it,
/// the deckhead over it.
pub const SEAM_REACH: f32 = DECK_THICKNESS + 0.05;

/// A face of a wall of hers that parts what is indoors from the open air: its plane, where it
/// runs, and how high.
#[derive(Clone, Copy, Debug)]
struct Seam {
    /// The axis the plane stands across (0 x, 2 z), and where on it.
    axis: usize,
    at: f32,

    /// Its span along the other level axis, and its foot and top.
    from: f32,
    to: f32,
    low: f32,
    high: f32,
}

/// Where her faces are cut (MeshBuilder.seams): along each face of a wall of hers that parts a
/// cell's inside from the open air — what lies a hair inside the wall is sorted with the room
/// it walls, so it is the wall's outside face —, on the decks it stands on, under the
/// deckheads over it and across the walls it meets. None where nothing is sorted.
pub fn seams(layout: &ShipLayout, indoors: Option<&dyn Fn(Vec3) -> bool>) -> Option<SeamsFn> {
    let indoors = indoors?;
    let mut seams = Vec::new();
    seams_of(layout, indoors, 0, layout.blockers.len(), &mut seams);
    cutting(seams)
}

/// The seams of her blockers from and short of two numbers in her layout (Seams), added to
/// seams in its order.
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

        // Each of its four faces: two across her (constant x), two along her (constant z).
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

/// Faces cut at seams found (Seams), in her layout's order; None for none.
fn cutting(seams: Vec<Seam>) -> Option<SeamsFn> {
    if seams.is_empty() {
        return None;
    }

    // Each axis's seams in order along it, for the few an edge crosses to be found at once.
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
    }))
}

/// How far past the end of a face a seam's run may stop and still cut it: a wall meeting
/// another at its corner.
pub const SEAM_TOUCH: f32 = 0.01;

/// The shares of the way along a level edge from a corner the seams cross it at, added to
/// cuts, where the face the edge and its other edge span lies across a seam's run.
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

    // The first seam past the edge's low end, then on along it.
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

/// The way of a point across her: 1 to starboard or on her centreline, -1 to port.
fn way_of(z: f64) -> i32 {
    if z >= 0.0 {
        1
    } else {
        -1
    }
}

/// Whether a point of her space is inside her drawn shell by an inset: between her ends, over
/// her keel, and no further out than her side — or over her sheer, where she has no side.
pub fn within(shell: &HullShape, point: Vec3, inset: f32) -> bool {
    let keel = shell.keel(point.x as f64);
    if keel.is_nan() || (point.y as f64) < keel + inset as f64 {
        return false;
    }

    let breadth = shell.breadth(point.x as f64, point.y as f64, way_of(point.z as f64));
    breadth.is_nan() || (point.z.abs() as f64) <= breadth - inset as f64
}

/// A corner brought in onto her shell, a plate's thickness inside it, where it stands past
/// it: up onto her keel, and in onto her side. A corner past her ends stays.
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

/// The sorting of a builder's faces into those that look into a cell of hers, inside her
/// shell, and the rest — the rest taking in the strip of a cell's box under its roof's eaves,
/// outside its walls (Eaves), which a wall's outside face looks at. A point inside her drawn
/// shell is in a cell whose box holds it even where the sim's own hull
/// (ShipStructure.HalfBreadth, which CellMap holds a cell to) stands inside the drawn one, as at
/// a tug's bow: else the inside of her plating there was sorted into the open air plate by
/// plate, a fan of sky-lit white and unlit black (#177).
pub fn indoors(layout: &Arc<ShipLayout>) -> Option<IndoorsFn> {
    indoors_over(layout, None, None)
}

/// The same sorting over a frame of hers worked out once (BodyFrame::bare), its eaves its
/// own: one worker's, since its eaves remember what they are asked, where the frame is read by
/// every worker at once — her fittings' families, each dressed on a worker of its own
/// (ShipFittings, #312). None for a ship with no cells.
pub fn indoors_in(layout: &Arc<ShipLayout>, frame: Option<&BodyFrame>) -> Option<IndoorsFn> {
    frame.and_then(|frame| indoors_over(layout, None, Some(frame)))
}

/// The drawn cell (drawn_cell_at) of the last point a body's sorting found indoors, for its
/// coat (Line), which asks of the same point next (MeshBuilder.sorted): one builder's, on one
/// thread.
#[derive(Clone, Copy, Debug, Default)]
struct LastDrawn {
    known: bool,
    point: Vec3,
    cell: i32,
}

impl LastDrawn {
    /// The drawn cell of a point: the one kept, where it is the point kept, else worked out.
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

fn indoors_over(
    layout: &Arc<ShipLayout>,
    last: Option<Arc<Mutex<LastDrawn>>>,
    frame: Option<&BodyFrame>,
) -> Option<IndoorsFn> {
    if !has_cells(layout) {
        return None;
    }

    let structure = Arc::clone(layout.structure.as_ref()?);
    let cells = frame.map_or_else(
        || Arc::new(CellMap::new_standing(Arc::clone(&structure), true)),
        |frame| Arc::clone(&frame.cells),
    );
    let shell = frame.map_or_else(
        || Arc::new(HullShape::of(layout)),
        |frame| Arc::clone(&frame.shell),
    );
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

        // The cell it is in asked once, for the eaves and for the cell it is drawn in.
        let at = axes::to_sim(point);
        let found = cells.cell_at(at);
        if eaves.lock().expect("eaves").under_in(at, found) {
            return false;
        }

        let cell = drawn_cell_found(&layout, &cells, &shell, at, found);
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
pub const DECK_OVER: f64 = 0.1;

/// The cell a point of her drawn inside lies in: the sim's (CellMap), else, under her sheer,
/// inside her drawn side and under a deck, the first of her hull-shaped cells whose box holds
/// it — a point her drawn shell holds that the sim's hull does not; NONE for none.
pub fn drawn_cell_at(layout: &ShipLayout, cells: &CellMap, shell: &HullShape, at: SimVec3) -> i32 {
    drawn_cell_found(layout, cells, shell, at, cells.cell_at(at))
}

/// The cell a point of her drawn inside lies in (drawn_cell_at), the sim's (CellMap.cell_at) given.
fn drawn_cell_found(
    layout: &ShipLayout,
    _cells: &CellMap,
    shell: &HullShape,
    at: SimVec3,
    found: i32,
) -> i32 {
    if found != CellMap::NONE {
        return found;
    }
    let Some(structure) = layout.structure.as_ref() else {
        return CellMap::NONE;
    };

    let breadth = shell.breadth(at.x, at.y, way_of(at.z));
    let keel = shell.keel(at.x);
    // NaN compares false, as C#'s does: a NaN breadth holds no point out, a NaN sheer every one.
    let sheer = shell.sheer(at.x);
    if keel.is_nan() || at.y < keel || sheer.is_nan() || at.y >= sheer || at.z.abs() > breadth {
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

/// What Line sets on a builder: its coat, dado and dado rail, and the rooms' linings and her
/// cells they are worked out over.
pub struct Lined {
    pub linings: Arc<Mutex<RoomLining>>,
    pub cells: Arc<CellMap>,
    pub coat: CoatFn,
    pub dado: DadoFn,
    pub dado_rail: DadoRailFn,
}

/// Whether a paint is one a room's lining takes the place of: a deck's planks, a wall's or a
/// deckhead's white.
fn lined_paint(paint: usize) -> bool {
    paint == ShipPaint::Deck.index()
        || paint == ShipPaint::Ceiling.index()
        || paint == ShipPaint::House.index()
}

/// Sets a builder to paint each face inside her in the lining of the room it looks into
/// (RoomLining) — a deck's planks, a wall's or a deckhead's white become that room's floor,
/// walls and deckhead —, a wall under its room's dado rail in its dado and cut along the rail,
/// with the rail along the cut in the dado's paint; in no room, the lining of the cell it looks
/// into. Her iron and her stairs keep their own. Returns the rooms' linings and her cells, or
/// None for a ship with no cells to line.
pub fn line(layout: &Arc<ShipLayout>, mesh: &mut MeshBuilder) -> Option<Lined> {
    let lined = line_over(layout, None, None)?;
    mesh.coat = Some(Arc::clone(&lined.coat));
    mesh.dado = Some(Arc::clone(&lined.dado));
    mesh.dado_rail = Some(Arc::clone(&lined.dado_rail));
    Some(lined)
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
    let cells = frame.map_or_else(
        || Arc::new(CellMap::new_standing(Arc::clone(&structure), true)),
        |frame| Arc::clone(&frame.cells),
    );
    let shell = frame.map_or_else(
        || Arc::new(HullShape::of(layout)),
        |frame| Arc::clone(&frame.shell),
    );
    let linings = Arc::new(Mutex::new(RoomLining::new(Arc::clone(layout), None)));

    let coat: CoatFn = {
        let (layout, structure, cells, shell, linings) = (
            Arc::clone(layout),
            Arc::clone(&structure),
            Arc::clone(&cells),
            Arc::clone(&shell),
            Arc::clone(&linings),
        );
        Arc::new(move |point: Vec3, normal: Vec3, paint: usize, top: f32| {
            if !lined_paint(paint) {
                return paint;
            }

            let at = axes::to_sim(point);
            let cell = match &last {
                Some(last) => LastDrawn::of(last, &layout, &cells, &shell, point, at),
                None => drawn_cell_at(&layout, &cells, &shell, at),
            };
            if cell == CellMap::NONE || structure.cells[cell as usize].kind == CellKind::OpenWell {
                return paint;
            }

            // The room it looks into found once, for its lining and its dado.
            let kind = structure.cells[cell as usize].kind;
            let mut linings = linings.lock().expect("linings");
            let room = linings.room_at(at);
            let floor = normal.y > LEVEL;
            let overhead = normal.y < -LEVEL;
            let mut under = false;
            if !floor && !overhead {
                let rail = linings.dado_in(room, kind);
                under = !rail.is_nan() && top as f64 <= rail + 0.005;
            }

            linings
                .in_room(room, kind)
                .of(floor, overhead, under)
                .index()
        })
    };
    let dado: DadoFn = {
        let (layout, structure, cells, shell, linings) = (
            Arc::clone(layout),
            Arc::clone(&structure),
            Arc::clone(&cells),
            Arc::clone(&shell),
            Arc::clone(&linings),
        );
        Arc::new(move |point: Vec3| {
            let at = axes::to_sim(point);
            let cell = drawn_cell_at(&layout, &cells, &shell, at);
            if cell == CellMap::NONE || structure.cells[cell as usize].kind == CellKind::OpenWell {
                return f32::NAN;
            }

            linings
                .lock()
                .expect("linings")
                .dado_at(at, structure.cells[cell as usize].kind) as f32
        })
    };
    let dado_rail: DadoRailFn = {
        let (layout, structure, cells, shell, linings) = (
            Arc::clone(layout),
            Arc::clone(&structure),
            Arc::clone(&cells),
            Arc::clone(&shell),
            Arc::clone(&linings),
        );
        Arc::new(move |point: Vec3, paint: usize| {
            if !lined_paint(paint) {
                return None;
            }

            let at = axes::to_sim(point);
            let cell = drawn_cell_at(&layout, &cells, &shell, at);
            if cell == CellMap::NONE || structure.cells[cell as usize].kind == CellKind::OpenWell {
                return None;
            }

            linings
                .lock()
                .expect("linings")
                .at(at, structure.cells[cell as usize].kind)
                .dado
                .map(ShipPaint::index)
        })
    };
    Some(Lined {
        linings,
        cells,
        coat,
        dado,
        dado_rail,
    })
}

/// Her railings but those gone: a top rail and two under it on stanchions along every span, as
/// high as the rules have a railing stand; of a span gone, what it leaves (RailingRemains).
pub fn railings(
    mesh: &mut MeshBuilder,
    layout: &ShipLayout,
    railing_height: f64,
    gone: &HashSet<usize>,
) {
    let paint = paint(ShipPaint::Rail);
    for (index, railing) in layout.railings.iter().enumerate() {
        if gone.contains(&index) {
            railing_remains::draw(
                mesh,
                layout,
                index,
                railing_remains::held(layout, index, gone),
                railing_height,
            );
            continue;
        }

        let deck = layout.platforms[railing.platform as usize].height;
        let from = axes::point_of(railing.from.x, deck, railing.from.y);
        let to = axes::point_of(railing.to.x, deck, railing.to.y);
        let top = Vec3::Y * (railing_height as f32 - (RAIL_THICKNESS * 0.5));
        mesh.rod(paint, from + top, to + top, RAIL_THICKNESS, 8);
        mesh.rod(
            paint,
            from + (top * 0.66),
            to + (top * 0.66),
            RAIL_THICKNESS * 0.5,
            8,
        );
        mesh.rod(
            paint,
            from + (top * 0.33),
            to + (top * 0.33),
            RAIL_THICKNESS * 0.5,
            8,
        );
        let posts = (((to - from).length() / POST_SPACING).ceil() as i32).max(1);
        for post in 0..=posts {
            let at = from.lerp(to, post as f32 / posts as f32);
            mesh.rod(paint, at, at + top, RAIL_THICKNESS * 0.8, 8);
        }
    }
}

/// Her loose props where two snapshots' entries have them, each that is aboard and in
/// nobody's hands: those a kit models (modelled, the client's `PropModels`), handed to model
/// with their index, place and whether they stand inside her — the client drawing an indoor
/// one's model with `LAYER_NO_SEA`, where Unity put its box in the sea's excluder —; any other,
/// or with no kit, a box, unturned. Her lifebuoys are LooseView's. Given on, only those where
/// it is true of: a piece's own crates, once she is in pieces.
#[allow(clippy::too_many_arguments)]
pub fn props(
    mesh: &mut MeshBuilder,
    layout: &ShipLayout,
    then: &[PropState],
    now: &[PropState],
    alpha: f32,
    on: Option<&dyn Fn(SimVec3) -> bool>,
    from: usize,
    to: usize,
    modelled: Option<&dyn Fn(&ShipProp) -> bool>,
    model: Option<&mut dyn FnMut(usize, SimVec3, bool)>,
) {
    let mut model = model;
    let last = to.min(now.len()).min(layout.props.len());
    for index in from..last {
        let prop = &layout.props[index];
        let state = now[index].body;
        if prop.kind == LIFEBUOY
            || state == PropBody::Lost
            || state == PropBody::Hung
            || state == PropBody::Held
        {
            continue;
        }

        let pos = then[index].pos.lerp(now[index].pos, alpha as f64);
        if on.is_some_and(|on| !on(pos)) {
            continue;
        }
        let half = prop.radius * CRATE_SIDE;
        if let (Some(model), Some(modelled)) = (model.as_mut(), modelled) {
            if modelled(prop) {
                let inside = mesh.indoors.as_ref().is_some_and(|indoors| {
                    indoors(axes::point_of(pos.x, pos.y + (prop.height * 0.5), pos.z))
                });
                model(index, pos, inside);
                continue;
            }
        }

        mesh.cuboid(
            paint(ShipPaint::Tread),
            axes::point_of(pos.x - half, pos.y, pos.z - half),
            axes::point_of(pos.x + half, pos.y + prop.height, pos.z + half),
        );
    }
}

/// Whether her props are drawn anywhere else than they were last (Props): each one's state and
/// its place between two snapshots, kept in seen for the next asking. The same places draw the
/// same boxes, so a mesh of them that has not moved need not be made again — most of a large
/// ship's props stand still most of a match.
pub fn props_moved(
    then: &[PropState],
    now: &[PropState],
    alpha: f32,
    seen: &mut Vec<(PropBody, SimVec3)>,
    from: usize,
    to: usize,
) -> bool {
    let to = to.min(now.len());
    let count = to.saturating_sub(from);
    let afresh = seen.len() != count;
    let mut moved = afresh;
    if afresh {
        seen.clear();
    }

    for index in from..to {
        let state = now[index].body;
        let at = then[index].pos.lerp(now[index].pos, alpha as f64);
        if afresh {
            seen.push((state, at));
        } else if seen[index - from].0 != state || seen[index - from].1 != at {
            seen[index - from] = (state, at);
            moved = true;
        }
    }

    moved
}

/// A stair up a ramp: treads at the heights the ramp has under their middles, between two stringers.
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
        mesh.sheet(steel, steel, foot, head, head + drop, foot + drop, facing);
    }
}

/// Whether a deck of hers stands on a blocker: one at its top over some of its footprint, whose
/// planks would fight its top for the same plane. Only then is it drawn BLOCKER_SHORT short; a
/// roof of hers that is a blocker, with no deck on it, keeps its whole thickness, and its top,
/// over her cell's box, is out of doors (#176, #182).
pub fn decked(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    let area = blocker.area;
    layout.platforms.iter().any(|platform| {
        (platform.height - blocker.top).abs() < 0.01 && platform.area.intersects(area, false)
    })
}

/// Whether a blocker lies wholly within a larger roof's rim (Rim) that rises to its own top: a
/// doorway's head under a deckhouse's roof slab. Each a rim (RimBox), both their tops stood
/// RIM_PROUD proud in one plane, and the head's white fought the roof's planks in a torn patch
/// over the door (#282). Drawn BLOCKER_SHORT short, as under a deck (Decked), its top is the
/// roof's to show.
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

/// How far a roof's rim stands proud of the walls under it, in metres: past their faces and
/// over their tops, so the two never share a plane.
pub const RIM_PROUD: f32 = 0.005;

/// Whether a wall of hers rises to a rim's foot from under it: a box under its bottom, through
/// it, across its footprint.
fn bears(rim: &ShipBlocker, wall: &ShipBlocker) -> bool {
    !std::ptr::eq(wall, rim)
        && wall.shape == BlockerShape::Box
        && wall.bottom < rim.bottom - 0.01
        && wall.top > rim.bottom + 0.01
        && wall.area.intersects(rim.area, false)
}

/// Whether a blocker is the rim of a roof borne on walls (#188): a box no thicker than a slab
/// (RoomWalls.WALL_MAX), standing on no deck of hers but on walls that rise to it, their faces
/// flush with its sides. Drawn RIM_PROUD wider and higher (RimBox), so its sides stand clear of
/// the walls' faces under it — sharing the plane, the two fought for it, and the rim's dark
/// steel showed through the white walls in teeth along a deckhouse's roof edge.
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

/// A roof's rim (Rim), RIM_PROUD proud of its walls every way: out past their faces, and up
/// over their tops, which rise to its own — sharing its top's plane, their white fought its
/// steel in ragged patches over a deckhouse's roof (#219). Its underside is cut where the
/// outermost wall under it stands, so the lip it overhangs its walls by is sorted as the open
/// air it looks down into, not with the rest of it into the house's cell: one face, it was on
/// the indoor layer, a black stripe under the rim (#219). Painted as the Godot game paints a
/// slab over a room (ShipArt._blocker): its sides and underside the house's white of the walls
/// it stands on, a roof's top planked as a deck, a doorway's head white all over — not the dark
/// steel of gear on a deck, a black band round a deckhouse's top at dusk.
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

/// Where a rim's underside is cut along one of her axes (x, or z): at its own ends and at the
/// outermost face of the walls under it toward each, where that stands in from it.
fn rim_cuts(layout: &ShipLayout, rim: &ShipBlocker, from: f64, to: f64, along_x: bool) -> Vec<f32> {
    let mut first = to;
    let mut last = from;
    for wall in layout.blockers.iter().filter(|wall| bears(rim, wall)) {
        first = first.min(if along_x {
            wall.area.position.x
        } else {
            wall.area.position.y
        });
        last = last.max(if along_x {
            wall.area.end().x
        } else {
            wall.area.end().y
        });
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

/// Whether a box of hers is gear on a deck, painted her dark steel: lower than GEAR_HEIGHT and
/// standing on a deck of hers. One that hangs — the wall over a doorway, from its head to the
/// deckhead — is a wall, the house's white and lined as its room is: drawn as gear, it was a
/// dark unlined panel over every door, inside her and out (#223). Nor is one a deck rests on
/// (deck_on): a raised roof's casing, the side of a house, which stood along the Titanic's boat
/// deck as a near-black band a metre high.
pub fn gear(layout: &ShipLayout, blocker: &ShipBlocker, bottom: f32, top: f32) -> bool {
    if top - bottom >= GEAR_HEIGHT || bottom <= -0.01 {
        return false;
    }

    for platform in &layout.platforms {
        if (platform.height - bottom as f64).abs() < DECK_OVER
            && platform.area.intersects(blocker.area, false)
        {
            return !deck_on(layout, blocker);
        }
    }

    false
}

/// How far inside a deck's edge a box must reach to bear it (Unity's `DeckFurniture.Sliver`).
pub const DECK_SLIVER: f64 = 0.01;

/// Whether a deck of hers rests on a box: one at its top, or a deck's thickness over it, over
/// more of it than a sliver of the deck's edge (Unity's `DeckFurniture.DeckOn`, package C2's,
/// ported here for her body's paint).
pub fn deck_on(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    layout.platforms.iter().any(|platform| {
        let rests = (platform.height - blocker.top).abs() < 1e-4
            || (platform.height - layout.deck_thickness - blocker.top).abs() < 1e-4;
        rests
            && platform
                .area
                .grow(-DECK_SLIVER)
                .intersects(blocker.area, false)
    })
}

/// How near a boat's foot and outer side stand to a deck's (Unity's `BoatFittings.Sliver`).
pub const BOAT_SLIVER: f64 = 1e-6;

/// Whether a blocker is a boat stowed at a station: a box at one of her Lifeboat fittings on its
/// side, whose outer side is the edge of a deck it stands on, under the open sky (Unity's
/// `BoatFittings.IsBoat`, package C2's, ported here for what her body leaves out).
pub fn is_boat(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    let Some(structure) = &layout.structure else {
        return false;
    };
    if blocker.shape != BlockerShape::Box {
        return false;
    }

    let area = blocker.area;
    let middle = area.get_center();
    let side = sign(middle.y);
    let station = structure.fittings.iter().any(|fitting| {
        fitting.kind == FittingKind::Lifeboat
            && fitting.side == side
            && area.position.x <= fitting.x
            && fitting.x <= area.end().x
    });
    if !station {
        return false;
    }

    let edge = if side > 0 {
        area.end().y
    } else {
        area.position.y
    };
    for platform in &layout.platforms {
        if (platform.height - blocker.bottom).abs() > BOAT_SLIVER
            || !platform.contains(middle.x, middle.y)
        {
            continue;
        }

        let deck_edge = if side > 0 {
            platform.area.end().y
        } else {
            platform.area.position.y
        };
        if (deck_edge - edge).abs() <= BOAT_SLIVER {
            return open_sky(layout, middle, blocker.bottom);
        }
    }

    false
}

/// C#'s Math.Sign: -1, 0 or 1.
fn sign(value: f64) -> i32 {
    if value > 0.0 {
        1
    } else if value < 0.0 {
        -1
    } else {
        0
    }
}

/// Whether the sky is over a point of a deck: no deck of hers over it (BoatFittings.Open).
fn open_sky(layout: &ShipLayout, point: Vec2, deck: f64) -> bool {
    !layout
        .platforms
        .iter()
        .any(|platform| platform.height > deck + BOAT_SLIVER && platform.contains(point.x, point.y))
}

/// A blocker of hers as a box or a cylinder (a funnel in her colours), in the builder given.
pub fn blocker(mesh: &mut MeshBuilder, layout: &ShipLayout, blocker: &ShipBlocker) {
    let short = if decked(layout, blocker) || roofed(layout, blocker) {
        BLOCKER_SHORT
    } else {
        0.0
    };
    let top = blocker.top as f32 - short;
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
        mesh.cuboid(paint, low.min(high), low.max(high));
        return;
    }

    let foot = axes::point_of(blocker.centre.x, bottom as f64, blocker.centre.y);
    if !sail_rig::is_funnel(layout, blocker) {
        mesh.cylinder(
            paint(ShipPaint::Steel),
            foot,
            blocker.radius as f32,
            top - bottom,
            16,
            false,
        );
        return;
    }

    // A funnel: buff, and black from its top down a fifth of it.
    let buff = (top - bottom) * (1.0 - FUNNEL_TOP);
    mesh.cylinder(
        paint(ShipPaint::Funnel),
        foot,
        blocker.radius as f32,
        buff,
        48,
        true,
    );
    mesh.cylinder(
        paint(ShipPaint::FunnelTop),
        foot + (Vec3::Y * buff),
        blocker.radius as f32,
        top - bottom - buff,
        48,
        false,
    );
}

/// Two stiles and their rungs just outboard of where a ladder hangs at each height
/// (ShipLayout.ladder_at): down her side, on her shell, from its deck to under her waterline.
fn ladder(mesh: &mut MeshBuilder, layout: &ShipLayout, ladder: &ShipLadder) {
    let top = layout.platforms[ladder.platform as usize].height;
    let bottom = top - layout.freeboard - LADDER_DRAFT as f64;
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
