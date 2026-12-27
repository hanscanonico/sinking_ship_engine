//! Her shell lofted section to section, keel to sheer, stern and deck plating (ADR 0041, 0038).

use crate::axes;
use crate::axes::BOW;
use crate::bulwark;
use crate::hull_shape::{self, along, length, shares, HullShape};
use crate::livery::WhiteLine;
use crate::mesh_builder::MeshBuilder;
use crate::paint::ShipPaint;
use crate::ship_drawing;
use crate::ship_looks;
use crate::stair_steps::is_deck;
use glam::{Vec2 as GVec2, Vec3};
use sim::rect2::Rect2;
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::vec2::Vec2;
use sim::vec3::Vec3 as SimVec3;

/// A sheer this much higher than the next section's is a step.
pub const STEP: f64 = 0.05;

pub const BOOT_ABOVE: f64 = 0.35;

/// A deck's plating lies this far under its planks' top.
pub(crate) const PLATE_DROP: f64 = 0.011;

pub(crate) const PLATE_STEP: f64 = 0.5;

/// A deck over her `white_above`: her houses' white over it (Godot's OPEN_ROOM_HEIGHT).
pub(crate) const SUPERSTRUCTURE: f64 = 2.5;

/// Far along `u`, so a livery's lettering on her sides never falls on her flat stern (ADR 0038).
pub const TRANSOM_U: f32 = 1000.0;

/// A deck this near her sheer covers her there: no lid.
pub(crate) const LID_SLACK: f64 = 0.35;

pub(crate) const GAP_LEAST: f64 = 0.01;

/// Share of her breadth a section's floor crosses her boot line at and is flat (`level`).
const FLOOR_BROAD: f64 = 0.5;
/// How far over her boot line such a floor may stand and still wear her bottom's paint.
const FLOOR_RISE: f64 = 0.12;

/// How far short of her end a deck may stop and still be hers there (`run_out`).
const END_SHORT: f64 = 1.0;

/// A side no higher than this over her highest deck is a bulwark, not a space to close over.
pub const BULWARK: f64 = 1.3;

/// A step of her sheer this high is a deck's; how far in a wall may end that it is plated to.
const RETURN_LEAST: f64 = 0.9;
const RETURN_REACH: f64 = 1.0;
/// Its edge stands so far inside her shell, and inside a bulwark on it.
const RETURN_IN: f64 = 0.03;
/// Its edge's paint over its white.
const RETURN_SKIN: f64 = 0.006;
/// How far short of the step that wall may stop, up and down.
const RETURN_SLACK: f64 = 0.7;
/// A wall thinner along her than this stands across her.
const RETURN_WALL: f64 = 0.35;

/// Past the plate's thickness a deck is brought in by (ShipDrawing.ShellInset), under its edge.
pub(crate) const SEAM: f64 = ship_drawing::SHELL_INSET as f64 + 0.02;

pub fn draw(mesh: &mut MeshBuilder, layout: &ShipLayout, shape: &HullShape) {
    into(mesh, layout, shape, 0, 1, 1, true);
}

/// Only stations `from_share` of so many shares, stern and plating if told: a BodyRun's part.
pub fn into(
    mesh: &mut MeshBuilder,
    layout: &ShipLayout,
    shape: &HullShape,
    from_share: usize,
    to_share: usize,
    shares: usize,
    rest: bool,
) {
    let structure = layout
        .structure
        .as_ref()
        .expect("a layout with a structure");
    let stations = &shape.stations;
    let lines = &shape.lines;
    let boot = structure.waterline_y + BOOT_ABOVE;
    let cuts = Cuts::of(layout, boot, structure.waterline_y);
    let seams = Seams::of(shape, cuts);
    let lofts = stations.len().saturating_sub(1);
    let first = lofts * from_share / shares;
    let last = lofts * to_share / shares;
    let mut station = first;
    while station < last && station + 1 < stations.len() {
        let aft = stations[station];
        let fore = stations[station + 1];
        let mut tops = [[Vec3::ZERO; 2]; 2];
        for side in 0..2 {
            let aft_line = &lines[side][station];
            let fore_line = &lines[side][station + 1];
            let strip = Strip::new((aft, aft_line), (fore, fore_line), cuts);
            let (aft_below, fore_below) = (&strip.aft_below, &strip.fore_below);
            let aft_ring = seams.held(station, side, &strip.aft);
            let fore_ring = seams.held(station + 1, side, &strip.fore);
            let [aft_from, fore_from] =
                [&strip.aft, &strip.fore].map(|ring| strip.foot_v(ring, boot));
            let aft_skin = Skin::new(shape, side, station, aft, &aft_ring, aft_from)
                .seamed(&seams, side, station, aft, &aft_ring);
            let fore_skin = Skin::new(shape, side, station + 1, fore, &fore_ring, fore_from)
                .seamed(&seams, side, station + 1, fore, &fore_ring);
            loft(mesh, &aft_skin, &fore_skin, &strip.rows, boot);
            tops[side] = [
                aft_skin.points[aft_ring.len() - 1],
                fore_skin.points[fore_ring.len() - 1],
            ];
            let halfway = (aft + fore) * 0.5;
            if let Some(Over {
                rows,
                ring,
                halfway: cut,
            }) = &strip.over[0]
            {
                let ring = seams.held(station, side, ring);
                let girth = aft_from + length(aft_below);
                loft(
                    mesh,
                    &Skin::new(shape, side, station, aft, &ring, girth)
                        .seamed(&seams, side, station, aft, &ring),
                    &Skin::new(shape, side, station, halfway, cut, girth),
                    rows,
                    boot,
                );
            }

            if let Some(Over {
                rows,
                ring,
                halfway: cut,
            }) = &strip.over[1]
            {
                let ring = seams.held(station + 1, side, ring);
                let girth = fore_from + length(fore_below);
                loft(
                    mesh,
                    &Skin::new(shape, side, station + 1, halfway, cut, girth),
                    &Skin::new(shape, side, station + 1, fore, &ring, girth).seamed(
                        &seams,
                        side,
                        station + 1,
                        fore,
                        &ring,
                    ),
                    rows,
                    boot,
                );
            }
        }

        lid(
            mesh,
            layout,
            shape,
            (aft + fore) * 0.5,
            [tops[1][0], tops[0][0], tops[0][1], tops[1][1]],
        );
        station += 1;
    }

    if !rest {
        return;
    }

    // Flat across her stern where she does not round in; open where her hull parted (TornAft).
    let transom = cuts.paints(stations[0], f64::NEG_INFINITY);
    let (rows, starboard_ring, port_ring) =
        rings((&lines[0][0], &transom), (&lines[1][0], &transom));
    let paints: Vec<ShipPaint> = rows
        .iter()
        .flat_map(|&(count, paint)| std::iter::repeat_n(paint, count))
        .collect();
    let mut point = 0;
    while point + 1 < starboard_ring.len() && !shape.torn_aft {
        let paint = paints[point];
        let [a, b, c, d] = [
            axes::point_of(stations[0], port_ring[point].y, port_ring[point].x),
            axes::point_of(
                stations[0],
                starboard_ring[point].y,
                starboard_ring[point].x,
            ),
            axes::point_of(
                stations[0],
                starboard_ring[point + 1].y,
                starboard_ring[point + 1].x,
            ),
            axes::point_of(stations[0], port_ring[point + 1].y, port_ring[point + 1].x),
        ];
        let place = |p: Vec3| GVec2::new(p.z + TRANSOM_U, p.y - boot as f32);
        let facing = |ring: &[Vec2], side: usize, up: usize| {
            let facing = seams.facing(0, side, ring[point + up]);
            facing.map_or(-BOW, |facing| facing[1 - up])
        };
        // Port then starboard, at the plate's foot and at its head.
        let [foot, head] = [0, 1].map(|up| {
            [(&port_ring, 1), (&starboard_ring, 0)].map(|(ring, side)| facing(ring, side, up))
        });
        mesh.with_outdoors(true, |mesh| {
            for (points, facings) in [
                ([a, b, c], [foot[0], foot[1], head[1]]),
                ([a, c, d], [foot[0], head[1], head[0]]),
            ] {
                mesh.curved(paint.index(), points, facings, points.map(place));
            }
        });
        mesh.quad(ShipPaint::Ceiling.index(), a, b, c, d, BOW);
        point += 1;
    }

    plating(mesh, layout, shape);
    if bulwark::has_teak_rails(layout) {
        returns(mesh, layout, shape, cuts);
    }
}

