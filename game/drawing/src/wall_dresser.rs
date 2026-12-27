//! What the families that dress her rooms' walls share.

use crate::axes;
use crate::door_leaf::{self, Leaf};
use crate::fittings::{stand_scaled, way};
use crate::room_walls::{self, RoomWalls, Wall, HEADROOM, OUTWARD};
use crate::survey::Survey;
use glam::{Mat4, Vec3 as GVec3};
use sim::rect2::Rect2;
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::sinking::ship_opening::OpeningKind;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

/// Anything standing this far out from a wall leaves no room for a fitting.
pub(crate) const FITTING_OUT: f64 = 0.15;
pub(crate) const GLASS_CLEAR: f64 = 0.15;

/// Metres past a pane's edge where its frame still hides what ends there.
const UNDER_FRAME: f64 = 0.05;

/// How far a stair keeps clear what is set beside it.
pub(crate) const BESIDE: f64 = 0.5;
pub(crate) const BODY_REACH: f64 = 0.4;

/// A body's height open this far before a wall, or a fitting on it is screened from view.
pub(crate) const SCREENED: f64 = 1.2;

/// A bay's width in whole tenths of a metre: of few sizes, a part is drawn in few calls.
pub(crate) fn stepped(width: f64) -> f64 {
    (width * 10.0 + 1e-6).floor() / 10.0
}

/// `count` bays between two ends, a tenth of a metre's step wide: how wide, and their middles.
pub(crate) fn equal_bays(from: f64, to: f64, count: f64) -> (f64, impl Iterator<Item = f64>) {
    let width = stepped((to - from) / count);
    let middle = (from + to) * 0.5;
    let at = move |bay: i32| middle + width * (bay as f64 + 0.5 - count * 0.5);
    (width, (0..count as i32).map(at))
}

/// MachineryFittings' model.
pub const BUCKETS: &str = crate::machinery_fittings::BUCKETS;
pub const BUCKETS_HALF: f64 = 0.45;
pub const BUCKETS_HIGH: f64 = crate::corridor_fittings::BUCKETS_HIGH;
pub const BUCKETS_FOOT: f64 = crate::corridor_fittings::BUCKETS_FOOT;

#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub part: &'static str,
    pub place: Mat4,
    pub room: usize,
    /// Hangs wholly over a head's height.
    pub overhead: bool,
    pub blocker: Option<usize>,
}

/// `centre` is on the room's wall face.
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

/// Her data's lights and the windows hung where it sets none, each in the room it looks into.
pub fn glass(
    layout: &ShipLayout,
    walls: &mut RoomWalls,
    indoors: Option<&dyn Fn(GVec3) -> bool>,
) -> Vec<Pane> {
    let mut panes = Vec::new();
    let Some(structure) = &layout.structure else {
        return panes;
    };
    let hung = indoors.map_or_else(Vec::new, |indoors| {
        crate::house_trim::house_windows(layout, indoors)
    });
    let hung = hung.iter().map(|(window, _, _)| window);
    let traced = crate::traced_lights::others(layout);
    for opening in structure.openings.iter().chain(&traced).chain(hung) {
        let porthole = opening.kind == OpeningKind::Porthole;
        let axis = opening.facing();
        if (!porthole && opening.kind != OpeningKind::Window) || (axis != 0 && axis != 2) {
            continue;
        }
        let along_x = axis == 2;
        let ports = if porthole {
            crate::house_trim::ports(layout, opening)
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
                let (low, high) = room.area.span(along_x);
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

/// Where along a wall its panes are at those heights, each with a margin beside it and over it.
fn glazed<'g>(
    wall: &Wall,
    rise: Range<f64>,
    glass: &'g [Pane],
    (beside, over): (f64, f64),
) -> impl Iterator<Item = (f64, f64)> + 'g {
    let side = wall.side;
    let (low, high) = (wall.floor + rise.start, wall.floor + rise.end);
    let at_height = move |pane: &&Pane| {
        let half = pane.high * 0.5 + over;
        pane.side == side && pane.centre.y - half < high && pane.centre.y + half > low
    };
    glass.iter().filter(at_height).map(move |pane| {
        let reach = pane.wide * 0.5 + beside;
        (pane.along - reach, pane.along + reach)
    })
}

/// What its panes leave of a wall at those heights, up to under their frames.
pub(crate) fn unglazed(wall: &Wall, rise: Range<f64>, glass: &[Pane]) -> Vec<(f64, f64)> {
    let mut panes: Vec<(f64, f64)> =
        glazed(wall, rise, glass, (UNDER_FRAME, UNDER_FRAME)).collect();
    panes.sort_by(|a, b| a.0.total_cmp(&b.0));
    panes.push((wall.to, wall.to));
    let mut free = Vec::new();
    let mut from = wall.from;
    for (low, high) in panes {
        let to = low.min(wall.to);
        if to > from {
            free.push((from, to));
        }
        from = from.max(high);
    }
    free
}

/// Flat on a wall, reaching `half` either side of its pivot; heights over the floor.
#[derive(Clone, Copy)]
pub(crate) struct WallPart {
    pub part: &'static str,
    pub height: f64,
    pub half: f64,
    pub low: f64,
    pub high: f64,
    pub scale: GVec3,
}

pub(crate) struct WallDresser<'s> {
    pub placed: Vec<Placed>,
    pub layout: Arc<ShipLayout>,
    pub indoors: Option<&'s dyn Fn(GVec3) -> bool>,
    pub leaves: Option<&'s [Leaf]>,
    pub walls: RoomWalls,
    pub survey: &'s Survey,
    /// By the room they look into (`find_glass`).
    pub glass: BTreeMap<usize, Vec<Pane>>,
}

