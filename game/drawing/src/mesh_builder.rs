//! Faces gathered into one mesh, wound here; uvs in metres along her axes, so planks run fore-aft.

use crate::axes::{BOW, STARBOARD};
use crate::set_out::SetOut;
use crate::wall_ends::Sides;
use glam::{Vec2, Vec3, Vec4};
use std::sync::Arc;

pub type IndoorsFn = Arc<dyn Fn(Vec3) -> bool + Send + Sync>;
/// The paint a face sorted indoors takes, and how it is laid.
pub(crate) type CoatFn = Arc<dyn Fn(Bare) -> (usize, SetOut) + Send + Sync>;
/// The dado rail's height in the room a point looks into, NaN for none.
pub(crate) type DadoFn = Arc<dyn Fn(Vec3) -> f32 + Send + Sync>;
/// The paint of the rail on a wall cut at its dado, by probe point and wall paint.
pub(crate) type DadoRailFn = Arc<dyn Fn(Vec3, usize) -> Option<usize> + Send + Sync>;
/// Where a corner is drawn, for a builder that keeps what it draws inside her shell.
pub(crate) type FitFn = Arc<dyn Fn(Vec3) -> Vec3 + Send + Sync>;
/// Cuts besides the `FIT_STEP` grid: given (corner, edge, edge), adds shares along each edge.
pub(crate) type SeamsFn = Arc<dyn Fn(Vec3, Vec3, Vec3, &mut Vec<f32>, &mut Vec<f32>) + Send + Sync>;

/// A face sorted indoors, as its room is asked what to coat it in.
#[derive(Clone, Copy, Debug)]
pub struct Bare {
    /// Just before its middle.
    pub looking: Vec3,
    pub normal: Vec3,
    pub paint: usize,
    /// Its highest corner's y.
    pub top: f32,
    /// Too narrow for a panel: a wall's end, a doorway's reveal.
    pub slim: bool,
}

/// One corner as Shoal's `Vertex` lays it out.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct DrawVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    /// xyz tangent, w which hand the paint's other axis is on.
    pub tangent: [f32; 4],
    pub uv: [f32; 2],
    /// Its uv on a picture baked for a model (65535 is 1); none here, so the top-left (0, 0).
    pub uv1: [u16; 2],
}

/// A stretch of her (`MeshBuilder::to_chunks`), its paints in order.
#[derive(Clone, Debug, Default)]
pub struct Chunk {
    /// Along her and up her, in stretches.
    pub along: i32,
    pub up: i32,
    pub vertices: Vec<DrawVertex>,
    /// (paint, its triangles' corners as indices into `vertices`).
    pub paints: Vec<(usize, Vec<u32>)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Target {
    Own,
    Indoor,
}

/// The builder a face goes into, its paint there and how that is laid.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Coated {
    into: Target,
    paint: usize,
    laid: SetOut,
}

impl Coated {
    /// This builder's own, in the paint given.
    fn own(paint: usize) -> Coated {
        Coated {
            into: Target::Own,
            paint,
            laid: SetOut::HERS,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Piece {
    coated: Coated,
    normal: Vec3,
    swapped: bool,
}

impl Piece {
    fn alike(&self, other: Option<&Piece>) -> bool {
        other.is_some_and(|o| o.coated == self.coated && o.swapped == self.swapped)
    }
}

/// A stretch of a wall with one dado: shares along the wall, its line's up it, its rail's paint.
#[derive(Clone, Copy, Debug)]
struct Railed {
    from: f32,
    to: f32,
    line: f32,
    rail: Option<usize>,
    /// The face goes up from a to d, not from a to b.
    upward: bool,
}

/// A block of a cut face's pieces drawn as one: columns `from..to`, rows from `top` down.
#[derive(Clone, Copy, Debug)]
struct Run {
    from: usize,
    to: usize,
    top: usize,
    piece: Piece,
}

pub struct MeshBuilder {
    /// A face looking at a point this holds is painted into `indoor` instead.
    pub indoors: Option<IndoorsFn>,
    pub indoor: Option<Box<MeshBuilder>>,
    pub coat: Option<CoatFn>,
    pub dado: Option<DadoFn>,
    pub dado_rail: Option<DadoRailFn>,
    /// Every face is this builder's own whatever it looks at: her shell's outside.
    pub outdoors: bool,
    pub fit: Option<FitFn>,
    pub seams: Option<SeamsFn>,

    /// The face being drawn is an upright one narrower than SLIM.
    slim: bool,

    points: Vec<Vec3>,
    normals: Vec<Vec3>,
    places: Vec<Vec2>,
    tangents: Vec<Vec4>,
    triangles: Vec<Vec<u32>>,

    // Scratch kept between faces.
    columns: Vec<f32>,
    rows: Vec<f32>,
    grid: Vec<Vec3>,
    moved: Vec<bool>,
    cells: Vec<Option<Piece>>,
    row: Vec<Run>,
    runs: Vec<Run>,
    /// Runs closed, each with its last row.
    blocks: Vec<(Run, usize)>,
    /// Of the grid's points, those a drawn piece or block has a corner on.
    corners: Vec<bool>,
    round: Vec<Vec3>,
}

/// An oval round a spar: its middle, and its two halves, square to each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub middle: Vec3,
    pub long: Vec3,
    pub wide: Vec3,
}

impl Ring {
    fn at(&self, angle: f32) -> Vec3 {
        self.middle + self.long * angle.cos() + self.wide * angle.sin()
    }

    fn outward(&self, angle: f32) -> Vec3 {
        let (long, wide) = (self.long.length_squared(), self.wide.length_squared());
        (self.long * (angle.cos() / long) + self.wide * (angle.sin() / wide)).normalize_or_zero()
    }
}

/// How far in front of a face the point `indoors` is asked about lies.
pub const PROBE: f32 = 0.05;
/// The longest edge of a piece a face is cut in where its corners are fitted.
pub(crate) const FIT_STEP: f32 = 0.5;
/// The nearest two cuts of a face stand, in metres.
pub(crate) const SEAM_NEAR: f32 = 0.01;
/// A wall no steeper off the upright than this is cut at its room's dado rail.
pub(crate) const DADO_SLOPE: f32 = 0.3;
/// Metres: an upright face narrower than this shows no panel whole.
const SLIM: f32 = 0.45;
/// How near a corner's height a rail is no cut, in metres.
const DADO_SLIVER: f32 = 0.01;
/// A rail along a dado cut is drawn on a wall at least this high over it and this deep under it.
pub(crate) const RAIL_WALL: f32 = 0.8;
pub(crate) const RAIL_FLOOR: f32 = 0.5;
/// How far from a skin triangle's middle to its highest corner `looking` probes, as a share.
const TIP_SHARE: f32 = 0.8;

/// Dado rail moulding, wall under to wall over, as (proud, over its line): 55 by 22 mm.
pub const RAIL_PROFILE: [Vec2; 6] = [
    Vec2::new(0.0, -0.028),
    Vec2::new(0.016, -0.028),
    Vec2::new(0.022, -0.016),
    Vec2::new(0.022, 0.006),
    Vec2::new(0.012, 0.018),
    Vec2::new(0.0, 0.027),
];
const RAIL_ANCHOR: Vec2 = Vec2::ZERO;

/// A moulding's profile (out of the wall, up it), its facets facing away from `anchor`.
#[derive(Clone, Copy)]
pub(crate) struct Section<'p> {
    pub profile: &'p [Vec2],
    pub anchor: Vec2,
}

const RAIL: Section<'static> = Section {
    profile: &RAIL_PROFILE,
    anchor: RAIL_ANCHOR,
};

fn max4(a: f32, b: f32, c: f32, d: f32) -> f32 {
    a.max(b).max(c.max(d))
}

