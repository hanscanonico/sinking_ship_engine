//! A liner's dining saloons, public rooms and the landings of her grand staircase dressed (the
//! Godot game's LinerDining and LinerPublic), in the models of tools/models/public.py, from her
//! data alone (Unity's `PublicFittings`). Their panelling is their lining (RoomLining); on it:
//!
//! the first-class dining saloon pilasters on a FIRST_PITCH from end to end of each wall, gilt
//! capitals under the deckhead, a sconce in each bay between and a sideboard on each inside wall
//! long enough, and a chandelier round each lamp; the other dining saloons plain pilasters on a
//! PLAIN_PITCH, a serving hatch on the wall nearest the galley, a clock on the forward wall and
//! fire buckets over a side wall. A public room by the first word of STYLES its name holds: the
//! smoking room mahogany pilasters with a picture between each two and sconces along it; the
//! lounge and the restaurant gilt mirrors with sconces between, the lounge a chandelier round
//! each lamp; the reading room bookcases on its inside walls about a clock; the café baskets of
//! green from its deckhead; the reception room white pilasters and a mirror; third class's rooms
//! a notice board, a clock and fire buckets; a landing the carved clock panel on its forward
//! wall and a chandelier round each lamp, the boat deck's under its glass dome.
//!
//! Under a head's height everything stands flat on a wall, on a stretch of it with nothing
//! standing before it — no box, no stair, no pane, no door's leaf —, so nothing stands in a
//! body's way where her data says it can walk; what hangs from a deckhead hangs over a head's
//! height, and a basket over a head on a table. The coffered deckheads the Godot game draws are
//! left to her deckhead's own beams. Drawn only (D6).
//!
//! Ported against Unity's: rooms are held by their index in her layout. Her lamps are C3's
//! (`LampPlaces.All`): `placements` takes them as a callback ([`Lamps`]), which `dress` gives it
//! from `lamp_places` ([`hung`]).

use crate::axes;
use crate::cabin_fittings::{self, Pane, PICTURE};
use crate::fittings::{stand_scaled, way, Fittings, Kit};
use crate::lamp_fittings::Hung;
use crate::machinery_fittings;
use crate::paint::Finish;
use crate::room_kind::RoomKind;
use crate::room_walls::{self, RoomWalls, Wall, HEADROOM, OPEN_ROOM, SLIVER};
use crate::ship_drawing::DECK_THICKNESS;
use glam::{Mat4, Vec3 as GVec3};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::BTreeMap;
use std::sync::Arc;

pub const BASE: &str = "pilaster_base";
pub const SHAFT: &str = "pilaster_shaft";
pub const CAPITAL: &str = "capital";
pub const SCONCE: &str = "sconce";
pub const MIRROR: &str = "wall_mirror";
pub const BOOKCASE: &str = "bookcase";
pub const CLOCK: &str = "wall_clock";
pub const CLOCK_PANEL: &str = "clock_panel";
pub const SIDEBOARD: &str = "sideboard";
pub const HATCH: &str = "serving_hatch";
pub const BUCKETS: &str = machinery_fittings::BUCKETS;
pub const NOTICES: &str = "notice_board";
pub const BASKET: &str = "hanging_basket";
pub const CHANDELIER: &str = "chandelier";
pub const DOME: &str = "dome";

const PARTS: [&str; 16] = [
    BASE,
    SHAFT,
    CAPITAL,
    SCONCE,
    MIRROR,
    BOOKCASE,
    CLOCK,
    CLOCK_PANEL,
    SIDEBOARD,
    HATCH,
    BUCKETS,
    NOTICES,
    BASKET,
    CHANDELIER,
    DOME,
    PICTURE,
];

/// What a public room is dressed as, by its name (LinerPublic.Style).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Saloon,
    Landing,
    Entrance,
    Smoking,
    Lounge,
    Reading,
    Cafe,
    Restaurant,
    Reception,
    Third,
}

/// The first of these a room's name holds, any case, says its Style (LinerPublic.STYLES).
const STYLES: [(&str, Style); 13] = [
    ("third-class entrance", Style::Third),
    ("third-class smoking", Style::Third),
    ("staircase", Style::Landing),
    ("entrance", Style::Entrance),
    ("smoking", Style::Smoking),
    ("lounge", Style::Lounge),
    ("reading", Style::Reading),
    ("library", Style::Reading),
    ("café", Style::Cafe),
    ("restaurant", Style::Restaurant),
    ("reception", Style::Reception),
    ("general room", Style::Third),
    ("open space", Style::Third),
];

