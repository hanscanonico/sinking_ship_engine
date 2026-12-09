//! The water inside her, from the sim and nothing else (Unity's `InnerWater`; D7): each cell's
//! at the world height the pose has for it (`ShipPose::levels`), a flat sheet level with the
//! world however she lies, cut to the cell's box — where the level stands between its floor
//! and its ceiling — and to her shell, in one of the paints: shallow where the cell holds less
//! than `SHALLOW` of it at its deepest, and deep — and under a pocket of air, a third that glows
//! faintly with the sea's light (`POCKET_PAINT`). One sheet a cell, seen from above only, and
//! while a cell's first water is still running across its floor only as far as its fronts have
//! run (`front_mask`), never closer than `CLEAR` over its floor and with a lip of white water
//! `LIP` wide at each front. A cell full to its ceiling shows nothing of its own. Each cell's
//! water sloshes as she turns (`CellSlosh`). Where her water flows (`WaterFlow`, ADR 0055) a
//! cell's sheet is cut `FLOW_STEP` small and each corner carries the flow there in its
//! tangent — its way across her, `w` its speed in m/s — for the water's shader to carry its
//! ripples and whitewater along; still water's corners carry a speed of 0.
//!
//! Unity took her transform in the world; here the ship as drawn is given as the world's up in
//! her ship space (unit) and her origin's world height — the bow's and starboard's rise are
//! that up's x and z.
//!
//! **Client glue.** Each frame call `InnerWater::show` with the levels interpolated between the
//! two ticks' poses (as world heights), the ship as drawn, both poses and the share between
//! them, the match's seconds and the eye in her ship space; upload `mesh()` (`to_mesh`, one
//! dynamic mesh under her node) with `PAINTS` materials in order: shallow, deep, a front's lip,
//! under a pocket (the HDRP water's look becomes the client's water shader). Draw it on her
//! indoor layers with `LAYER_NO_SEA` (ADR 0004). For it to flow, give it a `WaterFlow`
//! (`with_flow`) and set that under each frame's pose before `show` (`flow_mut`).

use crate::axes::point_of;
use crate::cell_slosh::CellSlosh;
use crate::front_mask;
use crate::hull_shape::HullShape;
use crate::mesh_builder::MeshBuilder;
use crate::water_flow::{FlowGrid, WaterFlow};
use glam::Vec4 as Tangent;
use sim::aabb::Aabb;
use sim::ship_pose::ShipPose;
use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_structure::ShipStructure;
use sim::vec3::Vec3;
use sim::vec4::Vec4;
use std::sync::Arc;

/// How long a strip of a cell's sheet is, along her.
pub const STEP: f64 = 0.5;
/// How long a strip of a spreading cell's sheet is, along her.
pub const FINE: f64 = 0.125;
/// How far inside her shell a sheet stops.
pub(crate) const INSET: f64 = 0.03;
/// A cell with no more water than this over the lowest of its floor is in the shallow paint.
pub(crate) const SHALLOW: f64 = 0.4;
/// How wide the lip of white water at a spreading front is, and how far over its water it lies.
pub const LIP: f64 = 0.3;
pub(crate) const LIP_LIFT: f64 = 0.004;
/// The least a spreading cell's water stands over the corner of its floor that lies lowest.
pub const CLEAR: f64 = 0.008;
/// The paints of the sheets, in order: shallow, deep, a front's lip, under a pocket.
pub const PAINTS: usize = 4;
pub const LIP_PAINT: usize = 2;
pub(crate) const POCKET_PAINT: usize = 3;
/// How near the eye a cell's water is drawn again every frame; one further off is drawn again
/// one frame in `EVERY`, in turn with the rest, and kept as it was drawn between.
pub const NEAR: f64 = 30.0;
pub const EVERY: usize = 6;
/// The longest edge of a piece of a flowing cell's sheet, in metres: its flow is read at each
/// corner and drawn straight between.
pub(crate) const FLOW_STEP: f64 = 0.5;
/// A flow slower than this, in m/s, is drawn as none.
pub(crate) const FLOW_LEAST: f64 = 1e-3;
/// A cell's flow grid is made afresh one build in `FLOW_EVERY`, in turn with the rest, and kept
/// between: its flow changes as slowly as her water's levels do.
pub(crate) const FLOW_EVERY: usize = 8;