/// None for a triangle with no area.
fn normal_of(a: Vec3, b: Vec3, c: Vec3) -> Option<Vec3> {
    let normal = (b - a).cross(c - a);
    (normal.length_squared() >= 1e-12).then(|| normal.normalize())
}

/// An axis a line is not along, to square a bar's sides by.
fn off_line(along: Vec3) -> Vec3 {
    if along.y.abs() > 0.99 {
        STARBOARD
    } else {
        Vec3::Y
    }
}

impl MeshBuilder {
    pub fn new(paints: usize) -> Self {
        Self {
            indoors: None,
            indoor: None,
            coat: None,
            dado: None,
            dado_rail: None,
            outdoors: false,
            fit: None,
            seams: None,
            slim: false,
            points: Vec::new(),
            normals: Vec::new(),
            places: Vec::new(),
            tangents: Vec::new(),
            triangles: vec![Vec::new(); paints],
            columns: Vec::new(),
            rows: Vec::new(),
            grid: Vec::new(),
            moved: Vec::new(),
            cells: Vec::new(),
            row: Vec::new(),
            runs: Vec::new(),
            blocks: Vec::new(),
            corners: Vec::new(),
            round: Vec::new(),
        }
    }

    pub fn paints(&self) -> usize {
        self.triangles.len()
    }

    /// Puts the modes back after `draw`: a mode set for one part never leaks into the next.
    pub(crate) fn keeping_modes<R>(&mut self, draw: impl FnOnce(&mut MeshBuilder) -> R) -> R {
        let indoors = self.indoors.clone();
        let coat = self.coat.clone();
        let dado = self.dado.clone();
        let dado_rail = self.dado_rail.clone();
        let outdoors = self.outdoors;
        let fit = self.fit.clone();
        let seams = self.seams.clone();
        let drawn = draw(self);
        self.indoors = indoors;
        self.coat = coat;
        self.dado = dado;
        self.dado_rail = dado_rail;
        self.outdoors = outdoors;
        self.fit = fit;
        self.seams = seams;
        drawn
    }

    /// Cheaper than `keeping_modes` for a face at a time.
    pub(crate) fn with_outdoors<R>(
        &mut self,
        outdoors: bool,
        draw: impl FnOnce(&mut MeshBuilder) -> R,
    ) -> R {
        let kept = std::mem::replace(&mut self.outdoors, outdoors);
        let drawn = draw(self);
        self.outdoors = kept;
        drawn
    }

    /// Every mode off: what a builder drawn whole is handed on with.
    pub fn clear_modes(&mut self) {
        self.indoors = None;
        self.coat = None;
        self.dado = None;
        self.dado_rail = None;
        self.outdoors = false;
        self.fit = None;
        self.seams = None;
    }

    fn target(&mut self, into: Target) -> &mut MeshBuilder {
        match into {
            Target::Own => self,
            Target::Indoor => self
                .indoor
                .as_deref_mut()
                .expect("sorted indoors with no indoor builder"),
        }
    }

    /// A flat face through four corners in order round it, seen from the side `facing` points to.
    pub fn quad(&mut self, paint: usize, a: Vec3, b: Vec3, c: Vec3, d: Vec3, facing: Vec3) {
        // Fitted only at its corners: cut small enough that her shell is all but straight between.
        let (mut across, mut along) = (1usize, 1usize);
        if self.fit.is_some() {
            across = ((b - a).length().max((c - d).length()) / FIT_STEP)
                .ceil()
                .max(1.0) as usize;
            along = ((d - a).length().max((c - b).length()) / FIT_STEP)
                .ceil()
                .max(1.0) as usize;
        }
        self.columns.clear();
        self.rows.clear();
        for column in 0..=across {
            self.columns.push(column as f32 / across as f32);
        }
        for row in 0..=along {
            self.rows.push(row as f32 / along as f32);
        }
        if let Some(seams) = self.seams.clone() {
            seams(a, b - a, d - a, &mut self.columns, &mut self.rows);
            tidy(&mut self.columns, (b - a).length());
            tidy(&mut self.rows, (d - a).length());
        }
        let upright = facing.normalize_or_zero().y.abs() < DADO_SLOPE;
        let railed = match self.dado.is_some() && upright {
            true => self.cut_at_dado(paint, [a, b, c, d], facing),
            false => Vec::new(),
        };
        let level = |p: Vec3, q: Vec3| Vec2::new(p.x - q.x, p.z - q.z).length();
        self.slim = upright && level(a, b).max(level(a, d)).max(level(a, c)) < SLIM;
        if self.fit.is_none() && self.columns.len() == 2 && self.rows.len() == 2 {
            self.flat(paint, a, b, c, d, facing);
        } else {
            self.gridded(paint, a, b, c, d, facing);
        }
        self.slim = false;
        // After the face: the rail is drawn in faces of its own, which cut afresh.
        for rail in railed {
            self.rail_across([a, b, c, d], facing, rail);
        }
    }

    fn gridded(&mut self, paint: usize, a: Vec3, b: Vec3, c: Vec3, d: Vec3, facing: Vec3) {
        let wide = self.columns.len();
        let high = self.rows.len();
        self.grid.clear();
        self.moved.clear();
        for r in 0..high {
            let share = self.rows[r];
            for col in 0..wide {
                let left = self.columns[col];
                let corner = a.lerp(b, left).lerp(d.lerp(c, left), share);
                let fitted = match &self.fit {
                    Some(f) => f(corner),
                    None => corner,
                };
                self.grid.push(fitted);
                self.moved.push(fitted != corner);
            }
        }
        self.corners.clear();
        self.corners.resize(wide * high, false);
        // Pieces the fit left unmoved, side by side and sorted alike, are drawn as one block.
        self.runs.clear();
        self.blocks.clear();
        for r in 0..high - 1 {
            self.cells.clear();
            for col in 0..wide - 1 {
                let at = r * wide + col;
                let piece = self.plain(at, wide, paint, facing);
                self.cells.push(piece);
                if piece.is_none() {
                    let of = [at, at + 1, at + wide + 1, at + wide];
                    for corner in of {
                        self.corners[corner] = true;
                    }
                    let [p, q, s, t] = of.map(|corner| self.grid[corner]);
                    self.flat(paint, p, q, s, t, facing);
                }
            }
            self.row.clear();
            let mut col = 0;
            while col < wide - 1 {
                let piece = self.cells[col];
                let mut end = col + 1;
                if let Some(p) = piece {
                    while end < wide - 1 && p.alike(self.cells[end].as_ref()) {
                        end += 1;
                    }
                    self.row.push(Run {
                        from: col,
                        to: end,
                        top: r,
                        piece: p,
                    });
                }
                col = end;
            }
            // A run of the row above carries on down where this row has the same run.
            let mut open = self.runs.len();
            while open > 0 {
                open -= 1;
                let run = self.runs[open];
                let same = self.row.iter().position(|next| {
                    next.from == run.from && next.to == run.to && next.piece.alike(Some(&run.piece))
                });
                match same {
                    Some(i) => {
                        self.row.remove(i);
                    }
                    None => {
                        self.blocks.push((run, r));
                        self.runs.remove(open);
                    }
                }
            }
            self.runs.append(&mut self.row);
        }
        let mut blocks = std::mem::take(&mut self.blocks);
        blocks.extend(self.runs.drain(..).map(|run| (run, high - 1)));
        for (run, last) in &blocks {
            for row in [run.top, *last] {
                self.corners[row * wide + run.from] = true;
                self.corners[row * wide + run.to] = true;
            }
        }
        for (run, last) in &blocks {
            self.merged(run, *last, wide);
        }
        self.blocks = blocks;
    }

