//! What the families that dress her rooms' walls share: a part set down ([`Placed`]), the panes
//! in her rooms' sides ([`glass`]), and the work of dressing one layout's rooms (`WallDresser`).

use crate::axes;
use crate::fittings::{stand_scaled, way};
use crate::room_walls::{self, RoomWalls, Wall, HEADROOM, OUTWARD};
use crate::survey::Survey;
use glam::{Mat4, Vec3 as GVec3};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::sinking::ship_opening::OpeningKind;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

/// How far out from a wall what stands there leaves no room for a fitting; how far beyond a
/// pane's half width (and over and under it) a fitting keeps clear of it.
pub(crate) const FITTING_OUT: f64 = 0.15;
pub(crate) const GLASS_CLEAR: f64 = 0.15;

/// How far round what is set by a stair the stair keeps it off, and how far a body standing
/// under something reaches out round it.
pub(crate) const BESIDE: f64 = 0.5;
pub(crate) const BODY_REACH: f64 = 0.4;

/// How far before a wall a body's height must stand open for a fitting on it to be seen: none
/// behind a screen of her data a step in front of it.
pub(crate) const SCREENED: f64 = 1.2;

/// The fire buckets' shelf (MachineryFittings' model): its reach either side of its middle, how
/// high it stands over its pivot at a head's height, how far under that its brackets start.
pub const BUCKETS: &str = crate::machinery_fittings::BUCKETS;
pub const BUCKETS_HALF: f64 = 0.45;
pub const BUCKETS_HIGH: f64 = crate::corridor_fittings::BUCKETS_HIGH;
pub const BUCKETS_FOOT: f64 = crate::corridor_fittings::BUCKETS_FOOT;

/// One part set down on a room's walls: which, where, the room it dresses (by index); whether
/// it hangs wholly over a head's height; the box of hers it stands in or fills (by index), if any.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub part: &'static str,
    pub place: Mat4,
    pub room: usize,
    pub overhead: bool,
    pub blocker: Option<usize>,
}

/// A pane in a room's side: where on the room's wall face its middle is, the way into the
/// room, its side, how far along it, and its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pane {
    pub room: usize,
    pub side: usize,
    pub along: f64,
    pub centre: Vec3,
    pub porthole: bool,
    pub wide: f64,
    pub high: f64,
}

impl Pane {
    pub fn normal(&self) -> Vec2 {
        -OUTWARD[self.side]
    }
}

/// The panes of a layout's portholes and windows, each in the room it looks into.
pub fn glass(layout: &ShipLayout, walls: &mut RoomWalls) -> Vec<Pane> {
    let mut panes = Vec::new();
    let Some(structure) = &layout.structure else {
        return panes;
    };
    for opening in &structure.openings {
        let porthole = opening.kind == OpeningKind::Porthole;
        let axis = opening.facing();
        if (!porthole && opening.kind != OpeningKind::Window) || (axis != 0 && axis != 2) {
            continue;
        }
        let along_x = axis == 2;
        let ports = if porthole {
            crate::house_trim::ports(opening)
        } else {
            vec![opening.clone()]
        };
        for port in &ports {
            let c = port.centre;
            let along = if along_x { c.x } else { c.z };
            let plane = if along_x { c.z } else { c.x };
            let wide = if along_x { port.size.x } else { port.size.z };
            for (index, room) in layout.rooms.iter().enumerate() {
                if c.y < room.floor_height + 0.3
                    || c.y > room.floor_height + 2.4
                    || !room.area.grow(0.7).has_point(Vec2::new(c.x, c.z))
                {
                    continue;
                }
                let low = if along_x {
                    room.area.position.x
                } else {
                    room.area.position.y
                };
                let high = if along_x {
                    room.area.end().x
                } else {
                    room.area.end().y
                };
                if along < low + 0.2 || along > high - 0.2 {
                    continue;
                }
                let sides: [usize; 2] = if along_x { [0, 2] } else { [1, 3] };
                for side in sides {
                    let line = room_walls::line_of(room, side);
                    let inward = -OUTWARD[side];
                    let depth = (plane - line) * if along_x { inward.y } else { inward.x };
                    if !(-0.6..=0.3).contains(&depth) {
                        continue;
                    }
                    let mut face = depth.max(0.0);
                    for run in walls.of(index) {
                        if run.side == side && along >= run.from && along <= run.to {
                            face = run.half;
                        }
                    }
                    let on = room_walls::on_side(room, side, along, face);
                    panes.push(Pane {
                        room: index,
                        side,
                        along,
                        centre: Vec3::new(on.x, c.y, on.y),
                        porthole,
                        wide,
                        high: port.size.y,
                    });
                }
            }
        }
    }
    panes
}

/// A part laid flat on a wall: its pivot so high over the floor, reaching `half` along the wall
/// either side of it and from `low` to `high` over the floor, and its scale.
#[derive(Clone, Copy)]
pub(crate) struct WallPart {
    pub part: &'static str,
    pub height: f64,
    pub half: f64,
    pub low: f64,
    pub high: f64,
    pub scale: GVec3,
}

/// The work of dressing one layout's rooms' walls: what it reads once, and what it has set
/// down. A family keeps its own work round it, reading this through it.
pub(crate) struct WallDresser<'s> {
    pub placed: Vec<Placed>,
    pub layout: Arc<ShipLayout>,
    pub indoors: Option<&'s dyn Fn(GVec3) -> bool>,
    pub leaves: Option<&'s [Rect2]>,
    pub leaves_at: Option<&'s [f64]>,
    pub walls: RoomWalls,
    pub survey: &'s Survey,
    /// Her panes by the room they look into (`find_glass`).
    pub glass: BTreeMap<usize, Vec<Pane>>,
}

