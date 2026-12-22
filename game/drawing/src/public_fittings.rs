//! A liner's dining saloons, public rooms and landings dressed (tools/models/public.py).

use crate::axes;
use crate::cabin_fittings::PICTURE;
use crate::fittings::{Fittings, Kit};
use crate::lamp_fittings::Hung;
use crate::paint::Finish;
use crate::room_kind::RoomKind;
use crate::room_kinds::{self, Says};
use crate::room_walls::{self, Wall, HEADROOM, SLIVER};
use crate::survey::Survey;
use crate::wall_dresser::{Pane, WallDresser, WallPart, BESIDE, BODY_REACH, GLASS_CLEAR};
use glam::Vec3 as GVec3;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

pub use crate::wall_dresser::{Placed, BUCKETS, BUCKETS_FOOT, BUCKETS_HALF, BUCKETS_HIGH};

pub(crate) const BASE: &str = "pilaster_base";
pub const SHAFT: &str = "pilaster_shaft";
pub const CAPITAL: &str = "capital";
pub const SCONCE: &str = "sconce";
pub const MIRROR: &str = "wall_mirror";
pub const BOOKCASE: &str = "bookcase";
pub(crate) const CLOCK: &str = "wall_clock";
pub const CLOCK_PANEL: &str = "clock_panel";
pub(crate) const SIDEBOARD: &str = "sideboard";
pub const HATCH: &str = "serving_hatch";
pub const NOTICES: &str = "notice_board";
pub(crate) const BASKET: &str = "hanging_basket";
pub const CHANDELIER: &str = "chandelier";
pub const DOME: &str = "dome";
/// Made here (tools/models/furnishings.py): hung only where the kit holds it.
pub const TRELLIS: &str = "trellis";
pub(crate) const CASTING: &[&str] = &[BOOKCASE, SIDEBOARD];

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

/// LinerPublic.Style.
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

/// The first a room's name holds, any case, says its Style (LinerPublic.STYLES).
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

/// As made in tools/models/public.py: reach along the wall either side of the pivot, heights.
pub const PILASTER_HALF: f64 = 0.15;
pub const BASE_HEIGHT: f64 = 0.15;
pub const CAPITAL_HEIGHT: f64 = 0.16;
pub const SCONCE_HALF: f64 = 0.16;
pub(crate) const SCONCE_HEIGHT: f64 = 1.7;
pub const MIRROR_HALF: f64 = 0.49;
pub const MIRROR_HEIGHT: f64 = 1.55;
/// How low a public room's mirror reaches over the floor: nothing stands before it above this.
pub const MIRROR_LOW: f64 = 0.85;
pub const MIRROR_TOP: f64 = 2.31;
pub const BAY_WIDTH: f64 = 1.0;
pub const BOOKCASE_TOP: f64 = 2.35;
pub const CLOCK_RADIUS: f64 = 0.16;
pub const PANEL_HALF: f64 = 0.9;
pub const PANEL_TOP: f64 = 2.55;
pub const SIDEBOARD_HALF: f64 = 0.9;
pub const SIDEBOARD_TOP: f64 = 1.15;
pub const HATCH_HALF: f64 = 0.65;
pub(crate) const HATCH_HEIGHT: f64 = 1.3;
pub const NOTICES_HALF: f64 = 0.33;
pub(crate) const NOTICES_HEIGHT: f64 = 1.45;
pub const BASKET_DROP: f64 = 0.67;
pub const BASKET_REACH: f64 = 0.3;
pub const CHANDELIER_DROP: f64 = 0.44;
pub const CHANDELIER_REACH: f64 = 0.55;
pub const DOME_REACH: f64 = 1.92;
/// The square of sky her dome lets in, of its reach, and how far under her deckhead (ADR 0204).
const DOME_GLASS: f64 = 1.4;
const DOME_PROUD: f32 = 0.05;

