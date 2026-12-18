//! Her shell lofted section to section, keel to sheer, stern and deck plating (ADR 0041, 0038).

use crate::axes;
use crate::axes::BOW;
use crate::hull_shape::{self, HullShape};
use crate::mesh_builder::MeshBuilder;
use crate::paint::ShipPaint;
use crate::ship_drawing;
use glam::{Vec2 as GVec2, Vec3};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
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

/// A side no higher than this over her highest deck is a bulwark, not a space to close over.
pub const BULWARK: f64 = 1.3;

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
    let cuts = Cuts {
        boot,
        white: layout.white_above,
    };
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
            let strip = Strip::new(aft_line, fore_line, cuts);
            let (aft_below, fore_below) = (&strip.aft_below, &strip.fore_below);
            let aft_ring = seams.held(station, side, &strip.aft);
            let fore_ring = seams.held(station + 1, side, &strip.fore);
            // Her counter, between two stations both wholly over her boot line, by its height.
            let counter = aft_below[0].y > boot && fore_below[0].y > boot;
            let aft_from = foot_v(aft_below, boot, counter);
            let fore_from = foot_v(fore_below, boot, counter);
            let aft_skin = Skin::new(shape, side, station, aft, &aft_ring, aft_from)
                .seamed(&seams, side, station, aft, &aft_ring);
            let fore_skin = Skin::new(shape, side, station + 1, fore, &fore_ring, fore_from)
                .seamed(&seams, side, station + 1, fore, &fore_ring);
            loft(
                mesh,
                &aft_skin,
                &fore_skin,
                &painted(&strip.rows, true),
                boot,
            );
            tops[side] = [
                aft_skin.points[aft_ring.len() - 1],
                fore_skin.points[fore_ring.len() - 1],
            ];
            let halfway = (aft + fore) * 0.5;
            if let Some((rows, ring)) = &strip.over[0] {
                let ring = seams.held(station, side, ring);
                let girth = over_v(aft_line, aft_below, aft_from, boot, counter);
                loft(
                    mesh,
                    &Skin::new(shape, side, station, aft, &ring, girth)
                        .seamed(&seams, side, station, aft, &ring),
                    &Skin::new(shape, side, station, halfway, &ring, girth),
                    &painted(rows, false),
                    boot,
                );
            }

            if let Some((rows, ring)) = &strip.over[1] {
                let ring = seams.held(station + 1, side, ring);
                let girth = over_v(fore_line, fore_below, fore_from, boot, counter);
                loft(
                    mesh,
                    &Skin::new(shape, side, station + 1, halfway, &ring, girth),
                    &Skin::new(shape, side, station + 1, fore, &ring, girth).seamed(
                        &seams,
                        side,
                        station + 1,
                        fore,
                        &ring,
                    ),
                    &painted(rows, false),
                    boot,
                );
            }
        }

        lid(
            mesh,
            layout,
            (aft + fore) * 0.5,
            [tops[1][0], tops[0][0], tops[0][1], tops[1][1]],
        );
        station += 1;
    }

    if !rest {
        return;
    }

    // Flat across her stern where she does not round in; open where her hull parted (TornAft).
    let (rows, starboard_ring, port_ring) = rings(&lines[0][0], &lines[1][0], &[boot]);
    let bottom = rows[0];
    let mut point = 0;
    while point + 1 < starboard_ring.len() && !shape.torn_aft {
        let paint = if point < bottom {
            ShipPaint::HullBottom
        } else {
            ShipPaint::Hull
        };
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
        mesh.with_outdoors(true, |mesh| {
            mesh.curved(paint.index(), [a, b, c], [-BOW; 3], [a, b, c].map(place));
            mesh.curved(paint.index(), [a, c, d], [-BOW; 3], [a, c, d].map(place));
        });
        mesh.quad(ShipPaint::Ceiling.index(), a, b, c, d, BOW);
        point += 1;
    }

    plating(mesh, layout, shape);
}

/// Where a strip's rings are cut into rows: her boot line, and her white under her houses.
#[derive(Clone, Copy)]
struct Cuts {
    boot: f64,
    white: f64,
}

impl Cuts {
    /// Over her white where her side stands a deck higher still: her superstructure's.
    fn houses(self, top: f64) -> bool {
        self.white.is_finite() && self.white > self.boot && top >= self.white + SUPERSTRUCTURE
    }

