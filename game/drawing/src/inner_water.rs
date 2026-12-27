//! Per cell one level sheet, cut to her shell, spread as far as its fronts ran (ADR 0055).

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
use sim::sinking::flood_cell::CellKind;
use sim::sinking::ship_structure::ShipStructure;
use sim::vec3::Vec3;
use sim::vec4::Vec4;
use std::sync::Arc;

/// Strip lengths along her, in metres: a still cell's and a spreading one's.
pub const STEP: f64 = 0.5;
pub const FINE: f64 = 0.125;
pub(crate) const WATERLINE: f64 = 0.005;
pub(crate) const INSET: f64 = 0.03;
/// Metres over the lowest of its floor.
pub(crate) const SHALLOW: f64 = 0.4;
/// White water at a spreading front: its width and its lift over the water.
pub const LIP: f64 = 0.3;
pub(crate) const LIP_LIFT: f64 = 0.004;
pub const CLEAR: f64 = 0.008;
/// Shallow, deep, a front's lip, under a pocket, fouled, and under the sky: its water and its lip.
pub const PAINTS: usize = 7;
pub const LIP_PAINT: usize = 2;
pub(crate) const POCKET_PAINT: usize = 3;
pub const FOULED_PAINT: usize = 4;
pub const OPEN_PAINT: usize = 5;
pub const OPEN_LIP_PAINT: usize = 6;
/// Water further than `NEAR` from the eye is redrawn one frame in `EVERY`, kept between.
pub const NEAR: f64 = 30.0;
pub const EVERY: usize = 6;
/// Metres: flow is read at each corner and drawn straight between.
pub(crate) const FLOW_STEP: f64 = 0.5;
/// m/s.
pub(crate) const FLOW_LEAST: f64 = 1e-3;
/// Flow changes as slowly as her levels do, so its grid is remade one build in this.
pub(crate) const FLOW_EVERY: usize = 8;