pub struct InnerWater {
    structure: Arc<ShipStructure>,
    cells: CellMap,
    all: MeshBuilder,
    each: Vec<MeshBuilder>,
    built: Vec<bool>,
    shown: usize,
    slosh: CellSlosh,
    rects: Vec<Vec4>,
    reaches: Vec<f64>,
    fronts: Vec<f64>,
    middle: Vec<f64>,
    whole: Vec<f64>,
    behind: Vec<f64>,
    before: Vec<f64>,
    after: Vec<f64>,
    /// Her shell as it is drawn, which her water is held inside of too.
    shell: Option<Arc<HullShape>>,
    /// How her water flows, if it is told; per cell, its flow grid as last made (none: still)
    /// and whether one has been; and whether the cell being drawn flows.
    flow: Option<WaterFlow>,
    grids: Vec<Option<FlowGrid>>,
    gridded: Vec<bool>,
    flowing: bool,
}

impl InnerWater {
    pub fn new(structure: Arc<ShipStructure>, shell: Option<Arc<HullShape>>) -> InnerWater {
        let cells = CellMap::new(Arc::clone(&structure));
        let slosh = CellSlosh::new(&cells);
        let count = cells.count().max(0) as usize;
        InnerWater {
            structure,
            all: MeshBuilder::new(PAINTS),
            each: (0..count).map(|_| MeshBuilder::new(PAINTS)).collect(),
            built: vec![false; count],
            shown: 0,
            slosh,
            cells,
            rects: Vec::new(),
            reaches: Vec::new(),
            fronts: Vec::new(),
            middle: Vec::new(),
            whole: Vec::new(),
            behind: Vec::new(),
            before: Vec::new(),
            after: Vec::new(),
            shell,
            flow: None,
            grids: vec![None; count],
            gridded: vec![false; count],
            flowing: false,
        }
    }

    /// Its water flowing as `flow` has it (ADR 0055).
    pub fn with_flow(mut self, flow: WaterFlow) -> InnerWater {
        self.flow = Some(flow);
        self
    }

    /// How its water flows, to be set under each frame's pose before `show`.
    pub fn flow_mut(&mut self) -> Option<&mut WaterFlow> {
        self.flow.as_mut()
    }

    /// Her water as last shown.
    pub fn mesh(&self) -> &MeshBuilder {
        &self.all
    }