    /// The piece at a grid corner as `flat` would draw it, if the fit moved none of its corners.
    fn plain(&self, at: usize, wide: usize, paint: usize, facing: Vec3) -> Option<Piece> {
        if self.moved[at]
            || self.moved[at + 1]
            || self.moved[at + wide]
            || self.moved[at + wide + 1]
        {
            return None;
        }
        let (a, b, c, d) = (
            self.grid[at],
            self.grid[at + 1],
            self.grid[at + wide + 1],
            self.grid[at + wide],
        );
        let mut normal = normal_of(a, b, c).or_else(|| normal_of(a, c, d))?;
        let swapped = normal.dot(facing) < 0.0;
        if swapped {
            normal = -normal;
        }
        let top = max4(a.y, b.y, c.y, d.y);
        Some(Piece {
            coated: self.sorted((a + b + c + d) * 0.25, normal, top, paint),
            normal,
            swapped,
        })
    }

    /// Drawn through every other's corner along its edges: daylight pricked in beside one left out.
    fn merged(&mut self, run: &Run, last: usize, wide: usize) {
        let (across, down) = (run.to - run.from, last - run.top);
        let sides = [
            (run.top * wide + run.from, 1, across),
            (run.top * wide + run.to, wide as isize, down),
            (last * wide + run.to, -1, across),
            (last * wide + run.from, -(wide as isize), down),
        ];
        let mut round = std::mem::take(&mut self.round);
        round.clear();
        let mut turns = sides.map(|(from, step, count)| {
            let turn = round.len();
            let along = (0..count as isize).map(|k| from.wrapping_add_signed(k * step));
            round.extend(along.filter(|&at| self.corners[at]).map(|at| self.grid[at]));
            turn
        });
        if run.piece.swapped {
            round.reverse();
            turns = turns.map(|turn| round.len() - 1 - turn);
            turns.reverse();
        }
        let Piece { coated, normal, .. } = run.piece;
        self.target(coated.into)
            .patch(coated, normal, &round, turns);
        self.round = round;
    }

    /// Cuts the wall at its rooms' dados, and says where along it each runs.
    fn cut_at_dado(&mut self, paint: usize, q: [Vec3; 4], facing: Vec3) -> Vec<Railed> {
        let [a, b, _, d] = q;
        // The rail runs along whichever pair of the face's edges is level.
        let upward = (d - a).y.abs() >= (b - a).y.abs();
        let rise = if upward { d - a } else { b - a };
        if rise.y.abs() < DADO_SLIVER * 2.0 {
            return Vec::new();
        }
        let dado = self.dado.clone().expect("dado");
        let rail_fn = self.dado_rail.clone();
        let out = facing.normalize_or_zero() * PROBE;
        let margin = DADO_SLIVER / rise.y.abs();
        let along = if upward { &self.columns } else { &self.rows };
        let mut found: Vec<Railed> = Vec::new();
        for pair in along.windows(2) {
            let probe = across(q, upward, (pair[0] + pair[1]) * 0.5, 0.5) + out;
            let line = (dado(probe) - a.y) / rise.y;
            if line.is_nan() || line <= margin || line >= 1.0 - margin {
                continue;
            }
            let rail = rail_fn.as_ref().and_then(|rail| rail(probe, paint));
            match found.last_mut() {
                Some(last)
                    if last.to == pair[0]
                        && last.rail == rail
                        && (last.line - line).abs() < margin =>
                {
                    last.to = pair[1];
                }
                _ => found.push(Railed {
                    from: pair[0],
                    to: pair[1],
                    line,
                    rail,
                    upward,
                }),
            }
        }
        let cuts = if upward {
            &mut self.rows
        } else {
            &mut self.columns
        };
        for railed in &found {
            cut_to(cuts, railed.line, margin);
        }
        found
    }

    /// The dado rail along its cut, where the lining has one and the wall is high enough.
    fn rail_across(&mut self, q: [Vec3; 4], facing: Vec3, railed: Railed) {
        let Some(rail) = railed.rail else {
            return;
        };
        let [a, b, c, d] = q;
        let top = max4(a.y, b.y, c.y, d.y);
        let bottom = a.y.min(b.y).min(c.y.min(d.y));
        let from = across(q, railed.upward, railed.from, railed.line);
        let to = across(q, railed.upward, railed.to, railed.line);
        let line = (from.y + to.y) * 0.5;
        if top < line + RAIL_WALL || bottom > line - RAIL_FLOOR {
            return;
        }
        self.moulding(rail, from, to, facing, RAIL, true);
    }

    /// The section swept from `from` to `to`, facets facing off its anchor; never cut at a dado.
    pub(crate) fn moulding(
        &mut self,
        paint: usize,
        from: Vec3,
        to: Vec3,
        outward: Vec3,
        section: Section,
        capped: bool,
    ) {
        let Section { profile, anchor } = section;
        let along = to - from;
        if along.length_squared() < 1e-8 {
            return;
        }
        let along = along.normalize();
        let out_of = (outward - along * outward.dot(along)).normalize_or_zero();
        let mut up = out_of.cross(along);
        if up.y < 0.0 {
            up = -up;
        }
        let dado = self.dado.take();
        let rail = self.dado_rail.take();
        for w in profile.windows(2) {
            let (one, other) = (w[0], w[1]);
            let run = other - one;
            let mut normal = Vec2::new(run.y, -run.x);
            if normal.dot((one + other) * 0.5 - anchor) < 0.0 {
                normal = -normal;
            }
            let near = out_of * one.x + up * one.y;
            let far = out_of * other.x + up * other.y;
            self.quad(
                paint,
                from + near,
                to + near,
                to + far,
                from + far,
                out_of * normal.x + up * normal.y,
            );
        }
        if capped {
            let root = out_of * anchor.x + up * anchor.y;
            for w in profile.windows(2) {
                let near = out_of * w[0].x + up * w[0].y;
                let far = out_of * w[1].x + up * w[1].y;
                self.triangle(paint, from + root, from + near, from + far, -along);
                self.triangle(paint, to + root, to + near, to + far, along);
            }
        }
        self.dado = dado;
        self.dado_rail = rail;
    }

    /// A quad drawn uncut.
    fn flat(&mut self, paint: usize, a: Vec3, b: Vec3, c: Vec3, d: Vec3, facing: Vec3) {
        let Some(mut normal) = normal_of(a, b, c).or_else(|| normal_of(a, c, d)) else {
            return;
        };
        let (mut b, mut d) = (b, d);
        if normal.dot(facing) < 0.0 {
            normal = -normal;
            std::mem::swap(&mut b, &mut d);
        }
        let top = max4(a.y, b.y, c.y, d.y);
        let coated = self.sorted((a + b + c + d) * 0.25, normal, top, paint);
        self.target(coated.into)
            .patch(coated, normal, &[a, b, c, d], [0, 1, 2, 3]);
    }

    pub fn triangle(&mut self, paint: usize, a: Vec3, b: Vec3, c: Vec3, facing: Vec3) {
        let Some(mut normal) = normal_of(a, b, c) else {
            return;
        };
        let (mut b, mut c) = (b, c);
        if normal.dot(facing) < 0.0 {
            normal = -normal;
            std::mem::swap(&mut b, &mut c);
        }
        let top = a.y.max(b.y).max(c.y);
        let coated = self.sorted((a + b + c) / 3.0, normal, top, paint);
        self.target(coated.into).add_flat(coated, normal, [a, b, c]);
    }

