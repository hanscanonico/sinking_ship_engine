//! Her main steam pipes, boilers to engines: drawn only, no body is held off one.

use crate::fittings::{cross, stand_scaled, Fittings, Kit};
use crate::lamp_places::{self, Overhead};
use crate::machinery::{self, Piece, Space};
use crate::machinery_fittings;
use crate::room_kind::RoomKind;
use crate::room_sides::HEADROOM;
use glam::{Mat4, Vec3 as GVec3};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

pub const PIPE: &str = "steam_pipe";
pub(crate) const FLANGE: &str = "steam_flange";
pub(crate) const BEND: &str = "steam_bend";
pub(crate) const VALVE: &str = "steam_valve";
pub(crate) const CLIP: &str = "steam_clip";
pub const ROD: &str = "hanger_rod";

const PARTS: [&str; 6] = [PIPE, FLANGE, BEND, VALVE, CLIP, ROD];

/// The parts are made to it (machinery.py's STEAM_RADIUS).
pub const MADE_RADIUS: f64 = 0.1;
pub(crate) const SMALL_RADIUS: f64 = 0.07;
pub(crate) const MAIN_RADIUS: f64 = 0.16;

/// Also its height over its axis (machinery.py).
pub const VALVE_LENGTH: f64 = 0.6;

/// Off a bulkhead to its axis: with its radius, no deeper than a wall fitting.
pub(crate) const SMALL_OFF: f64 = 0.12;

/// Over her tallest boiler's top.
pub(crate) const MAIN_RISE: f64 = 1.2;

pub(crate) const FLANGE_SPAN: f64 = 4.0;
pub(crate) const HANGER_SPAN: f64 = 3.0;

/// This near a stair or deck in plan, a pipe stands over a body on it (EngineRoom).
pub(crate) const OVERHEAD_REACH: f64 = 0.35;

/// Off a lamp's light past its flanges' reach (FLARE times its radius): a globe's own.
pub(crate) const LAMP_CLEAR: f64 = 0.15;
pub const FLARE: f64 = 1.6;

/// Steps each way of the engine's middle a liner's main is looked for.
pub(crate) const SEARCH: i32 = 40;
pub(crate) const SEARCH_STEP: f64 = 0.25;
pub(crate) const LINES_APART: f64 = 1.5;

pub(crate) const BRANCH_RADIUS: f64 = 0.1;

#[derive(Clone, Debug)]
pub struct Route<'a> {
    pub points: Vec<Vec3>,
    pub radius: f64,
    pub room: &'a ShipRoom,
    /// Where a part's up turns on a leg not level: into the room, or along its bulkhead.
    pub side: Vec3,
    /// The leg a stop valve stands on, -1 for none; `valve_at` how far along it.
    pub valve_leg: i32,
    pub valve_at: f64,
    pub main: bool,
    /// Flanged at each, along her.
    pub bulkheads: Vec<f64>,
    /// Its first point capped with a bend (a main's forward end); `flanged`: into an engine.
    pub capped: bool,
    pub flanged: bool,
}

impl<'a> Route<'a> {
    fn new(radius: f64, room: &'a ShipRoom, side: Vec3) -> Route<'a> {
        Route {
            points: Vec::new(),
            radius,
            room,
            side,
            valve_leg: -1,
            valve_at: f64::NAN,
            main: false,
            bulkheads: Vec::new(),
            capped: false,
            flanged: true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Placed<'a> {
    pub part: &'static str,
    pub place: Mat4,
    pub room: &'a ShipRoom,
}

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) {
        return;
    }

    for placed in placements(fittings.layout()) {
        let middle = placed.room.area.get_center();
        let inside = fittings.inside(crate::axes::point_of(
            middle.x,
            placed.room.floor_height + 1.0,
            middle.y,
        ));
        fittings.add(placed.part, placed.place, inside);
    }
}

pub fn routes(layout: &ShipLayout) -> Vec<Route<'_>> {
    let spaces = machinery::of(layout, None);
    let mut routes = Vec::new();
    let mut lamps = Vec::new();
    let overhead = if spaces.is_empty() {
        None
    } else {
        Some(Overhead::new(layout))
    };
    for space in &spaces {
        for hung in lamp_places::all(layout, space.room, None, overhead.as_ref()) {
            lamps.push(hung.light);
        }
    }