/// Where her side steps a deck down, plated in from her shell to the wall that ends there.
fn returns(mesh: &mut MeshBuilder, layout: &ShipLayout, shape: &HullShape, cuts: Cuts) {
    for fore in 1..shape.stations.len() {
        let x = (shape.stations[fore - 1] + shape.stations[fore]) * 0.5;
        for (lines, way) in shape.lines.iter().zip([1.0, -1.0]) {
            let [aft, fore] = [fore - 1, fore].map(|at| lines[at][lines[at].len() - 1]);
            let (low, high) = if aft.y < fore.y {
                (aft, fore)
            } else {
                (fore, aft)
            };
            if high.y - low.y < RETURN_LEAST {
                continue;
            }
            let side = high.x.abs().min(low.x.abs()) - RETURN_IN;
            let outer = |area: Rect2| (area.end().y * way).max(area.position.y * way);
            let wall = layout
                .blockers
                .iter()
                .filter(|b| b.shape == BlockerShape::Box)
                .filter(|b| b.bottom < low.y + RETURN_SLACK && b.top > high.y - RETURN_SLACK)
                .map(|b| b.area)
                .filter(|area| (area.position.x - 0.12..area.end().x + 0.12).contains(&x))
                .filter(|area| (side - RETURN_REACH..side - 0.02).contains(&outer(*area)))
                .min_by(|a, b| outer(*a).total_cmp(&outer(*b)));
            let Some(wall) = wall else {
                continue;
            };
            let (from, to) = if wall.size.x < RETURN_WALL {
                (wall.position.x, wall.end().x)
            } else {
                (x - 0.04, x + 0.04)
            };
            let (inner, rim) = ((outer(wall) - 0.01) * way, side * way);
            mesh.cuboid(
                ShipPaint::House.index(),
                axes::point_of(from, low.y, inner.min(rim)),
                axes::point_of(to, high.y, inner.max(rim)),
            );
            // Its edge shows between her shell and a bulwark's end: in her side's paints.
            let ends = [from, to].map(|x| cuts.paints(x, high.y));
            for row in 0..ends[0].len() - 1 {
                let paint = ends[0][row].1;
                let [foot, head] = [row, row + 1]
                    .map(|at| [0, 1].map(|end: usize| ends[end][at].0.clamp(low.y, high.y)));
                if head[0] - foot[0] < GAP_LEAST {
                    continue;
                }
                let corners = [
                    (from, foot[0]),
                    (to, foot[1]),
                    (to, head[1]),
                    (from, head[0]),
                ];
                let points = corners.map(|(x, y)| axes::point_of(x, y, rim + RETURN_SKIN * way));
                let places = corners
                    .map(|(x, y)| GVec2::new(shape.paint_u(x) as f32, (y - cuts.boot) as f32));
                let out = [axes::STARBOARD * way as f32; 3];
                mesh.with_outdoors(true, |mesh| {
                    for half in [[0, 1, 2], [0, 2, 3]] {
                        let points = half.map(|at| points[at]);
                        mesh.curved(paint.index(), points, out, half.map(|at| places[at]));
                    }
                });
            }
        }
    }
}