    /// Draws every cell's water at its level — the world heights a pose has, one per cell — on
    /// the ship as drawn (`up`, the world's up in her ship space; `rise`, her origin's world
    /// height); a cell the pose has spreading only as far as its fronts have run, `alpha` of the
    /// way on from the pose before it. No pose: every cell whole. At a moment of the match, in
    /// seconds, each cell's water sloshes as she turns; at none (NaN) it lies level. With an
    /// eye (her ship space), a cell further than `NEAR` is drawn again one frame in `EVERY`.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        levels: &[f64],
        up: Vec3,
        rise: f64,
        now: Option<&ShipPose>,
        then: Option<&ShipPose>,
        alpha: f64,
        seconds: f64,
        eye: Option<Vec3>,
    ) -> &MeshBuilder {
        self.shown += 1;
        self.all.clear();
        self.slosh.begin(up, up.x, up.z, seconds);
        if up.y > 0.05 {
            let count = self.each.len().min(levels.len());
            for cell in 0..count {
                let mut level = levels[cell] - rise;
                let mut sheet = up;

                // Its slosh is stepped every frame, drawn or not.
                let slope = self.slosh.slope(cell, level);
                if let Some(seen) = eye {
                    if self.built[cell]
                        && !(cell + self.shown).is_multiple_of(EVERY)
                        && self.far(cell, seen)
                    {
                        self.all.append(&self.each[cell]);
                        continue;
                    }
                }

                self.built[cell] = true;
                let mut builder = std::mem::replace(&mut self.each[cell], MeshBuilder::new(0));
                builder.clear();
                if slope != Vec3::ZERO {
                    // Tilted about the water's middle: (up - slope)·p = level - slope·middle.
                    let aabb = self.cells.box_of(cell as i32);
                    let middle = aabb.position + aabb.size * 0.5;
                    sheet = up - slope;
                    level -= slope.dot(middle);
                }

                let aabb = self.cells.box_of(cell as i32);
                if let Some(flow) = self.flow.as_mut() {
                    if !self.gridded[cell] || (cell + self.shown).is_multiple_of(FLOW_EVERY) {
                        let floor = lowest(aabb, aabb.position.y + CellMap::DRY, up);
                        let depth = (level - floor).max(0.0) / up.y.max(0.05);
                        self.grids[cell] = flow.grid(cell as i32, aabb, depth);
                        self.gridded[cell] = true;
                    }
                }
                self.flowing = self.grids[cell].is_some();
                let pocket =
                    now.is_some_and(|now| cell < now.pockets.len() && now.pockets[cell] > 0.0);
                let masked = now.is_some_and(|now| {
                    front_mask::of(
                        now,
                        then.unwrap_or(now),
                        alpha,
                        cell as i32,
                        &mut self.rects,
                        &mut self.reaches,
                    )
                });
                if masked {
                    self.masked(&mut builder, cell, level, sheet, pocket);
                } else {
                    self.sheet(&mut builder, cell, level, sheet, pocket);
                }

                self.carry(&mut builder, cell);
                self.all.append(&builder);
                self.each[cell] = builder;
            }
        }

        &self.all
    }

    /// Writes into each corner of a cell's sheet the flow there (ADR 0055): its way across her
    /// in the tangent, its speed in `w`; none where the cell's water is still.
    fn carry(&mut self, builder: &mut MeshBuilder, cell: usize) {
        let still = |tangent: Tangent| {
            if tangent.truncate().length_squared() > 1e-12 {
                tangent.truncate().extend(0.0)
            } else {
                Tangent::new(1.0, 0.0, 0.0, 0.0)
            }
        };
        let Some(grid) = self.grids[cell].as_ref().filter(|_| self.flowing) else {
            builder.retangent(0, |_, tangent| still(tangent));
            return;
        };

        builder.retangent(0, |point, tangent| {
            let moving = grid.at(point.x as f64, point.z as f64);
            let speed = moving.length();
            if speed < FLOW_LEAST {
                still(tangent)
            } else {
                Tangent::new(
                    (moving.x / speed) as f32,
                    0.0,
                    (moving.y / speed) as f32,
                    speed as f32,
                )
            }
        });
    }

    /// How many pieces a flowing cell's face this wide is cut into across: one where it is still.
    fn pieces(&self, wide: f64) -> usize {
        if self.flowing {
            ((wide / FLOW_STEP).ceil() as usize).max(1)
        } else {
            1
        }
    }

    /// Whether a cell's box lies further than `NEAR` from a point of her ship space.
    fn far(&self, cell: usize, eye: Vec3) -> bool {
        let aabb = self.cells.box_of(cell as i32);
        let end = aabb.end();
        let x = 0.0f64.max((aabb.position.x - eye.x).max(eye.x - end.x));
        let y = 0.0f64.max((aabb.position.y - eye.y).max(eye.y - end.y));
        let z = 0.0f64.max((aabb.position.z - eye.z).max(eye.z - end.z));
        x * x + y * y + z * z > NEAR * NEAR
    }

    /// One cell's sheet: strips along her, each from where the water meets one side of the cell
    /// to the other.
    fn sheet(&self, builder: &mut MeshBuilder, cell: usize, level: f64, up: Vec3, pocket: bool) {
        let aabb = self.cells.box_of(cell as i32);
        if level <= lowest(aabb, aabb.position.y + CellMap::DRY, up)
            || level >= highest(aabb, aabb.end().y, up)
        {
            return;
        }

        let strips = 1.max((aabb.size.x / STEP).ceil() as i32);
        let mut joined = false;
        let paint = if pocket {
            POCKET_PAINT
        } else {
            paint_of(aabb, level, up)
        };
        let facing = point_of(up.x, up.y, up.z);
        let (mut before_port, mut before_starboard) = (glam::Vec3::ZERO, glam::Vec3::ZERO);
        for strip in 0..=strips {
            let bow = aabb.position.x + aabb.size.x * strip as f64 / strips as f64;
            let Some((port, starboard, rest, slope)) = self.across(aabb, level, up, bow) else {
                joined = false;
                continue;
            };

            let now_port = point_of(bow, rest + slope * port, port);
            let now_starboard = point_of(bow, rest + slope * starboard, starboard);
            if joined {
                let wide = (before_starboard - before_port)
                    .length()
                    .max((now_starboard - now_port).length());
                cut(
                    builder,
                    paint,
                    [before_port, before_starboard, now_starboard, now_port],
                    facing,
                    self.pieces(wide as f64),
                );
            }

            joined = true;
            before_port = now_port;
            before_starboard = now_starboard;
        }
    }

    /// A spreading cell's sheet, only where its fronts have run, never closer than `CLEAR` over
    /// the lowest of its floor, and over its edge a front's lip.
    fn masked(
        &mut self,
        builder: &mut MeshBuilder,
        cell: usize,
        level: f64,
        up: Vec3,
        pocket: bool,
    ) {
        let aabb = self.cells.box_of(cell as i32);
        let level = level.max(lowest(aabb, aabb.position.y + CellMap::DRY, up) + CLEAR);
        let paint = if pocket {
            POCKET_PAINT
        } else {
            paint_of(aabb, level, up)
        };
        self.layer(builder, aabb, level, up, paint, 0.0);
        self.layer(builder, aabb, level, up, LIP_PAINT, LIP);
    }

    /// One layer of a spreading cell's sheet, the water (lip 0) or its fronts' lip (lip its
    /// width, drawn `LIP_LIFT` over the water): narrow strips along her, each spanning across her
    /// what the layer has at either end, joined to the station before where both have as many
    /// spans, and squared off at the strip's middle where they part or join.
    fn layer(
        &mut self,
        builder: &mut MeshBuilder,
        aabb: Aabb,
        level: f64,
        up: Vec3,
        paint: usize,
        lip: f64,
    ) {
        let strips = 1.max((aabb.size.x / FINE).ceil() as i32);
        let lift = if lip > 0.0 { LIP_LIFT } else { 0.0 };
        let mut before_spans = std::mem::take(&mut self.before);
        let mut after_spans = std::mem::take(&mut self.after);
        let mut middle_spans = std::mem::take(&mut self.middle);
        let mut before = self.cut(aabb, level, up, aabb.position.x, lip, &mut before_spans);
        for strip in 1..=strips {
            let from = aabb.position.x + aabb.size.x * (strip - 1) as f64 / strips as f64;
            let to = aabb.position.x + aabb.size.x * strip as f64 / strips as f64;
            let after = self.cut(aabb, level, up, to, lip, &mut after_spans);
            if before == after {
                for span in 0..after {
                    let wide = (before_spans[2 * span + 1] - before_spans[2 * span])
                        .max(after_spans[2 * span + 1] - after_spans[2 * span]);
                    strip_quad(
                        builder,
                        paint,
                        level + lift,
                        up,
                        [from, before_spans[2 * span], before_spans[2 * span + 1]],
                        [to, after_spans[2 * span], after_spans[2 * span + 1]],
                        self.pieces(wide),
                    );
                }
            } else {
                let middle = self.cut(aabb, level, up, (from + to) * 0.5, lip, &mut middle_spans);
                for span in 0..middle {
                    let (low, high) = (middle_spans[2 * span], middle_spans[2 * span + 1]);
                    strip_quad(
                        builder,
                        paint,
                        level + lift,
                        up,
                        [from, low, high],
                        [to, low, high],
                        self.pieces(high - low),
                    );
                }
            }

            before = after;
            std::mem::swap(&mut before_spans, &mut after_spans);
        }

        self.before = before_spans;
        self.after = after_spans;
        self.middle = middle_spans;
    }

    /// The spans across her at a station that are wet and inside one of the cell's fronts (with
    /// a lip, only the last of that width before a front's edge), as pairs (port, starboard)
    /// into spans: how many.
    fn cut(
        &mut self,
        aabb: Aabb,
        level: f64,
        up: Vec3,
        bow: f64,
        lip: f64,
        spans: &mut Vec<f64>,
    ) -> usize {
        spans.clear();
        let Some((port, starboard, _, _)) = self.across(aabb, level, up, bow) else {
            return 0;
        };

        if lip <= 0.0 {
            return self.within(bow, port, starboard, 0.0, spans);
        }

        let mut whole = std::mem::take(&mut self.whole);
        let mut behind = std::mem::take(&mut self.behind);
        self.within(bow, port, starboard, 0.0, &mut whole);
        self.within(bow, port, starboard, lip, &mut behind);
        let count = front_mask::less(&whole, &behind, spans);
        self.whole = whole;
        self.behind = behind;
        count
    }

    /// The fronts' spans at a station, each held back by so much, cut to the wet span between
    /// port and starboard.
    fn within(
        &mut self,
        bow: f64,
        port: f64,
        starboard: f64,
        back: f64,
        spans: &mut Vec<f64>,
    ) -> usize {
        spans.clear();
        front_mask::spans(&self.rects, &self.reaches, bow, &mut self.fronts, back);
        for pair in self.fronts.chunks(2) {
            let low = pair[0].max(port);
            let high = pair[1].min(starboard);
            if high - low > INSET {
                spans.push(low);
                spans.push(high);
            }
        }

        spans.len() / 2
    }

    /// Where across her a cell's water spans at a station along her: from where it meets one
    /// side of the cell — its floor, its ceiling, her shell — to the other, her local height of
    /// the water over (bow, z) being rest + slope·z: (port, starboard, rest, slope), none where
    /// it spans nothing.
    fn across(&self, aabb: Aabb, level: f64, up: Vec3, bow: f64) -> Option<(f64, f64, f64, f64)> {
        let floor = aabb.position.y + CellMap::DRY;
        let ceiling = aabb.end().y;
        let rest = (level - up.x * bow) / up.y;
        let slope = -up.z / up.y;
        let mut port = aabb.position.z;
        let mut starboard = aabb.end().z;
        if slope.abs() < 1e-6 {
            if !(rest > floor && rest < ceiling) {
                return None;
            }
        } else {
            let at_floor = (floor - rest) / slope;
            let at_ceiling = (ceiling - rest) / slope;
            port = port.max(at_floor.min(at_ceiling));
            starboard = starboard.min(at_floor.max(at_ceiling));
        }

        let height = rest + slope * (port + starboard) * 0.5;
        let shell_port = self.structure.half_breadth(bow, height, -1);
        let shell_starboard = self.structure.half_breadth(bow, height, 1);
        if shell_port > 0.0 {
            port = port.max(INSET - shell_port);
        }

        if shell_starboard > 0.0 {
            starboard = starboard.min(shell_starboard - INSET);
        }

        // Inside her shell as drawn too, which brings her ends in onto a ship's lines.
        if let Some(shell) = &self.shell {
            let keel = shell.keel(bow);
            if !keel.is_nan() && height < keel {
                return None;
            }

            let drawn_port = shell.breadth(bow, height, -1);
            let drawn_starboard = shell.breadth(bow, height, 1);
            if !drawn_port.is_nan() {
                port = port.max(INSET - drawn_port);
            }

            if !drawn_starboard.is_nan() {
                starboard = starboard.min(drawn_starboard - INSET);
            }
        }

        (starboard - port > INSET).then_some((port, starboard, rest, slope))
    }
}