    for space in &spaces {
        for route in from_bulkhead(layout, space) {
            if clear(layout, &route, &lamps) {
                routes.push(route);
            }
        }
    }

    for route in mains(layout, &spaces, &lamps) {
        if clear(layout, &route, &lamps) {
            routes.push(route);
        }
    }

    routes
}

pub fn placements(layout: &ShipLayout) -> Vec<Placed<'_>> {
    let mut placed = Vec::new();
    for route in routes(layout) {
        draw(layout, &route, &mut placed);
    }

    placed
}

/// EngineRoom.steam_routes.
fn from_bulkhead<'a>(layout: &ShipLayout, space: &Space<'a>) -> Vec<Route<'a>> {
    let mut routes = Vec::new();
    let Some(engine) = space
        .machines
        .iter()
        .find(|found| found.piece == Piece::Engine)
    else {
        return routes;
    };
    if space.boilers.is_empty() {
        return routes;
    }

    let gear = engine.blocker;
    let area = gear.area;
    let along_x = area.size.x >= area.size.y;
    let bay = area.size.x.max(area.size.y) / machinery::bays(gear) as f64;
    let inlet = if along_x {
        Vec2::new(area.position.x + (bay * 0.5), area.get_center().y)
    } else {
        Vec2::new(area.get_center().x, area.position.y + (bay * 0.5))
    };
    let r = SMALL_RADIUS;
    let deck = machinery::deckhead(layout, inlet, gear.top - 0.49);
    if deck.is_nan() {
        return routes;
    }

    let height = deck - machinery::BEAMS - r - 0.03;
    if height - r < gear.top + 0.05 {
        return routes;
    }

    let beside = area.grow(0.25);
    for boiler in &space.boilers {
        let side = &space.sides[boiler.side];
        let scale = boiler.radius * 2.0 / machinery_fittings::FRONT_CIRCLE as f64;
        let start = side.at(
            boiler.along,
            (machinery_fittings::SHELL_BOX.z as f64 * scale) + 0.02,
            SMALL_OFF,
        );
        let over = machinery::deckhead(layout, Vec2::new(start.x, start.z), start.y - 0.49);
        if height - start.y < VALVE_LENGTH + (r * 4.0)
            || (!over.is_nan() && over - machinery::BEAMS < height + (r * FLARE))
        {
            continue;
        }

        let up = start.with_y(height);
        let athwart = side.outward.x.abs() > 0.5;
        let along = if athwart {
            Vec3::new(
                start.x,
                height,
                clamp(start.z, beside.position.y, beside.end().y),
            )
        } else {
            Vec3::new(
                clamp(start.x, beside.position.x, beside.end().x),
                height,
                start.z,
            )
        };
        let aft = if athwart {
            Vec3::new(inlet.x, height, along.z)
        } else {
            Vec3::new(along.x, height, inlet.y)
        };
        let mut route = Route::new(r, space.room, Vec3::new(side.along.x, 0.0, side.along.y));
        for point in [
            start,
            up,
            along,
            aft,
            Vec3::new(inlet.x, height, inlet.y),
            Vec3::new(inlet.x, gear.top, inlet.y),
        ] {
            add(&mut route.points, point);
        }

        // The stop valve at the head of the pipe up the bulkhead.
        route.valve_leg = 0;
        route.valve_at = (height - start.y) - (VALVE_LENGTH * r / MADE_RADIUS * 0.5) - (r * 2.0);
        routes.push(route);
    }

    routes
}

