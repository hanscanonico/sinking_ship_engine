//! A liner's baths, her squash court, her rooms of service and any ship's wheelhouse dressed
//! (the Godot game's LinerBath, LinerSquash, LinerService and HelmDressing), in the models of
//! tools/models/service.py and the wall clock, notice board, fire buckets and mirror of
//! tools/models/public.py, from her data alone (Unity's `ServiceFittings`). Their tile and
//! plaster are their lining (RoomLining); on it:
//!
//! the swimming bath its pool — the box on its floor broad both ways — drawn as what it is,
//! tiled sides under a rim round blue-tiled water, the brass handles of its steps over its after
//! end, a blue course of tile round its walls and a clock; the Turkish bath a dado of blue tile
//! in green borders, arched niches on its inside walls, a green frieze under its deckhead and a
//! brass lantern round each lamp; the squash court its red lines — the tin, the service line and
//! the out line across its front wall, the out line falling along its sides to the back wall's
//! where the gallery roofs it — and the gallery's mahogany front; a galley a blue course of
//! tile, racks of pans over a head's height, a dresser of plates and fire buckets; a gymnasium
//! wall bars between its windows, a tall mirror, a notice board, a plaque and a clock; an office
//! pigeonholes, a notice board and a clock, and a post office mail sacks on hooks; a wheelhouse
//! the wheel on its telemotor between the binnacle and the telegraph on its forward wall under a
//! clock, voice pipes beside it, and a chart over its case on its after wall.
//!
//! Under a head's height everything stands flat on a wall, on a stretch of it with nothing
//! before it — no box, no stair, no pane, no door's leaf —, but the pool, in its own box; what
//! hangs from a deckhead or along a wall overhead hangs over a head's height. Drawn only (D6).
//!
//! Ported against Unity's: rooms and blockers are held by their index in her layout. Her lamps
//! are C3's (`LampPlaces.All`): `placements` takes them as a callback
//! ([`public_fittings::Lamps`]); `dress` has none until C3's `LampPlaces` lands, so the Turkish
//! bath's lanterns wait on it.

use crate::axes;
use crate::cabin_fittings::{self, Pane};
use crate::fittings::{stand_scaled, way, Fittings, Kit};
use crate::public_fittings::{self as public, Lamps};
use crate::room_kind::RoomKind;
use crate::room_walls::{RoomWalls, Wall, HEADROOM, OPEN_ROOM, OUTWARD};
use crate::ship_drawing::DECK_THICKNESS;
use glam::{Mat4, Vec3 as GVec3};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::BTreeMap;
use std::sync::Arc;

pub const POOL_SIDE: &str = "pool_side";
pub const POOL_RIM: &str = "pool_rim";
pub const POOL_WATER: &str = "pool_water";
pub const POOL_LADDER: &str = "pool_ladder";
pub const COURSE: &str = "tile_course";
pub const DADO: &str = "moorish_dado";
pub const NICHE: &str = "niche";
pub const FRIEZE: &str = "frieze";
pub const LANTERN: &str = "bath_lantern";
pub const LINE: &str = "court_line";
pub const FASCIA: &str = "gallery_fascia";
pub const PAN_RACK: &str = "pan_rack";
pub const DRESSER: &str = "dresser";
pub const WALL_BARS: &str = "wall_bars";
pub const PLAQUE: &str = "plaque";
pub const PIGEONHOLES: &str = "pigeonholes";
pub const MAIL_SACK: &str = "mail_sack";
pub const WHEEL: &str = "wheel_stand";
pub const CHART_CASE: &str = "chart_case";
pub const VOICE_PIPE: &str = "voice_pipe";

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

/// A box on a bath's floor this broad both ways is its pool; its rim's width; how far under its
/// rim its water stands.
pub const POOL_WIDTH: f64 = 2.0;
pub const RIM: f64 = 0.3;
pub const WATER_DOWN: f64 = 0.035;

/// The longest bay of tile, of dado or of frieze along a wall (LinerBath.BAY).
pub const BAY: f64 = 1.2;