/// Where a station's ring is cut into rows, each a paint of its own.
#[derive(Clone, Copy)]
struct Cuts {
    boot: f64,
    white: f64,
    waterline: f64,
    line: Option<WhiteLine>,
    /// Her sections are her builders' own: two that turn at one height share a knuckle.
    drawn: bool,
}

/// Up a ring from her keel: each paint and the height it starts at.
type Paints = Vec<(f64, ShipPaint)>;

/// Each row's paint and how many plates it is high.
type Rows = Vec<(usize, ShipPaint)>;

impl Cuts {
    fn of(layout: &ShipLayout, boot: f64, waterline: f64) -> Cuts {
        let looks = ship_looks::of(&layout.resource_name);
        Cuts {
            boot,
            white: layout.white_above,
            waterline,
            line: looks.scheme.white_line,
            drawn: looks.stern_frame.is_some(),
        }
    }

    /// Over her white where her side stands a deck higher still: her superstructure's.
    fn houses(self, top: f64) -> bool {
        self.white.is_finite() && self.white > self.boot && top >= self.white + SUPERSTRUCTURE
    }

    fn paints(self, x: f64, top: f64) -> Paints {
        let mut paints = vec![
            (f64::NEG_INFINITY, ShipPaint::HullBottom),
            (self.boot, ShipPaint::Hull),
        ];
        if let Some(line) = self.line {
            let white = self.waterline + line.over_water(x);
            paints.push((white - line.gilt, ShipPaint::Gilt));
            paints.push((white, ShipPaint::House));
        } else if self.houses(top) {
            paints.push((self.white, ShipPaint::House));
        }
        paints
    }

    /// Two stations' paints, cut again at each knuckle they share, which is else drawn in teeth.
    fn pair(self, aft: (f64, &[Vec2]), fore: (f64, &[Vec2]), top: f64) -> [Paints; 2] {
        let mut paints = [aft.0, fore.0].map(|x| self.paints(x, top));
        if !self.drawn {
            return paints;
        }
        for turn in knuckles(aft.1) {
            let same = |other: &f64| (other - turn).abs() < hull_shape::LEVEL;
            let Some(other) = knuckles(fore.1).find(same) else {
                continue;
            };
            let turns = [turn, other];
            let rows = [0, 1].map(|end| {
                let under = |&(foot, _): &(f64, ShipPaint)| foot < turns[end] - hull_shape::LEVEL;
                let clear =
                    |&(foot, _): &(f64, ShipPaint)| (foot - turns[end]).abs() > hull_shape::LEVEL;
                let row = paints[end].iter().take_while(|paint| under(paint)).count();
                paints[end].iter().all(clear).then_some(row)
            });
            if let [Some(row), Some(other)] = rows {
                if row == other {
                    for (paints, turn) in paints.iter_mut().zip(turns) {
                        paints.insert(row, (turn, paints[row - 1].1));
                    }
                }
            }
        }
        paints
    }
}

/// The heights a line turns at between its ends.
fn knuckles(line: &[Vec2]) -> impl Iterator<Item = f64> + '_ {
    let ends = line.len().saturating_sub(1);
    line.iter().take(ends).skip(1).map(|point| point.y)
}

/// A line standing over the next station's sheer by a step, drawn halfway there.
struct Over {
    rows: Rows,
    ring: Vec<Vec2>,
    halfway: Vec<Vec2>,
}

/// One side between two stations: its rings up to the lower sheer, and a higher sheer's own.
struct Strip {
    rows: Rows,
    aft: Vec<Vec2>,
    fore: Vec<Vec2>,
    aft_below: Vec<Vec2>,
    fore_below: Vec<Vec2>,
    /// Aft, fore.
    over: [Option<Over>; 2],
}

impl Strip {
    fn new(aft: (f64, &[Vec2]), fore: (f64, &[Vec2]), cuts: Cuts) -> Strip {
        let (aft_x, aft_line) = aft;
        let (fore_x, fore_line) = fore;
        let aft_top = aft_line[aft_line.len() - 1].y;
        let fore_top = fore_line[fore_line.len() - 1].y;
        let shared = aft_top.min(fore_top);
        let (aft_below, fore_below) = (below(aft_line, shared), below(fore_line, shared));
        let [aft_paints, fore_paints] =
            cuts.pair((aft_x, &aft_below), (fore_x, &fore_below), shared);
        let (rows, aft, fore) = rings((&aft_below, &aft_paints), (&fore_below, &fore_paints));
        let halfway = (aft_x + fore_x) * 0.5;
        let ends = [(aft_x, aft_line, aft_top), (fore_x, fore_line, fore_top)];
        let over = ends.map(|(x, line, top)| {
            (top > shared + STEP).then(|| {
                let over = above(line, shared);
                let (rows, ring, halfway) = rings(
                    (&over, &cuts.paints(x, top)),
                    (&over, &cuts.paints(halfway, top)),
                );
                Over {
                    rows,
                    ring,
                    halfway,
                }
            })
        });
        Strip {
            rows,
            aft,
            fore,
            aft_below,
            fore_below,
            over,
        }
    }

    /// As `foot_v`, down from where this strip's bottom paint ends on the ring.
    fn foot_v(&self, ring: &[Vec2], boot: f64) -> f64 {
        let bottom = self.rows.iter();
        let bottom = bottom.take_while(|(_, paint)| *paint == ShipPaint::HullBottom);
        let count: usize = bottom.map(|(count, _)| count).sum();
        let under = length(&ring[..=count]);
        if under > 0.0 {
            -under
        } else {
            foot_v(ring, boot)
        }
    }
}

/// Points nearer than this on a station's line are one.
const SAME_POINT: f64 = 1e-6;

/// A point this near an edge's line is on it: a ring may round a corner by a hair's breadth.
const ON_EDGE: f64 = 5e-4;

/// Cosines between plates that meet: a knuckle under the first, one curve over the second.
const CREASE: [f32; 2] = [0.5, 0.94];