/// A liner's mains over her boilers to her largest engines abaft them, and each boiler's branch.
fn mains<'a>(layout: &ShipLayout, spaces: &[Space<'a>], lamps: &[Vec3]) -> Vec<Route<'a>> {
    let mut routes = Vec::new();
    let boiler_rooms: Vec<&Space<'a>> = spaces
        .iter()
        .filter(|space| {
            space.kind == RoomKind::Boiler
                && space
                    .machines
                    .iter()
                    .any(|found| found.piece == Piece::Boiler)
        })
        .collect();
    if boiler_rooms.is_empty() {
        return routes;
    }

    let mut aftmost = f64::INFINITY;
    let mut reach = f64::NEG_INFINITY;
    let mut top = f64::NEG_INFINITY;
    for room in &boiler_rooms {
        aftmost = aftmost.min(room.room.area.position.x);
        reach = reach.max(room.room.area.end().x);
        for boiler in &room.machines {
            top = top.max(boiler.blocker.top);
        }
    }

    let mut engines: Option<&Space<'a>> = None;
    for space in spaces {
        if space.kind == RoomKind::Engine
            && space.room.area.end().x <= aftmost + 0.5
            && space
                .machines
                .iter()
                .any(|found| found.piece == Piece::Engine)
            && engines.is_none_or(|engines| space.room.area.end().x > engines.room.area.end().x)
        {
            engines = Some(space);
        }
    }

    let Some(engines) = engines else {
        return routes;
    };

    let mut largest: Option<&machinery::Found> = None;
    for found in &engines.machines {
        largest = if found.piece == Piece::Engine
            && largest.is_none_or(|largest| {
                found.blocker.area.get_area() > largest.blocker.area.get_area()
            }) {
            Some(found)
        } else {
            largest
        };
    }
    let largest = largest.expect("the engine room has an engine");

    let r = MAIN_RADIUS;
    let mut height = top + MAIN_RISE;
    for room in &boiler_rooms {
        let middle = room.room.area.get_center();
        let deck = machinery::deckhead(layout, middle, room.room.floor_height);
        if !deck.is_nan() {
            height = height.min(deck - machinery::BEAMS - r - 0.05);
        }
    }

    let mut served: Vec<&machinery::Found> = engines
        .machines
        .iter()
        .filter(|found| {
            found.piece == Piece::Engine && machinery::alike(found.blocker, largest.blocker)
        })
        .collect();
    served.sort_by(|a, b| {
        a.blocker
            .area
            .get_center()
            .y
            .total_cmp(&b.blocker.area.get_center().y)
    });
    let mut lines = Vec::new();
    for engine in &served {
        // Into its engine's forward face over a head's height, clear over her boilers.
        if height - r <= top
            || height + r >= engine.blocker.top - 0.1
            || height - r <= engine.blocker.bottom + HEADROOM
        {
            return routes;
        }

        lines.push(engine.blocker.area.get_center().y);
    }

    if lines.is_empty() {
        return routes;
    }

    // Under every deck and lamp over a line, by its flanges and a globe.
    for &y in &lines {
        let plan = Rect2::new(Vec2::new(served[0].blocker.area.end().x, y), Vec2::ZERO)
            .expand(Vec2::new(reach, y))
            .grow(r * FLARE);
        for platform in &layout.platforms {
            if platform.height > top + 0.1 && platform.area.intersects(plan, false) {
                height = height.min(platform.height - machinery::BEAMS - (r * FLARE) - 0.03);
            }
        }

        for lamp in lamps {
            if lamp.y > height
                && (lamp.z - y).abs() < r + 0.3
                && lamp.x > served[0].blocker.area.end().x - 0.3
                && lamp.x < reach
            {
                height = height.min(lamp.y - LAMP_CLEAR - (r * FLARE) - 0.01);
            }
        }
    }

    if height - top < VALVE_LENGTH + (BRANCH_RADIUS * 2.0) {
        return Vec::new();
    }

    // Each line nearest its engine's middle that is clear, jogged to it inside the bulkhead.
    let mut fore = f64::NEG_INFINITY;
    for room in &boiler_rooms {
        for boiler in &room.machines {
            fore = fore.max(boiler.blocker.area.get_center().x);
        }
    }

    let bulkhead = engines.room.area.end().x;
    let mut chosen: Vec<f64> = Vec::new();
    let mut main_routes: Vec<Route<'a>> = Vec::new();
    for index in 0..lines.len() {
        let face = served[index].blocker.area.end().x;
        let mut found: Option<Route<'a>> = None;
        let mut step = 0;
        while step <= 2 * SEARCH && found.is_none() {
            let y = lines[index]
                + (((step + 1) / 2) as f64 * SEARCH_STEP * if step % 2 == 1 { 1.0 } else { -1.0 });
            step += 1;
            if chosen.iter().any(|other| (other - y).abs() < LINES_APART) {
                continue;
            }

            let mut main = Route::new(r, engines.room, Vec3::new(0.0, 0.0, 1.0));
            main.main = true;
            main.capped = true;
            let jog = (bulkhead + face) * 0.5;
            add(&mut main.points, Vec3::new(fore, height, y));
            add(&mut main.points, Vec3::new(jog, height, y));
            add(&mut main.points, Vec3::new(jog, height, lines[index]));
            add(&mut main.points, Vec3::new(face, height, lines[index]));
            if clear(layout, &main, lamps) {
                found = Some(main);
                chosen.push(y);
            }
        }

        let Some(found) = found else {
            return routes;
        };

        main_routes.push(found);
    }

    let mut forward = vec![f64::NEG_INFINITY; main_routes.len()];
    for room in &boiler_rooms {
        for boiler in &room.machines {
            let at = boiler.blocker.area.get_center();
            let line = nearest(&chosen, at.y);
            let y = if (at.y - chosen[line]).abs() <= 0.3 {
                chosen[line]
            } else {
                at.y
            };
            let mut branch = Route::new(BRANCH_RADIUS, room.room, Vec3::new(1.0, 0.0, 0.0));
            branch.flanged = false;
            add(&mut branch.points, Vec3::new(at.x, boiler.blocker.top, y));
            add(&mut branch.points, Vec3::new(at.x, height, y));
            add(&mut branch.points, Vec3::new(at.x, height, chosen[line]));
            branch.valve_leg = 0;
            branch.valve_at = VALVE_LENGTH * branch.radius / MADE_RADIUS * 0.5;
            routes.push(branch);
            forward[line] = forward[line].max(at.x);
        }
    }

    for (index, mut main) in main_routes.into_iter().enumerate() {
        if forward[index] == f64::NEG_INFINITY {
            continue;
        }

        // From its forward boiler's branch, a stop valve before the engine room's bulkhead.
        main.points[0] = main.points[0].with_x(forward[index]);
        let jog = main.points[1].x;
        for room in &boiler_rooms {
            for wall in [room.room.area.position.x, room.room.area.end().x] {
                if wall < forward[index] - 0.5
                    && wall > jog + 0.3
                    && !main.bulkheads.iter().any(|each| (each - wall).abs() < 0.3)
                {
                    main.bulkheads.push(wall);
                }
            }
        }

        let valve = bulkhead + 1.0;
        if valve < forward[index] - (VALVE_LENGTH * r / MADE_RADIUS) {
            main.valve_leg = 0;
            main.valve_at = forward[index] - valve;
        }

        routes.push(main);
    }

    routes
}