impl<'s> WallDresser<'s> {
    /// A door's leaves lie open over the rectangles given, at their sills.
    pub fn new(
        survey: &'s Survey,
        indoors: Option<&'s dyn Fn(GVec3) -> bool>,
        leaves: Option<&'s [Rect2]>,
        leaves_at: Option<&'s [f64]>,
    ) -> Self {
        WallDresser {
            placed: Vec::new(),
            layout: Arc::clone(survey.layout()),
            indoors,
            leaves,
            leaves_at,
            walls: survey.walls(),
            survey,
            glass: BTreeMap::new(),
        }
    }

    /// Her panes found, each kept by the room it looks into.
    pub(crate) fn find_glass(&mut self) {
        for &pane in self.survey.panes() {
            self.glass.entry(pane.room).or_default().push(pane);
        }
    }

    /// The panes looking into a room.
    pub(crate) fn glass_of(&self, room: usize) -> Vec<Pane> {
        self.glass.get(&room).cloned().unwrap_or_default()
    }

    /// A part set down at a point of her ship space, its across and its front ways of her plan,
    /// scaled along its own axes.
    #[expect(
        clippy::too_many_arguments,
        reason = "the fields of the `Placed` it pushes"
    )]
    pub fn put(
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
        let place = stand_scaled(axes::point(at), way(across), way(front), GVec3::Y, scale);
        self.placed.push(Placed {
            part,
            place,
            room,
            overhead,
            blocker,
        });
    }

    /// Whether a door's leaf lies open over a strip of a floor.
    pub(crate) fn leaf_over(&self, strip: Rect2, floor: f64) -> bool {
        let (Some(leaves), Some(leaves_at)) = (self.leaves, self.leaves_at) else {
            return false;
        };
        leaves
            .iter()
            .zip(leaves_at)
            .any(|(leaf, &at)| (at - floor).abs() < 0.3 && leaf.grow(0.05).intersects(strip, false))
    }

    /// Whether what stands beyond a wall, at a body's middle, is outdoors: her side.
    pub(crate) fn outdoors_beyond(&self, wall: &Wall) -> bool {
        let Some(indoors) = self.indoors else {
            return false;
        };
        let beyond = wall.on_plan(wall.middle(), -wall.half - 0.3);
        !indoors(axes::point_of(beyond.x, wall.floor + 1.0, beyond.y))
    }

    /// Whether nothing stands before a stretch of a wall (`along` it) from one height over its
    /// floor to another (`rise`) — no blocker, no stair, no door's leaf, no screen a step before
    /// it — and no pane is within margin of it along the wall.
    pub fn clear(
        &mut self,
        wall: &Wall,
        along: Range<f64>,
        rise: Range<f64>,
        glass: &[Pane],
        margin: f64,
    ) -> bool {
        let (a, b, low, high) = (along.start, along.end, rise.start, rise.end);
        for pane in glass {
            let reach = pane.wide * 0.5 + margin;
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
        !self.leaf_over(strip, wall.floor)
    }

    /// A part flat on a wall (`WallPart`), its pivot so far along it: set down only where
    /// nothing stands before it.
    pub(crate) fn wall_part(
        &mut self,
        wall_part: WallPart,
        wall: &Wall,
        along: f64,
        glass: &[Pane],
    ) -> bool {
        let WallPart {
            part,
            height,
            half,
            low,
            high,
            scale,
        } = wall_part;
        if along - half < wall.from - 0.001
            || along + half > wall.to + 0.001
            || !self.clear(
                wall,
                along - half..along + half,
                low..high,
                glass,
                GLASS_CLEAR,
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
            scale,
            low >= HEADROOM - 0.001,
            None,
        );
        true
    }

    /// Fire buckets on their shelf over a head's height on a wall at a point along it, where the
    /// deckhead leaves room and nothing a body may stand on is under them.
    pub(crate) fn hang_buckets(&mut self, wall: &Wall, along: f64, glass: &[Pane]) -> bool {
        if self.head_over(wall, along) < HEADROOM + BUCKETS_HIGH {
            return false;
        }
        let under = wall
            .rect(along - BUCKETS_HALF, along + BUCKETS_HALF, 0.0, 0.3)
            .grow(BODY_REACH);
        let layout = Arc::clone(&self.layout);
        for index in self.walls.near(under) {
            let blocker = &layout.blockers[index];
            let above = blocker.top - wall.floor;
            if above > 0.1 && above < 1.0 && blocker.area.intersects(under, false) {
                return false;
            }
        }
        self.wall_part(
            WallPart {
                part: BUCKETS,
                height: HEADROOM - BUCKETS_FOOT,
                half: BUCKETS_HALF,
                low: HEADROOM,
                high: HEADROOM + BUCKETS_HIGH,
                scale: GVec3::ONE,
            },
            wall,
            along,
            glass,
        )
    }

    /// The underside of what roofs a room over a point of its plan (RoomWalls::deckhead).
    pub fn deckhead(&mut self, room: &ShipRoom, at: Vec2) -> f64 {
        self.walls.deckhead(room, at.x, at.y)
    }

    /// How high over its floor a room is roofed a step in from a wall at a point along it, to
    /// its deckhead's underside; NaN where nothing roofs it.
    pub(crate) fn head_over(&mut self, wall: &Wall, along: f64) -> f64 {
        let inside = wall.on_plan(along, wall.half + 0.3);
        let layout = Arc::clone(&self.layout);
        self.deckhead(&layout.rooms[wall.room], inside) - wall.floor
    }
}