/// Every point a strip stands on each station's line, per side (ADR 0200).
#[derive(Clone, Default)]
struct Seam {
    points: Vec<Vec2>,
    /// Out of the plates under each of them and of those over it; none, as `Skin::new` has it.
    facings: Vec<Option<[Vec3; 2]>>,
}

struct Seams(Vec<[Seam; 2]>);

/// Where along a row's edge a corner stands: its plates are over a foot and under a head.
#[derive(Clone, Copy)]
enum On {
    Foot,
    Between,
    Head,
}

impl Seams {
    fn of(shape: &HullShape, cuts: Cuts) -> Seams {
        let mut seams = Seams(vec![Default::default(); shape.stations.len()]);
        let mut strips = Vec::new();
        for station in 0..shape.stations.len().saturating_sub(1) {
            for side in 0..2 {
                let lines = &shape.lines[side];
                let strip = Strip::new(
                    (shape.stations[station], &lines[station]),
                    (shape.stations[station + 1], &lines[station + 1]),
                    cuts,
                );
                let ends = [
                    (station, &strip.aft, &strip.over[0]),
                    (station + 1, &strip.fore, &strip.over[1]),
                ];
                for (at, ring, over) in ends {
                    let over = over.iter().flat_map(|over| &over.ring);
                    for &point in ring.iter().chain(over) {
                        let known = &mut seams.0[at][side].points;
                        if !known
                            .iter()
                            .any(|held| held.distance_to(point) < SAME_POINT)
                        {
                            known.push(point);
                        }
                    }
                }
                strips.push((station, side, strip));
            }
        }
        if cuts.drawn {
            seams.faced(shape, &strips);
        }
        seams
    }

    /// Each point's facings, by how her plates that meet there stand and how wide each is there.
    fn faced(&mut self, shape: &HullShape, strips: &[(usize, usize, Strip)]) {
        let mut sums: Vec<[Vec<[Vec3; 2]>; 2]> = self
            .0
            .iter()
            .map(|sides| [0, 1].map(|side| vec![[Vec3::ZERO; 2]; sides[side].points.len()]))
            .collect();
        for (station, side, strip) in strips {
            let ends = [(*station, &strip.aft), (station + 1, &strip.fore)];
            let rings = ends.map(|(at, ring)| self.held(at, *side, ring));
            for row in 0..rings[0].len().saturating_sub(1) {
                let edges = [0, 1].map(|end| {
                    let ring = &rings[end];
                    self.edge(shape, ends[end].0, *side, ring[row], ring[row + 1])
                });
                for plate in plates(&edges[0], &edges[1]) {
                    let [a, b, c] = plate.map(|(_, _, _, point)| point);
                    let way = if *side == 0 { 1.0 } else { -1.0 };
                    let out = ((b - a).cross(c - a) * way).normalize_or_zero();
                    let angles = [(a, b, c), (b, c, a), (c, a, b)]
                        .map(|(at, to, too)| (to - at).angle_between(too - at));
                    for ((at, index, on, _), angle) in plate.into_iter().zip(angles) {
                        let sum = &mut sums[at][*side][index];
                        let share = if angle.is_finite() { angle } else { 0.0 };
                        if !matches!(on, On::Foot) {
                            sum[0] += out * share;
                        }
                        if !matches!(on, On::Head) {
                            sum[1] += out * share;
                        }
                    }
                }
            }
        }
        // The flat plate across her stern meets her sides too, over its foot and under its head.
        if let (Some(sides), Some(sums), false) = (self.0.first(), sums.first_mut(), shape.torn_aft)
        {
            for (seam, sums) in sides.iter().zip(sums) {
                let heights = || seam.points.iter().map(|point| point.y);
                let (foot, head) = (
                    heights().fold(f64::INFINITY, f64::min),
                    heights().fold(f64::NEG_INFINITY, f64::max),
                );
                for (point, sum) in seam.points.iter().zip(sums) {
                    let square = -BOW * std::f32::consts::FRAC_PI_2;
                    if point.x.abs() > hull_shape::LEVEL && point.y > foot + hull_shape::LEVEL {
                        sum[0] += square;
                    }
                    if point.x.abs() > hull_shape::LEVEL && point.y < head - hull_shape::LEVEL {
                        sum[1] += square;
                    }
                }
            }
        }
        for (sides, sums) in self.0.iter_mut().zip(sums) {
            for (seam, sums) in sides.iter_mut().zip(sums) {
                let points = seam.points.iter().zip(sums);
                seam.facings = points.map(|(&at, sums)| faced(at, sums)).collect();
            }
        }
    }

    /// A row's edge on a station's line, foot to head: (station, its point there, where on it).
    fn edge(
        &self,
        shape: &HullShape,
        station: usize,
        side: usize,
        from: Vec2,
        to: Vec2,
    ) -> Vec<(usize, usize, On, Vec3)> {
        let known = &self.0[station][side].points;
        let corner = |at: Vec2, on: On| {
            let same = |held: &Vec2| held.distance_to(at) < SAME_POINT;
            let index = known.iter().position(same).expect("a seam's own point");
            let point = axes::point_of(shape.stations[station], at.y, at.x);
            (station, index, on, point)
        };
        let between = self.between(station, side, from, to);
        std::iter::once(corner(from, On::Foot))
            .chain(between.into_iter().map(|at| corner(at, On::Between)))
            .chain(std::iter::once(corner(to, On::Head)))
            .collect()
    }

    fn facing(&self, station: usize, side: usize, point: Vec2) -> Option<[Vec3; 2]> {
        let seam = &self.0[station][side];
        let at = seam
            .points
            .iter()
            .position(|held| held.distance_to(point) < SAME_POINT)?;
        seam.facings.get(at).copied().flatten()
    }