/// The parts as made (tools/models/public.py): each one's reach along its wall either side of
/// its pivot, and its heights.
pub const PILASTER_HALF: f64 = 0.15;
pub const BASE_HEIGHT: f64 = 0.15;
pub const CAPITAL_HEIGHT: f64 = 0.16;
pub const SCONCE_HALF: f64 = 0.16;
pub const SCONCE_HEIGHT: f64 = 1.7;
pub const MIRROR_HALF: f64 = 0.49;
pub const MIRROR_HEIGHT: f64 = 1.55;
pub const MIRROR_TOP: f64 = 2.31;
pub const BAY_WIDTH: f64 = 1.0;
pub const BOOKCASE_TOP: f64 = 2.35;
pub const CLOCK_RADIUS: f64 = 0.16;
pub const PANEL_HALF: f64 = 0.9;
pub const PANEL_TOP: f64 = 2.55;
pub const SIDEBOARD_HALF: f64 = 0.9;
pub const SIDEBOARD_TOP: f64 = 1.13;
pub const HATCH_HALF: f64 = 0.65;
pub const HATCH_HEIGHT: f64 = 1.3;
pub const BUCKETS_HALF: f64 = 0.45;
/// The fire buckets' shelf, the machinery's (MachineryFittings): how high it stands over its
/// pivot at a head's height.
pub const BUCKETS_HIGH: f64 = crate::corridor_fittings::BUCKETS_HIGH;

/// How far over its pivot the machinery's fire buckets' brackets start: it is set down this far
/// under a head's height.
pub const BUCKETS_FOOT: f64 = crate::corridor_fittings::BUCKETS_FOOT;
pub const NOTICES_HALF: f64 = 0.33;
pub const NOTICES_HEIGHT: f64 = 1.45;
pub const BASKET_DROP: f64 = 0.51;
pub const BASKET_REACH: f64 = 0.24;
pub const CHANDELIER_DROP: f64 = 0.4;
pub const CHANDELIER_REACH: f64 = 0.55;
pub const DOME_RADIUS: f64 = 1.5;
pub const DOME_REACH: f64 = 1.92;

/// A public room's picture is the cabins' drawn this much larger, its middle this high.
pub const PICTURE_SCALE: f32 = 2.0;
pub const PICTURE_HEIGHT: f64 = 1.45;

/// The Godot game's pitches: the first-class saloon's pilasters, the others', the public rooms'
/// pilasters, sconces, mirrors and baskets.
pub const FIRST_PITCH: f64 = 3.0;
pub const PLAIN_PITCH: f64 = 4.0;
pub const PILASTER_PITCH: f64 = 2.5;
pub const SCONCE_PITCH: f64 = 3.0;
pub const MIRROR_PITCH: f64 = 2.5;
pub const BASKET_PITCH: f64 = 3.0;

/// A sideboard stands on an inside wall this long at least; a bookcase's bay is this wide at
/// most.
pub const SIDEBOARD_RUN: f64 = 3.0;
pub const BAY: f64 = 1.3;

/// How far round what hangs from a deckhead a stair keeps it off, and how far past a basket a
/// body on a table reaches.
pub const BESIDE: f64 = 0.5;
pub const BODY_REACH: f64 = 0.4;

/// How far out from a wall what stands there leaves no room for a fitting; how far either side
/// of a pane's middle beyond its half width a fitting keeps clear of it.
pub const FITTING_OUT: f64 = 0.15;
pub const GLASS_CLEAR: f64 = 0.15;

/// How far before a wall a body's height must stand open for a fitting on it to be seen: none
/// behind a screen of her data a step in front of it.
pub const SCREENED: f64 = 1.2;

/// One part set down: which, where, the room it dresses (by index); whether it hangs wholly
/// over a head's height.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub part: &'static str,
    pub place: Mat4,
    pub room: usize,
    pub overhead: bool,
}

/// The lamps hung in a room of hers, by its index (C3's `LampPlaces.All`).
pub type Lamps<'l> = &'l dyn Fn(usize) -> Vec<Hung>;