    /// A curved skin's triangle, wound by its corners' normals; `u` their uvs in metres.
    pub fn curved(&mut self, paint: usize, p: [Vec3; 3], n: [Vec3; 3], u: [Vec2; 3]) {
        let [a, mut b, mut c] = p;
        let [na, mut nb, mut nc] = n;
        let [ua, mut ub, mut uc] = u;
        let Some(mut normal) = normal_of(a, b, c) else {
            return;
        };
        if normal.dot(na + nb + nc) < 0.0 {
            normal = -normal;
            std::mem::swap(&mut b, &mut c);
            std::mem::swap(&mut nb, &mut nc);
            std::mem::swap(&mut ub, &mut uc);
        }
        let (p, n, u) = ([a, b, c], [na, nb, nc], [ua, ub, uc]);
        if self.dado.is_some()
            && !self.outdoors
            && normal.y.abs() < DADO_SLOPE
            && self.cut_curved(paint, normal, p, n, u)
        {
            return;
        }
        let looking = self.looking(a, b, c, normal);
        let coated = self.sorted(looking, normal, a.y.max(b.y).max(c.y), paint);
        let u = match coated.laid == SetOut::HERS {
            true => u,
            false => p.map(|p| coated.laid.uv(normal, p)),
        };
        self.target(coated.into).add(coated.paint, p, n, u);
    }

    /// Sorted from its middle, or toward its top corner where only that looks into her cells.
    fn looking(&self, a: Vec3, b: Vec3, c: Vec3, normal: Vec3) -> Vec3 {
        let middle = (a + b + c) / 3.0;
        let Some(indoors) = &self.indoors else {
            return middle;
        };
        if self.outdoors || indoors(middle + normal * PROBE) {
            return middle;
        }
        let highest = if a.y >= b.y && a.y >= c.y {
            a
        } else if b.y >= c.y {
            b
        } else {
            c
        };
        let toward = middle.lerp(highest, TIP_SHARE);
        if indoors(toward + normal * PROBE) {
            toward
        } else {
            middle
        }
    }

    /// Cut at its room's dado, with the rail; false, drawing nothing, where no rail crosses it.
    fn cut_curved(
        &mut self,
        paint: usize,
        normal: Vec3,
        p: [Vec3; 3],
        n: [Vec3; 3],
        u: [Vec2; 3],
    ) -> bool {
        let [mut a, mut b, mut c] = p;
        let [mut na, mut nb, mut nc] = n;
        let [mut ua, mut ub, mut uc] = u;
        let probe = (a + b + c) / 3.0 + normal * PROBE;
        let dado = self.dado.clone().expect("dado");
        let line = dado(probe);
        if line.is_nan()
            || line <= a.y.min(b.y.min(c.y)) + DADO_SLIVER
            || line >= a.y.max(b.y.max(c.y)) - DADO_SLIVER
        {
            return false;
        }
        // The corner alone on its side of the rail first, the order round kept.
        let under = a.y < line;
        if (b.y < line) == under {
            (a, b, c) = (c, a, b);
            (na, nb, nc) = (nc, na, nb);
            (ua, ub, uc) = (uc, ua, ub);
        } else if (c.y < line) == under {
            (a, b, c) = (b, c, a);
            (na, nb, nc) = (nb, nc, na);
            (ua, ub, uc) = (ub, uc, ua);
        }
        let to_b = (line - a.y) / (b.y - a.y);
        let to_c = (line - a.y) / (c.y - a.y);
        let ab = a.lerp(b, to_b);
        let ac = a.lerp(c, to_c);
        let nab = na.lerp(nb, to_b).normalize_or_zero();
        let nac = na.lerp(nc, to_c).normalize_or_zero();
        let uab = ua.lerp(ub, to_b);
        let uac = ua.lerp(uc, to_c);
        let saved = self.dado.take();
        self.curved(paint, [a, ab, ac], [na, nab, nac], [ua, uab, uac]);
        self.curved(paint, [ab, b, c], [nab, nb, nc], [uab, ub, uc]);
        self.curved(paint, [ab, c, ac], [nab, nc, nac], [uab, uc, uac]);
        self.dado = saved;
        let rail = self.dado_rail.clone().and_then(|f| f(probe, paint));
        if let Some(rail) = rail {
            self.moulding(rail, ab, ac, normal, RAIL, false);
        }
        true
    }

    /// A quad seen from both sides, each in its own paint.
    pub fn sheet(&mut self, front: usize, back: usize, corners: [Vec3; 4], facing: Vec3) {
        let [a, b, c, d] = corners;
        self.quad(front, a, b, c, d, facing);
        self.with_outdoors(false, |mesh| mesh.quad(back, a, b, c, d, -facing));
    }

    pub(crate) fn box_topped(&mut self, paint: usize, top_paint: usize, low: Vec3, high: Vec3) {
        let centre = (low + high) * 0.5;
        let half = (high - low) * 0.5;
        // Unity's right, up, forward: her starboard, up, her bow.
        self.block_topped(
            paint,
            top_paint,
            centre,
            STARBOARD * half.z,
            Vec3::Y * half.y,
            BOW * half.x,
        );
    }

    /// Unity's `Box(paint, low, high)`.
    pub fn cuboid(&mut self, paint: usize, low: Vec3, high: Vec3) {
        self.box_topped(paint, paint, low, high);
    }

    /// A box's top, foot and those of its upright sides that show.
    pub(crate) fn walled(&mut self, paint: usize, low: Vec3, high: Vec3, sides: Sides) {
        let centre = (low + high) * 0.5;
        let half = (high - low) * 0.5;
        let (right, up, forward) = (STARBOARD * half.z, Vec3::Y * half.y, BOW * half.x);
        self.side(paint, centre + up, right, forward, up);
        self.side(paint, centre - up, right, forward, -up);
        if sides.starboard {
            self.side(paint, centre + right, up, forward, right);
        }
        if sides.port {
            self.side(paint, centre - right, up, forward, -right);
        }
        if sides.fore {
            self.side(paint, centre + forward, right, up, forward);
        }
        if sides.aft {
            self.side(paint, centre - forward, right, up, -forward);
        }
    }

    /// `right`, `up` and `forward` are half its extent along each edge.
    pub(crate) fn block_topped(
        &mut self,
        paint: usize,
        top_paint: usize,
        centre: Vec3,
        right: Vec3,
        up: Vec3,
        forward: Vec3,
    ) {
        self.side(top_paint, centre + up, right, forward, up);
        self.side(paint, centre - up, right, forward, -up);
        self.side(paint, centre + right, up, forward, right);
        self.side(paint, centre - right, up, forward, -right);
        self.side(paint, centre + forward, right, up, forward);
        self.side(paint, centre - forward, right, up, -forward);
    }

    pub(crate) fn block(
        &mut self,
        paint: usize,
        centre: Vec3,
        right: Vec3,
        up: Vec3,
        forward: Vec3,
    ) {
        self.block_topped(paint, paint, centre, right, up, forward);
    }

    pub fn bar(&mut self, paint: usize, from: Vec3, to: Vec3, thickness: f32) {
        let along = to - from;
        if along.length_squared() < 1e-10 {
            return;
        }
        let other = off_line(along.normalize());
        let side = along.cross(other).normalize();
        let over = along.cross(side).normalize();
        let half = thickness * 0.5;
        self.block(
            paint,
            (from + to) * 0.5,
            side * half,
            over * half,
            along * 0.5,
        );
    }

    /// A round bar, smooth, its ends open, sorted indoors or out by its middle.
    pub(crate) fn rod(&mut self, paint: usize, from: Vec3, to: Vec3, thickness: f32, sides: usize) {
        let along = to - from;
        let length = along.length();
        if length < 1e-5 {
            return;
        }
        let along = along / length;
        let other = off_line(along);
        let side = along.cross(other).normalize();
        let over = along.cross(side);
        let radius = thickness * 0.5;
        let Coated { into, paint, .. } =
            self.sorted((from + to) * 0.5, side, from.y.max(to.y), paint);
        self.target(into)
            .tube(paint, [from, to], [along, side, over], radius, sides);
    }

