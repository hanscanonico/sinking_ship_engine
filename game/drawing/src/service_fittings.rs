//! Baths, squash court, service rooms and wheelhouse dressed (tools/models/service.py).

use crate::axes;
use crate::door_leaf::Leaf;
use crate::fittings::{stand_scaled, way, Fittings, Kit};
use crate::public_fittings::{self as public, Lamps};
use crate::room_kind::RoomKind;
use crate::room_kinds::{self, Says};
use crate::room_walls::{RoomWalls, Wall, HEADROOM, OUTWARD};
use crate::survey::Survey;
use crate::wall_dresser::{stepped, unglazed, Pane, WallDresser, WallPart, BESIDE, GLASS_CLEAR};
use glam::Vec3 as GVec3;
use sim::rect2::Rect2;
use sim::ship_room::ShipRoom;
use sim::sim_math::SimMath;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::ops::Range;
use std::sync::Arc;

pub use crate::wall_dresser::Placed;

pub const POOL_SIDE: &str = "pool_side";
pub(crate) const POOL_RIM: &str = "pool_rim";
pub const POOL_WATER: &str = "pool_water";
pub const POOL_LADDER: &str = "pool_ladder";
pub const SKIRTING: &str = "tile_skirting";
pub const COURSE: &str = "tile_course";
pub const DADO: &str = "moorish_dado";
pub const NICHE: &str = "niche";
pub(crate) const FRIEZE: &str = "frieze";
pub const LANTERN: &str = "bath_lantern";
pub const LINE: &str = "court_line";
pub(crate) const FASCIA: &str = "gallery_fascia";
pub const PAN_RACK: &str = "pan_rack";
pub(crate) const DRESSER: &str = "dresser";
pub const WALL_BARS: &str = "wall_bars";
pub(crate) const PLAQUE: &str = "plaque";
pub(crate) const PIGEONHOLES: &str = "pigeonholes";
pub(crate) const MAIL_SACK: &str = "mail_sack";
pub const WHEEL: &str = "wheel_stand";
pub(crate) const CHART_CASE: &str = "chart_case";
pub(crate) const VOICE_PIPE: &str = "voice_pipe";
pub(crate) const CASTING: &[&str] = &[WHEEL, DRESSER];

const PARTS: [&str; 24] = [
    POOL_SIDE,
    POOL_RIM,
    POOL_WATER,
    POOL_LADDER,
    COURSE,
    DADO,
    NICHE,
    FRIEZE,
    LANTERN,
    LINE,
    FASCIA,
    PAN_RACK,
    DRESSER,
    WALL_BARS,
    PLAQUE,
    PIGEONHOLES,
    MAIL_SACK,
    WHEEL,
    CHART_CASE,
    VOICE_PIPE,
    public::CLOCK,
    public::NOTICES,
    public::BUCKETS,
    public::MIRROR,
];

/// A box on a bath's floor this broad both ways is its pool.
pub(crate) const POOL_WIDTH: f64 = 2.0;
pub const RIM: f64 = 0.3;
pub(crate) const WATER_DOWN: f64 = 0.035;

/// LinerBath.BAY.
pub(crate) const BAY: f64 = 1.2;

pub const DADO_HEIGHT: f64 = 1.0;
pub const NICHE_HALF: f64 = 0.29;
pub const NICHE_TOP: f64 = 1.9;
pub(crate) const NICHE_PITCH: f64 = 3.6;
pub(crate) const FRIEZE_FOOT: f64 = 1.95;
pub const FRIEZE_DEPTH: f64 = 0.32;
pub const LANTERN_DROP: f64 = 0.62;
pub const LANTERN_REACH: f64 = 0.22;

/// Squash lines' tops (LinerSquash).
pub(crate) const TIN: f64 = 0.48;
pub(crate) const SERVICE: f64 = 1.78;
pub const FRONT_OUT: f64 = 4.57;
pub(crate) const BACK_OUT: f64 = 2.13;
pub const LINE_BROAD: f64 = 0.05;
pub const FASCIA_DEEP: f64 = 0.35;

/// Pans' drop under the rack's bar.
pub const RACK_DROP: f64 = 0.34;
const RACK_OUT: f64 = 0.38;
pub(crate) const RACK_BAY: f64 = 1.5;
pub const DRESSER_HALF: f64 = 0.72;
pub const DRESSER_TOP: f64 = 1.8;