impl<'s> WallDresser<'s> {
    pub fn new(
        survey: &'s Survey,
        indoors: Option<&'s dyn Fn(GVec3) -> bool>,
        leaves: Option<&'s [Leaf]>,
    ) -> Self {
        WallDresser {
            placed: Vec::new(),
            layout: Arc::clone(survey.layout()),
            indoors,
            leaves,
            walls: survey.walls(),
            survey,
            glass: BTreeMap::new(),
        }
    }

    pub(crate) fn find_glass(&mut self) {
        for &pane in self.survey.panes(self.indoors) {
            self.glass.entry(pane.room).or_default().push(pane);
        }
    }

    pub(crate) fn glass_of(&self, room: usize) -> Vec<Pane> {
        self.glass.get(&room).cloned().unwrap_or_default()
    }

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

    /// `part`s of about `wide` side by side from `a` to `b` along a wall, stretched to fill it.
    pub(crate) fn fill(
        &mut self,
        part: &'static str,
        (room, wall): (usize, &Wall),
        (a, b, up): (f64, f64, f64),
        wide: f64,
        overhead: bool,
    ) {
        let count = ((b - a) / wide).round().max(1.0);
        let each = (b - a) / count;
        for index in 0..count as usize {
            let at = wall.at(a + (index as f64 + 0.5) * each, up, 0.0);
            let scale = GVec3::new((each / wide) as f32, 1.0, 1.0);
            self.put(
                part,
                room,
                at,
                wall.right(),
                wall.normal(),
                scale,
                overhead,
                None,
            );
        }
    }

    /// Whether a door's leaf lies open over an area of a floor, or swings through it.
    pub(crate) fn swept(&self, area: Rect2, floor: f64) -> bool {
        let mut leaves = self.leaves.unwrap_or_default().iter();
        leaves.any(|leaf| leaf.sweeps(area, floor))
    }

    /// The stretches along a wall no leaf lies over or swings through, `deep` out of its face.
    pub(crate) fn unswept(&self, wall: &Wall, from: f64, to: f64, deep: f64) -> Vec<(f64, f64)> {
        let leaves = self.leaves.unwrap_or_default();
        let strip = wall.rect(from, to, 0.0, deep);
        door_leaf::unswept(leaves, (from, to), strip, wall.floor, wall.along_x())
    }

    /// Whether the wall is her side: outdoors beyond it at a body's middle.
    pub(crate) fn outdoors_beyond(&self, wall: &Wall) -> bool {
        let Some(indoors) = self.indoors else {
            return false;
        };
        let beyond = wall.on_plan(wall.middle(), -wall.half - 0.3);
        !indoors(axes::point_of(beyond.x, wall.floor + 1.0, beyond.y))
    }

