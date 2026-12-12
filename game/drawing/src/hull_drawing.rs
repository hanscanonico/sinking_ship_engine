//! Her shell, lofted section to section through every corner of both, from keel to sheer;
//! her stern flat or rounded in (ADR 0041), her boot line and `white_above` rows of the loft
//! (ADR 0038); deck plating out to the shell, and lids where no deck covers her.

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

/// How far over her waterline her boot line runs.
pub const BOOT_ABOVE: f64 = 0.35;

/// A deck's plating lies this far under its planks' top.
pub(crate) const PLATE_DROP: f64 = 0.011;

/// How long a piece of deck plating is, along her.
pub(crate) const PLATE_STEP: f64 = 0.5;

/// How far over her `white_above` her shell must stand for its side over that to be her
/// superstructure's, painted her houses' white: a deck (the Godot game's OPEN_ROOM_HEIGHT).
pub(crate) const SUPERSTRUCTURE: f64 = 2.5;

/// Her flat stern is laid out on its paint this far along `u` from her sides, so a livery's
/// lettering and ports along her sides never fall on it, nor its on them (ADR 0038).
pub const TRANSOM_U: f32 = 1000.0;

/// A deck this near her sheer covers her there: no lid.
pub(crate) const LID_SLACK: f64 = 0.35;

/// A stretch of her shorter than this along her is no gap.
pub(crate) const GAP_LEAST: f64 = 0.01;

/// A side standing no more than this over her highest deck is a bulwark round an open deck,
/// not a space to close over.
pub const BULWARK: f64 = 1.3;

/// How far in from her shell her deck plating starts where a deck reaches it: past the
/// plate's thickness a deck is brought in by (ShipDrawing.ShellInset), under its edge.
pub(crate) const SEAM: f64 = ship_drawing::SHELL_INSET as f64 + 0.02;

/// Her whole shell into a builder (`into` with one share and the rest).
pub fn draw(mesh: &mut MeshBuilder, layout: &ShipLayout, shape: &HullShape) {
    into(mesh, layout, shape, 0, 1, 1, true);
}

/// Her shell into a builder: only the lofts of stations `from_share` up to the other share,
/// out of so many, and her stern and plating only if told: a run of her body on a worker of
/// its own (BodyRun).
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
    let white = layout.white_above;
    // Over her white where her side stands a deck higher still: her superstructure's.
    let cuts_under = |top: f64| -> Vec<f64> {
        if white.is_finite() && white > boot && top >= white + SUPERSTRUCTURE {
            vec![boot, white]
        } else {
            vec![boot]
        }
    };
    let over_cuts = |top: f64| -> Vec<f64> {
        if white.is_finite() && white > boot && top >= white + SUPERSTRUCTURE {
            vec![white]
        } else {
            Vec::new()
        }
    };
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
            let aft_top = aft_line[aft_line.len() - 1].y;
            let fore_top = fore_line[fore_line.len() - 1].y;
            let shared = aft_top.min(fore_top);
            let (aft_below, fore_below) = (below(aft_line, shared), below(fore_line, shared));
            let cuts = cuts_under(shared);
            let (rows, aft_ring, fore_ring) = rings(&aft_below, &fore_below, &cuts);
            // Her counter, between two stations both wholly over her boot line, by its height.
            let counter = aft_below[0].y > boot && fore_below[0].y > boot;
            let aft_from = foot_v(&aft_below, boot, counter);
            let fore_from = foot_v(&fore_below, boot, counter);
            let aft_skin = Skin::new(shape, side, station, aft, &aft_ring, aft_from);
            let fore_skin = Skin::new(shape, side, station + 1, fore, &fore_ring, fore_from);
            loft(mesh, &aft_skin, &fore_skin, &painted(&rows, true), boot);
            tops[side] = [
                aft_skin.points[aft_ring.len() - 1],
                fore_skin.points[fore_ring.len() - 1],
            ];
            let halfway = (aft + fore) * 0.5;
            if aft_top > shared + STEP {
                let over = above(aft_line, shared);
                let (rows, ring, _) = rings(&over, &over, &over_cuts(aft_top));
                let girth = over_v(aft_line, &aft_below, aft_from, boot, counter);
                loft(
                    mesh,
                    &Skin::new(shape, side, station, aft, &ring, girth),
                    &Skin::new(shape, side, station, halfway, &ring, girth),
                    &painted(&rows, false),
                    boot,
                );
            }

            if fore_top > shared + STEP {
                let over = above(fore_line, shared);
                let (rows, ring, _) = rings(&over, &over, &over_cuts(fore_top));
                let girth = over_v(fore_line, &fore_below, fore_from, boot, counter);
                loft(
                    mesh,
                    &Skin::new(shape, side, station + 1, halfway, &ring, girth),
                    &Skin::new(shape, side, station + 1, fore, &ring, girth),
                    &painted(&rows, false),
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

    // Flat across her stern, port to starboard, where she does not round in to a point
    // there; open where her hull parted (HullShape.TornAft). Laid out across her and up from
    // her boot line, as her sides are.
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

/// A ring of her skin: points, normals leaning with her breadth so she shades as one skin,
/// and paint places: u along her (`HullShape::paint_u`, ADR 0041), v round her girth from
/// her boot line, so her boot line is at v = 0 on every ship (ADR 0026).
struct Skin {
    points: Vec<Vec3>,
    normals: Vec<Vec3>,
    places: Vec<GVec2>,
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
}

/// The point a share of the way from one point of a line to the next, by height.
fn crossing(under: Vec2, over: Vec2, height: f64) -> Vec2 {
    under + (over - under) * ((height - under.y) / (over.y - under.y))
}

/// The part of a side's line at or under a height, cut where it crosses it.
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

/// The part of a side's line over a height, from where it crosses it.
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

/// Two stations' lines as two rings of as many points, in (z, y), each keeping every corner
/// of its own line and each height of `cuts` a row. Returns how many rows each part has,
/// from the foot, and the two rings.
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

/// The paint of each part of a loft's rows (`rings`), from its foot: her bottom's under her
/// boot line where it is cut there (`from_keel`), her topsides' black, her houses' white over
/// her white where it is cut there too.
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

/// A side's line as the part under her boot line and the part over it, each at least a point.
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

/// The shares of their lengths, 0 to 1 in order, at which either of two lines has a corner.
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

/// How far round a side's line from its foot her boot line is: 0 where it starts over it.
fn boot_girth(line: &[Vec2], boot: f64) -> f64 {
    length(&split(line, boot).0)
}

/// Her paint's `v` at the foot of a side's line: minus its girth under her boot line; on her
/// counter, its height instead, so a livery band runs round her counter at its own height,
/// not down it; never under 0 there.
fn foot_v(line: &[Vec2], boot: f64, counter: bool) -> f64 {
    if counter {
        (line[line.len() - 1].y - boot - length(line)).max(0.0)
    } else {
        -boot_girth(line, boot)
    }
}

/// Her paint's `v` at the foot of the part of a line over a step in her sheer: on from the
/// top of `below` (whose foot's `v` is `from`) on her counter, else from her boot line.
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

/// The point a share of the way along a line, by its length.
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

/// The plates between two rings, in the paints of its parts, from the foot. Her houses'
/// white is laid out up from her waterline's datum, as a house's wall is, not from her boot
/// line.
fn loft(mesh: &mut MeshBuilder, aft: &Skin, fore: &Skin, parts: &[(usize, ShipPaint)], boot: f64) {
    // Each plate is two triangles: a plate from a full section to one that has closed
    // to a point is far from flat.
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
            plate(
                mesh,
                paint,
                [(aft, row), (fore, row), (fore, row + 1)],
                lift,
            );
            plate(
                mesh,
                paint,
                [(aft, row), (fore, row + 1), (aft, row + 1)],
                lift,
            );
            row += 1;
        }
    }
}