pub const BAR_BAY: f64 = 0.62;
pub(crate) const BAR_BAYS: usize = 4;
/// LinerService._wall_bars' own margin off a pane.
pub(crate) const BAR_GLASS: f64 = 0.03;
pub const HOLE_BAY: f64 = 0.98;
pub(crate) const SACK_SPACING: f64 = 0.55;
pub const SACK_TOP: f64 = 0.46;
const SACK_HALF: f64 = 0.13;
const SACK_OUT: f64 = 0.24;

pub const WHEEL_HALF: f64 = 0.77;
pub const WHEEL_TOP: f64 = 1.48;
pub const CASE_HALF: f64 = 0.52;
pub const CASE_TOP: f64 = 1.76;
pub(crate) const PIPE_MOUTH: f64 = 1.5;

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) {
        return;
    }
    let layout = fittings.shared();
    let placed = {
        let indoors = fittings.indoors();
        let sorting = indoors
            .as_ref()
            .map(|i| i.as_ref() as &dyn Fn(GVec3) -> bool);
        let lamps = public::hung(layout);
        placements(
            fittings.survey(),
            sorting,
            Some(&lamps),
            Some(fittings.leaves()),
        )
    };
    for placed in placed {
        let room = &layout.rooms[placed.room];
        let middle = room.area.get_center();
        let inside = fittings.inside(axes::point_of(middle.x, room.floor_height + 1.0, middle.y));
        fittings.add(placed.part, placed.place, inside);
    }
}

/// The boxes ShipDrawing leaves to these models.
pub fn drawn(survey: &Survey) -> Vec<usize> {
    let layout = survey.layout();
    let mut walls = survey.walls();
    let kinds = survey.kinds();
    let mut found = Vec::new();
    for (index, kind) in kinds.iter().enumerate() {
        if *kind == RoomKind::Bath {
            found.extend(pools(&mut walls, &layout.rooms[index]));
        }
    }
    found
}

pub(crate) fn pools(walls: &mut RoomWalls, room: &ShipRoom) -> Vec<usize> {
    let layout = Arc::clone(walls.layout());
    walls
        .boxes_at(room, 0.0)
        .into_iter()
        .filter(|&index| {
            let found = &layout.blockers[index];
            found.area.size.x.min(found.area.size.y) >= POOL_WIDTH && found.top - found.bottom < 2.0
        })
        .collect()
}

pub(crate) fn is_office(room: &ShipRoom) -> bool {
    room_kinds::is_office(&room.name)
}

/// With no `lamps`, no lanterns.
pub fn placements(
    survey: &Survey,
    indoors: Option<&dyn Fn(GVec3) -> bool>,
    lamps: Option<Lamps>,
    leaves: Option<&[Leaf]>,
) -> Vec<Placed> {
    let mut work = Work {
        work: WallDresser::new(survey, indoors, leaves),
        lamps,
    };
    work.dress();
    work.work.placed
}

/// Tile laid along a wall, from its foot to its top over the floor.
struct Band {
    part: &'static str,
    rise: Range<f64>,
    /// Its bays' widths go up by this: of few widths, they are drawn in few calls.
    step: f64,
}

const COURSES: [Band; 2] = [
    Band {
        part: SKIRTING,
        rise: 0.0..0.15,
        step: BAY,
    },
    Band {
        part: COURSE,
        rise: 1.21..1.29,
        step: BAY,
    },
];
const MOORISH: [Band; 2] = [
    Band {
        part: DADO,
        rise: 0.0..DADO_HEIGHT,
        step: 0.05,
    },
    Band {
        part: FRIEZE,
        rise: FRIEZE_FOOT..FRIEZE_FOOT + FRIEZE_DEPTH,
        step: 0.05,
    },
];

/// Of a band's height, less under a stair is left bare.
const BAND_LEAST: f64 = 0.3;

/// Metres every other bay stands proud, so two that lap do not flicker.
const PROUD: f64 = 0.0005;

/// Bays from end to end of a stretch, each lapping the next where their width is stepped up.
fn lapped(from: f64, to: f64, step: f64) -> impl Iterator<Item = (f64, f64)> {
    let long = to - from;
    let count = (long / BAY).ceil().max(1.0);
    let wide = if count > 1.0 {
        (long / count / step).ceil() * step
    } else {
        long
    };
    let pitch = (long - wide) / (count - 1.0).max(1.0);
    (0..count as i32).map(move |index| {
        let start = from + pitch * f64::from(index);
        (start, start + wide)
    })
}