    /// A ring's points as the seam holds them: the same numbers in every strip.
    fn held(&self, station: usize, side: usize, ring: &[Vec2]) -> Vec<Vec2> {
        let known = &self.0[station][side].points;
        let held = |point: Vec2| {
            let same = |held: &&Vec2| held.distance_to(point) < SAME_POINT;
            known.iter().find(same).copied().unwrap_or(point)
        };
        ring.iter().copied().map(held).collect()
    }

    /// The seam's points strictly between two of a ring's, in their order from the first.
    fn between(&self, station: usize, side: usize, from: Vec2, to: Vec2) -> Vec<Vec2> {
        let edge = to - from;
        let span = edge.length();
        let on_edge = |point: &Vec2| {
            let off = *point - from;
            let along = off.dot(edge) / span;
            let aside = (off.x * edge.y - off.y * edge.x) / span;
            along > SAME_POINT && along < span - SAME_POINT && aside.abs() < ON_EDGE
        };
        let mut found: Vec<Vec2> = self.0[station][side]
            .points
            .iter()
            .copied()
            .filter(on_edge)
            .collect();
        found.sort_by(|a, b| a.distance_to(from).total_cmp(&b.distance_to(from)));
        found
    }
}

#[derive(Clone, Copy)]
struct Corner {
    point: Vec3,
    normal: Vec3,
    place: GVec2,
}

/// What a point's plates face, under it and over it: as one but at a knuckle; her two sides meet.
fn faced(at: Vec2, sums: [Vec3; 2]) -> Option<[Vec3; 2]> {
    let whole = |sum: Vec3| {
        let mut out = sum.normalize_or_zero();
        if at.x.abs() < hull_shape::LEVEL && 1.0 - 2.0 * out.z * out.z > CREASE[0] {
            out.z = 0.0;
        }
        out.normalize_or_zero()
    };
    let [under, over] = sums.map(whole);
    match (under == Vec3::ZERO, over == Vec3::ZERO) {
        (true, true) => None,
        (true, false) => Some([over; 2]),
        (false, true) => Some([under; 2]),
        _ => {
            let [knuckle, curve] = CREASE;
            let share = ((under.dot(over) - knuckle) / (curve - knuckle)).clamp(0.0, 1.0);
            let one = whole(sums[0] + sums[1]);
            Some([under, over].map(|own| own.lerp(one, share).normalize_or_zero()))
        }
    }
}

/// The plates between a row's two edges: from its aft foot, then to its fore head.
fn plates<T: Copy>(aft: &[T], fore: &[T]) -> Vec<[T; 3]> {
    let (low, high) = (aft[0], fore[fore.len() - 1]);
    let fore = fore.windows(2).map(|pair| [low, pair[0], pair[1]]);
    let aft = aft.windows(2).map(|pair| [pair[0], high, pair[1]]);
    fore.chain(aft).collect()
}

/// v runs round her girth from her boot line, at v = 0 on every ship (ADR 0026, 0041).
struct Skin {
    points: Vec<Vec3>,
    /// As the head of the plates under each, and as the foot of those over it.
    normals: Vec<[Vec3; 2]>,
    places: Vec<GVec2>,
    /// Per row, the corners other strips stand between this ring's point and its next.
    between: Vec<Vec<Corner>>,
}

impl Skin {
    fn new(
        shape: &HullShape,
        side: usize,
        station: usize,
        x: f64,
        ring: &[Vec2],
        mut girth: f64,
    ) -> Skin {
        let way = if side == 0 { 1.0 } else { -1.0 };
        let lines = &shape.lines[side];
        let before = station.saturating_sub(1);
        let after = (station + 1).min(lines.len() - 1);
        let span = shape.stations[after] - shape.stations[before];
        let mut skin = Skin {
            points: Vec::with_capacity(ring.len()),
            normals: Vec::with_capacity(ring.len()),
            places: Vec::with_capacity(ring.len()),
            between: Vec::new(),
        };
        for point in 0..ring.len() {
            let at = ring[point];
            if point > 0 {
                girth += at.distance_to(ring[point - 1]);
            }

            let run = ring[(point + 1).min(ring.len() - 1)] - ring[point.saturating_sub(1)];
            let length = run.length();
            let outward = if length > 1e-9 {
                Vec2::new(run.y, -run.x) * (way / length)
            } else {
                Vec2::new(way, 0.0)
            };
            let own = at.x.abs();
            let aft = HullShape::at(&lines[before], at.y, way);
            let fore = HullShape::at(&lines[after], at.y, way);
            let lean = if span > 0.0 {
                ((if fore.is_nan() { own } else { fore }) - (if aft.is_nan() { own } else { aft }))
                    / span
            } else {
                0.0
            };
            let normal = SimVec3::new(-lean * outward.x.abs(), outward.y, outward.x);
            skin.points.push(axes::point_of(x, at.y, at.x));
            skin.normals.push([axes::point(normal).normalize(); 2]);
            skin.places
                .push(GVec2::new(shape.paint_u(x) as f32, girth as f32));
        }
        skin
    }

    /// Given every corner its station's seam holds along it, shaded as its own surface there.
    fn seamed(mut self, seams: &Seams, side: usize, station: usize, x: f64, ring: &[Vec2]) -> Skin {
        for (normal, &at) in self.normals.iter_mut().zip(ring) {
            *normal = seams.facing(station, side, at).unwrap_or(*normal);
        }
        let corners = |row: usize| -> Vec<Corner> {
            let (from, to) = (ring[row], ring[row + 1]);
            let span = from.distance_to(to);
            let corner = |at: Vec2| {
                let share = (at.distance_to(from) / span) as f32;
                let between = self.normals[row][1].lerp(self.normals[row + 1][0], share);
                Corner {
                    point: axes::point_of(x, at.y, at.x),
                    normal: seams
                        .facing(station, side, at)
                        .map_or_else(|| between.normalize(), |[_, over]| over),
                    place: self.places[row].lerp(self.places[row + 1], share),
                }
            };
            let between = seams.between(station, side, from, to);
            between.into_iter().map(corner).collect()
        };
        self.between = (0..ring.len().saturating_sub(1)).map(corners).collect();
        self
    }