/// Over the cabins' picture.
pub(crate) const PICTURE_SCALE: f32 = 3.2;
pub(crate) const PICTURE_HEIGHT: f64 = 1.55;
const LARGE_PICTURE: WallPart = WallPart {
    part: PICTURE,
    height: PICTURE_HEIGHT,
    half: 0.15 * PICTURE_SCALE as f64,
    low: PICTURE_HEIGHT - 0.12 * PICTURE_SCALE as f64,
    high: PICTURE_HEIGHT + 0.12 * PICTURE_SCALE as f64,
    scale: GVec3::splat(PICTURE_SCALE),
};

/// The Godot game's pitches.
pub(crate) const FIRST_PITCH: f64 = 3.0;
pub(crate) const PLAIN_PITCH: f64 = 4.0;
pub(crate) const PILASTER_PITCH: f64 = 2.5;
pub(crate) const SCONCE_PITCH: f64 = 3.0;
pub(crate) const MIRROR_PITCH: f64 = 2.5;
pub(crate) const BASKET_PITCH: f64 = 3.0;

/// A trellis as made: a metre wide, its laths from just over the skirting to a door's head.
pub const TRELLIS_WIDE: f64 = 1.0;
pub const TRELLIS_FOOT: f64 = 0.1;
pub const TRELLIS_TOP: f64 = 2.1;
/// A stretch of wall narrower than this is left bare.
pub(crate) const TRELLIS_LEAST: f64 = 0.5;
const TRELLIS_STEP: f64 = 0.1;

/// The shortest inside wall a sideboard stands on.
pub(crate) const SIDEBOARD_RUN: f64 = 3.0;
/// The widest bookcase bay.
pub(crate) const BAY: f64 = 1.3;

/// By room index (C3's `LampPlaces.All`).
pub type Lamps<'l> = &'l dyn Fn(usize) -> Vec<Hung>;

/// Of no cells, indexed once first asked (Unity's `LampIndex`, `LampPlaces.Overhead`).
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
        let lamps = hung(layout);
        placements(
            fittings.survey(),
            sorting,
            Some(&lamps),
            Some(fittings.leaves()),
            Some(fittings.leaves_at()),
        )
    };
    for placed in placed {
        if placed.part == TRELLIS && !fittings.kit().has(TRELLIS) {
            continue;
        }
        let room = &layout.rooms[placed.room];
        let middle = room.area.get_center();
        let inside = fittings.inside(axes::point_of(middle.x, room.floor_height + 1.0, middle.y));
        let mut painted = None;
        if placed.part == CAPITAL && room_kinds::says(&room.name, Says::Dining) {
            painted = Some(Finish::Brass);
        } else if matches!(placed.part, BASE | SHAFT | CAPITAL) && style_of(room) == Style::Smoking
        {
            painted = Some(Finish::Wood);
        }
        let mut recoated = Vec::new();
        if placed.part == DOME {
            recoated.push((Finish::Glass, Finish::Daylight));
            let glass = (DOME_REACH * DOME_GLASS) as f32;
            fittings.daylit.push(crate::fittings::Pane {
                at: placed.place.w_axis.truncate() - GVec3::Y * DOME_PROUD,
                inward: GVec3::NEG_Y,
                wide: glass,
                high: glass,
            });
        }
        fittings.add_coated(
            placed.part,
            placed.place,
            inside,
            crate::fittings::Coats {
                painted,
                recoated,
                ..Default::default()
            },
        );
    }
}

pub fn style_of(room: &ShipRoom) -> Style {
    style_named(&room.name)
}

pub(crate) fn style_named(name: &str) -> Style {
    let named = name.to_lowercase();
    STYLES
        .iter()
        .find(|(word, _)| named.contains(word))
        .map_or(Style::Saloon, |&(_, style)| style)
}

/// No lamps given, no chandelier hung.
pub fn placements(
    survey: &Survey,
    indoors: Option<&dyn Fn(GVec3) -> bool>,
    lamps: Option<Lamps>,
    leaves: Option<&[Rect2]>,
    leaves_at: Option<&[f64]>,
) -> Vec<Placed> {
    let mut publics = Publics {
        work: WallDresser::new(survey, indoors, leaves, leaves_at),
        lamps,
        galley: None,
    };
    publics.dress();
    publics.work.placed
}