    fn tube(&mut self, paint: usize, ends: [Vec3; 2], frame: [Vec3; 3], radius: f32, sides: usize) {
        let [from, to] = ends;
        let [along, side, over] = frame;
        let length = (to - from).length();
        let first = self.points.len() as u32;
        let lengthwise = along.extend(-1.0);
        for step in 0..=sides {
            let angle = step as f32 * std::f32::consts::TAU / sides as f32;
            let outward = side * angle.cos() + over * angle.sin();
            self.points.push(from + outward * radius);
            self.points.push(to + outward * radius);
            self.normals.push(outward);
            self.normals.push(outward);
            self.places.push(Vec2::new(0.0, angle * radius));
            self.places.push(Vec2::new(length, angle * radius));
            self.tangents.push(lengthwise);
            self.tangents.push(lengthwise);
        }
        let tris = &mut self.triangles[paint];
        for step in 0..sides as u32 {
            let at = first + step * 2;
            tris.extend_from_slice(&[at, at + 3, at + 1, at, at + 2, at + 3]);
        }
    }

    /// Always this builder's own; its paint runs round it, a metre to a metre.
    pub fn cylinder(
        &mut self,
        paint: usize,
        foot: Vec3,
        radius: f32,
        height: f32,
        sides: usize,
        open: bool,
    ) {
        let rise = Vec3::Y * height;
        let first = self.points.len() as u32;
        for step in 0..=sides {
            let angle = step as f32 * std::f32::consts::TAU / sides as f32;
            let outward = Vec3::new(angle.cos(), 0.0, angle.sin());
            let round = Vec4::new(-outward.z, 0.0, outward.x, -1.0);
            self.points.push(foot + outward * radius);
            self.points.push(foot + outward * radius + rise);
            self.normals.push(outward);
            self.normals.push(outward);
            self.places.push(Vec2::new(angle * radius, foot.y));
            self.places.push(Vec2::new(angle * radius, foot.y + height));
            self.tangents.push(round);
            self.tangents.push(round);
        }
        let tris = &mut self.triangles[paint];
        for step in 0..sides as u32 {
            let at = first + step * 2;
            tris.extend_from_slice(&[at, at + 1, at + 3, at, at + 3, at + 2]);
        }
        if open {
            return;
        }
        let top = foot + rise;
        for step in 0..sides {
            let angle = step as f32 * std::f32::consts::TAU / sides as f32;
            let next = (step + 1) as f32 * std::f32::consts::TAU / sides as f32;
            let a = top + Vec3::new(angle.cos(), 0.0, angle.sin()) * radius;
            let b = top + Vec3::new(next.cos(), 0.0, next.sin()) * radius;
            let normal = (a - top).cross(b - top);
            if normal.y < 0.0 {
                self.add_flat(Coated::own(paint), Vec3::Y, [top, b, a]);
            } else {
                self.add_flat(Coated::own(paint), Vec3::Y, [top, a, b]);
            }
        }
    }

    /// Its sides into `indoor` where most of the air round its middle is indoors.
    pub fn cylinder_where_it_stands(
        &mut self,
        paint: usize,
        foot: Vec3,
        radius: f32,
        height: f32,
        sides: usize,
    ) {
        let into = self.air_round(foot + Vec3::Y * (height * 0.5), radius);
        self.target(into)
            .cylinder(paint, foot, radius, height, sides, true);
    }

    /// Whose air stands round an upright: the room's it stands in, or the open.
    fn air_round(&self, middle: Vec3, radius: f32) -> Target {
        const ROUND: usize = 8;
        let indoors = !self.outdoors
            && self.indoor.is_some()
            && self.indoors.as_ref().is_some_and(|indoors| {
                let beside = |step: usize| {
                    let angle = step as f32 * std::f32::consts::TAU / ROUND as f32;
                    middle + Vec3::new(angle.cos(), 0.0, angle.sin()) * (radius + PROBE)
                };
                (0..ROUND).filter(|&step| indoors(beside(step))).count() * 2 > ROUND
            });
        if indoors {
            Target::Indoor
        } else {
            Target::Own
        }
    }

    /// As `skin`, into `indoor` where most of the air round its middle is indoors.
    pub fn skin_where_it_stands(&mut self, paint: usize, low: Ring, high: Ring, sides: usize) {
        let into = self.air_round((low.middle + high.middle) * 0.5, low.long.length());
        self.target(into).skin(paint, low, high, sides);
    }

    /// The smooth skin from one ring up to another, always this builder's own.
    pub fn skin(&mut self, paint: usize, low: Ring, high: Ring, sides: usize) {
        self.skinned(paint, low, high, sides, 1.0);
    }

    /// The same seen from within, as down a funnel.
    pub fn bore(&mut self, paint: usize, low: Ring, high: Ring, sides: usize) {
        self.skinned(paint, low, high, sides, -1.0);
    }

    fn skinned(&mut self, paint: usize, low: Ring, high: Ring, sides: usize, way: f32) {
        let first = self.points.len() as u32;
        let up = (high.middle - low.middle).normalize_or_zero();
        let mut round = 0.0;
        for step in 0..=sides {
            let angle = step as f32 * std::f32::consts::TAU / sides as f32;
            if step > 0 {
                let before = (step - 1) as f32 * std::f32::consts::TAU / sides as f32;
                round += low.at(angle).distance(low.at(before));
            }
            let outward = high.outward(angle);
            let along = outward.cross(up).normalize_or_zero();
            for ring in [&low, &high] {
                self.points.push(ring.at(angle));
                self.normals.push(outward * way);
                self.places.push(Vec2::new(round, ring.middle.y));
                self.tangents.push(along.extend(-way));
            }
        }
        let tris = &mut self.triangles[paint];
        for step in 0..sides as u32 {
            let at = first + step * 2;
            let [a, b, c, d] = [at, at + 1, at + 3, at + 2];
            if way > 0.0 {
                tris.extend_from_slice(&[a, b, c, a, c, d]);
            } else {
                tris.extend_from_slice(&[a, c, b, a, d, c]);
            }
        }
    }