    /// `over`: 1 as the foot of the plates over it, 0 as the head of those under it.
    fn corner(&self, at: usize, over: usize) -> Corner {
        Corner {
            point: self.points[at],
            normal: self.normals[at][over],
            place: self.places[at],
        }
    }

    /// A row's edge on this ring, end to end, through the seam's corners along it.
    fn edge(&self, row: usize) -> Vec<Corner> {
        let between = self.between.get(row).map_or(&[][..], Vec::as_slice);
        let mut edge = Vec::with_capacity(between.len() + 2);
        edge.push(self.corner(row, 1));
        edge.extend_from_slice(between);
        edge.push(self.corner(row + 1, 0));
        edge
    }
}

fn crossing(under: Vec2, over: Vec2, height: f64) -> Vec2 {
    under + (over - under) * ((height - under.y) / (over.y - under.y))
}

fn below(line: &[Vec2], height: f64) -> Vec<Vec2> {
    let mut kept = vec![line[0]];
    for index in 1..line.len() {
        if line[index].y > height + hull_shape::LEVEL {
            let under = line[index - 1];
            if line[index].y > under.y {
                kept.push(crossing(under, line[index], height));
            }
            break;
        }
        kept.push(line[index]);
    }
    kept
}

fn above(line: &[Vec2], height: f64) -> Vec<Vec2> {
    let mut kept = Vec::new();
    for index in 1..line.len() {
        if line[index].y <= height + hull_shape::LEVEL {
            continue;
        }
        if kept.is_empty() {
            let under = line[index - 1];
            kept.push(if line[index].y > under.y {
                crossing(under, line[index], height)
            } else {
                under
            });
        }
        kept.push(line[index]);
    }
    kept
}

/// Each ring, in (z, y), keeps every corner of its own line, each paint's foot a row's.
fn rings(aft: (&[Vec2], &Paints), fore: (&[Vec2], &Paints)) -> (Rows, Vec<Vec2>, Vec<Vec2>) {
    let parts = |(line, paints): (&[Vec2], &Paints)| -> Vec<Vec<Vec2>> {
        let mut parts = Vec::with_capacity(paints.len());
        let mut rest = line.to_vec();
        for &(height, _) in &paints[1..] {
            let (under, over) = split(&rest, height);
            parts.push(under);
            rest = over;
        }
        parts.push(rest);
        parts
    };
    let (mut aft_parts, mut fore_parts) = (parts(aft), parts(fore));
    level(&mut aft_parts, &fore_parts);
    level(&mut fore_parts, &aft_parts);
    let mut rows = Vec::with_capacity(aft_parts.len());
    let mut aft_points = vec![aft.0[0]];
    let mut fore_points = vec![fore.0[0]];
    for ((aft, fore), &(_, paint)) in aft_parts.iter().zip(&fore_parts).zip(aft.1) {
        if aft.len() < 2 && fore.len() < 2 {
            continue;
        }
        let shares = shares(aft, fore);
        rows.push((shares.len() - 1, paint));
        for &share in &shares[1..] {
            aft_points.push(along(aft, share));
            fore_points.push(along(fore, share));
        }
    }
    (rows, aft_points, fore_points)
}

/// A flat floor rising out of the lowest paint keeps its share of it, or it lofts up her side.
fn level(parts: &mut [Vec<Vec2>], other: &[Vec<Vec2>]) {
    if parts.len() < 2 || parts[0].len() > 1 || other[0].len() < 2 {
        return;
    }
    // Her boot line, where the other's bottom paint ends.
    let boot = other[0][other[0].len() - 1].y;
    if parts[0][0].y - boot > FLOOR_RISE {
        return;
    }
    let reach = |parts: &[Vec<Vec2>]| parts.iter().map(|part| length(part)).sum::<f64>();
    let floor = other[0][other[0].len() - 1].x.abs();
    let broadest = other.iter().flatten().map(|point| point.x.abs());
    if floor < FLOOR_BROAD * broadest.fold(0.0, f64::max) {
        return;
    }
    let up = reach(parts) * length(&other[0]) / reach(other);
    if up < length(&parts[1]) {
        let (under, over) = parted(&parts[1], up);
        parts[0] = under;
        parts[1] = over;
    }
}

/// A line in two, so far along it.
fn parted(line: &[Vec2], reach: f64) -> (Vec<Vec2>, Vec<Vec2>) {
    let mut gone = 0.0;
    let kept = line.windows(2).take_while(|span| {
        gone += span[1].distance_to(span[0]);
        gone < reach
    });
    let kept = kept.count() + 1;
    let at = along(line, reach / length(line));
    let mut under = line[..kept].to_vec();
    under.push(at);
    let mut over = vec![at];
    over.extend_from_slice(&line[kept..]);
    (under, over)
}

fn split(line: &[Vec2], boot: f64) -> (Vec<Vec2>, Vec<Vec2>) {
    let mut under = below(line, boot);
    let mut over = above(line, boot);
    if over.is_empty() {
        over = vec![under[under.len() - 1]];
    }
    if line[0].y > boot {
        under = vec![line[0]];
        over = line.to_vec();
    }
    (under, over)
}

fn boot_girth(line: &[Vec2], boot: f64) -> f64 {
    length(&split(line, boot).0)
}

/// Its girth down from her boot line, or how high it stands over that: one from station to station.
fn foot_v(line: &[Vec2], boot: f64) -> f64 {
    if line[0].y > boot {
        line[0].y - boot
    } else {
        -boot_girth(line, boot)
    }
}