fn spans(from: f64, to: f64) -> Vec<(f64, f64)> {
    let count = (((to - from) / BAY).ceil() as i32).max(1);
    (0..count)
        .map(|index| {
            (
                from + (to - from) * index as f64 / count as f64,
                from + (to - from) * (index + 1) as f64 / count as f64,
            )
        })
        .collect()
}

struct Work<'s> {
    work: WallDresser<'s>,
    lamps: Option<Lamps<'s>>,
}

impl<'s> std::ops::Deref for Work<'s> {
    type Target = WallDresser<'s>;
    fn deref(&self) -> &WallDresser<'s> {
        &self.work
    }
}

impl std::ops::DerefMut for Work<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.work
    }
}

impl Work<'_> {
    fn dress(&mut self) {
        let kinds = self.survey.kinds();
        if !kinds.iter().any(|kind| {
            matches!(
                kind,
                RoomKind::Bath | RoomKind::Squash | RoomKind::Service | RoomKind::Helm
            )
        }) {
            return;
        }
        let layout = Arc::clone(&self.layout);
        self.find_glass();
        for (index, kind) in kinds.iter().enumerate() {
            let room = &layout.rooms[index];
            let says = |what| room_kinds::says(&room.name, what);
            let glass = self.glass_of(index);
            match kind {
                RoomKind::Bath => {
                    if says(Says::TurkishBath) {
                        self.turkish(index, &glass);
                    } else if says(Says::SwimmingBath) {
                        self.swimming(index, &glass);
                    }
                }
                RoomKind::Squash => {
                    if !says(Says::Gallery) {
                        self.squash(index);
                    }
                }
                RoomKind::Service => {
                    if says(Says::Galley) {
                        self.galley(index, &glass);
                    } else if says(Says::Gymnasium) {
                        self.gymnasium(index, &glass);
                    } else if is_office(room) {
                        self.office(index, &glass, says(Says::Post));
                    }
                }
                RoomKind::Helm => self.helm(index, &glass),
                _ => {}
            }
        }
    }

    fn tiled(&mut self, room: usize) -> Vec<Wall> {
        let mut faces = self.walls.of(room);
        faces.extend(self.walls.cased(room));
        faces
    }

    fn tile(&mut self, room: usize, bands: &[Band], glass: &[Pane]) {
        for wall in self.tiled(room) {
            for band in bands {
                self.band(&wall, band, glass);
            }
        }
    }

    /// Broken by panes alone: it is thinner than whatever else stands at the wall.
    fn band(&mut self, wall: &Wall, band: &Band, glass: &[Pane]) {
        let (foot, high) = (band.rise.start, band.rise.end - band.rise.start);
        let bare = unglazed(wall, band.rise.clone(), glass).into_iter();
        let bays = bare.flat_map(|(from, to)| lapped(from, to, band.step).enumerate());
        for (index, (a, b)) in bays {
            let along = (a + b) * 0.5;
            let deep = high.min(self.head_over(wall, along) - foot);
            if deep < high * BAND_LEAST {
                continue;
            }
            let off = if index % 2 == 0 { 0.0 } else { PROUD };
            self.put(
                band.part,
                wall.room,
                wall.at(along, foot, off),
                wall.right(),
                wall.normal(),
                GVec3::new((b - a) as f32, 1.0, (deep / high) as f32),
                foot > HEADROOM,
                None,
            );
        }
    }

    fn swimming(&mut self, room: usize, glass: &[Pane]) {
        let layout = Arc::clone(&self.layout);
        for pool in pools(&mut self.walls, &layout.rooms[room]) {
            self.pool(room, pool);
        }
        self.tile(room, &COURSES, glass);
        let mut longest: Option<Wall> = None;
        for wall in self.walls.of(room) {
            if self.clear(
                &wall,
                wall.middle() - 0.16..wall.middle() + 0.16,
                1.85..2.25,
                glass,
                GLASS_CLEAR,
            ) && self.head_over(&wall, wall.middle()) > 2.25
                && longest.is_none_or(|l| wall.length() > l.length())
            {
                longest = Some(wall);
            }
        }
        if let Some(longest) = longest {
            self.put(
                public::CLOCK,
                room,
                longest.at(longest.middle(), 2.05, 0.0),
                longest.right(),
                longest.normal(),
                GVec3::ONE,
                false,
                None,
            );
        }
    }

    fn pool(&mut self, room: usize, pool: usize) {
        let the_box = self.layout.blockers[pool].clone();
        let area = the_box.area;
        let top = the_box.top;
        let height = the_box.top - the_box.bottom;
        let middle = area.get_center();
        let inner = area.grow(-RIM);
        for side in 0..4 {
            let outward = OUTWARD[side];
            let along_x = side % 2 == 0;
            let length = if along_x { area.size.x } else { area.size.y };
            let half = if along_x {
                area.size.y * 0.5
            } else {
                area.size.x * 0.5
            };
            let on = middle + outward * half;
            let across = Vec2::new(-outward.y, outward.x);
            self.put(
                POOL_SIDE,
                room,
                Vec3::new(on.x, top, on.y),
                across,
                outward,
                GVec3::new(length as f32, 1.0, height as f32),
                false,
                Some(pool),
            );

            // The long strips run the pool's whole length, the short between them.
            let strip = if along_x { area.size.x } else { inner.size.y };
            let rim = middle + outward * (half - RIM * 0.5);
            self.put(
                POOL_RIM,
                room,
                Vec3::new(rim.x, top, rim.y),
                across,
                outward,
                GVec3::new(strip as f32, RIM as f32, 1.0),
                false,
                Some(pool),
            );
        }
        self.put(
            POOL_WATER,
            room,
            Vec3::new(middle.x, top - WATER_DOWN, middle.y),
            Vec2::new(1.0, 0.0),
            Vec2::new(0.0, -1.0),
            GVec3::new(
                inner.size.x as f32,
                inner.size.y as f32,
                (height - WATER_DOWN - 0.05) as f32,
            ),
            false,
            Some(pool),
        );
        let steps = Vec2::new(inner.position.x, middle.y);
        self.put(
            POOL_LADDER,
            room,
            Vec3::new(steps.x, top, steps.y),
            Vec2::new(0.0, -1.0),
            Vec2::new(1.0, 0.0),
            GVec3::ONE,
            false,
            Some(pool),
        );
    }

    fn turkish(&mut self, room: usize, glass: &[Pane]) {
        self.tile(room, &MOORISH, glass);
        for wall in self.tiled(room) {
            if self.outdoors_beyond(&wall) {
                continue;
            }
            let count = (wall.length() / NICHE_PITCH).floor() as i32;
            for index in 0..count {
                let along = wall.from + wall.length() * (index as f64 + 0.5) / count as f64;
                if self.head_over(&wall, along) > NICHE_TOP
                    && self.clear_behind_furniture(
                        &wall,
                        along - NICHE_HALF..along + NICHE_HALF,
                        0.0..NICHE_TOP,
                        glass,
                        GLASS_CLEAR,
                    )
                {
                    self.put(
                        NICHE,
                        room,
                        wall.at(along, 0.0, 0.0),
                        wall.right(),
                        wall.normal(),
                        GVec3::ONE,
                        false,
                        None,
                    );
                }
            }
        }
        let Some(lamps) = self.lamps else {
            return;
        };
        let floor = self.layout.rooms[room].floor_height;
        for hung in lamps(room) {
            let mount = hung.mount;
            let at = Vec2::new(mount.x, mount.z);
            if !hung.fitted
                || hung.out.y > -0.9
                || mount.y - LANTERN_DROP < floor + HEADROOM
                || self.walls.over_a_ramp(
                    Rect2::new(at, Vec2::ZERO).grow(LANTERN_REACH + BESIDE),
                    floor - 0.01,
                    mount.y,
                )
            {
                continue;
            }
            self.put(
                LANTERN,
                room,
                mount,
                Vec2::new(1.0, 0.0),
                Vec2::new(0.0, -1.0),
                GVec3::ONE,
                true,
                None,
            );
        }
    }

    /// Its front wall is the end wall with the most room over it.
    fn squash(&mut self, room: usize) {
        let walls = self.walls.of(room);
        let mut front: Option<Wall> = None;
        let mut most = f64::NEG_INFINITY;
        for wall in &walls {
            let over = if wall.along_x() {
                f64::NEG_INFINITY
            } else {
                self.head_over(wall, wall.middle())
            };
            if !over.is_nan() && over > most {
                front = Some(*wall);
                most = over;
            }
        }
        let Some(front) = front else {
            return;
        };
        let layout = Arc::clone(&self.layout);
        let the_room = &layout.rooms[room];
        let depth = the_room.area.size.x;
        let mut play = depth;
        let mut out = 0.1;
        while out < depth {
            if self.over(the_room, front.on_plan(front.middle(), front.half + out))
                < FRONT_OUT + LINE_BROAD
            {
                play = out - 0.05;
                break;
            }
            out += 0.05;
        }
        // A line runs its whole side: over a doorway the wall of the deck above carries it.
        let mut sides: Vec<Wall> = Vec::new();
        for wall in &walls {
            match sides.iter_mut().find(|side| side.side == wall.side) {
                Some(side) => {
                    side.from = side.from.min(wall.from);
                    side.to = side.to.max(wall.to);
                    side.half = side.half.min(wall.half);
                }
                None => sides.push(*wall),
            }
        }
        // A side with no wall of its own (a trunk's face) takes its line all the same.
        let area = the_room.area;
        for side in 0..4 {
            if sides.iter().any(|wall| wall.side == side) {
                continue;
            }
            let (from, to) = if side % 2 == 0 {
                (area.position.x, area.end().x)
            } else {
                (area.position.y, area.end().y)
            };
            let line = [area.position.y, area.end().x, area.end().y, area.position.x][side];
            sides.push(Wall {
                room,
                floor: the_room.floor_height,
                side,
                from,
                to,
                half: 0.0,
                line,
            });
        }
        for wall in &sides {
            if wall.side == front.side {
                for top in [TIN, SERVICE, FRONT_OUT] {
                    self.stripe(wall, wall.from, wall.to, top, top);
                }
            } else if !wall.along_x() {
                self.stripe(wall, wall.from, wall.to, BACK_OUT, BACK_OUT);
            } else {
                // Along a side, by how far from the front wall's face.
                let face = front.on_plan(front.middle(), front.half);
                let face_along = face.x;
                let toward = front.normal().x;
                let bend = face_along + toward * play;
                let tops = |along: f64| {
                    SimMath::lerp(
                        FRONT_OUT,
                        BACK_OUT,
                        ((along - face_along) * toward / play).clamp(0.0, 1.0),
                    )
                };
                let mut stops = vec![wall.from, wall.to];
                if bend > wall.from && bend < wall.to {
                    stops.insert(1, bend);
                }
                for pair in stops.windows(2) {
                    self.stripe(wall, pair[0], pair[1], tops(pair[0]), tops(pair[1]));
                }
            }
        }
        if play < depth - 0.1 {
            let edge = front.on_plan(front.middle(), front.half + play + 0.1);
            let deck = self.walls.ceiling(the_room, edge.x, edge.y);
            if deck - FASCIA_DEEP >= the_room.floor_height + HEADROOM {
                for (a, b) in spans(front.from, front.to) {
                    let at = front.on_plan((a + b) * 0.5, front.half + play);
                    let spot = Rect2::new(at, Vec2::ZERO).grow(0.2);
                    if self
                        .walls
                        .over_a_ramp(spot, the_room.floor_height + 0.5, deck + 0.1)
                    {
                        continue;
                    }
                    self.put(
                        FASCIA,
                        room,
                        Vec3::new(at.x, deck, at.y),
                        front.right(),
                        -front.normal(),
                        GVec3::new((b - a) as f32, 1.0, 1.0),
                        true,
                        None,
                    );
                }
            }
        }
    }

    /// Its top `from_top` over the floor at `a` to `to_top` at `b`, on the wall as it stands there.
    fn stripe(&mut self, wall: &Wall, a: f64, b: f64, from_top: f64, to_top: f64) {
        for (from, to) in spans(a, b) {
            let top_from = SimMath::lerp(from_top, to_top, (from - a) / (b - a));
            let top_to = SimMath::lerp(from_top, to_top, (to - a) / (b - a));
            let need = top_from.max(top_to) + LINE_BROAD;
            if self.head_over(wall, from) < need || self.head_over(wall, to) < need {
                continue;
            }
            let middle = (top_from + top_to - LINE_BROAD) * 0.5;
            let Some(out) = self.stands_out(wall, from..to, middle) else {
                continue;
            };
            let start = axes::point(wall.at(from, top_from, out));
            let end = axes::point(wall.at(to, top_to, out));
            // The line's across is its run, its length the run's.
            let place = stand_scaled(start, end - start, way(wall.normal()), GVec3::Y, GVec3::ONE);
            self.placed.push(Placed {
                part: LINE,
                place,
                room: wall.room,
                overhead: false,
                blocker: None,
            });
        }
    }

    /// LinerService._galley.
    fn galley(&mut self, room: usize, glass: &[Pane]) {
        let around = self.walls.of(room);
        let mut buckets: Option<Wall> = None;
        for wall in &around {
            if wall.length() >= 2.0 && buckets.is_none_or(|b| wall.length() > b.length()) {
                buckets = Some(*wall);
            }
        }
        self.tile(room, &COURSES, glass);
        for wall in &around {
            let mut start = wall.from + 0.2;
            if Some(*wall) == buckets && self.hang_buckets(wall, wall.from + 0.55, glass) {
                start = wall.from + 1.2;
            }
            for (from, to) in self.unswept(wall, start, wall.to - 0.2, RACK_OUT) {
                self.pan_racks(wall, from, to, glass);
            }
            if !self.outdoors_beyond(wall) {
                let (from, to) = self.widest(wall, glass, 0.95, DRESSER_TOP);
                let room_for = 1.8f64.min(to - from - 0.2);
                if room_for >= 1.2 {
                    let wide = (room_for / (DRESSER_HALF * 2.0)) as f32;
                    self.put(
                        DRESSER,
                        room,
                        wall.at((from + to) * 0.5, 0.0, 0.0),
                        wall.right(),
                        wall.normal(),
                        GVec3::new(wide, 1.0, 1.0),
                        false,
                        None,
                    );
                }
            }
        }
    }

    /// None before a port: her sculleries' ports had pans hung over them.
    fn pan_racks(&mut self, wall: &Wall, from: f64, to: f64, glass: &[Pane]) {
        if to - from < RACK_BAY * 0.5 {
            return;
        }
        let bays = ((to - from) / RACK_BAY).floor().max(1.0);
        let bay = stepped((to - from) / bays);
        for index in 0..bays as i32 {
            let along = (from + to) * 0.5 + bay * (index as f64 + 0.5 - bays * 0.5);
            let bar = (HEADROOM + 0.4).min(self.head_over(wall, along) - 0.12);
            let before_glass = glass.iter().any(|pane| {
                pane.side == wall.side
                    && (pane.along - along).abs() < (pane.wide + bay) * 0.5
                    && pane.centre.y + pane.high * 0.5 > wall.floor + bar - RACK_DROP
            });
            if bar.is_nan()
                || before_glass
                || bar - RACK_DROP < HEADROOM
                || self.walls.over_a_ramp(
                    wall.rect(along - bay * 0.5, along + bay * 0.5, 0.0, 0.6),
                    wall.floor - 0.01,
                    wall.floor + bar,
                )
            {
                continue;
            }
            self.put(
                PAN_RACK,
                wall.room,
                wall.at(along, bar, 0.0),
                wall.right(),
                wall.normal(),
                GVec3::new((bay / RACK_BAY) as f32, 1.0, 1.0),
                true,
                None,
            );
        }
    }

    /// Where a set of wall bars may hang along a wall (LinerService._wall_bars), from its middle out.
    fn bar_bays(&mut self, wall: &Wall, glass: &[Pane]) -> Vec<f64> {
        let mut spots = Vec::new();
        let half = BAR_BAY * 0.5;
        let mut at = wall.from + half;
        while at <= wall.to - half + 1e-9 {
            if self.head_over(wall, at) > 2.36
                && self.clear(wall, at - half..at + half, 0.0..2.28, glass, BAR_GLASS)
            {
                spots.push(at);
                at += BAR_BAY + 0.02;
            } else {
                at += 0.05;
            }
        }
        let middle = wall.middle();
        spots.sort_by(|a: &f64, b: &f64| (a - middle).abs().total_cmp(&(b - middle).abs()));
        spots
    }

    /// LinerService._gymnasium: wall bars on the long wall with the most glass, or on a short one.
    fn gymnasium(&mut self, room: usize, glass: &[Pane]) {
        let area = self.layout.rooms[room].area;
        let along = if area.size.x >= area.size.y { 0 } else { 1 };
        let mut panes = [0; 4];
        for pane in glass {
            panes[pane.side] += 1;
        }
        let bars = if panes[along] >= panes[along + 2] {
            along
        } else {
            along + 2
        };
        let walls = self.walls.of(room).into_iter();
        let bays: Vec<(Wall, Vec<f64>)> = walls
            .map(|wall| (wall, self.bar_bays(&wall, glass)))
            .collect();
        let has_room = |(wall, spots): &(Wall, Vec<f64>)| wall.side == bars && !spots.is_empty();
        let most = bays.iter().max_by_key(|(_, spots)| spots.len());
        let elsewhere = most.filter(|_| !bays.iter().any(has_room));
        let bars = elsewhere.map_or(bars, |(wall, _)| wall.side);
        for (wall, spots) in bays {
            if wall.side == bars {
                for &spot in spots.iter().take(BAR_BAYS) {
                    self.put(
                        WALL_BARS,
                        room,
                        wall.at(spot, 0.0, 0.0),
                        wall.right(),
                        wall.normal(),
                        GVec3::ONE,
                        false,
                        None,
                    );
                }
            } else if wall.side == (bars + 2) % 4 {
                let (from, to) = self.widest(&wall, glass, 0.0, 2.2);
                let wide = 1.4f64.min(to - from - 0.4);
                let middle = (from + to) * 0.5;
                if wide >= 0.6 {
                    self.put(
                        public::MIRROR,
                        room,
                        wall.at(middle, public::MIRROR_HEIGHT, 0.0),
                        wall.right(),
                        wall.normal(),
                        GVec3::new((wide / (public::MIRROR_HALF * 2.0)) as f32, 1.0, 1.0),
                        false,
                        None,
                    );
                }
                let left = middle + wide * 0.5 + 0.3;
                if to - left >= 1.6 {
                    let spot = left + 0.4;
                    self.wall_part(
                        WallPart {
                            part: public::NOTICES,
                            height: public::NOTICES_HEIGHT,
                            half: public::NOTICES_HALF,
                            low: 1.15,
                            high: 1.75,
                            scale: GVec3::ONE,
                        },
                        &wall,
                        spot,
                        glass,
                    );
                    self.wall_part(
                        WallPart {
                            part: public::CLOCK,
                            height: 2.05,
                            half: public::CLOCK_RADIUS,
                            low: 1.85,
                            high: 2.25,
                            scale: GVec3::ONE,
                        },
                        &wall,
                        spot,
                        glass,
                    );
                    self.wall_part(
                        WallPart {
                            part: PLAQUE,
                            height: 1.5,
                            half: 0.2,
                            low: 1.3,
                            high: 1.7,
                            scale: GVec3::ONE,
                        },
                        &wall,
                        spot + 0.8,
                        glass,
                    );
                }
            }
        }
    }

    /// LinerService._office.
    fn office(&mut self, room: usize, glass: &[Pane], post: bool) {
        let mut around = self.walls.of(room);
        if around.is_empty() {
            return;
        }
        around.sort_by(|a, b| b.length().total_cmp(&a.length()));
        let sacks = if post { Some(around[0]) } else { None };
        let board = if post && around.len() > 1 {
            around[1]
        } else {
            around[0]
        };
        for wall in &around {
            if Some(*wall) == sacks {
                self.mail_sacks(wall);
                continue;
            }
            let (mut from, to) = self.widest(wall, glass, 0.9, 1.8);
            if *wall == board
                && to - from >= 2.2
                && self.wall_part(
                    WallPart {
                        part: public::NOTICES,
                        height: public::NOTICES_HEIGHT,
                        half: public::NOTICES_HALF,
                        low: 1.15,
                        high: 1.75,
                        scale: GVec3::ONE,
                    },
                    wall,
                    from + 0.45,
                    glass,
                )
            {
                self.wall_part(
                    WallPart {
                        part: public::CLOCK,
                        height: 2.05,
                        half: public::CLOCK_RADIUS,
                        low: 1.85,
                        high: 2.25,
                        scale: GVec3::ONE,
                    },
                    wall,
                    from + 0.45,
                    glass,
                );
                from += 0.95;
            }
            let bays = (2.4f64.min(to - from - 0.1) / HOLE_BAY).floor() as i32;
            let first = (from + to) * 0.5 - (bays - 1) as f64 * HOLE_BAY * 0.5;
            for index in 0..bays {
                self.wall_part(
                    WallPart {
                        part: PIGEONHOLES,
                        height: 0.0,
                        half: HOLE_BAY * 0.5,
                        low: 0.9,
                        high: 1.8,
                        scale: GVec3::ONE,
                    },
                    wall,
                    first + index as f64 * HOLE_BAY,
                    glass,
                );
            }
        }
    }

    fn mail_sacks(&mut self, wall: &Wall) {
        let count = ((wall.length() - 0.4) / SACK_SPACING).floor() as i32;
        let first = wall.middle() - (count - 1) as f64 * SACK_SPACING * 0.5;
        for index in 0..count {
            let along = first + index as f64 * SACK_SPACING;
            if self.head_over(wall, along) - 0.08 < HEADROOM + SACK_TOP
                || self.walls.over_a_ramp(
                    wall.rect(along - 0.3, along + 0.3, 0.0, 0.6),
                    wall.floor - 0.01,
                    wall.floor + 2.5,
                )
                || self.swept(
                    wall.rect(along - SACK_HALF, along + SACK_HALF, 0.0, SACK_OUT),
                    wall.floor,
                )
            {
                continue;
            }
            self.put(
                MAIL_SACK,
                wall.room,
                wall.at(along, HEADROOM, 0.0),
                wall.right(),
                wall.normal(),
                GVec3::ONE,
                true,
                None,
            );
        }
    }

    /// HelmDressing.
    fn helm(&mut self, room: usize, glass: &[Pane]) {
        for wall in self.walls.of(room) {
            if wall.side == 1 {
                // No panes: the wheel stands before her forward windows (HelmDressing).
                let mut wheel = f64::NAN;
                let mut off = 0.0;
                while off <= wall.length() * 0.5 - WHEEL_HALF + 1e-9 && wheel.is_nan() {
                    for at in [wall.middle() - off, wall.middle() + off] {
                        if wheel.is_nan()
                            && self.wall_part(
                                WallPart {
                                    part: WHEEL,
                                    height: 0.0,
                                    half: WHEEL_HALF,
                                    low: 0.0,
                                    high: WHEEL_TOP,
                                    scale: GVec3::ONE,
                                },
                                &wall,
                                at,
                                &[],
                            )
                        {
                            wheel = at;
                        }
                    }
                    off += 0.05;
                }
                if wheel.is_nan() {
                    continue;
                }
                self.wall_part(
                    WallPart {
                        part: public::CLOCK,
                        height: 1.75,
                        half: public::CLOCK_RADIUS,
                        low: 1.55,
                        high: 1.95,
                        scale: GVec3::ONE,
                    },
                    &wall,
                    wheel,
                    glass,
                );
                for beside in [wheel - WHEEL_HALF - 0.12, wheel + WHEEL_HALF + 0.12] {
                    let head = self.head_over(&wall, beside);
                    if !head.is_nan()
                        && head > PIPE_MOUTH + 0.2
                        && self.clear(
                            &wall,
                            beside - 0.06..beside + 0.06,
                            PIPE_MOUTH - 0.1..head - 0.05,
                            glass,
                            GLASS_CLEAR,
                        )
                    {
                        self.put(
                            VOICE_PIPE,
                            room,
                            wall.at(beside, PIPE_MOUTH, 0.0),
                            wall.right(),
                            wall.normal(),
                            GVec3::new(1.0, 1.0, (head - PIPE_MOUTH) as f32),
                            false,
                            None,
                        );
                    }
                }
            } else if wall.side == 3 {
                self.wall_part(
                    WallPart {
                        part: CHART_CASE,
                        height: 0.0,
                        half: CASE_HALF,
                        low: 0.4,
                        high: CASE_TOP,
                        scale: GVec3::ONE,
                    },
                    &wall,
                    wall.middle(),
                    glass,
                );
            }
        }
    }

    /// Clear from `low` to `high`, or (0, 0).
    fn widest(&mut self, wall: &Wall, glass: &[Pane], low: f64, high: f64) -> (f64, f64) {
        let (mut from, mut to) = (0.0, 0.0);
        let mut start = f64::NAN;
        let mut at = wall.from + 0.1;
        while at <= wall.to - 0.1 + 1e-9 {
            let clear = self.clear(wall, at - 0.05..at + 0.05, low..high, glass, GLASS_CLEAR);
            if clear && start.is_nan() {
                start = at - 0.05;
            }
            if (!clear || at + 0.1 > wall.to - 0.1 + 1e-9) && !start.is_nan() {
                let end = if clear { at + 0.05 } else { at - 0.05 };
                if end - start > to - from {
                    from = start;
                    to = end;
                }
                start = f64::NAN;
            }
            at += 0.1;
        }
        (from, to)
    }

    fn over(&mut self, room: &ShipRoom, at: Vec2) -> f64 {
        self.walls.ceiling(room, at.x, at.y) - room.floor_height
    }
}