    fn under(self, top: f64) -> Vec<f64> {
        if self.houses(top) {
            vec![self.boot, self.white]
        } else {
            vec![self.boot]
        }
    }

    fn over(self, top: f64) -> Vec<f64> {
        if self.houses(top) {
            vec![self.white]
        } else {
            Vec::new()
        }
    }
}

/// One side between two stations: its rings up to the lower sheer, and a higher sheer's own.
struct Strip {
    rows: Vec<usize>,
    aft: Vec<Vec2>,
    fore: Vec<Vec2>,
    aft_below: Vec<Vec2>,
    fore_below: Vec<Vec2>,
    /// Aft, fore: the rows and ring of a line standing over the other's sheer by a step.
    over: [Option<(Vec<usize>, Vec<Vec2>)>; 2],
}

impl Strip {
    fn new(aft_line: &[Vec2], fore_line: &[Vec2], cuts: Cuts) -> Strip {
        let aft_top = aft_line[aft_line.len() - 1].y;
        let fore_top = fore_line[fore_line.len() - 1].y;
        let shared = aft_top.min(fore_top);
        let (aft_below, fore_below) = (below(aft_line, shared), below(fore_line, shared));
        let (rows, aft, fore) = rings(&aft_below, &fore_below, &cuts.under(shared));
        let over = [(aft_line, aft_top), (fore_line, fore_top)].map(|(line, top)| {
            (top > shared + STEP).then(|| {
                let over = above(line, shared);
                let (rows, ring, _) = rings(&over, &over, &cuts.over(top));
                (rows, ring)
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
}

/// Points nearer than this on a station's line are one.
const SAME_POINT: f64 = 1e-6;

/// A point this near an edge's line is on it: a ring may round a corner by a hair's breadth.
const ON_EDGE: f64 = 5e-4;

/// Every point a strip stands on each station's line, per side (ADR 0200).
struct Seams(Vec<[Vec<Vec2>; 2]>);

impl Seams {
    fn of(shape: &HullShape, cuts: Cuts) -> Seams {
        let mut seams = Seams(vec![Default::default(); shape.stations.len()]);
        for station in 0..shape.stations.len().saturating_sub(1) {
            for side in 0..2 {
                let lines = &shape.lines[side];
                let strip = Strip::new(&lines[station], &lines[station + 1], cuts);
                let ends = [
                    (station, &strip.aft, &strip.over[0]),
                    (station + 1, &strip.fore, &strip.over[1]),
                ];
                for (at, ring, over) in ends {
                    let over = over.iter().flat_map(|(_, ring)| ring);
                    for &point in ring.iter().chain(over) {
                        let known = &mut seams.0[at][side];
                        if !known
                            .iter()
                            .any(|held| held.distance_to(point) < SAME_POINT)
                        {
                            known.push(point);
                        }
                    }
                }
            }
        }
        seams
    }

    /// A ring's points as the seam holds them: the same numbers in every strip.
    fn held(&self, station: usize, side: usize, ring: &[Vec2]) -> Vec<Vec2> {
        let known = &self.0[station][side];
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

/// v runs round her girth from her boot line, at v = 0 on every ship (ADR 0026, 0041).
struct Skin {
    points: Vec<Vec3>,
    normals: Vec<Vec3>,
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
            skin.normals.push(axes::point(normal).normalize());
            skin.places
                .push(GVec2::new(shape.paint_u(x) as f32, girth as f32));
        }
        skin
    }

    /// Given every corner its station's seam holds along it, shaded as its own surface there.
    fn seamed(mut self, seams: &Seams, side: usize, station: usize, x: f64, ring: &[Vec2]) -> Skin {
        let corners = |row: usize| -> Vec<Corner> {
            let (from, to) = (ring[row], ring[row + 1]);
            let span = from.distance_to(to);
            let corner = |at: Vec2| {
                let share = (at.distance_to(from) / span) as f32;
                Corner {
                    point: axes::point_of(x, at.y, at.x),
                    normal: self.normals[row]
                        .lerp(self.normals[row + 1], share)
                        .normalize(),
                    place: self.places[row].lerp(self.places[row + 1], share),
                }
            };
            let between = seams.between(station, side, from, to);
            between.into_iter().map(corner).collect()
        };
        self.between = (0..ring.len().saturating_sub(1)).map(corners).collect();
        self
    }

    fn corner(&self, at: usize) -> Corner {
        Corner {
            point: self.points[at],
            normal: self.normals[at],
            place: self.places[at],
        }
    }

    /// A row's edge on this ring, end to end, through the seam's corners along it.
    fn edge(&self, row: usize) -> Vec<Corner> {
        let between = self.between.get(row).map_or(&[][..], Vec::as_slice);
        let mut edge = Vec::with_capacity(between.len() + 2);
        edge.push(self.corner(row));
        edge.extend_from_slice(between);
        edge.push(self.corner(row + 1));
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

/// Each ring, in (z, y), keeps every corner of its own line, each height of `cuts` a row.
fn rings(
    aft_line: &[Vec2],
    fore_line: &[Vec2],
    cuts: &[f64],
) -> (Vec<usize>, Vec<Vec2>, Vec<Vec2>) {
    let parts = |line: &[Vec2]| -> Vec<Vec<Vec2>> {
        let mut parts = Vec::with_capacity(cuts.len() + 1);
        let mut rest = line.to_vec();
        for &height in cuts {
            let (under, over) = split(&rest, height);
            parts.push(under);
            rest = over;
        }
        parts.push(rest);
        parts
    };
    let (aft_parts, fore_parts) = (parts(aft_line), parts(fore_line));
    let mut rows = Vec::with_capacity(aft_parts.len());
    let mut aft_points = Vec::new();
    let mut fore_points = Vec::new();
    for (part, (aft, fore)) in aft_parts.iter().zip(&fore_parts).enumerate() {
        let shares = shares(aft, fore);
        rows.push(shares.len() - 1);
        for &share in &shares[part.min(1)..] {
            aft_points.push(along(aft, share));
            fore_points.push(along(fore, share));
        }
    }
    (rows, aft_points, fore_points)
}

/// Bottom under her boot line if cut there, topsides black, houses' white over her white.
fn painted(rows: &[usize], from_keel: bool) -> Vec<(usize, ShipPaint)> {
    let mut paints = Vec::with_capacity(rows.len());
    for (part, &count) in rows.iter().enumerate() {
        let paint = match (from_keel, part) {
            (true, 0) => ShipPaint::HullBottom,
            (true, 1) | (false, 0) => ShipPaint::Hull,
            _ => ShipPaint::House,
        };
        paints.push((count, paint));
    }
    paints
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

fn shares(one: &[Vec2], other: &[Vec2]) -> Vec<f64> {
    let mut found = vec![0.0, 1.0];
    for line in [one, other] {
        let total = length(line);
        let mut reach = 0.0;
        let mut index = 1;
        while index + 1 < line.len() && total > 0.0 {
            reach += line[index].distance_to(line[index - 1]);
            found.push(reach / total);
            index += 1;
        }
    }
    found.sort_by(f64::total_cmp);
    let mut shares = vec![0.0];
    for share in found {
        if share - shares[shares.len() - 1] > 1e-6 && share < 1.0 - 1e-6 {
            shares.push(share);
        }
    }
    shares.push(1.0);
    shares
}

fn boot_girth(line: &[Vec2], boot: f64) -> f64 {
    length(&split(line, boot).0)
}

/// On her counter its height instead, so a livery band runs round her counter, not down it.
fn foot_v(line: &[Vec2], boot: f64, counter: bool) -> f64 {
    if counter {
        (line[line.len() - 1].y - boot - length(line)).max(0.0)
    } else {
        -boot_girth(line, boot)
    }
}

/// On her counter on from the top of `below` (its foot's v `from`), else from her boot line.
fn over_v(line: &[Vec2], below: &[Vec2], from: f64, boot: f64, counter: bool) -> f64 {
    if counter {
        from + length(below)
    } else {
        length(below) - boot_girth(line, boot)
    }
}

fn length(line: &[Vec2]) -> f64 {
    line.windows(2).map(|w| w[1].distance_to(w[0])).sum()
}

fn along(line: &[Vec2], share: f64) -> Vec2 {
    let mut reach = length(line) * share;
    for index in 1..line.len() {
        let span = line[index].distance_to(line[index - 1]);
        if reach <= span || index == line.len() - 1 {
            return if span > 0.0 {
                line[index - 1] + (line[index] - line[index - 1]) * (reach / span).min(1.0)
            } else {
                line[index]
            };
        }
        reach -= span;
    }
    line[0]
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
        for _ in 0..count {
            if row + 1 >= aft.points.len() {
                return;
            }
            let paint = paint.index();
            let (aft_edge, fore_edge) = (aft.edge(row), fore.edge(row));
            let (low, high) = (aft_edge[0], fore_edge[fore_edge.len() - 1]);
            for pair in fore_edge.windows(2) {
                plate(mesh, paint, [low, pair[0], pair[1]], lift);
            }
            for pair in aft_edge.windows(2) {
                plate(mesh, paint, [pair[0], high, pair[1]], lift);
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
fn lid(mesh: &mut MeshBuilder, layout: &ShipLayout, x: f64, corners: [Vec3; 4]) {
    let [aft_port, aft_starboard, fore_starboard, fore_port] = corners;
    let sheer = (aft_starboard.y + fore_starboard.y) as f64 * 0.5;
    let rise = (aft_starboard.y - fore_starboard.y).abs() as f64;
    let (deck, ceiling) = (ShipPaint::Deck.index(), ShipPaint::Ceiling.index());
    if lidded(layout, x, sheer, rise) {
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
    for gap in gaps(layout, aft, fore, sheer, rise) {
        if !open(layout, (gap.x + gap.y) * 0.5) {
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

fn gaps(layout: &ShipLayout, aft: f64, fore: f64, sheer: f64, rise: f64) -> Vec<Vec2> {
    let mut covered = Vec::new();
    for platform in &layout.platforms {
        let area = platform.area;
        if (platform.height - sheer).abs() < LID_SLACK + rise
            && area.end().x > aft
            && area.position.x < fore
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

fn open(layout: &ShipLayout, x: f64) -> bool {
    !layout
        .platforms
        .iter()
        .any(|p| p.area.position.x <= x && p.area.end().x >= x)
}

/// Over a bulwark only: else a lid is a second deck at chest height over the one people stand on.
pub(crate) fn lidded(layout: &ShipLayout, x: f64, sheer: f64, rise: f64) -> bool {
    let mut highest = f64::NEG_INFINITY;
    for platform in &layout.platforms {
        if platform.area.position.x > x || platform.area.end().x < x {
            continue;
        }
        if (platform.height - sheer).abs() < LID_SLACK + rise {
            return false;
        }
        if platform.height < sheer {
            highest = highest.max(platform.height);
        }
    }
    sheer - highest > BULWARK
}

/// Out to her shell, and across the seam where a deck reaches it: planks over, white under.
fn plating(mesh: &mut MeshBuilder, layout: &ShipLayout, shape: &HullShape) {
    let aft_end = shape.stations[0];
    let fore_end = shape.stations[shape.stations.len() - 1];
    let mut heights: Vec<f64> = layout.platforms.iter().map(|p| p.height).collect();
    heights.sort_by(f64::total_cmp);
    heights.dedup();

    // Her breadth runs straight only between stations: a plate across one leaves a sky sliver.
    let steps = ((fore_end - aft_end) / PLATE_STEP).ceil() as i64;
    let mut ends: Vec<f64> = shape.stations.clone();
    for step in 0..=steps {
        ends.push(aft_end + (fore_end - aft_end) * step as f64 / steps as f64);
    }
    ends.sort_by(f64::total_cmp);
    ends.dedup();

    let mut level: Vec<Rect2> = Vec::new();
    for height in heights {
        level.clear();
        level.extend(
            layout
                .platforms
                .iter()
                .filter(|p| p.height == height)
                .map(|p| p.area),
        );

        let y = height - PLATE_DROP;
        for step in 0..ends.len().saturating_sub(1) {
            let from = ends[step];
            let to = ends[step + 1];
            let x = (from + to) * 0.5;
            for way in [-1i32, 1] {
                let mut edge = f64::NEG_INFINITY;
                for area in &level {
                    if area.position.x <= x && area.end().x >= x {
                        edge = edge.max(if way > 0 {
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