/// The v her paint has at a height up her side, as `into` lays it; `way` 1 starboard, -1 port.
pub fn paint_v(shape: &HullShape, x: f64, y: f64, way: i32, boot: f64) -> f64 {
    let fore = shape.fore(x);
    let (from, to) = (shape.stations[fore - 1], shape.stations[fore]);
    let lines = &shape.lines[usize::from(way < 0)];
    let ends = [&lines[fore - 1], &lines[fore]];
    let [aft_v, fore_v] = ends.map(|line| foot_v(line, boot) + length(&below(line, y)));
    let share = if to > from {
        ((x - from) / (to - from)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    aft_v + (fore_v - aft_v) * share
}

/// Her houses' white is laid out up from her waterline's datum, as a house's wall is.
fn loft(mesh: &mut MeshBuilder, aft: &Skin, fore: &Skin, parts: &[(usize, ShipPaint)], boot: f64) {
    // Two triangles a plate: one to a section closed to a point is far from flat.
    let mut row = 0;
    for &(count, paint) in parts {
        let lift = if paint == ShipPaint::House {
            boot as f32
        } else {
            0.0
        };
        let bottom = paint == ShipPaint::HullBottom;
        for _ in 0..count {
            if row + 1 >= aft.points.len() {
                return;
            }
            let paint = paint.index();
            for mut corners in plates(&aft.edge(row), &fore.edge(row)) {
                // It ends in a point on a foot that has risen over her boot line.
                if bottom {
                    corners
                        .iter_mut()
                        .for_each(|c| c.place.y = c.place.y.min(0.0));
                }
                plate(mesh, paint, corners, lift);
            }
            row += 1;
        }
    }
}

/// White seen from inside her; `lift` in metres up its paint.
fn plate(mesh: &mut MeshBuilder, paint: usize, corners: [Corner; 3], lift: f32) {
    let p = corners.map(|corner| corner.point);
    let n = corners.map(|corner| corner.normal);
    let u = corners.map(|corner| corner.place + GVec2::new(0.0, lift));
    mesh.with_outdoors(true, |mesh| mesh.curved(paint, p, n, u));
    mesh.curved(ShipPaint::Ceiling.index(), p, n.map(|n| -n), u);
}

/// Not where `lidded` says she is open to the sky (a trawler's working deck).
fn lid(mesh: &mut MeshBuilder, layout: &ShipLayout, shape: &HullShape, x: f64, corners: [Vec3; 4]) {
    let [aft_port, aft_starboard, fore_starboard, fore_port] = corners;
    let sheer = (aft_starboard.y + fore_starboard.y) as f64 * 0.5;
    let rise = (aft_starboard.y - fore_starboard.y).abs() as f64;
    let (deck, ceiling) = (ShipPaint::Deck.index(), ShipPaint::Ceiling.index());
    if lidded(layout, shape, x, sheer, rise) {
        mesh.sheet(
            deck,
            ceiling,
            [aft_port, aft_starboard, fore_starboard, fore_port],
            Vec3::Y,
        );
        return;
    }

    // The lid closes past a deck stopping short, or a slot opens at her forecastle's end wall.
    let aft = aft_starboard.x as f64;
    let fore = fore_starboard.x as f64;
    for gap in gaps(layout, shape, [aft, fore], sheer, rise) {
        if !open(layout, shape, (gap.x + gap.y) * 0.5) {
            continue;
        }
        let from = ((gap.x - aft) / (fore - aft)) as f32;
        let to = ((gap.y - aft) / (fore - aft)) as f32;
        mesh.sheet(
            deck,
            ceiling,
            [
                aft_port.lerp(fore_port, from),
                aft_starboard.lerp(fore_starboard, from),
                aft_starboard.lerp(fore_starboard, to),
                aft_port.lerp(fore_port, to),
            ],
            Vec3::Y,
        );
    }
}

/// A deck's plan, carried on to her very end where it stops short of a bulwark standing round it.
fn run_out(shape: &HullShape, deck: &ShipPlatform) -> Rect2 {
    let mut area = deck.area;
    let (from, to) = (area.position.x, area.end().x);
    let bulwarked = |end: f64| {
        let over = shape.sheer(end) - deck.height;
        !deck.in_a_stair() && over > LID_SLACK && over <= BULWARK
    };
    let (aft, fore) = (shape.stations[0], shape.stations[shape.stations.len() - 1]);
    if !shape.torn_aft && from > aft && from - aft < END_SHORT && bulwarked(aft) {
        area.position.x = aft;
        area.size.x += from - aft;
    }
    if !shape.torn_fore && to < fore && fore - to < END_SHORT && bulwarked(fore) {
        area.size.x += fore - to;
    }
    area
}

/// Her decks where they cross a station's x: each one's plan and height, a climbing one's there.
fn decks_at<'a>(
    layout: &'a ShipLayout,
    shape: &'a HullShape,
    x: f64,
) -> impl Iterator<Item = (Rect2, f64)> + 'a {
    let flat = layout.platforms.iter();
    let flat = flat.map(move |p| (run_out(shape, p), p.height));
    let climbing = layout.ramps.iter().filter(|ramp| is_deck(ramp));
    flat.chain(climbing.map(move |ramp| {
        let middle = ramp.area.get_center();
        (ramp.area, ramp.height_at(x, middle.y))
    }))
}

fn gaps(
    layout: &ShipLayout,
    shape: &HullShape,
    [aft, fore]: [f64; 2],
    sheer: f64,
    rise: f64,
) -> Vec<Vec2> {
    let mut covered = Vec::new();
    for (area, height) in decks_at(layout, shape, (aft + fore) * 0.5) {
        if (height - sheer).abs() < LID_SLACK + rise && area.end().x > aft && area.position.x < fore
        {
            covered.push(Vec2::new(aft.max(area.position.x), fore.min(area.end().x)));
        }
    }
    covered.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut gaps = Vec::new();
    let mut reached = aft;
    for span in covered {
        if span.x > reached + GAP_LEAST {
            gaps.push(Vec2::new(reached, span.x));
        }
        reached = reached.max(span.y);
    }
    if fore > reached + GAP_LEAST {
        gaps.push(Vec2::new(reached, fore));
    }
    gaps
}