/// Level legs a head over decks and stairs, every leg clear of lamps and under the beams.
pub fn clear(layout: &ShipLayout, route: &Route, lamps: &[Vec3]) -> bool {
    let r = route.radius;
    for index in 0..route.points.len().saturating_sub(1) {
        let from = route.points[index];
        let to = route.points[index + 1];
        for &lamp in lamps {
            if distance(lamp, from, to) < LAMP_CLEAR + (r * FLARE) {
                return false;
            }
        }

        if (from.y - to.y).abs() > 0.01 {
            for platform in &layout.platforms {
                if platform.area.grow(r).has_point(Vec2::new(from.x, from.z))
                    && platform.height > from.y.min(to.y) + 0.05
                    && platform.height - machinery::BEAMS < from.y.max(to.y) + r
                {
                    return false;
                }
            }

            continue;
        }

        let bottom = from.y - r;
        let plan = Rect2::new(Vec2::new(from.x.min(to.x), from.z.min(to.z)), Vec2::ZERO)
            .expand(Vec2::new(from.x.max(to.x), from.z.max(to.z)));
        let near = plan.grow(OVERHEAD_REACH);
        for platform in &layout.platforms {
            if platform.area.intersects(near, false)
                && platform.height < bottom
                && bottom - platform.height < HEADROOM
            {
                return false;
            }

            // Nor may it run into a deck under its beams.
            if platform.area.intersects(plan.grow(r), false)
                && platform.height >= bottom
                && platform.height - machinery::BEAMS < from.y + (r * FLARE)
            {
                return false;
            }
        }

        for ramp in &layout.ramps {
            if !ramp.area.intersects(near, false) {
                continue;
            }

            let under = intersection(ramp.area, near);
            let one = ramp.height_at(under.position.x, under.position.y);
            let other = ramp.height_at(under.end().x, under.end().y);
            if one.min(other) < bottom && one.max(other) > bottom - HEADROOM {
                return false;
            }
        }
    }

    true
}