/// The lamps hung in each room of hers, by its index, as `dress` gives `placements` them: C3's
/// `lamp_places::all`, of no cells, over her platforms and blockers indexed once first asked
/// (Unity's `LampIndex`, `LampPlaces.Overhead`).
pub fn hung(layout: &ShipLayout) -> impl Fn(usize) -> Vec<Hung> + '_ {
    let overhead = std::sync::OnceLock::new();
    move |room| {
        crate::lamp_places::all(
            layout,
            &layout.rooms[room],
            None,
            Some(overhead.get_or_init(|| crate::lamp_places::Overhead::new(layout))),
        )
    }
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
        // Her lamps, for her chandeliers and her café's baskets.
        let lamps = hung(layout);
        placements(
            layout,
            sorting,
            Some(&lamps),
            Some(fittings.leaves()),
            Some(fittings.leaves_at()),
        )
    };
    for placed in placed {
        let room = &layout.rooms[placed.room];
        let middle = room.area.get_center();
        let inside = fittings.inside(axes::point_of(middle.x, room.floor_height + 1.0, middle.y));
        let mut painted = None;
        if placed.part == CAPITAL && room.name.to_lowercase().contains("dining") {
            painted = Some(Finish::Brass);
        } else if matches!(placed.part, BASE | SHAFT | CAPITAL) && style_of(room) == Style::Smoking
        {
            painted = Some(Finish::Wood);
        }
        fittings.add_coated(
            placed.part,
            placed.place,
            inside,
            crate::fittings::Coats {
                painted,
                ..Default::default()
            },
        );
    }
}

/// What a public room is dressed as: the first of STYLES its name holds.
pub fn style_of(room: &ShipRoom) -> Style {
    let named = room.name.to_lowercase();
    STYLES
        .iter()
        .find(|(word, _)| named.contains(word))
        .map_or(Style::Saloon, |&(_, style)| style)
}

/// Every part her dining saloons, public rooms and landings are dressed in, each with its place;
/// a door's leaves lie open over the rectangles given, at their sills; her lamps are those
/// given, by room (none: no chandelier is hung).
pub fn placements(
    layout: &Arc<ShipLayout>,
    indoors: Option<&dyn Fn(GVec3) -> bool>,
    lamps: Option<Lamps>,
    leaves: Option<&[Rect2]>,
    leaves_at: Option<&[f64]>,
) -> Vec<Placed> {
    let mut dresser = Dresser {
        placed: Vec::new(),
        layout: Arc::clone(layout),
        indoors,
        lamps,
        leaves,
        leaves_at,
        walls: RoomWalls::new(Arc::clone(layout)),
        glass: BTreeMap::new(),
        galley: None,
    };
    dresser.dress();
    dresser.placed
}

/// Where along a wall pieces so wide either side stand, pitch apart and centred on it, clear of
/// its ends by end (LinerPublic._spots, but for what stands before them, which the piece's own
/// check reads).
fn spots(wall: &Wall, pitch: f64, half: f64, end: f64) -> Vec<f64> {
    let length = wall.length() - (half + end) * 2.0;
    if length < 0.0 {
        return Vec::new();
    }
    let count = (length / pitch).floor() as i32 + 1;
    (0..count)
        .map(|index| wall.middle() + (index as f64 - (count - 1) as f64 * 0.5) * pitch)
        .collect()
}

/// Where along a wall its pilasters stand from end to end about pitch apart — an odd number of
/// bays between them when told, so a bay is in its middle (LinerDining.pilasters).
fn pilasters(wall: &Wall, pitch: f64, odd: bool) -> Vec<f64> {
    let from = wall.from + PILASTER_HALF;
    let span = wall.length() - PILASTER_HALF * 2.0;
    if span <= 0.0 {
        return Vec::new();
    }
    // C#'s Math.Round: to even.
    let mut count = ((span / pitch).round_ties_even() as i32).max(1);
    if odd && count % 2 == 0 {
        count += if span / pitch > count as f64 { 1 } else { -1 };
    }
    (0..=count)
        .map(|index| from + span * index as f64 / count as f64)
        .collect()
}

fn bays(posts: &[f64]) -> Vec<f64> {
    posts
        .windows(2)
        .map(|pair| (pair[0] + pair[1]) * 0.5)
        .collect()
}

/// The middle of the bay between a wall's plain pilasters nearest its middle.
fn bay_by_middle(wall: &Wall) -> f64 {
    let mut best = wall.middle();
    let mut gap = f64::INFINITY;
    for along in bays(&pilasters(wall, PLAIN_PITCH, false)) {
        if (along - wall.middle()).abs() < gap {
            gap = (along - wall.middle()).abs();
            best = along;
        }
    }
    best
}

fn score(wall: &Wall) -> f64 {
    wall.length() + if wall.side == 1 { 100.0 } else { 0.0 }
}

/// Whether a pane stands in a wall.
fn glazed(wall: &Wall, glass: &[Pane]) -> bool {
    glass.iter().any(|pane| {
        pane.side == wall.side && pane.along >= wall.from - 0.3 && pane.along <= wall.to + 0.3
    })
}