    /// No blocker, stair, door's leaf or screen before the stretch, no pane within `margin`.
    pub fn clear(
        &mut self,
        wall: &Wall,
        along: Range<f64>,
        rise: Range<f64>,
        glass: &[Pane],
        margin: f64,
    ) -> bool {
        self.clear_but(wall, along, rise, glass, margin, &|_| false)
    }

    /// As `clear`, the furnisher's pieces left out: what lies flat on a wall stays behind them.
    pub(crate) fn clear_behind_furniture(
        &mut self,
        wall: &Wall,
        along: Range<f64>,
        rise: Range<f64>,
        glass: &[Pane],
        margin: f64,
    ) -> bool {
        let low = &crate::furnishing::stands_before;
        self.clear_but(wall, along, rise, glass, margin, low)
    }

    fn clear_but(
        &mut self,
        wall: &Wall,
        along: Range<f64>,
        rise: Range<f64>,
        glass: &[Pane],
        margin: f64,
        but: &dyn Fn(&sim::ship_blocker::ShipBlocker) -> bool,
    ) -> bool {
        let (a, b, low, high) = (along.start, along.end, rise.start, rise.end);
        let mut panes = glazed(wall, rise, glass, (margin, GLASS_CLEAR));
        if panes.any(|(from, to)| b > from && a < to) {
            return false;
        }
        let strip = wall.rect(a, b, 0.0, FITTING_OUT);
        let top = wall.floor + high.max(low + 0.1);
        if !self.walls.clear_but(strip, wall.floor + low, top, but)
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
        !self.swept(strip, wall.floor)
    }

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

    /// Over a head's height, where nothing a body may stand on is under them.
    pub(crate) fn hang_buckets(&mut self, wall: &Wall, along: f64, glass: &[Pane]) -> bool {
        if self.head_over(wall, along) < HEADROOM + BUCKETS_HIGH {
            return false;
        }
        let under = wall
            .rect(along - BUCKETS_HALF, along + BUCKETS_HALF, 0.0, 0.3)
            .grow(BODY_REACH);
        if self.swept(under.grow(-BODY_REACH), wall.floor) {
            return false;
        }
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

    pub fn deckhead(&mut self, room: &ShipRoom, at: Vec2) -> f64 {
        self.walls.deckhead(room, at.x, at.y)
    }

    /// How far past the wall's own face a solid stands `height` over the floor; None where none does.
    pub(crate) fn stands_out(
        &mut self,
        wall: &Wall,
        along: Range<f64>,
        height: f64,
    ) -> Option<f64> {
        let middle = (along.start + along.end) * 0.5;
        let reach = wall.rect(
            along.start,
            along.end,
            -wall.half,
            room_walls::WALL_MAX - wall.half,
        );
        let at = wall.floor + height;
        let inward = wall.normal();
        let sign = if wall.along_x() { inward.y } else { inward.x };
        let layout = Arc::clone(&self.layout);
        let mut out: Option<f64> = None;
        for index in self.walls.near(reach) {
            let blocker = &layout.blockers[index];
            if blocker.shape != BlockerShape::Box || blocker.bottom > at || blocker.top < at {
                continue;
            }
            let area = blocker.area;
            let (low, high, from, to) = if wall.along_x() {
                (area.position.y, area.end().y, area.position.x, area.end().x)
            } else {
                (area.position.x, area.end().x, area.position.y, area.end().y)
            };
            let face = if sign > 0.0 { high } else { low };
            let past = (face - wall.line) * sign - wall.half;
            if wall.line < low - room_walls::SLIVER
                || wall.line > high + room_walls::SLIVER
                || middle < from
                || middle > to
                || past + wall.half > room_walls::WALL_MAX
            {
                continue;
            }
            out = Some(out.map_or(past, |kept| kept.max(past)));
        }
        out
    }

    /// Over the floor a step in from the wall; NaN where nothing roofs it.
    pub(crate) fn head_over(&mut self, wall: &Wall, along: f64) -> f64 {
        let inside = wall.on_plan(along, wall.half + 0.3);
        let layout = Arc::clone(&self.layout);
        self.deckhead(&layout.rooms[wall.room], inside) - wall.floor
    }
}