/// `alpha` from her pose then to now; no pose, no fronts.
#[derive(Clone, Copy)]
pub struct Fronts<'a> {
    pub now: Option<&'a ShipPose>,
    pub then: Option<&'a ShipPose>,
    pub alpha: f64,
}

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
    /// Her shell as drawn, which her water keeps inside too.
    shell: Option<Arc<HullShape>>,
    flow: Option<WaterFlow>,
    /// Per cell, as last made; none: still.
    grids: Vec<Option<FlowGrid>>,
    gridded: Vec<bool>,
    flowing: bool,
    /// Per cell, along her, where `FloodField` draws its water and no sheet is.
    covered: Vec<Option<(f64, f64)>>,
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
            covered: Vec::new(),
        }
    }

    pub fn with_flow(mut self, flow: WaterFlow) -> InnerWater {
        self.flow = Some(flow);
        self
    }

    pub fn cover(&mut self, covered: Vec<Option<(f64, f64)>>) {
        self.covered = covered;
    }

    /// Set under each frame's pose before `show`.
    pub fn flow_mut(&mut self) -> Option<&mut WaterFlow> {
        self.flow.as_mut()
    }

    pub fn mesh(&self) -> &MeshBuilder {
        &self.all
    }

    /// `up` in her ship space, `rise` her origin's height; seconds NaN: no slosh.
    pub fn show(
        &mut self,
        levels: &[f64],
        up: Vec3,
        rise: f64,
        fronts: Fronts,
        seconds: f64,
        eye: Option<Vec3>,
    ) -> &MeshBuilder {
        let Fronts { now, then, alpha } = fronts;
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
                let covered = self.covered.get(cell).copied().flatten();
                if covered.is_some() {
                    self.built[cell] = false;
                }
                let left = outside(self.cells.box_of(cell as i32), covered);
                if left.iter().all(Option::is_none) {
                    continue;
                }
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
                let own = match self.structure.cells[cell].kind {
                    kind if open(kind) => Some(OPEN_PAINT),
                    _ if pocket => Some(POCKET_PAINT),
                    kind => fouled(kind).then_some(FOULED_PAINT),
                };
                for aabb in left.into_iter().flatten() {
                    if masked {
                        self.masked(&mut builder, aabb, level, sheet, own);
                    } else {
                        self.sheet(&mut builder, aabb, level, sheet, own);
                    }
                }

                self.carry(&mut builder, cell);
                self.all.append(&builder);
                self.each[cell] = builder;
            }
        }

        &self.all
    }

    /// The flow at each corner (ADR 0055): its way in the tangent, its speed in `w`.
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

    fn pieces(&self, wide: f64) -> usize {
        if self.flowing {
            ((wide / FLOW_STEP).ceil() as usize).max(1)
        } else {
            1
        }
    }

    fn far(&self, cell: usize, eye: Vec3) -> bool {
        let aabb = self.cells.box_of(cell as i32);
        let end = aabb.end();
        let x = 0.0f64.max((aabb.position.x - eye.x).max(eye.x - end.x));
        let y = 0.0f64.max((aabb.position.y - eye.y).max(eye.y - end.y));
        let z = 0.0f64.max((aabb.position.z - eye.z).max(eye.z - end.z));
        x * x + y * y + z * z > NEAR * NEAR
    }

    fn sheet(
        &self,
        builder: &mut MeshBuilder,
        aabb: Aabb,
        level: f64,
        up: Vec3,
        own: Option<usize>,
    ) {
        if level <= lowest(aabb, aabb.position.y + CellMap::DRY, up)
            || level >= highest(aabb, aabb.end().y, up)
        {
            return;
        }

        let strips = 1.max((aabb.size.x / STEP).ceil() as i32);
        let mut joined = false;
        let paint = own.unwrap_or_else(|| paint_of(aabb, level, up));
        let facing = point_of(up.x, up.y, up.z);
        let (mut before_port, mut before_starboard) = (glam::Vec3::ZERO, glam::Vec3::ZERO);
        let mut before_bow = aabb.position.x;
        let ends = |bow: f64, (port, starboard, rest, slope): (f64, f64, f64, f64)| {
            (
                point_of(bow, rest + slope * port, port),
                point_of(bow, rest + slope * starboard, starboard),
            )
        };
        let mut join = |from: (glam::Vec3, glam::Vec3), to: (glam::Vec3, glam::Vec3)| {
            let wide = (from.1 - from.0).length().max((to.1 - to.0).length());
            cut(
                builder,
                paint,
                [from.0, from.1, to.1, to.0],
                facing,
                self.pieces(wide as f64),
            );
        };
        for strip in 0..=strips {
            let bow = aabb.position.x + aabb.size.x * strip as f64 / strips as f64;
            let Some(span) = self.across(aabb, level, up, bow) else {
                // Its water ends between the last station and this: drawn to where it does.
                if joined {
                    if let Some((end, span)) = self.waterline(aabb, level, up, before_bow, bow) {
                        join((before_port, before_starboard), ends(end, span));
                    }
                }

                joined = false;
                before_bow = bow;
                continue;
            };

            let now = ends(bow, span);
            if joined {
                join((before_port, before_starboard), now);
            } else if strip > 0 {
                // Its water begins between them: drawn from where it does.
                if let Some((end, span)) = self.waterline(aabb, level, up, bow, before_bow) {
                    join(ends(end, span), now);
                }
            }

            joined = true;
            before_bow = bow;
            (before_port, before_starboard) = now;
        }
    }

    /// Bisects from `wet` toward `dry` for the last station still wet; none within `WATERLINE`.
    fn waterline(
        &self,
        aabb: Aabb,
        level: f64,
        up: Vec3,
        wet: f64,
        dry: f64,
    ) -> Option<(f64, (f64, f64, f64, f64))> {
        let (mut wet, mut dry, start) = (wet, dry, wet);
        let mut found = None;
        while (dry - wet).abs() > WATERLINE {
            let middle = (wet + dry) * 0.5;
            match self.across(aabb, level, up, middle) {
                Some(span) => {
                    wet = middle;
                    found = Some((middle, span));
                }
                None => dry = middle,
            }
        }

        found.filter(|_| (wet - start).abs() > WATERLINE)
    }

    fn masked(
        &mut self,
        builder: &mut MeshBuilder,
        aabb: Aabb,
        level: f64,
        up: Vec3,
        own: Option<usize>,
    ) {
        let level = level.max(lowest(aabb, aabb.position.y + CellMap::DRY, up) + CLEAR);
        let paint = own.unwrap_or_else(|| paint_of(aabb, level, up));
        self.layer(builder, aabb, level, up, paint, 0.0);
        let lip = if paint == OPEN_PAINT {
            OPEN_LIP_PAINT
        } else {
            LIP_PAINT
        };
        self.layer(builder, aabb, level, up, lip, LIP);
    }

    /// Where spans part or join between stations, the strip is squared off at its middle.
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

    /// Wet spans inside the fronts (with a lip, only its last width), as (port, starboard) pairs.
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

    /// (port, starboard, rest, slope), its height being rest + slope·z.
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

        // Her shell as drawn brings her ends in onto a ship's lines.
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

/// A cell's box but for a stretch of it along her: what lies aft of it and what lies ahead.
fn outside(aabb: Aabb, covered: Option<(f64, f64)>) -> [Option<Aabb>; 2] {
    let Some((low, high)) = covered else {
        return [Some(aabb), None];
    };
    let part = |from: f64, to: f64| {
        (to - from > INSET).then(|| {
            Aabb::new(
                Vec3::new(from, aabb.position.y, aabb.position.z),
                Vec3::new(to - from, aabb.size.y, aabb.size.z),
            )
        })
    };
    [part(aabb.position.x, low), part(high, aabb.end().x)]
}

/// `from` and `to`: (bow, port, starboard).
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

/// Corners in order round it: `a b` one station's span, `c d` the next's.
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

fn on_level(level: f64, up: Vec3, bow: f64, starboard: f64) -> glam::Vec3 {
    let rest = (level - up.x * bow) / up.y;
    let slope = -up.z / up.y;
    point_of(bow, rest + slope * starboard, starboard)
}

/// Whether the water in such a cell is fouled with its bilge's oil and rust.
pub fn fouled(kind: CellKind) -> bool {
    kind == CellKind::Machinery
}

/// Whether such a cell is a deck under the sky, which lights the water on it.
pub fn open(kind: CellKind) -> bool {
    kind == CellKind::OpenWell
}

fn paint_of(aabb: Aabb, level: f64, up: Vec3) -> usize {
    if level - lowest(aabb, aabb.position.y + CellMap::DRY, up) < SHALLOW {
        0
    } else {
        1
    }
}

/// Over her origin, along the world's up.
pub fn lowest(aabb: Aabb, floor: f64, up: Vec3) -> f64 {
    corners(aabb, floor, up)
        .into_iter()
        .fold(f64::INFINITY, f64::min)
}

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