/// One triangle of her plating, seen from outside in its paint and from inside her in white,
/// its places `lift` metres further up its paint.
fn plate(mesh: &mut MeshBuilder, paint: usize, corners: [(&Skin, usize); 3], lift: f32) {
    let p = corners.map(|(skin, at)| skin.points[at]);
    let n = corners.map(|(skin, at)| skin.normals[at]);
    let u = corners.map(|(skin, at)| skin.places[at] + GVec2::new(0.0, lift));
    mesh.with_outdoors(true, |mesh| mesh.curved(paint, p, n, u));
    mesh.curved(ShipPaint::Ceiling.index(), p, n.map(|n| -n), u);
}

/// A lid from sheer to sheer over a stretch no deck covers, unless `lidded` says it is open
/// to the sky (a trawler's working deck). Corners: aft port, aft starboard, fore starboard,
/// fore port.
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

    // A deck at her sheer may stop short of the stretch's ends: the lid closes the rest,
    // or a black slot opens down into her at the foot of her forecastle's end wall.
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

/// The stretches, aft to fore (x from, x to), of her from aft to fore that no deck at about
/// a sheer's height covers.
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

/// Whether no deck of hers at all stands at x: open down into her.
fn open(layout: &ShipLayout, x: f64) -> bool {
    !layout
        .platforms
        .iter()
        .any(|p| p.area.position.x <= x && p.area.end().x >= x)
}

/// Whether a stretch at x (sheer at `sheer`, rising by `rise`) is lidded: no deck at about her
/// sheer and her sheer more than a bulwark over the highest deck under it (a forecastle over it
/// at her break, not): else a lid is a second deck at chest height over the one people stand on.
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

/// Her deck plating out to her shell, either side, wherever her decks' rectangles at a
/// height stop short of it, and across the seam where they reach it (Seam): planks
/// over, white under.
fn plating(mesh: &mut MeshBuilder, layout: &ShipLayout, shape: &HullShape) {
    let aft_end = shape.stations[0];
    let fore_end = shape.stations[shape.stations.len() - 1];
    let mut heights: Vec<f64> = layout.platforms.iter().map(|p| p.height).collect();
    heights.sort_by(f64::total_cmp);
    heights.dedup();

    // Cut at every station as well as every PLATE_STEP: her breadth runs straight only
    // between stations, and a plate across one leaves a sliver the sky shows through.
    let steps = ((fore_end - aft_end) / PLATE_STEP).ceil() as i64;
    let mut ends: Vec<f64> = shape.stations.clone();
    for step in 0..=steps {
        ends.push(aft_end + (fore_end - aft_end) * step as f64 / steps as f64);
    }
    ends.sort_by(f64::total_cmp);
    ends.dedup();

    let mut level: Vec<Rect2> = Vec::new();
    for height in heights {
        // The decks at this height, gathered once, not asked at every plate.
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

                // A deck reaching her shell is drawn a plate's thickness inside it: the
                // plating closes that seam too, or the sun shines down it.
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