/// A quad of a cell's water on its level, from one station's span across her (bow, port,
/// starboard) to another's, cut into so many pieces across.
fn strip_quad(
    builder: &mut MeshBuilder,
    paint: usize,
    level: f64,
    up: Vec3,
    from: [f64; 3],
    to: [f64; 3],
    pieces: usize,
) {
    cut(
        builder,
        paint,
        [
            on_level(level, up, from[0], from[1]),
            on_level(level, up, from[0], from[2]),
            on_level(level, up, to[0], to[2]),
            on_level(level, up, to[0], to[1]),
        ],
        point_of(up.x, up.y, up.z),
        pieces,
    );
}

/// A flat quad (its corners in order round it, the first two one station's span across her
/// and the last two the next's, ending where it began) cut into so many pieces across her, each
/// a quad of its own.
fn cut(
    builder: &mut MeshBuilder,
    paint: usize,
    [a, b, c, d]: [glam::Vec3; 4],
    facing: glam::Vec3,
    pieces: usize,
) {
    if pieces <= 1 {
        builder.quad(paint, a, b, c, d, facing);
        return;
    }

    let share = |piece: usize| piece as f32 / pieces as f32;
    for piece in 0..pieces {
        let (low, high) = (share(piece), share(piece + 1));
        builder.quad(
            paint,
            a.lerp(b, low),
            a.lerp(b, high),
            d.lerp(c, high),
            d.lerp(c, low),
            facing,
        );
    }
}