/// LinerPublic._spots, but for what stands before them, which the piece's own check reads.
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

/// Odd: an odd number of bays, so one is in the middle (LinerDining.pilasters).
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

fn glazed(wall: &Wall, glass: &[Pane]) -> bool {
    glass.iter().any(|pane| {
        pane.side == wall.side && pane.along >= wall.from - 0.3 && pane.along <= wall.to + 0.3
    })
}

struct Publics<'s> {
    work: WallDresser<'s>,
    lamps: Option<Lamps<'s>>,
    galley: Option<usize>,
}

impl<'s> std::ops::Deref for Publics<'s> {
    type Target = WallDresser<'s>;
    fn deref(&self) -> &WallDresser<'s> {
        &self.work
    }
}

impl std::ops::DerefMut for Publics<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.work
    }
}

impl Publics<'_> {
    fn dress(&mut self) {
        let kinds = self.survey.kinds();
        if !kinds.iter().any(|kind| {
            matches!(
                kind,
                RoomKind::Dining | RoomKind::Public | RoomKind::Staircase
            )
        }) {
            return;
        }
        let layout = Arc::clone(&self.layout);
        self.find_glass();
        let size = |room: &ShipRoom| room.area.size.x * room.area.size.y;
        for (index, room) in layout.rooms.iter().enumerate() {
            if room_kinds::says(&room.name, Says::Galley)
                && self
                    .galley
                    .is_none_or(|galley| size(room) > size(&layout.rooms[galley]))
            {
                self.galley = Some(index);
            }
        }
        for (index, kind) in kinds.iter().enumerate() {
            let glass = self.glass_of(index);
            match kind {
                RoomKind::Dining => self.dining(index, &glass),
                RoomKind::Public | RoomKind::Staircase => self.public(index, &glass),
                _ => {}
            }
        }
    }

    /// LinerDining.build.
    fn dining(&mut self, room: usize, glass: &[Pane]) {
        let first = room_kinds::says(&self.layout.rooms[room].name, Says::FirstClass);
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
                    WallPart {
                        part: SCONCE,
                        height: SCONCE_HEIGHT,
                        half: SCONCE_HALF,
                        low: SCONCE_HEIGHT - 0.12,
                        high: SCONCE_HEIGHT + 0.17,
                        scale: GVec3::ONE,
                    },
                    wall,
                    along,
                    glass,
                );
            }
            if wall.length() >= SIDEBOARD_RUN && !self.outdoors_beyond(wall) {
                self.wall_part(
                    WallPart {
                        part: SIDEBOARD,
                        height: 0.0,
                        half: SIDEBOARD_HALF,
                        low: 0.0,
                        high: SIDEBOARD_TOP,
                        scale: GVec3::ONE,
                    },
                    wall,
                    wall.middle(),
                    glass,
                );
            }
        }
        if first {
            self.chandeliers(room, false);
            return;
        }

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
                WallPart {
                    part: HATCH,
                    height: HATCH_HEIGHT,
                    half: HATCH_HALF,
                    low: HATCH_HEIGHT - 0.5,
                    high: HATCH_HEIGHT + 0.47,
                    scale: GVec3::ONE,
                },
                &nearest,
                bay_by_middle(&nearest),
                glass,
            );
        }
        if let Some(forward) = forward {
            self.wall_part(
                WallPart {
                    part: CLOCK,
                    height: 2.05,
                    half: CLOCK_RADIUS,
                    low: 1.85,
                    high: 2.25,
                    scale: GVec3::ONE,
                },
                &forward,
                bay_by_middle(&forward),
                glass,
            );
        }
        if let Some(side) = side {
            self.hang_buckets(&side, bay_by_middle(&side), glass);
        }
    }

    /// LinerPublic.build.
    fn public(&mut self, room: usize, glass: &[Pane]) {
        let style = style_of(&self.layout.rooms[room]);
        let around = self.walls.of(room);
        match style {
            Style::Landing | Style::Entrance => {
                self.panelled_clock(room, glass);
                if style == Style::Landing {
                    let domed = room_kinds::says(&self.layout.rooms[room].name, Says::BoatDeck)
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
                                let between = (pair[0] + pair[1]) * 0.5;
                                self.wall_part(LARGE_PICTURE, wall, between, glass);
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
                            WallPart {
                                part: MIRROR,
                                height: MIRROR_HEIGHT,
                                half: MIRROR_HALF,
                                low: MIRROR_LOW,
                                high: MIRROR_TOP,
                                scale: GVec3::ONE,
                            },
                            wall,
                            along,
                            glass,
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
            Style::Cafe => {
                self.baskets(room);
                self.trellises(room, glass);
            }
            Style::Reception => {
                for wall in &around {
                    let mut posts = Vec::new();
                    for along in spots(wall, PILASTER_PITCH, PILASTER_HALF, 0.05) {
                        if self.pilaster(wall, along, glass, true) {
                            posts.push(along);
                        }
                    }
                    if wall.side != 3 && !self.outdoors_beyond(wall) {
                        for pair in posts.windows(2) {
                            if pair[1] - pair[0] <= PILASTER_PITCH * 1.01 {
                                let between = (pair[0] + pair[1]) * 0.5;
                                self.wall_part(LARGE_PICTURE, wall, between, glass);
                            }
                        }
                    }
                    if wall.side == 3 {
                        self.wall_part(
                            WallPart {
                                part: MIRROR,
                                height: MIRROR_HEIGHT,
                                half: MIRROR_HALF,
                                low: MIRROR_LOW,
                                high: MIRROR_TOP,
                                scale: GVec3::ONE,
                            },
                            wall,
                            wall.middle(),
                            glass,
                        );
                    }
                }
            }
            Style::Third => self.third(room, glass),
            Style::Saloon => {}
        }
    }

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
                    WallPart {
                        part: CLOCK,
                        height: 1.6,
                        half: CLOCK_RADIUS,
                        low: 1.4,
                        high: 1.8,
                        scale: GVec3::ONE,
                    },
                    wall,
                    wall.middle(),
                    glass,
                )
            {
                self.bookcases(wall, wall.from + 0.2, wall.middle() - 0.4, glass);
                self.bookcases(wall, wall.middle() + 0.4, wall.to - 0.2, glass);
            } else {
                self.bookcases(wall, wall.from + 0.2, wall.to - 0.2, glass);
            }
        }
    }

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
                    WallPart {
                        part: NOTICES,
                        height: NOTICES_HEIGHT,
                        half: NOTICES_HALF,
                        low: 1.15,
                        high: 1.75,
                        scale: GVec3::ONE,
                    },
                    wall,
                    along,
                    glass,
                ) {
                    self.wall_part(
                        WallPart {
                            part: CLOCK,
                            height: 2.05,
                            half: CLOCK_RADIUS,
                            low: 1.85,
                            high: 2.25,
                            scale: GVec3::ONE,
                        },
                        wall,
                        along,
                        glass,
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

    /// On the longest forward wall, else the longest, with room for it.
    fn panelled_clock(&mut self, room: usize, glass: &[Pane]) {
        let mut walls = self.walls.of(room);
        walls.sort_by(|a, b| score(b).total_cmp(&score(a)));
        for wall in &walls {
            if wall.length() >= 2.0
                && self.head_over(wall, wall.middle()) >= PANEL_TOP + 0.02
                && self.wall_part(
                    WallPart {
                        part: CLOCK_PANEL,
                        height: 0.0,
                        half: PANEL_HALF,
                        low: 0.0,
                        high: PANEL_TOP,
                        scale: GVec3::ONE,
                    },
                    wall,
                    wall.middle(),
                    glass,
                )
            {
                return;
            }
        }
    }

    /// Round each deckhead lamp (LampPlaces) over a head's height, clear of stairs and dome.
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
                None,
            );
        }
    }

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
            None,
        );
        true
    }

    /// Panels side by side over each clear stretch of a café's walls, drawn out to fill it.
    fn trellises(&mut self, room: usize, glass: &[Pane]) {
        for wall in self.walls.of(room) {
            let steps = (wall.length() / TRELLIS_STEP).floor() as usize;
            let mut from = None;
            let mut stretches = Vec::new();
            for step in 0..=steps {
                let a = wall.from + step as f64 * TRELLIS_STEP;
                let clear = step < steps
                    && self.head_over(&wall, a + TRELLIS_STEP * 0.5) >= TRELLIS_TOP + 0.05
                    && self.clear_behind_furniture(
                        &wall,
                        a..a + TRELLIS_STEP,
                        TRELLIS_FOOT..TRELLIS_TOP,
                        glass,
                        GLASS_CLEAR,
                    );
                match (clear, from) {
                    (true, None) => from = Some(a),
                    (false, Some(start)) => {
                        stretches.push((start, a));
                        from = None;
                    }
                    _ => {}
                }
            }
            for (a, b) in stretches {
                if b - a < TRELLIS_LEAST {
                    continue;
                }
                let count = ((b - a) / TRELLIS_WIDE).round().max(1.0);
                let wide = (b - a) / count;
                for index in 0..count as usize {
                    self.put(
                        TRELLIS,
                        room,
                        wall.at(a + (index as f64 + 0.5) * wide, 0.0, 0.0),
                        wall.right(),
                        wall.normal(),
                        GVec3::new((wide / TRELLIS_WIDE) as f32, 1.0, 1.0),
                        false,
                        None,
                    );
                }
            }
        }
    }

    /// Each over the head of a body under it, standing on the floor or on its furniture.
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
                    None,
                );
            }
        }
    }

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
                    WallPart {
                        part: BOOKCASE,
                        height: 0.0,
                        half: width * 0.5,
                        low: 0.0,
                        high: BOOKCASE_TOP,
                        scale: GVec3::new((width / BAY_WIDTH) as f32, 1.0, 1.0),
                    },
                    wall,
                    middle,
                    glass,
                );
            }
        }
    }

    fn sconces(&mut self, wall: &Wall, pitch: f64, beside: &[f64], keep: f64, glass: &[Pane]) {
        for along in spots(wall, pitch, SCONCE_HALF, 0.25) {
            if !beside.iter().any(|&other| (other - along).abs() < keep) {
                self.wall_part(
                    WallPart {
                        part: SCONCE,
                        height: SCONCE_HEIGHT,
                        half: SCONCE_HALF,
                        low: SCONCE_HEIGHT - 0.12,
                        high: SCONCE_HEIGHT + 0.17,
                        scale: GVec3::ONE,
                    },
                    wall,
                    along,
                    glass,
                );
            }
        }
    }

    /// Floor to deckhead; none where nothing roofs it.
    fn pilaster(&mut self, wall: &Wall, along: f64, glass: &[Pane], capital: bool) -> bool {
        let head = self.head_over(wall, along);
        if head.is_nan()
            || head < HEADROOM + CAPITAL_HEIGHT
            || !self.clear(
                wall,
                along - PILASTER_HALF..along + PILASTER_HALF,
                0.0..head - 0.05,
                glass,
                GLASS_CLEAR,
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
            None,
        );
        self.put(
            SHAFT,
            wall.room,
            wall.at(along, BASE_HEIGHT, 0.0),
            wall.right(),
            wall.normal(),
            GVec3::new(1.0, 1.0, (top - BASE_HEIGHT) as f32),
            false,
            None,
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
                None,
            );
        }
        true
    }

    fn galley_off(&self, wall: &Wall) -> f64 {
        let galley = &self.layout.rooms[self.galley.expect("a galley")];
        (wall.on_plan(wall.middle(), 0.0) - galley.area.get_center()).length()
    }
}