fn open(layout: &ShipLayout, shape: &HullShape, x: f64) -> bool {
    !decks_at(layout, shape, x).any(|(area, _)| area.position.x <= x && area.end().x >= x)
}

/// Over a bulwark only: else a lid is a second deck at chest height over the one people stand on.
fn lidded(layout: &ShipLayout, shape: &HullShape, x: f64, sheer: f64, rise: f64) -> bool {
    let mut highest = f64::NEG_INFINITY;
    for (area, height) in decks_at(layout, shape, x) {
        if area.position.x > x || area.end().x < x {
            continue;
        }
        if (height - sheer).abs() < LID_SLACK + rise {
            return false;
        }
        if height < sheer {
            highest = highest.max(height);
        }
    }
    sheer - highest > BULWARK
}

/// A deck climbing fore or aft, plated out to her shell as the level ones are.
fn climbing_plate(mesh: &mut MeshBuilder, shape: &HullShape, ramp: &ShipRamp, ends: &[f64]) {
    let area = ramp.area;
    if ramp.axis != RampAxis::X {
        return;
    }
    // Her side is asked under the slope's foot, where every station of it still stands.
    let below = ramp.base() - PLATE_DROP;
    for pair in ends.windows(2) {
        let from = pair[0].max(area.position.x);
        let to = pair[1].min(area.end().x);
        if to - from < GAP_LEAST {
            continue;
        }
        for way in [-1i32, 1] {
            let w = way as f64;
            let edge = if way > 0 {
                area.end().y
            } else {
                -area.position.y
            };
            let point = |x: f64, z: f64| {
                let y = ramp.height_at(x, area.get_center().y) - PLATE_DROP;
                axes::point_of(x, y, z * w)
            };
            let (aft, fore) = (
                shape.breadth(from, below, way),
                shape.breadth(to, below, way),
            );
            if aft.is_nan() || fore.is_nan() {
                continue;
            }
            mesh.sheet(
                ShipPaint::Deck.index(),
                ShipPaint::Ceiling.index(),
                [
                    point(from, edge.min(aft - SEAM)),
                    point(to, edge.min(fore - SEAM)),
                    point(to, edge.min(fore - SEAM).max(fore)),
                    point(from, edge.min(aft - SEAM).max(aft)),
                ],
                Vec3::Y,
            );
        }
    }
}

/// Out to her shell, and across the seam where a deck reaches it: planks over, white under.
fn plating(mesh: &mut MeshBuilder, layout: &ShipLayout, shape: &HullShape) {
    let aft_end = shape.stations[0];
    let fore_end = shape.stations[shape.stations.len() - 1];
    // A staircase's landing is no deck: a plate at its height would cross the halls beside it.
    let decks = || layout.platforms.iter().filter(|p| !p.in_a_stair());
    let mut heights: Vec<f64> = decks().map(|p| p.height).collect();
    heights.sort_by(f64::total_cmp);
    heights.dedup();

    // Her breadth runs straight only between stations: a plate across one leaves a sky sliver.
    let steps = ((fore_end - aft_end) / PLATE_STEP).ceil() as i64;
    let mut ends: Vec<f64> = shape.stations.clone();
    for step in 0..=steps {
        ends.push(aft_end + (fore_end - aft_end) * step as f64 / steps as f64);
    }
    for deck in decks() {
        let out = run_out(shape, deck);
        if out.size.x != deck.area.size.x {
            ends.extend([deck.area.position.x, deck.area.end().x]);
        }
    }
    ends.sort_by(f64::total_cmp);
    ends.dedup();

    for ramp in layout.ramps.iter().filter(|ramp| is_deck(ramp)) {
        climbing_plate(mesh, shape, ramp, &ends);
    }
    // Each deck's plan, and as it is run out.
    let mut level: Vec<[Rect2; 2]> = Vec::new();
    for height in heights {
        level.clear();
        let decks = decks().filter(|p| p.height == height);
        level.extend(decks.map(|p| [p.area, run_out(shape, p)]));

        let y = height - PLATE_DROP;
        for step in 0..ends.len().saturating_sub(1) {
            let from = ends[step];
            let to = ends[step + 1];
            let x = (from + to) * 0.5;
            for way in [-1i32, 1] {
                let mut edge = f64::NEG_INFINITY;
                for [area, out] in &level {
                    if out.position.x <= x && out.end().x >= x {
                        // Past the deck's own end nothing is laid: plated whole, from her middle.
                        edge = edge.max(if x < area.position.x || x > area.end().x {
                            0.0
                        } else if way > 0 {
                            area.end().y
                        } else {
                            -area.position.y
                        });
                    }
                }
                if edge == f64::NEG_INFINITY {
                    continue;
                }

                let shell_aft = shape.breadth(from, y, way);
                let shell_fore = shape.breadth(to, y, way);
                if shell_aft.is_nan() || shell_fore.is_nan() {
                    continue;
                }

                // A deck stops a plate inside her shell: plate the seam or the sun shines down.
                let w = way as f64;
                let in_aft = edge.min(shell_aft - SEAM);
                let in_fore = edge.min(shell_fore - SEAM);
                mesh.sheet(
                    ShipPaint::Deck.index(),
                    ShipPaint::Ceiling.index(),
                    [
                        axes::point_of(from, y, in_aft * w),
                        axes::point_of(to, y, in_fore * w),
                        axes::point_of(to, y, in_fore.max(shell_fore) * w),
                        axes::point_of(from, y, in_aft.max(shell_aft) * w),
                    ],
                    Vec3::Y,
                );
            }
        }
    }
}