/// The work of dressing one layout's rooms: what it reads once, and what it has set down.
struct Dresser<'s> {
    placed: Vec<Placed>,
    layout: Arc<ShipLayout>,
    indoors: Option<&'s dyn Fn(GVec3) -> bool>,
    lamps: Option<Lamps<'s>>,
    leaves: Option<&'s [Rect2]>,
    leaves_at: Option<&'s [f64]>,
    walls: RoomWalls,
    glass: BTreeMap<usize, Vec<Pane>>,
    galley: Option<usize>,
}

impl Dresser<'_> {
    fn dress(&mut self) {
        let kinds = self.walls.kinds().to_vec();
        if !kinds.iter().any(|kind| {
            matches!(
                kind,
                RoomKind::Dining | RoomKind::Public | RoomKind::Staircase
            )
        }) {
            return;
        }
        let layout = Arc::clone(&self.layout);
        for pane in cabin_fittings::glass(&layout, &mut self.walls) {
            self.glass.entry(pane.room).or_default().push(pane);
        }
        let size = |room: &ShipRoom| room.area.size.x * room.area.size.y;
        for (index, room) in layout.rooms.iter().enumerate() {
            if room.name.to_lowercase().contains("galley")
                && self
                    .galley
                    .is_none_or(|galley| size(room) > size(&layout.rooms[galley]))
            {
                self.galley = Some(index);
            }
        }
        for (index, kind) in kinds.iter().enumerate() {
            let glass = self.glass.get(&index).cloned().unwrap_or_default();
            match kind {
                RoomKind::Dining => self.dining(index, &glass),
                RoomKind::Public | RoomKind::Staircase => self.public(index, &glass),
                _ => {}
            }
        }
    }

    /// A dining saloon (LinerDining.build): the first-class one grand, the others plain.
    fn dining(&mut self, room: usize, glass: &[Pane]) {
        let first = self.layout.rooms[room]
            .name
            .to_lowercase()
            .contains("first");
        let around = self.walls.of(room);
        for wall in &around {
            let posts = pilasters(wall, if first { FIRST_PITCH } else { PLAIN_PITCH }, first);
            if posts.len() < 2 {
                continue;
            }
            for &along in &posts {
                self.pilaster(wall, along, glass, first);
            }
            if !first {
                continue;
            }
            for along in bays(&posts) {
                self.wall_part(
                    SCONCE,
                    wall,
                    along,
                    SCONCE_HEIGHT,
                    SCONCE_HALF,
                    SCONCE_HALF,
                    SCONCE_HEIGHT - 0.12,
                    SCONCE_HEIGHT + 0.17,
                    glass,
                    None,
                );
            }
            if wall.length() >= SIDEBOARD_RUN && !self.outdoors_beyond(wall) {
                self.wall_part(
                    SIDEBOARD,
                    wall,
                    wall.middle(),
                    0.0,
                    SIDEBOARD_HALF,
                    SIDEBOARD_HALF,
                    0.0,
                    SIDEBOARD_TOP,
                    glass,
                    None,
                );
            }
        }
        if first {
            self.chandeliers(room, false);
            return;
        }

        // The plain saloon's own: a hatch nearest the galley, a clock forward, fire buckets on a
        // side.
        let mut nearest: Option<Wall> = None;
        let mut forward: Option<Wall> = None;
        let mut side: Option<Wall> = None;
        for wall in &around {
            if wall.length() < (HATCH_HALF + PILASTER_HALF) * 2.0 {
                continue;
            }
            if self.galley.is_some()
                && !self.outdoors_beyond(wall)
                && nearest.is_none_or(|n| self.galley_off(wall) < self.galley_off(&n))
            {
                nearest = Some(*wall);
            }
            if wall.side == 1 && forward.is_none_or(|f| wall.length() > f.length()) {
                forward = Some(*wall);
            }
            if wall.along_x() && side.is_none_or(|s| wall.length() > s.length()) {
                side = Some(*wall);
            }
        }
        if let Some(nearest) = nearest {
            self.wall_part(
                HATCH,
                &nearest,
                bay_by_middle(&nearest),
                HATCH_HEIGHT,
                HATCH_HALF,
                HATCH_HALF,
                HATCH_HEIGHT - 0.5,
                HATCH_HEIGHT + 0.47,
                glass,
                None,
            );
        }
        if let Some(forward) = forward {
            self.wall_part(
                CLOCK,
                &forward,
                bay_by_middle(&forward),
                2.05,
                CLOCK_RADIUS,
                CLOCK_RADIUS,
                1.85,
                2.25,
                glass,
                None,
            );
        }
        if let Some(side) = side {
            self.hang_buckets(&side, bay_by_middle(&side), glass);
        }
    }

    /// A public room or a landing, by its style (LinerPublic.build).
    fn public(&mut self, room: usize, glass: &[Pane]) {
        let style = style_of(&self.layout.rooms[room]);
        let around = self.walls.of(room);
        match style {
            Style::Landing | Style::Entrance => {
                self.panelled_clock(room, glass);
                if style == Style::Landing {
                    let domed = self.layout.rooms[room]
                        .name
                        .to_lowercase()
                        .contains("boat deck")
                        && self.hang_dome(room);
                    self.chandeliers(room, domed);
                }
            }
            Style::Smoking => {
                for wall in &around {
                    let mut posts = Vec::new();
                    for along in spots(wall, PILASTER_PITCH, PILASTER_HALF, 0.05) {
                        if self.pilaster(wall, along, glass, true) {
                            posts.push(along);
                        }
                    }
                    if !self.outdoors_beyond(wall) {
                        for pair in posts.windows(2) {
                            if pair[1] - pair[0] <= PILASTER_PITCH * 1.01 {
                                self.wall_part(
                                    PICTURE,
                                    wall,
                                    (pair[0] + pair[1]) * 0.5,
                                    PICTURE_HEIGHT,
                                    0.3,
                                    0.3,
                                    1.2,
                                    1.7,
                                    glass,
                                    Some(GVec3::splat(PICTURE_SCALE)),
                                );
                            }
                        }
                    }
                    self.sconces(wall, SCONCE_PITCH, &posts, PILASTER_HALF + 0.25, glass);
                }
            }
            Style::Lounge | Style::Restaurant => {
                for wall in &around {
                    let mut mirrors = Vec::new();
                    for along in spots(wall, MIRROR_PITCH, MIRROR_HALF + 0.04, 0.3) {
                        if self.wall_part(
                            MIRROR,
                            wall,
                            along,
                            MIRROR_HEIGHT,
                            MIRROR_HALF,
                            MIRROR_HALF,
                            0.85,
                            MIRROR_TOP,
                            glass,
                            None,
                        ) {
                            mirrors.push(along);
                        }
                    }
                    self.sconces(wall, MIRROR_PITCH * 0.5, &mirrors, MIRROR_HALF + 0.3, glass);
                }
                if style == Style::Lounge {
                    self.chandeliers(room, false);
                }
            }
            Style::Reading => self.reading(room, glass),
            Style::Cafe => self.baskets(room),
            Style::Reception => {
                for wall in &around {
                    for along in spots(wall, PILASTER_PITCH, PILASTER_HALF, 0.05) {
                        self.pilaster(wall, along, glass, true);
                    }
                    if wall.side == 3 {
                        self.wall_part(
                            MIRROR,
                            wall,
                            wall.middle(),
                            MIRROR_HEIGHT,
                            MIRROR_HALF,
                            MIRROR_HALF,
                            0.85,
                            MIRROR_TOP,
                            glass,
                            None,
                        );
                    }
                }
            }
            Style::Third => self.third(room, glass),
            Style::Saloon => {}
        }
    }

    /// The reading and writing room: bookcases on its inside walls, either side of a clock in
    /// the middle of the longest.
    fn reading(&mut self, room: usize, glass: &[Pane]) {
        let inside: Vec<Wall> = self
            .walls
            .of(room)
            .into_iter()
            .filter(|wall| !self.outdoors_beyond(wall) && !glazed(wall, glass))
            .collect();
        let mut longest: Option<Wall> = None;
        for wall in &inside {
            if longest.is_none_or(|l| wall.length() > l.length()) {
                longest = Some(*wall);
            }
        }
        for wall in &inside {
            if Some(*wall) == longest
                && self.wall_part(
                    CLOCK,
                    wall,
                    wall.middle(),
                    1.6,
                    CLOCK_RADIUS,
                    CLOCK_RADIUS,
                    1.4,
                    1.8,
                    glass,
                    None,
                )
            {
                self.bookcases(wall, wall.from + 0.2, wall.middle() - 0.4, glass);
                self.bookcases(wall, wall.middle() + 0.4, wall.to - 0.2, glass);
            } else {
                self.bookcases(wall, wall.from + 0.2, wall.to - 0.2, glass);
            }
        }
    }

    /// Third class's rooms: a notice board and a clock on the longest clear wall, fire buckets
    /// on the next.
    fn third(&mut self, room: usize, glass: &[Pane]) {
        let mut clear: Vec<Wall> = self
            .walls
            .of(room)
            .into_iter()
            .filter(|wall| wall.length() >= 2.0)
            .collect();
        clear.sort_by(|a, b| b.length().total_cmp(&a.length()));
        let mut boarded = None;
        'walls: for (at, wall) in clear.iter().enumerate() {
            for along in spots(wall, 1.6, 0.6, 1.2) {
                if self.wall_part(
                    NOTICES,
                    wall,
                    along,
                    NOTICES_HEIGHT,
                    NOTICES_HALF,
                    NOTICES_HALF,
                    1.15,
                    1.75,
                    glass,
                    None,
                ) {
                    self.wall_part(
                        CLOCK,
                        wall,
                        along,
                        2.05,
                        CLOCK_RADIUS,
                        CLOCK_RADIUS,
                        1.85,
                        2.25,
                        glass,
                        None,
                    );
                    boarded = Some(at);
                    break 'walls;
                }
            }
        }
        if let Some(at) = boarded {
            clear.remove(at);
        }
        if let Some(first) = clear.first().copied() {
            self.hang_buckets(&first, first.middle(), glass);
        }
    }

    /// The carved clock panel on a landing's or an entrance's wall: its longest forward wall,
    /// else its longest, whose middle has room for it clear of glass, stairs and doors.
    fn panelled_clock(&mut self, room: usize, glass: &[Pane]) {
        let mut walls = self.walls.of(room);
        walls.sort_by(|a, b| score(b).total_cmp(&score(a)));
        for wall in &walls {
            if wall.length() >= 2.0
                && self.head_over(wall, wall.middle()) >= PANEL_TOP + 0.02
                && self.wall_part(
                    CLOCK_PANEL,
                    wall,
                    wall.middle(),
                    0.0,
                    PANEL_HALF,
                    PANEL_HALF,
                    0.0,
                    PANEL_TOP,
                    glass,
                    None,
                )
            {
                return;
            }
        }
    }

    /// A chandelier round each lamp hung from her deckhead in a room (LampPlaces), over a head's
    /// height and clear of her stairs; none within the dome.
    fn chandeliers(&mut self, room: usize, domed: bool) {
        let Some(lamps) = self.lamps else {
            return;
        };
        let layout = Arc::clone(&self.layout);
        let the_room = &layout.rooms[room];
        let floor = the_room.floor_height;
        for hung in lamps(room) {
            if !hung.fitted || hung.out.y > -0.9 {
                continue;
            }
            let mount = hung.mount;
            let at = Vec2::new(mount.x, mount.z);
            if mount.y - CHANDELIER_DROP < floor + HEADROOM
                || (domed
                    && (at - the_room.area.get_center()).length() < DOME_REACH + CHANDELIER_REACH)
                || self.walls.over_a_ramp(
                    Rect2::new(at, Vec2::ZERO).grow(CHANDELIER_REACH + BESIDE),
                    floor - 0.01,
                    mount.y,
                )
            {
                continue;
            }
            self.put(
                CHANDELIER,
                room,
                mount,
                Vec2::new(1.0, 0.0),
                Vec2::new(0.0, -1.0),
                GVec3::ONE,
                true,
            );
        }
    }

    /// The boat-deck landing's glass dome over its middle, where the room is broad enough and
    /// high enough for it.
    fn hang_dome(&mut self, room: usize) -> bool {
        let layout = Arc::clone(&self.layout);
        let the_room = &layout.rooms[room];
        let middle = the_room.area.get_center();
        if the_room.area.size.x.min(the_room.area.size.y) < DOME_REACH * 2.0 {
            return false;
        }
        let top = self.deckhead(the_room, middle);
        if top.is_nan()
            || top - 0.1 < the_room.floor_height + HEADROOM + 0.1
            || self.walls.over_a_ramp(
                Rect2::new(middle, Vec2::ZERO).grow(DOME_REACH),
                the_room.floor_height + 0.3,
                top,
            )
        {
            return false;
        }
        self.put(
            DOME,
            room,
            Vec3::new(middle.x, top, middle.y),
            Vec2::new(1.0, 0.0),
            Vec2::new(0.0, -1.0),
            GVec3::ONE,
            true,
        );
        true
    }

    /// The café's baskets of green from its deckhead, BASKET_PITCH apart, none by a lamp and
    /// each over the head of a body standing under it — on the floor or on its furniture.
    fn baskets(&mut self, room: usize) {
        let layout = Arc::clone(&self.layout);
        let the_room = &layout.rooms[room];
        let area = the_room.area.grow(-1.0);
        if area.size.x <= 0.0 || area.size.y <= 0.0 {
            return;
        }
        let lamps: Vec<Vec2> = self.lamps.map_or(Vec::new(), |lamps| {
            lamps(room)
                .iter()
                .map(|hung| Vec2::new(hung.mount.x, hung.mount.z))
                .collect()
        });
        // C#'s Math.Round: to even.
        let across = ((area.size.x / BASKET_PITCH).round_ties_even() as i32).max(1);
        let down = ((area.size.y / BASKET_PITCH).round_ties_even() as i32).max(1);
        for i in 0..across {
            for j in 0..down {
                let at = area.position
                    + Vec2::new(
                        area.size.x * (i as f64 + 0.5) / across as f64,
                        area.size.y * (j as f64 + 0.5) / down as f64,
                    );
                let by_lamp = lamps.iter().any(|&lamp| (lamp - at).length() < 1.0);
                let hook = self.deckhead(the_room, at);
                if by_lamp || hook.is_nan() {
                    continue;
                }
                let mut stood = the_room.floor_height;
                let under = Rect2::new(at, Vec2::ZERO).grow(BASKET_REACH + BODY_REACH);
                for index in self.walls.near(under) {
                    let piece = &layout.blockers[index];
                    if !room_walls::is_wall(piece)
                        && piece.top < the_room.floor_height + 1.5
                        && piece.top > the_room.floor_height + SLIVER
                    {
                        stood = stood.max(piece.top);
                    }
                }
                if hook - BASKET_DROP < stood + HEADROOM + 0.05
                    || self.walls.over_a_ramp(
                        under.grow(BESIDE),
                        the_room.floor_height - 0.01,
                        hook,
                    )
                {
                    continue;
                }
                self.put(
                    BASKET,
                    room,
                    Vec3::new(at.x, hook, at.y),
                    Vec2::new(1.0, 0.0),
                    Vec2::new(0.0, -1.0),
                    GVec3::ONE,
                    true,
                );
            }
        }
    }

    /// Bookcases on a wall from one point along it to another, bays no wider than BAY, each
    /// where nothing stands before it and its deckhead leaves it room.
    fn bookcases(&mut self, wall: &Wall, a: f64, b: f64, glass: &[Pane]) {
        if b - a < 0.6 {
            return;
        }
        let bays = (((b - a) / BAY).ceil() as i32).max(1);
        let width = (b - a) / bays as f64;
        for bay in 0..bays {
            let middle = a + width * (bay as f64 + 0.5);
            if self.head_over(wall, middle) >= BOOKCASE_TOP + 0.02 {
                self.wall_part(
                    BOOKCASE,
                    wall,
                    middle,
                    0.0,
                    width * 0.5,
                    width * 0.5,
                    0.0,
                    BOOKCASE_TOP,
                    glass,
                    Some(GVec3::new((width / BAY_WIDTH) as f32, 1.0, 1.0)),
                );
            }
        }
    }

    /// A sconce on every pitch of a wall, further than keep from each of beside.
    fn sconces(&mut self, wall: &Wall, pitch: f64, beside: &[f64], keep: f64, glass: &[Pane]) {
        for along in spots(wall, pitch, SCONCE_HALF, 0.25) {
            if !beside.iter().any(|&other| (other - along).abs() < keep) {
                self.wall_part(
                    SCONCE,
                    wall,
                    along,
                    SCONCE_HEIGHT,
                    SCONCE_HALF,
                    SCONCE_HALF,
                    SCONCE_HEIGHT - 0.12,
                    SCONCE_HEIGHT + 0.17,
                    glass,
                    None,
                );
            }
        }
    }

    /// Fire buckets on their shelf over a head's height on a wall at a point along it, where the
    /// deckhead leaves room and nothing a body may stand on is under them.
    fn hang_buckets(&mut self, wall: &Wall, along: f64, glass: &[Pane]) {
        if self.head_over(wall, along) < HEADROOM + BUCKETS_HIGH {
            return;
        }
        let under = wall
            .rect(along - BUCKETS_HALF, along + BUCKETS_HALF, 0.0, 0.3)
            .grow(BODY_REACH);
        let layout = Arc::clone(&self.layout);
        for index in self.walls.near(under) {
            let blocker = &layout.blockers[index];
            let above = blocker.top - wall.floor;
            if above > 0.1 && above < 1.0 && blocker.area.intersects(under, false) {
                return;
            }
        }
        self.wall_part(
            BUCKETS,
            wall,
            along,
            HEADROOM - BUCKETS_FOOT,
            BUCKETS_HALF,
            BUCKETS_HALF,
            HEADROOM,
            HEADROOM + BUCKETS_HIGH,
            glass,
            None,
        );
    }

    /// A pilaster on a wall at a point along it, from its floor to its deckhead: its base, its
    /// shaft and its capital where told — none where nothing roofs it.
    fn pilaster(&mut self, wall: &Wall, along: f64, glass: &[Pane], capital: bool) -> bool {
        let head = self.head_over(wall, along);
        if head.is_nan()
            || head < HEADROOM + CAPITAL_HEIGHT
            || !self.clear(
                wall,
                along - PILASTER_HALF,
                along + PILASTER_HALF,
                0.0,
                head - 0.05,
                glass,
            )
        {
            return false;
        }
        let top = if capital { head - CAPITAL_HEIGHT } else { head };
        self.put(
            BASE,
            wall.room,
            wall.at(along, 0.0, 0.0),
            wall.right(),
            wall.normal(),
            GVec3::ONE,
            false,
        );
        self.put(
            SHAFT,
            wall.room,
            wall.at(along, BASE_HEIGHT, 0.0),
            wall.right(),
            wall.normal(),
            GVec3::new(1.0, 1.0, (top - BASE_HEIGHT) as f32),
            false,
        );
        if capital {
            self.put(
                CAPITAL,
                wall.room,
                wall.at(along, head, 0.0),
                wall.right(),
                wall.normal(),
                GVec3::ONE,
                false,
            );
        }
        true
    }

    /// A part flat on a wall, its pivot so far along it and so high, reaching so far either side
    /// and from low to high over its floor: set down only where nothing stands before it.
    #[allow(clippy::too_many_arguments)]
    fn wall_part(
        &mut self,
        part: &'static str,
        wall: &Wall,
        along: f64,
        height: f64,
        before: f64,
        after: f64,
        low: f64,
        high: f64,
        glass: &[Pane],
        scale: Option<GVec3>,
    ) -> bool {
        let a = along - before.max(after);
        let b = along + before.max(after);
        if a < wall.from - 0.001 || b > wall.to + 0.001 || !self.clear(wall, a, b, low, high, glass)
        {
            return false;
        }
        self.put(
            part,
            wall.room,
            wall.at(along, height, 0.0),
            wall.right(),
            wall.normal(),
            scale.unwrap_or(GVec3::ONE),
            low >= HEADROOM - 0.001,
        );
        true
    }

    /// Whether nothing stands before a stretch of a wall from one height over its floor to
    /// another — no blocker, no stair, no door's leaf — and no pane is within reach of it.
    fn clear(&mut self, wall: &Wall, a: f64, b: f64, low: f64, high: f64, glass: &[Pane]) -> bool {
        for pane in glass {
            let reach = pane.wide * 0.5 + GLASS_CLEAR;
            if pane.side == wall.side
                && b > pane.along - reach
                && a < pane.along + reach
                && pane.centre.y - pane.high * 0.5 - GLASS_CLEAR < wall.floor + high
                && pane.centre.y + pane.high * 0.5 + GLASS_CLEAR > wall.floor + low
            {
                return false;
            }
        }
        let strip = wall.rect(a, b, 0.0, FITTING_OUT);
        if !self
            .walls
            .clear(strip, wall.floor + low, wall.floor + high.max(low + 0.1))
            || self.walls.over_a_ramp(
                wall.rect(a, b, 0.0, BESIDE),
                wall.floor - 0.01,
                wall.floor + 2.5,
            )
            || !self.walls.clear(
                wall.rect(a, b, FITTING_OUT, SCREENED),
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

    fn galley_off(&self, wall: &Wall) -> f64 {
        let galley = &self.layout.rooms[self.galley.expect("a galley")];
        (wall.on_plan(wall.middle(), 0.0) - galley.area.get_center()).length()
    }

    /// The underside of the deck over a point of a room, or NaN where none roofs it.
    fn deckhead(&mut self, room: &ShipRoom, at: Vec2) -> f64 {
        let ceiling = self.walls.ceiling(room, at.x, at.y);
        if (ceiling - (room.floor_height + OPEN_ROOM)).abs() < 1e-6 {
            return f64::NAN;
        }
        ceiling - DECK_THICKNESS as f64
    }

    /// How high over its floor a room is roofed a step in from a wall at a point along it; NaN
    /// where nothing roofs it.
    fn head_over(&mut self, wall: &Wall, along: f64) -> f64 {
        let inside = wall.on_plan(along, wall.half + 0.3);
        let layout = Arc::clone(&self.layout);
        self.deckhead(&layout.rooms[wall.room], inside) - wall.floor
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
    ) {
        self.placed.push(Placed {
            part,
            place: stand_scaled(axes::point(at), way(across), way(front), GVec3::Y, scale),
            room,
            overhead,
        });
    }
}
