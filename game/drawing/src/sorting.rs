//! Which of her faces look indoors, and what each is lined with there (ADR 0004).

use crate::axes;
use crate::eaves::Eaves;
use crate::her_measures::{DECK_OVER, DECK_THICKNESS, LEVEL, SHELL_INSET};
use crate::house_windows::PortLights;
use crate::hull_shape::HullShape;
use crate::mesh_builder::{
    Bare, CoatFn, DadoFn, DadoRailFn, FitFn, IndoorsFn, MeshBuilder, SeamsFn,
};
use crate::neighbourhood::Neighbourhood;
use crate::paint::ShipPaint;
use crate::room_lining::RoomLining;
use crate::room_seams::{self, Seam};
use crate::room_space::RoomSpace;
use crate::set_out::SetOut;
use glam::Vec3;
use sim::rect2::Rect2;
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::CellKind;
use sim::sinking::ship_structure::ShipStructure;
use sim::vec2::Vec2;
use sim::vec3::Vec3 as SimVec3;
use std::sync::{Arc, Mutex};

pub(crate) fn has_cells(layout: &ShipLayout) -> bool {
    layout
        .structure
        .as_ref()
        .is_some_and(|structure| structure.sections.len() >= 2)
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

    pub(crate) fn parts(&mut self) -> (Arc<Mutex<RoomLining>>, &CellMap, &mut Neighbourhood) {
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
pub(crate) struct Level {
    /// In the deck's thickness, which hides the cut.
    at: f32,
    low: Vec2,
    high: Vec2,
}

/// Nearer a wall's foot or top than this, metres, a deck is the one it stands on or carries.
const LEVEL_OFF: f64 = 0.15;

pub(crate) fn levels_of(layout: &ShipLayout) -> Vec<Level> {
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
pub(crate) fn cuts(
    by_axis: &[Vec<Seam>; 3],
    corner: Vec3,
    edge: Vec3,
    side: Vec3,
    cuts: &mut Vec<f32>,
) {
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
pub(crate) fn way_of(z: f64) -> i32 {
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
pub(crate) struct Indoors {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::axes;
    use sim::ship_blocker::ShipBlocker;
    use sim::ship_platform::ShipPlatform;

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