    /// A ring's flat face, seen from over it or from under.
    pub fn disc(&mut self, paint: usize, ring: Ring, sides: usize, over: bool) {
        let up = ring.wide.cross(ring.long).normalize_or_zero();
        let normal = if over { up } else { -up };
        for step in 0..sides {
            let angle = |step: usize| step as f32 * std::f32::consts::TAU / sides as f32;
            let (a, b) = (ring.at(angle(step)), ring.at(angle(step + 1)));
            if over {
                self.add_flat(Coated::own(paint), normal, [ring.middle, b, a]);
            } else {
                self.add_flat(Coated::own(paint), normal, [ring.middle, a, b]);
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// `other` must have as many paints.
    pub fn append(&mut self, other: &MeshBuilder) {
        let first = self.points.len() as u32;
        self.points.extend_from_slice(&other.points);
        self.normals.extend_from_slice(&other.normals);
        self.places.extend_from_slice(&other.places);
        self.tangents.extend_from_slice(&other.tangents);
        for (into, from) in self.triangles.iter_mut().zip(&other.triangles) {
            into.extend(from.iter().map(|c| first + c));
        }
    }

    /// What of it lies aft of `at` along her (`toward` 1) or forward of it (-1), cut there.
    pub fn cut_off(&self, at: f32, toward: f32) -> MeshBuilder {
        let mut kept = MeshBuilder::new(self.paints());
        kept.indoor = self.indoor.as_ref().map(|indoor| {
            let indoor = indoor.cut_off(at, toward);
            Box::new(indoor)
        });
        for (paint, triangles) in self.triangles.iter().enumerate() {
            for face in triangles.as_chunks::<3>().0 {
                let corners = face.map(|corner| corner as usize);
                let within = |corner: usize| (at - self.points[corner].x) * toward;
                let first = kept.points.len() as u32;
                for k in 0..3 {
                    let (from, to) = (corners[k], corners[(k + 1) % 3]);
                    let (near, far) = (within(from), within(to));
                    if near >= 0.0 {
                        kept.push_between(self, from, from, 0.0);
                    }
                    if (near > 0.0 && far < 0.0) || (near < 0.0 && far > 0.0) {
                        kept.push_between(self, from, to, near / (near - far));
                    }
                }
                let round = kept.points.len() as u32 - first;
                for k in 2..round {
                    kept.triangles[paint].extend([first, first + k - 1, first + k]);
                }
            }
        }
        kept
    }

    /// A corner `share` of the way between two of another's.
    fn push_between(&mut self, other: &MeshBuilder, from: usize, to: usize, share: f32) {
        self.points
            .push(other.points[from].lerp(other.points[to], share));
        let normal = other.normals[from].lerp(other.normals[to], share);
        self.normals.push(normal.normalize_or_zero());
        self.places
            .push(other.places[from].lerp(other.places[to], share));
        self.tangents.push(other.tangents[from]);
    }

    pub(crate) fn reserve(&mut self, others: &[&MeshBuilder]) {
        let points: usize = others.iter().map(|o| o.points.len()).sum();
        self.points.reserve(points);
        self.normals.reserve(points);
        self.places.reserve(points);
        self.tangents.reserve(points);
        for (paint, tris) in self.triangles.iter_mut().enumerate() {
            let n: usize = others
                .iter()
                .filter_map(|o| o.triangles.get(paint))
                .map(Vec::len)
                .sum();
            tris.reserve(n);
        }
    }

    /// Remakes each corner's tangent from the `from`th on: a water's flow rides in it (ADR 0055).
    pub(crate) fn retangent(&mut self, from: usize, mut tangent: impl FnMut(Vec3, Vec4) -> Vec4) {
        for at in from..self.points.len() {
            self.tangents[at] = tangent(self.points[at], self.tangents[at]);
        }
    }

    /// (corners, triangles).
    pub fn counts(&self) -> (usize, usize) {
        (
            self.points.len(),
            self.triangles.iter().map(|t| t.len() / 3).sum(),
        )
    }

    /// FNV-1a over every corner and triangle: what a change made for speed must leave as it was.
    pub fn digest(&self) -> String {
        let mut hash: u64 = 14695981039346656037;
        let mut mix = |bits: u32| {
            for shift in (0..32).step_by(8) {
                hash = (hash ^ ((bits >> shift) & 0xff) as u64).wrapping_mul(1099511628211);
            }
        };
        for at in 0..self.points.len() {
            let (p, n, u, t) = (
                self.points[at],
                self.normals[at],
                self.places[at],
                self.tangents[at],
            );
            for v in [p.x, p.y, p.z, n.x, n.y, n.z, u.x, u.y, t.x, t.y, t.z, t.w] {
                mix(v.to_bits());
            }
        }
        let mut triangles = 0;
        for (paint, tris) in self.triangles.iter().enumerate() {
            mix(paint as u32);
            mix(tris.len() as u32);
            for &c in tris {
                mix(c);
            }
            triangles += tris.len() / 3;
        }
        format!(
            "{} corners, {} triangles, {:016x}",
            self.points.len(),
            triangles,
            hash
        )
    }

    pub fn to_mesh(&self) -> (Vec<DrawVertex>, Vec<Vec<u32>>) {
        let vertices = (0..self.points.len()).map(|i| self.vertex(i)).collect();
        (vertices, self.triangles.clone())
    }

    /// Its triangles whose bounds meet the box, each with its paint.
    pub fn near(&self, low: Vec3, high: Vec3) -> Vec<(usize, [DrawVertex; 3])> {
        let mut found = Vec::new();
        for (paint, triangles) in self.triangles.iter().enumerate() {
            for corners in triangles.as_chunks::<3>().0 {
                let [a, b, c] = corners.map(|at| self.points[at as usize]);
                let meets = a.min(b).min(c).cmple(high).all() && a.max(b).max(c).cmpge(low).all();
                if meets {
                    found.push((paint, corners.map(|at| self.vertex(at as usize))));
                }
            }
        }
        found
    }

    fn vertex(&self, i: usize) -> DrawVertex {
        DrawVertex {
            pos: self.points[i].into(),
            normal: self.normals[i].into(),
            tangent: self.tangents[i].into(),
            uv: self.places[i].into(),
            uv1: [0, 0],
        }
    }

    /// Cut into stretches, along her then up, so the camera and lights draw only what they see.
    pub fn to_chunks(&self, along: f32, deck: f32) -> Vec<Chunk> {
        let paints = self.triangles.len();
        let mut numbered: std::collections::HashMap<(i32, i32), usize> = Default::default();
        let mut places: Vec<(i32, i32)> = Vec::new();
        let mut stretch_of: Vec<Vec<usize>> = Vec::with_capacity(paints);
        for tris in &self.triangles {
            let mut stretches = Vec::with_capacity(tris.len() / 3);
            for t in tris.as_chunks::<3>().0 {
                let middle = (self.points[t[0] as usize]
                    + self.points[t[1] as usize]
                    + self.points[t[2] as usize])
                    / 3.0;
                // Along her: Unity's z, the sim's x.
                let key = (
                    (middle.x / along).floor() as i32,
                    (middle.y / deck).floor() as i32,
                );
                let stretch = *numbered.entry(key).or_insert_with(|| {
                    places.push(key);
                    places.len() - 1
                });
                stretches.push(stretch);
            }
            stretch_of.push(stretches);
        }
        let mut order: Vec<usize> = (0..places.len()).collect();
        order.sort_by_key(|&s| places[s]);
        let mut rank = vec![0; order.len()];
        for (at, &s) in order.iter().enumerate() {
            rank[s] = at;
        }
        let mut lists: Vec<Vec<Vec<usize>>> = vec![vec![Vec::new(); paints]; order.len()];
        for (paint, stretches) in stretch_of.iter().enumerate() {
            for (t, &s) in stretches.iter().enumerate() {
                lists[rank[s]][paint].push(t * 3);
            }
        }
        let mut remap = vec![u32::MAX; self.points.len()];
        let mut chunks = Vec::with_capacity(order.len());
        for (at, per_paint) in lists.into_iter().enumerate() {
            let (a, u) = places[order[at]];
            let mut chunk = Chunk {
                along: a,
                up: u,
                ..Default::default()
            };
            let mut from: Vec<usize> = Vec::new();
            for (paint, starts) in per_paint.into_iter().enumerate() {
                if starts.is_empty() {
                    continue;
                }
                let tris = &self.triangles[paint];
                let mut corners = Vec::with_capacity(starts.len() * 3);
                for start in starts {
                    for k in 0..3 {
                        let index = tris[start + k] as usize;
                        if remap[index] == u32::MAX {
                            remap[index] = from.len() as u32;
                            from.push(index);
                        }
                        corners.push(remap[index]);
                    }
                }
                chunk.paints.push((paint, corners));
            }
            chunk.vertices = from.iter().map(|&i| self.vertex(i)).collect();
            for &i in &from {
                remap[i] = u32::MAX;
            }
            chunks.push(chunk);
        }
        chunks
    }

    pub fn clear(&mut self) {
        self.points.clear();
        self.normals.clear();
        self.places.clear();
        self.tangents.clear();
        for t in &mut self.triangles {
            t.clear();
        }
    }

    /// `top` is its highest corner's y.
    fn sorted(&self, centre: Vec3, normal: Vec3, top: f32, paint: usize) -> Coated {
        let looking = centre + normal * PROBE;
        if let Some(indoors) = &self.indoors {
            if !self.outdoors && indoors(looking) {
                let into = if self.indoor.is_some() {
                    Target::Indoor
                } else {
                    Target::Own
                };
                let (paint, laid) = match &self.coat {
                    Some(coat) => coat(Bare {
                        looking,
                        normal,
                        paint,
                        top,
                        slim: self.slim,
                    }),
                    None => (paint, SetOut::HERS),
                };
                return Coated { into, paint, laid };
            }
        }
        Coated::own(paint)
    }

    /// Already wound.
    fn add_flat(&mut self, coated: Coated, normal: Vec3, p: [Vec3; 3]) {
        let u = p.map(|p| coated.laid.uv(normal, p));
        self.add(coated.paint, p, [normal; 3], u);
    }

    /// Already wound: a flat face through every point `round` it, its four corners at `turns`.
    fn patch(&mut self, coated: Coated, normal: Vec3, round: &[Vec3], turns: [usize; 4]) {
        let first = self.points.len() as u32;
        let [a, b, c, d] = turns;
        let corners = [a, b, c].map(|turn| round[turn]);
        let (along_u, along_v) = laid_along(corners, corners.map(|p| coated.laid.uv(normal, p)));
        let tangent = tangent(normal, along_u, along_v);
        for &point in round {
            self.points.push(point);
            self.normals.push(normal);
            self.places.push(coated.laid.uv(normal, point));
            self.tangents.push(tangent);
        }
        let triangles = &mut self.triangles[coated.paint];
        let mut triangle = |p, q, r| triangles.extend([p, q, r].map(|at| first + at as u32));
        // Each edge's points go to one off it: a triangle all along an edge would be no triangle.
        let (before_b, after_d) = (b - 1, (d + 1) % round.len());
        for at in b..c {
            triangle(before_b, at, at + 1);
        }
        for at in c..d {
            triangle(after_d, at, at + 1);
        }
        let mut at = after_d;
        while at != before_b {
            let next = (at + 1) % round.len();
            triangle(c, at, next);
            at = next;
        }
    }

    /// Three corners as given, the tangent worked out from their uvs.
    fn add(&mut self, paint: usize, p: [Vec3; 3], n: [Vec3; 3], u: [Vec2; 3]) {
        let (along_u, along_v) = laid_along(p, u);
        let first = self.points.len() as u32;
        self.points.extend_from_slice(&p);
        self.normals.extend_from_slice(&n);
        self.places.extend_from_slice(&u);
        for normal in n {
            self.tangents.push(tangent(normal, along_u, along_v));
        }
        self.triangles[paint].extend_from_slice(&[first, first + 1, first + 2]);
    }

    fn side(&mut self, paint: usize, centre: Vec3, across: Vec3, along: Vec3, facing: Vec3) {
        self.quad(
            paint,
            centre - across - along,
            centre + across - along,
            centre + across + along,
            centre - across + along,
            facing,
        );
    }
}

/// Which way u and v run over a triangle.
fn laid_along(p: [Vec3; 3], u: [Vec2; 3]) -> (Vec3, Vec3) {
    let (one, other) = (p[1] - p[0], p[2] - p[0]);
    let (place_one, place_other) = (u[1] - u[0], u[2] - u[0]);
    let area = place_one.x * place_other.y - place_other.x * place_one.y;
    if area.abs() <= 1e-12 {
        return (BOW, Vec3::Y);
    }
    (
        (one * place_other.y - other * place_one.y) / area,
        (other * place_one.x - one * place_other.x) / area,
    )
}

/// The point of a wall this share along it and this share up it.
fn across(q: [Vec3; 4], upward: bool, along: f32, up: f32) -> Vec3 {
    let [a, b, c, d] = q;
    match upward {
        true => a.lerp(b, along).lerp(d.lerp(c, along), up),
        false => a.lerp(d, along).lerp(b.lerp(c, along), up),
    }
}

/// A cut at `share`, or the one within `margin` of it moved there.
fn cut_to(cuts: &mut Vec<f32>, share: f32, margin: f32) {
    let at = cuts
        .iter()
        .position(|&x| x > share)
        .expect("a cut past the rail");
    let near = match (cuts[at] - share).abs() < (cuts[at - 1] - share).abs() {
        true => at,
        false => at - 1,
    };
    if (cuts[near] - share).abs() < margin && near != 0 && near != cuts.len() - 1 {
        cuts[near] = share;
        return;
    }
    cuts.insert(at, share);
}

/// Sorts the cuts, dropping any within `SEAM_NEAR` of the one before or of the far end.
fn tidy(cuts: &mut Vec<f32>, length: f32) {
    cuts.sort_by(f32::total_cmp);
    let near = SEAM_NEAR / length.max(SEAM_NEAR);
    let mut index = cuts.len().saturating_sub(2);
    while index >= 1 {
        if cuts[index] - cuts[index - 1] < near || cuts[cuts.len() - 1] - cuts[index] < near {
            cuts.remove(index);
        }
        index -= 1;
    }
}

/// The way the paint runs, square to the normal; w the hand of its other axis.
fn tangent(normal: Vec3, along_u: Vec3, along_v: Vec3) -> Vec4 {
    let mut t = along_u - normal * normal.dot(along_u);
    if t.length_squared() < 1e-12 {
        t = normal.cross(if normal.y.abs() > 0.99 {
            STARBOARD
        } else {
            Vec3::Y
        });
    }
    let t = t.normalize();
    let hand = if normal.cross(t).dot(along_v) < 0.0 {
        -1.0
    } else {
        1.0
    };
    t.extend(hand)
}

/// Tangents are the flow (way, m/s), uv foam and choppiness (1 to 2: a front), uv1 waves, depth.
#[derive(Clone, Debug, Default)]
pub struct FloodMesh {
    pub vertices: Vec<DrawVertex>,
    pub indices: Vec<u32>,
    /// What falls from step to step, as a pour's corners are.
    pub falls: (Vec<DrawVertex>, Vec<u32>),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tri(b: &MeshBuilder, t: &[u32]) -> (Vec3, Vec3, Vec3) {
        (
            b.points[t[0] as usize],
            b.points[t[1] as usize],
            b.points[t[2] as usize],
        )
    }

    fn wound_toward(b: &MeshBuilder, paint: usize, facing: Vec3) -> bool {
        b.triangles[paint].as_chunks::<3>().0.iter().all(|t| {
            let (p, q, r) = tri(b, t);
            // Counter-clockwise seen from `facing`: the cross product points to it.
            (q - p).cross(r - p).dot(facing) > 0.0
        })
    }

    #[test]
    fn a_quad_is_wound_to_face_the_way_it_looks_whatever_its_corner_order() {
        for facing in [Vec3::Y, -Vec3::Y] {
            let mut b = MeshBuilder::new(1);
            let far = Vec3::new(1.0, 0.0, 1.0);
            b.quad(0, Vec3::ZERO, Vec3::X, far, Vec3::Z, facing);
            assert_eq!(b.counts(), (4, 2));
            assert!(wound_toward(&b, 0, facing));
            assert!(b.normals.iter().all(|n| *n == facing));
        }
    }

    #[test]
    fn a_box_faces_out_on_every_side() {
        let mut b = MeshBuilder::new(2);
        b.box_topped(0, 1, Vec3::new(-1.0, 0.0, -2.0), Vec3::new(3.0, 1.0, 2.0));
        assert_eq!(b.counts(), (24, 12));
        let centre = Vec3::new(1.0, 0.5, 0.0);
        for paint in 0..2 {
            for t in b.triangles[paint].as_chunks::<3>().0 {
                let (p, q, r) = tri(&b, t);
                let n = (q - p).cross(r - p);
                assert!(n.dot((p + q + r) / 3.0 - centre) > 0.0);
            }
        }
        // The top alone in its own paint.
        assert_eq!(b.triangles[1].len(), 6);
    }

    #[test]
    fn a_deck_is_laid_out_in_metres_along_her() {
        let mut b = MeshBuilder::new(1);
        let y = 2.0;
        b.quad(
            0,
            Vec3::new(0.0, y, 0.0),
            Vec3::new(4.0, y, 0.0),
            Vec3::new(4.0, y, 3.0),
            Vec3::new(0.0, y, 3.0),
            Vec3::Y,
        );
        // u runs along her (x), v across her (z): planks fore and aft.
        let max_u = b.places.iter().map(|p| p.x).fold(f32::MIN, f32::max);
        let max_v = b.places.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        assert_eq!((max_u, max_v), (4.0, 3.0));
        for t in &b.tangents {
            assert!((t.truncate() - Vec3::X).length() < 1e-6);
        }
    }

    #[test]
    fn faces_looking_into_her_go_to_the_indoor_builder_in_their_coat() {
        let far = Vec3::new(1.0, 0.0, 1.0);
        let mut b = MeshBuilder::new(3);
        b.indoor = Some(Box::new(MeshBuilder::new(3)));
        b.indoors = Some(Arc::new(|p: Vec3| p.y > 0.0));
        b.coat = Some(Arc::new(|_| (2, SetOut::HERS)));
        // A floor at 0 looking up into the room: indoors, in its coat. Its underside: out.
        b.sheet(0, 1, [Vec3::ZERO, Vec3::X, far, Vec3::Z], Vec3::Y);
        let indoor = b.indoor.as_ref().unwrap();
        assert_eq!(indoor.counts(), (4, 2));
        assert_eq!(indoor.triangles[2].len(), 6);
        assert_eq!(b.counts(), (4, 2));
        assert_eq!(b.triangles[1].len(), 6);
    }

    #[test]
    fn a_fitted_face_is_cut_on_its_grid_and_merged_where_the_fit_left_it() {
        let mut b = MeshBuilder::new(1);
        // Pull everything past z = 1.6 back to it: the last column of the cut is moved.
        b.fit = Some(Arc::new(|p: Vec3| Vec3::new(p.x, p.y, p.z.min(1.6))));
        b.quad(
            0,
            Vec3::ZERO,
            Vec3::new(0.0, 0.0, 2.0),
            Vec3::new(2.0, 0.0, 2.0),
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::Y,
        );
        // 4 x 4 pieces: three unmoved columns merge, drawn through the last column's four's corners.
        assert_eq!(b.counts().1, 2 + 3 + 4 * 2);
        assert!(wound_toward(&b, 0, Vec3::Y));
        assert!(b.points.iter().all(|p| p.z <= 1.6 + 1e-6));
        assert_eq!(corners_on_edges(&b), 0);
    }

    /// Corners along another triangle's edge and none of its own: daylight pricks in beside each.
    fn corners_on_edges(b: &MeshBuilder) -> usize {
        let mut found = 0;
        for t in b.triangles.iter().flat_map(|t| t.as_chunks::<3>().0) {
            let (p, q, r) = tri(b, t);
            for (from, to) in [(p, q), (q, r), (r, p)] {
                let along = to - from;
                let between = b.points.iter().filter(|&&point| {
                    let share = (point - from).dot(along) / along.length_squared();
                    let off = (from + along * share).distance(point);
                    off < 1e-4 && share > 1e-3 && share < 1.0 - 1e-3
                });
                found += between.count();
            }
        }
        found
    }

    #[test]
    fn a_cut_faces_blocks_are_drawn_through_each_others_corners() {
        let courses = [[0, 0, 1, 1], [0, 1, 1, 1], [1, 1, 1, 0], [0, 0, 0, 0]];
        for turned in [false, true] {
            let mut b = MeshBuilder::new(2);
            b.seams = Some(Arc::new(
                |_: Vec3, _: Vec3, _: Vec3, columns: &mut Vec<f32>, rows: &mut Vec<f32>| {
                    for cuts in [columns, rows] {
                        cuts.extend([0.25, 0.5, 0.75]);
                    }
                },
            ));
            b.indoors = Some(Arc::new(|_| true));
            b.coat = Some(Arc::new(move |bare| {
                let at = bare.looking;
                (courses[at.z as usize][at.x as usize], SetOut::HERS)
            }));
            let (bow, side) = (Vec3::X * 4.0, Vec3::Z * 4.0);
            let (b_at, d_at) = if turned { (side, bow) } else { (bow, side) };
            b.quad(0, Vec3::ZERO, b_at, bow + side, d_at, Vec3::Y);
            assert_eq!(corners_on_edges(&b), 0);
            let area = |paint: usize| {
                assert!(wound_toward(&b, paint, Vec3::Y));
                let each = b.triangles[paint].as_chunks::<3>().0.iter();
                each.map(|t| {
                    let (p, q, r) = tri(&b, t);
                    (q - p).cross(r - p).length() * 0.5
                })
                .sum::<f32>()
            };
            assert!((area(0) - 8.0).abs() < 1e-4 && (area(1) - 8.0).abs() < 1e-4);
        }
    }

    #[test]
    fn a_wall_is_cut_at_its_dado_and_carries_the_rail() {
        let mut b = MeshBuilder::new(3);
        b.dado = Some(Arc::new(|_| 1.0));
        b.dado_rail = Some(Arc::new(|_, _| Some(1)));
        // A room on the wall's side: the dado (under the rail) in paint 2, the rail kept.
        b.indoors = Some(Arc::new(|_| true));
        b.coat = Some(Arc::new(|Bare { paint, top, .. }| {
            let under = paint == 0 && top <= 1.0 + 1e-4;
            (if under { 2 } else { paint }, SetOut::HERS)
        }));
        // A wall 3 m long, 2.5 m high, looking toward -z.
        b.quad(
            0,
            Vec3::ZERO,
            Vec3::new(3.0, 0.0, 0.0),
            Vec3::new(3.0, 2.5, 0.0),
            Vec3::new(0.0, 2.5, 0.0),
            -Vec3::Z,
        );
        // Two pieces, under the rail and over it; then the rail's five facets and its caps.
        assert_eq!(b.triangles[0].len() / 3, 2);
        assert_eq!(b.triangles[2].len() / 3, 2);
        assert_eq!(b.triangles[1].len() / 3, 5 * 2 + 2 * 5);
        assert!(b.points.iter().any(|p| (p.y - 1.0).abs() < 1e-6));
    }

    #[test]
    fn chunks_hold_every_triangle_once_in_stretches_along_her() {
        let mut b = MeshBuilder::new(2);
        for k in 0..10 {
            let x = k as f32 * 3.0;
            b.box_topped(0, 1, Vec3::new(x, 0.0, 0.0), Vec3::new(x + 1.0, 1.0, 1.0));
        }
        let chunks = b.to_chunks(8.0, 3.0);
        let along: Vec<i32> = chunks.iter().map(|c| c.along).collect();
        assert_eq!(along, vec![0, 1, 2, 3]);
        let total: usize = chunks
            .iter()
            .flat_map(|c| &c.paints)
            .map(|(_, t)| t.len() / 3)
            .sum();
        assert_eq!(total, b.counts().1);
        for c in &chunks {
            for (_, t) in &c.paints {
                assert!(t.iter().all(|&i| (i as usize) < c.vertices.len()));
            }
        }
    }

    #[test]
    fn a_rod_and_a_cylinder_face_out() {
        let mut b = MeshBuilder::new(1);
        b.rod(0, Vec3::ZERO, Vec3::new(0.0, 2.0, 0.0), 0.1, 8);
        b.cylinder(0, Vec3::new(5.0, 0.0, 0.0), 0.5, 1.0, 12, false);
        for t in b.triangles[0].as_chunks::<3>().0 {
            let (p, q, r) = tri(&b, t);
            let n = (q - p).cross(r - p);
            let mid = (p + q + r) / 3.0;
            let x = if mid.x > 2.5 { 5.0 } else { 0.0 };
            let out = mid - Vec3::new(x, mid.y, 0.0);
            // Sides face away from their axis; a cylinder's cap faces up.
            assert!(n.dot(out) > 0.0 || n.y > 0.0, "{mid:?}");
        }
    }
}