/// The Turkish bath's dado's height, its niches' half width and top, how far apart they stand;
/// its frieze's foot and depth.
pub const DADO_HEIGHT: f64 = 1.0;
pub const NICHE_HALF: f64 = 0.29;
pub const NICHE_TOP: f64 = 1.9;
pub const NICHE_PITCH: f64 = 3.6;
pub const FRIEZE_FOOT: f64 = 1.95;
pub const FRIEZE_DEPTH: f64 = 0.32;
pub const LANTERN_DROP: f64 = 0.62;
pub const LANTERN_REACH: f64 = 0.22;

/// A squash court's lines by the height of their tops (LinerSquash): the tin's, the service
/// line's, the front wall's out line and the back wall's; how broad.
pub const TIN: f64 = 0.48;
pub const SERVICE: f64 = 1.78;
pub const FRONT_OUT: f64 = 4.57;
pub const BACK_OUT: f64 = 2.13;
pub const LINE_BROAD: f64 = 0.05;
pub const FASCIA_DEEP: f64 = 0.35;

/// A galley's rack: how far its pans hang under its bar, its bay; a dresser's half width and its
/// top.
pub const RACK_DROP: f64 = 0.34;
pub const RACK_BAY: f64 = 1.5;
pub const DRESSER_HALF: f64 = 0.72;
pub const DRESSER_TOP: f64 = 1.8;

/// A bay of wall bars, how many at most; a pigeonhole bay's width; a mail sack's spacing and top.
pub const BAR_BAY: f64 = 0.62;
pub const BAR_BAYS: usize = 4;

/// How far wall bars keep off a pane's edge (LinerService._wall_bars' own margin).
pub const BAR_GLASS: f64 = 0.03;
pub const HOLE_BAY: f64 = 0.98;
pub const SACK_SPACING: f64 = 0.55;
pub const SACK_TOP: f64 = 0.46;

/// The wheel's stand's half width and its top, the chart case's half width and top; a voice
/// pipe's mouth's height.
pub const WHEEL_HALF: f64 = 0.7;
pub const WHEEL_TOP: f64 = 1.42;
pub const CASE_HALF: f64 = 0.52;
pub const CASE_TOP: f64 = 1.76;
pub const PIPE_MOUTH: f64 = 1.5;

/// What a room of service's name holds when it is an office (LinerService.OFFICES).
const OFFICES: [&str; 5] = [
    "office",
    "marconi room",
    "silent room",
    "chart room",
    "navigating room",
];

/// One part set down: which, where, the room it dresses (by index); whether it hangs wholly over
/// a head's height; the box it stands in (by index), if any.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub part: &'static str,
    pub place: Mat4,
    pub room: usize,
    pub overhead: bool,
    pub blocker: Option<usize>,
}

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
        // TODO(C3): her lamps from LampPlaces.All, for the Turkish bath's lanterns.
        placements(
            layout,
            sorting,
            None,
            Some(fittings.leaves()),
            Some(fittings.leaves_at()),
        )
    };
    for placed in placed {
        let room = &layout.rooms[placed.room];
        let middle = room.area.get_center();
        let inside = fittings.inside(axes::point_of(middle.x, room.floor_height + 1.0, middle.y));
        fittings.add(placed.part, placed.place, inside);
    }
}

/// The boxes drawn as a bath's pool, by index: those ShipDrawing leaves to these models.
pub fn drawn(layout: &Arc<ShipLayout>) -> Vec<usize> {
    let mut walls = RoomWalls::new(Arc::clone(layout));
    let kinds = walls.kinds().to_vec();
    let mut found = Vec::new();
    for (index, kind) in kinds.iter().enumerate() {
        if *kind == RoomKind::Bath {
            found.extend(pools(&mut walls, &layout.rooms[index]));
        }
    }
    found
}