fn draw<'a>(layout: &ShipLayout, route: &Route<'a>, placed: &mut Vec<Placed<'a>>) {
    let r = route.radius;
    let s = (r / MADE_RADIUS) as f32;
    let bend_trim = r;
    let valve_half = VALVE_LENGTH * s as f64 * 0.5;
    let points = &route.points;
    if route.capped {
        put(placed, route, BEND, points[0], points[1] - points[0], s, s);
    }

    for index in 0..points.len().saturating_sub(1) {
        let from = points[index];
        let to = points[index + 1];
        let way = to - from;
        let length = way.length();
        let unit = way / length;
        if index > 0 {
            put(placed, route, BEND, from, unit, s, s);
        }

        let mut cuts = Vec::new();
        let start = if index > 0 || route.capped {
            bend_trim
        } else {
            0.0
        };
        let end = if index + 2 < points.len() {
            length - bend_trim
        } else {
            length
        };
        if index as i32 == route.valve_leg && !route.valve_at.is_nan() {
            put(
                placed,
                route,
                VALVE,
                from + (unit * route.valve_at),
                unit,
                s,
                s,
            );
            cuts.push(route.valve_at - valve_half);
            cuts.push(route.valve_at + valve_half);
        }

        let mut flanges = Vec::new();
        if route.main {
            for bulkhead in &route.bulkheads {
                flanges.push((bulkhead - from.x).abs());
            }
        }

        let runs = if cuts.len() == 2 {
            vec![(start, cuts[0]), (cuts[1], end)]
        } else {
            vec![(start, end)]
        };

        for (a, b) in runs {
            let mut joints = vec![a];
            for &flange in &flanges {
                if flange > a + 0.3 && flange < b - 0.3 {
                    joints.push(flange);
                }
            }

            joints.push(b);
            joints.sort_by(f64::total_cmp);
            for joint in 0..joints.len() - 1 {
                let low = joints[joint];
                let high = joints[joint + 1];
                if high - low < 0.05 {
                    continue;
                }

                let lengths = 1.max(((high - low) / FLANGE_SPAN).ceil() as i32);
                let each = (high - low) / lengths as f64;
                for piece in 0..lengths {
                    let middle = low + ((piece as f64 + 0.5) * each);
                    put(
                        placed,
                        route,
                        PIPE,
                        from + (unit * middle),
                        unit,
                        each as f32,
                        s,
                    );
                    if piece > 0 || joint > 0 {
                        put(
                            placed,
                            route,
                            FLANGE,
                            from + (unit * (low + (piece as f64 * each))),
                            unit,
                            s,
                            s,
                        );
                    }
                }
            }
        }

        if index + 2 == points.len() {
            // Not flanged: a branch into its main at a tee.
            if route.flanged {
                put(placed, route, FLANGE, to - (unit * 0.02), unit, s, s);
            } else {
                put(placed, route, BEND, to, unit, s, s);
            }
        }

        if way.y.abs() < 0.01 && length > HANGER_SPAN * 0.5 {
            let hangers = 1.max((length / HANGER_SPAN).floor() as i32);
            for hanger in 0..hangers {
                let at = from + (unit * (length * (hanger as f64 + 0.5) / hangers as f64));
                let deck = machinery::deckhead(layout, Vec2::new(at.x, at.z), at.y - 0.49);
                let foot = at.y + r + (0.05 * s as f64);
                let reach = deck - machinery::BEAMS - foot;
                if deck.is_nan() || reach < 0.05 {
                    continue;
                }

                put(placed, route, CLIP, at, unit, s, s);
                let place = crate::axes::point(Vec3::new(at.x, foot, at.z));
                let along = crate::axes::point(unit);
                placed.push(Placed {
                    part: ROD,
                    room: route.room,
                    place: stand_scaled(
                        place,
                        along,
                        -cross(along, GVec3::Y),
                        GVec3::Y,
                        GVec3::new(1.0, 1.0, reach as f32),
                    ),
                });
            }
        }
    }
}