/// The point of the water's level over ship (bow, starboard).
fn on_level(level: f64, up: Vec3, bow: f64, starboard: f64) -> glam::Vec3 {
    let rest = (level - up.x * bow) / up.y;
    let slope = -up.z / up.y;
    point_of(bow, rest + slope * starboard, starboard)
}

/// Which paint a cell's water is in: shallow while it stands less than `SHALLOW` over the corner
/// of its floor that lies lowest, deep past it.
fn paint_of(aabb: Aabb, level: f64, up: Vec3) -> usize {
    if level - lowest(aabb, aabb.position.y + CellMap::DRY, up) < SHALLOW {
        0
    } else {
        1
    }
}

/// How high over her origin, along the world's up, the corner of a cell's floor that lies lowest
/// stands.
pub fn lowest(aabb: Aabb, floor: f64, up: Vec3) -> f64 {
    corners(aabb, floor, up)
        .into_iter()
        .fold(f64::INFINITY, f64::min)
}

/// How high over her origin the corner of a cell's ceiling that lies highest stands.
pub fn highest(aabb: Aabb, ceiling: f64, up: Vec3) -> f64 {
    corners(aabb, ceiling, up)
        .into_iter()
        .fold(f64::NEG_INFINITY, f64::max)
}

fn corners(aabb: Aabb, height: f64, up: Vec3) -> [f64; 4] {
    let end = aabb.end();
    [
        up.dot(Vec3::new(aabb.position.x, height, aabb.position.z)),
        up.dot(Vec3::new(end.x, height, aabb.position.z)),
        up.dot(Vec3::new(aabb.position.x, height, end.z)),
        up.dot(Vec3::new(end.x, height, end.z)),
    ]
}