/// A bath's pools, by index: the boxes on its floor broad both ways.
pub fn pools(walls: &mut RoomWalls, room: &ShipRoom) -> Vec<usize> {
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

/// Whether a room of service is an office, by its name.
pub fn is_office(room: &ShipRoom) -> bool {
    let named = room.name.to_lowercase().replace("officer", "");
    OFFICES.iter().any(|word| named.contains(word))
}

/// Every part these rooms are dressed in, each with its place; a door's leaves lie open over
/// the rectangles given, at their sills; her lamps are those given, by room (none: no lantern
/// is hung).
pub fn placements(
    layout: &Arc<ShipLayout>,
    indoors: Option<&dyn Fn(GVec3) -> bool>,
    lamps: Option<Lamps>,
    leaves: Option<&[Rect2]>,
    leaves_at: Option<&[f64]>,
) -> Vec<Placed> {
    let mut work = Work {
        placed: Vec::new(),
        layout: Arc::clone(layout),
        indoors,
        lamps,
        leaves,
        leaves_at,
        walls: RoomWalls::new(Arc::clone(layout)),
        glass: BTreeMap::new(),
    };
    work.dress();
    work.placed
}

/// A wall cut into bays no longer than BAY, end to end.
fn bays(wall: &Wall) -> Vec<(f64, f64)> {
    spans(wall.from, wall.to)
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

/// The sim's `SimMath.Lerp`.
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// The work of dressing one layout's rooms: what it reads once, and what it has set down.
struct Work<'s> {
    placed: Vec<Placed>,
    layout: Arc<ShipLayout>,
    indoors: Option<&'s dyn Fn(GVec3) -> bool>,
    lamps: Option<Lamps<'s>>,
    leaves: Option<&'s [Rect2]>,
    leaves_at: Option<&'s [f64]>,
    walls: RoomWalls,
    glass: BTreeMap<usize, Vec<Pane>>,
}

impl Work<'_> {
    fn dress(&mut self) {
        let kinds = self.walls.kinds().to_vec();
        if !kinds.iter().any(|kind| {
            matches!(
                kind,
                RoomKind::Bath | RoomKind::Squash | RoomKind::Service | RoomKind::Helm
            )
        }) {
            return;
        }
        let layout = Arc::clone(&self.layout);
        for pane in cabin_fittings::glass(&layout, &mut self.walls) {
            self.glass.entry(pane.room).or_default().push(pane);
        }
        for (index, kind) in kinds.iter().enumerate() {
            let room = &layout.rooms[index];
            let named = room.name.to_lowercase();
            let glass = self.glass.get(&index).cloned().unwrap_or_default();
            match kind {
                RoomKind::Bath => {
                    if named.contains("turkish") {
                        self.turkish(index, &glass);
                    } else if named.contains("swimming") {
                        self.swimming(index, &glass);
                    }
                }
                RoomKind::Squash => {
                    if !named.contains("gallery") {
                        self.squash(index);
                    }
                }
                RoomKind::Service => {
                    if named.contains("galley") {
                        self.galley(index, &glass);
                    } else if named.contains("gymnasium") {
                        self.gymnasium(index, &glass);
                    } else if is_office(room) {
                        self.office(index, &glass, named.contains("post"));
                    }
                }
                RoomKind::Helm => self.helm(index, &glass),
                _ => {}
            }
        }
    }

    /// The swimming bath: its pools, a blue course of tile round its walls and a clock on its
    /// longest wall clear at its middle.
    fn swimming(&mut self, room: usize, glass: &[Pane]) {
        let layout = Arc::clone(&self.layout);
        for pool in pools(&mut self.walls, &layout.rooms[room]) {
            self.pool(room, pool);
        }
        let mut longest: Option<Wall> = None;
        for wall in self.walls.of(room) {
            for (a, b) in bays(&wall) {
                if self.clear(&wall, a, b, 0.0, 1.3, glass, public::GLASS_CLEAR) {
                    self.put(
                        COURSE,
                        room,
                        wall.at((a + b) * 0.5, 0.0, 0.0),
                        wall.right(),
                        wall.normal(),
                        GVec3::new((b - a) as f32, 1.0, 1.0),
                        false,
                        None,
                    );
                }
            }
            if self.clear(
                &wall,
                wall.middle() - 0.16,
                wall.middle() + 0.16,
                1.85,
                2.25,
                glass,
                public::GLASS_CLEAR,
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

    /// A pool in its box: its sides, its rim, its water and its steps' handles at its after end,
    /// all inside the box.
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

            // The rim: the long strips the pool's whole length, the short between them.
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

    /// The Turkish bath: a dado and a frieze along every wall a bay at a time, niches on its
    /// inside walls, a lantern round each lamp.
    fn turkish(&mut self, room: usize, glass: &[Pane]) {
        for wall in self.walls.of(room) {
            for (a, b) in bays(&wall) {
                let along = (a + b) * 0.5;
                if !self.clear(&wall, a, b, 0.0, DADO_HEIGHT, glass, public::GLASS_CLEAR) {
                    continue;
                }
                self.put(
                    DADO,
                    room,
                    wall.at(along, 0.0, 0.0),
                    wall.right(),
                    wall.normal(),
                    GVec3::new((b - a) as f32, 1.0, 1.0),
                    false,
                    None,
                );
                let head = self.head_over(&wall, along);
                let deep = FRIEZE_DEPTH.min(head - FRIEZE_FOOT);
                if deep >= 0.1 {
                    self.put(
                        FRIEZE,
                        room,
                        wall.at(along, FRIEZE_FOOT, 0.0),
                        wall.right(),
                        wall.normal(),
                        GVec3::new((b - a) as f32, 1.0, (deep / FRIEZE_DEPTH) as f32),
                        true,
                        None,
                    );
                }
            }
            if self.outdoors_beyond(&wall) {
                continue;
            }
            let count = (wall.length() / NICHE_PITCH).floor() as i32;
            for index in 0..count {
                let along = wall.from + wall.length() * (index as f64 + 0.5) / count as f64;
                if self.head_over(&wall, along) > NICHE_TOP
                    && self.clear(
                        &wall,
                        along - NICHE_HALF,
                        along + NICHE_HALF,
                        0.0,
                        NICHE_TOP,
                        glass,
                        public::GLASS_CLEAR,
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
            let mount = axes::to_sim(hung.mount);
            let at = Vec2::new(mount.x, mount.z);
            if !hung.fitted
                || hung.out.y > -0.9
                || mount.y - LANTERN_DROP < floor + HEADROOM
                || self.walls.over_a_ramp(
                    Rect2::new(at, Vec2::ZERO).grow(LANTERN_REACH + public::BESIDE),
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

    /// A squash court's lines (LinerSquash.build): across its front wall — the end wall with the
    /// most room over it — the tin, the service line and the out line; the out line across its
    /// back wall; along each side the out line falling from the front wall's to the back wall's
    /// where the gallery roofs the court, and on at the back wall's height; and the gallery's
    /// front over the court.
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
        for wall in &walls {
            if *wall == front {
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
                    lerp(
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

    /// A red line along a wall from one point to another, its top so high over the floor at
    /// each, a bay at a time — none of a bay the deckhead stands too low over.
    fn stripe(&mut self, wall: &Wall, a: f64, b: f64, from_top: f64, to_top: f64) {
        for (from, to) in spans(a, b) {
            let top_from = lerp(from_top, to_top, (from - a) / (b - a));
            let top_to = lerp(from_top, to_top, (to - a) / (b - a));
            let need = top_from.max(top_to) + LINE_BROAD;
            if self.head_over(wall, from) < need || self.head_over(wall, to) < need {
                continue;
            }
            let start = axes::point(wall.at(from, top_from, 0.0));
            let end = axes::point(wall.at(to, top_to, 0.0));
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

    /// A galley (LinerService._galley): a blue course of tile, racks of pans over every full
    /// wall, a dresser on the widest clear stretch of each inside wall, fire buckets on the
    /// longest wall.
    fn galley(&mut self, room: usize, glass: &[Pane]) {
        let around = self.walls.of(room);
        let mut buckets: Option<Wall> = None;
        for wall in &around {
            if wall.length() >= 2.0 && buckets.is_none_or(|b| wall.length() > b.length()) {
                buckets = Some(*wall);
            }
        }
        for wall in &around {
            for (a, b) in bays(wall) {
                if self.clear(wall, a, b, 0.0, 1.3, glass, public::GLASS_CLEAR) {
                    self.put(
                        COURSE,
                        room,
                        wall.at((a + b) * 0.5, 0.0, 0.0),
                        wall.right(),
                        wall.normal(),
                        GVec3::new((b - a) as f32, 1.0, 1.0),
                        false,
                        None,
                    );
                }
            }
            let mut start = wall.from + 0.2;
            if Some(*wall) == buckets && self.hang_buckets(wall, wall.from + 0.55, glass) {
                start = wall.from + 1.2;
            }
            self.pan_racks(wall, start, wall.to - 0.2);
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

    /// Racks of pans along a wall from one point to another over a head's height, a bay at a
    /// time, none by a stair or where the deckhead leaves no room.
    fn pan_racks(&mut self, wall: &Wall, from: f64, to: f64) {
        if to - from < RACK_BAY * 0.5 {
            return;
        }
        let bays = (((to - from) / RACK_BAY).floor() as i32).max(1);
        let bay = (to - from) / bays as f64;
        for index in 0..bays {
            let along = from + bay * (index as f64 + 0.5);
            let bar = (HEADROOM + 0.4).min(self.head_over(wall, along) - 0.12);
            if bar.is_nan()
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

    /// A gymnasium (LinerService._gymnasium): wall bars on the long wall with the most glass, a
    /// tall mirror on the other's widest stretch, a notice board, a plaque and a clock on its
    /// next.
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
        for wall in self.walls.of(room) {
            if wall.side == bars {
                // Bay after bay along each stretch clear of its glass (LinerService._wall_bars),
                // the nearest its middle hung.
                let mut spots = Vec::new();
                let half = BAR_BAY * 0.5;
                let mut at = wall.from + half;
                while at <= wall.to - half + 1e-9 {
                    if self.head_over(&wall, at) > 2.36
                        && self.clear(&wall, at - half, at + half, 0.0, 2.28, glass, BAR_GLASS)
                    {
                        spots.push(at);
                        at += BAR_BAY + 0.02;
                    } else {
                        at += 0.05;
                    }
                }
                let middle = wall.middle();
                spots.sort_by(|a: &f64, b: &f64| (a - middle).abs().total_cmp(&(b - middle).abs()));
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
                        public::NOTICES,
                        &wall,
                        spot,
                        public::NOTICES_HEIGHT,
                        public::NOTICES_HALF,
                        1.15,
                        1.75,
                        glass,
                    );
                    self.wall_part(
                        public::CLOCK,
                        &wall,
                        spot,
                        2.05,
                        public::CLOCK_RADIUS,
                        1.85,
                        2.25,
                        glass,
                    );
                    self.wall_part(PLAQUE, &wall, spot + 0.8, 1.5, 0.2, 1.3, 1.7, glass);
                }
            }
        }
    }

    /// An office (LinerService._office): pigeonholes on each wall's widest clear stretch, a
    /// notice board under a clock on its longest; a post office's mail sacks on hooks along its
    /// longest wall.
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
                    public::NOTICES,
                    wall,
                    from + 0.45,
                    public::NOTICES_HEIGHT,
                    public::NOTICES_HALF,
                    1.15,
                    1.75,
                    glass,
                )
            {
                self.wall_part(
                    public::CLOCK,
                    wall,
                    from + 0.45,
                    2.05,
                    public::CLOCK_RADIUS,
                    1.85,
                    2.25,
                    glass,
                );
                from += 0.95;
            }
            let bays = (2.4f64.min(to - from - 0.1) / HOLE_BAY).floor() as i32;
            let first = (from + to) * 0.5 - (bays - 1) as f64 * HOLE_BAY * 0.5;
            for index in 0..bays {
                self.wall_part(
                    PIGEONHOLES,
                    wall,
                    first + index as f64 * HOLE_BAY,
                    0.0,
                    HOLE_BAY * 0.5,
                    0.9,
                    1.8,
                    glass,
                );
            }
        }
    }

    /// Mail sacks along a wall on their hooks over a head's height, none by a stair or under too
    /// low a deckhead.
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

    /// A wheelhouse (HelmDressing): the wheel at the middle of its forward wall, under its
    /// windows if it has them, a clock over it, voice pipes beside it; a chart over its case on
    /// its after wall.
    fn helm(&mut self, room: usize, glass: &[Pane]) {
        for wall in self.walls.of(room) {
            if wall.side == 1 {
                // At its middle, else as near it as it stands clear: not over a stair's head. No
                // panes: the wheel stands before its forward windows, as a helmsman does
                // (HelmDressing).
                let mut wheel = f64::NAN;
                let mut off = 0.0;
                while off <= wall.length() * 0.5 - WHEEL_HALF + 1e-9 && wheel.is_nan() {
                    for at in [wall.middle() - off, wall.middle() + off] {
                        if wheel.is_nan()
                            && self.wall_part(
                                WHEEL,
                                &wall,
                                at,
                                0.0,
                                WHEEL_HALF,
                                0.0,
                                WHEEL_TOP,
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
                    public::CLOCK,
                    &wall,
                    wheel,
                    1.75,
                    public::CLOCK_RADIUS,
                    1.55,
                    1.95,
                    glass,
                );
                for beside in [wheel - WHEEL_HALF - 0.12, wheel + WHEEL_HALF + 0.12] {
                    let head = self.head_over(&wall, beside);
                    if !head.is_nan()
                        && head > PIPE_MOUTH + 0.2
                        && self.clear(
                            &wall,
                            beside - 0.06,
                            beside + 0.06,
                            PIPE_MOUTH - 0.1,
                            head - 0.05,
                            glass,
                            public::GLASS_CLEAR,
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
                    CHART_CASE,
                    &wall,
                    wall.middle(),
                    0.0,
                    CASE_HALF,
                    0.4,
                    CASE_TOP,
                    glass,
                );
            }
        }
    }

    /// Fire buckets on their shelf over a head's height on a wall at a point along it
    /// (PublicFittings' own).
    fn hang_buckets(&mut self, wall: &Wall, along: f64, glass: &[Pane]) -> bool {
        if self.head_over(wall, along) < HEADROOM + public::BUCKETS_HIGH {
            return false;
        }
        self.wall_part(
            public::BUCKETS,
            wall,
            along,
            HEADROOM - public::BUCKETS_FOOT,
            public::BUCKETS_HALF,
            HEADROOM,
            HEADROOM + public::BUCKETS_HIGH,
            glass,
        )
    }

    /// The widest stretch of a wall with nothing before it from one height to another, or
    /// (0, 0).
    fn widest(&mut self, wall: &Wall, glass: &[Pane], low: f64, high: f64) -> (f64, f64) {
        let (mut from, mut to) = (0.0, 0.0);
        let mut start = f64::NAN;
        let mut at = wall.from + 0.1;
        while at <= wall.to - 0.1 + 1e-9 {
            let clear = self.clear(
                wall,
                at - 0.05,
                at + 0.05,
                low,
                high,
                glass,
                public::GLASS_CLEAR,
            );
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

    /// A part flat on a wall, its pivot so far along it and so high, reaching half either side
    /// and from low to high over its floor: set down only where nothing stands before it.
    #[allow(clippy::too_many_arguments)]
    fn wall_part(
        &mut self,
        part: &'static str,
        wall: &Wall,
        along: f64,
        height: f64,
        half: f64,
        low: f64,
        high: f64,
        glass: &[Pane],
    ) -> bool {
        if along - half < wall.from - 0.001
            || along + half > wall.to + 0.001
            || !self.clear(
                wall,
                along - half,
                along + half,
                low,
                high,
                glass,
                public::GLASS_CLEAR,
            )
        {
            return false;
        }
        self.put(
            part,
            wall.room,
            wall.at(along, height, 0.0),
            wall.right(),
            wall.normal(),
            GVec3::ONE,
            low >= HEADROOM - 0.001,
            None,
        );
        true
    }

    /// Whether nothing stands before a stretch of a wall from one height over its floor to
    /// another — no blocker, no stair, no door's leaf, no screen a step before it — and no pane
    /// is within reach of it.
    #[allow(clippy::too_many_arguments)]
    fn clear(
        &mut self,
        wall: &Wall,
        a: f64,
        b: f64,
        low: f64,
        high: f64,
        glass: &[Pane],
        margin: f64,
    ) -> bool {
        for pane in glass {
            let reach = pane.wide * 0.5 + margin;
            if pane.side == wall.side
                && b > pane.along - reach
                && a < pane.along + reach
                && pane.centre.y - pane.high * 0.5 - public::GLASS_CLEAR < wall.floor + high
                && pane.centre.y + pane.high * 0.5 + public::GLASS_CLEAR > wall.floor + low
            {
                return false;
            }
        }
        let strip = wall.rect(a, b, 0.0, public::FITTING_OUT);
        if !self
            .walls
            .clear(strip, wall.floor + low, wall.floor + high.max(low + 0.1))
            || self.walls.over_a_ramp(
                wall.rect(a, b, 0.0, public::BESIDE),
                wall.floor - 0.01,
                wall.floor + 2.5,
            )
            || !self.walls.clear(
                wall.rect(a, b, public::FITTING_OUT, public::SCREENED),
                wall.floor + 1.2,
                wall.floor + 1.8,
            )
        {
            return false;
        }
        if let (Some(leaves), Some(leaves_at)) = (self.leaves, self.leaves_at) {
            if leaves.iter().zip(leaves_at).any(|(leaf, &at)| {
                (at - wall.floor).abs() < 0.3 && leaf.grow(0.05).intersects(strip, false)
            }) {
                return false;
            }
        }
        true
    }

    /// How high a room's deckhead stands over its floor at a point of her plan.
    fn over(&mut self, room: &ShipRoom, at: Vec2) -> f64 {
        self.walls.ceiling(room, at.x, at.y) - room.floor_height
    }

    /// How high over its floor a room is roofed a step in from a wall at a point along it, to
    /// its deck's underside; NaN where nothing roofs it.
    fn head_over(&mut self, wall: &Wall, along: f64) -> f64 {
        let inside = wall.on_plan(along, wall.half + 0.3);
        let layout = Arc::clone(&self.layout);
        let ceiling = self
            .walls
            .ceiling(&layout.rooms[wall.room], inside.x, inside.y);
        if (ceiling - (wall.floor + OPEN_ROOM)).abs() < 1e-6 {
            return f64::NAN;
        }

        // A deck's underside is its thickness under it; a slab's is its bottom.
        if layout
            .platforms
            .iter()
            .any(|deck| (deck.height - ceiling).abs() < 1e-6 && deck.contains(inside.x, inside.y))
        {
            return ceiling - DECK_THICKNESS as f64 - wall.floor;
        }
        ceiling - wall.floor
    }

    /// Whether what stands beyond a wall, at a body's middle, is outdoors: her side.
    fn outdoors_beyond(&self, wall: &Wall) -> bool {
        let Some(indoors) = self.indoors else {
            return false;
        };
        let beyond = wall.on_plan(wall.middle(), -wall.half - 0.3);
        !indoors(axes::point_of(beyond.x, wall.floor + 1.0, beyond.y))
    }

    /// A part set down at a point of her ship space, its across and its front ways of her plan,
    /// scaled along its own axes.
    #[allow(clippy::too_many_arguments)]
    fn put(
        &mut self,
        part: &'static str,
        room: usize,
        at: Vec3,
        across: Vec2,
        front: Vec2,
        scale: GVec3,
        overhead: bool,
        blocker: Option<usize>,
    ) {
        self.placed.push(Placed {
            part,
            place: stand_scaled(axes::point(at), way(across), way(front), GVec3::Y, scale),
            room,
            overhead,
            blocker,
        });
    }
}