/// Its up is the world's on a level leg, else the route's side.
fn put<'a>(
    placed: &mut Vec<Placed<'a>>,
    route: &Route<'a>,
    part: &'static str,
    at: Vec3,
    way: Vec3,
    along: f32,
    across: f32,
) {
    let x = crate::axes::point(way).normalize();
    let up = if x.y.abs() < 0.7 {
        GVec3::Y
    } else {
        crate::axes::point(route.side).normalize()
    };
    let up = (up - (x * up.dot(x))).normalize();
    let forward = cross(x, up);
    placed.push(Placed {
        part,
        room: route.room,
        place: stand_scaled(
            crate::axes::point(at),
            x,
            -forward,
            up,
            GVec3::new(along, across, across),
        ),
    });
}

fn add(points: &mut Vec<Vec3>, point: Vec3) {
    if points
        .last()
        .is_some_and(|&last| last.distance_to(point) < 0.05)
    {
        return;
    }

    // A point in line with the two before it only lengthens the leg.
    if points.len() > 1 {
        let a = points[points.len() - 2];
        let b = points[points.len() - 1];
        let first = (b - a) / (b - a).length();
        let second = (point - b) / (point - b).length();
        if first.dot(second) > 0.9999 {
            let last = points.len() - 1;
            points[last] = point;
            return;
        }
    }

    points.push(point);
}

fn nearest(lines: &[f64], y: f64) -> usize {
    let mut best = 0;
    for index in 1..lines.len() {
        if (lines[index] - y).abs() < (lines[best] - y).abs() - 1e-6 {
            best = index;
        }
    }

    best
}

fn clamp(value: f64, low: f64, high: f64) -> f64 {
    low.max(high.min(value))
}

fn intersection(a: Rect2, b: Rect2) -> Rect2 {
    let low = Vec2::new(
        a.position.x.max(b.position.x),
        a.position.y.max(b.position.y),
    );
    let high = Vec2::new(a.end().x.min(b.end().x), a.end().y.min(b.end().y));
    Rect2::new(
        low,
        Vec2::new(0.0f64.max(high.x - low.x), 0.0f64.max(high.y - low.y)),
    )
}

fn distance(point: Vec3, from: Vec3, to: Vec3) -> f64 {
    let way = to - from;
    let t = clamp(
        (point - from).dot(way) / way.length_squared().max(1e-9),
        0.0,
        1.0,
    );
    point.distance_to(from + (way * t))
}
