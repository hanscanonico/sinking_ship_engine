//! The four sides of a room of hers (Unity's `RoomSides`), as what dresses its walls reads them
//! (the Godot game's RoomDressing.Wall): the way out of the room through each, its face — the
//! face toward the room of the wall that stands along it, or the room's edge where none does
//! —, whether her shell is beyond it (the sea), and where along it a wall stands behind a
//! fitting, so nothing is hung in a doorway. Read from her data alone.

use crate::axes;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

/// A wall is no thicker than this, and stands this near the room's edge to be its side's.
pub(crate) const WALL_THICK: f64 = 0.5;
pub const NEAR: f64 = 0.3;

/// How far apart along a side a wall behind a fitting is looked for.
pub const STEP: f64 = 0.1;

/// How far past a side the point asked whether it is inside her lies.
pub(crate) const BEYOND: f64 = 0.6;

/// A stair a body climbs within this, in plan, of a fitting reaches it (EngineRoom.STAIR_REACH).
pub(crate) const STAIR_REACH: f64 = 0.8;

/// A head's height: under it nothing hangs proud of a wall more than a wall fitting does.
pub const HEADROOM: f64 = 1.85;

/// One side of a room.
#[derive(Clone, Debug)]
pub struct Side {
    /// Its room, by index, and that room's floor.
    pub room: usize,
    pub floor: f64,
    /// The way out of the room through it, a unit vector of her plan along one of her axes.
    pub outward: Vec2,
    /// The way along it, the room on its left looking out: Outward turned a quarter.
    pub along: Vec2,
    /// Along it, from and to, in her plan's coordinate along Along's axis.
    pub from: f64,
    pub to: f64,
    /// Its face's coordinate along Outward's axis.
    pub face: f64,
    /// Whether her side is beyond it: her shell, or a void inside it that is no room of hers.
    pub hull: bool,
    /// The walls along it, those a fitting may stand against.
    pub walls: Vec<ShipBlocker>,
}

impl Side {
    pub fn length(&self) -> f64 {
        self.to - self.from
    }

    pub fn middle(&self) -> f64 {
        (self.from + self.to) * 0.5
    }

    /// The point of her ship space on its face at a distance along it, a height over the
    /// room's floor, and so far off the face into the room.
    pub fn at(&self, along: f64, up: f64, off: f64) -> Vec3 {
        let axis = Vec2::new(self.along.x.abs(), self.along.y.abs());
        let across = Vec2::new(self.outward.x.abs(), self.outward.y.abs());
        let plan = axis * along + across * self.face - self.outward * off;
        Vec3::new(plan.x, self.floor + up, plan.y)
    }

    /// Whether a wall of hers stands behind the face from one distance along it to another,
    /// from one height over the floor to another: her shell does, all along a side she is
    /// beyond.
    pub(crate) fn backed(&self, from: f64, to: f64, low: f64, high: f64) -> bool {
        if self.hull {
            return true;
        }
        let count = (((to - from) / STEP).ceil() as i32).max(1);
        for index in 0..=count {
            let at = self.at(from + (to - from) * index as f64 / count as f64, 0.0, 0.0);
            let behind = Vec2::new(at.x, at.z) + self.outward * (STEP * 0.5);
            // The walls stacked behind the point, one over another, reaching from low to high
            // without a gap.
            let mut reached = self.floor + low;
            let mut grew = true;
            while grew && reached < self.floor + high - 0.01 {
                grew = false;
                for wall in &self.walls {
                    if wall.bottom <= reached + 0.01
                        && wall.top > reached + 0.01
                        && wall.area.grow(0.01).has_point(behind)
                    {
                        reached = wall.top;
                        grew = true;
                    }
                }
            }
            if reached < self.floor + high - 0.01 {
                return false;
            }
        }
        true
    }

    /// The stretches of a run along it, each one long at least, clear of every stair a body
    /// climbing would reach a fitting at a height over the floor from: within StairReach of
    /// the face in plan, its treads less than a head's height under it.
    pub(crate) fn clear_of_stairs(
        &self,
        layout: &ShipLayout,
        from: f64,
        to: f64,
        height: f64,
        least: f64,
    ) -> Vec<(f64, f64)> {
        let mut runs = Vec::new();
        let mut start = f64::NAN;
        let count = (((to - from) / STEP).ceil() as i32).max(1);
        let top = self.floor + height;
        for index in 0..=count {
            let along = from + (to - from) * index as f64 / count as f64;
            let at = self.at(along, 0.0, 0.0);
            let near = Rect2::new(Vec2::new(at.x, at.z), Vec2::ZERO).grow(STAIR_REACH);
            let clear = !layout.ramps.iter().any(|ramp| {
                if !ramp.area.intersects(near, false) {
                    return false;
                }
                let low = ramp.start_height.min(ramp.end_height);
                let high = ramp.start_height.max(ramp.end_height);
                low < top && high > top - HEADROOM
            });
            if clear && start.is_nan() {
                start = along;
            }
            if (!clear || index == count) && !start.is_nan() {
                let end = if clear {
                    along
                } else {
                    from + (to - from) * (index - 1) as f64 / count as f64
                };
                if end - start >= least {
                    runs.push((start, end));
                }
                start = f64::NAN;
            }
        }
        runs
    }
}

/// Whether a point of her ship space is in a room of hers other than one, standing over its
/// floor by less than a deck's height. A room is told from another by its name, area and
/// floor (Unity compared the objects: a neighbourhood's layout holds copies here).
pub(crate) fn in_a_room(layout: &ShipLayout, but: &ShipRoom, at: Vec3) -> bool {
    layout.rooms.iter().any(|room| {
        !same(room, but)
            && at.y >= room.floor_height - 0.05
            && at.y < room.floor_height + 2.5
            && room.area.has_point(Vec2::new(at.x, at.z))
    })
}

fn same(one: &ShipRoom, other: &ShipRoom) -> bool {
    one.name == other.name && one.area == other.area && one.floor_height == other.floor_height
}

/// A room's four sides: aft, forward, port, starboard (ways out of it -x, +x, -z, +z). The
/// room is one of the layout's, or a copy of one; its index in her own layout given, kept in
/// each side.
pub fn of(
    layout: &ShipLayout,
    of: &ShipRoom,
    room: usize,
    indoors: Option<&dyn Fn(glam::Vec3) -> bool>,
) -> Vec<Side> {
    let area = of.area;
    let mut sides = Vec::with_capacity(4);
    for way in [
        Vec2::new(-1.0, 0.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(0.0, -1.0),
        Vec2::new(0.0, 1.0),
    ] {
        let across_x = way.x != 0.0;
        let edge = if across_x {
            if way.x > 0.0 {
                area.end().x
            } else {
                area.position.x
            }
        } else if way.y > 0.0 {
            area.end().y
        } else {
            area.position.y
        };
        let mut side = Side {
            room,
            floor: of.floor_height,
            outward: way,
            along: Vec2::new(-way.y, way.x),
            from: if across_x {
                area.position.y
            } else {
                area.position.x
            },
            to: if across_x { area.end().y } else { area.end().x },
            face: edge,
            hull: false,
            walls: Vec::new(),
        };

        // The walls along it, standing through a body's height over its floor; its face is
        // theirs toward the room.
        let out = if across_x { way.x } else { way.y };
        let mut face = f64::NAN;
        for blocker in &layout.blockers {
            if blocker.shape != BlockerShape::Box
                || blocker.top <= of.floor_height + 0.05
                || blocker.bottom > of.floor_height + HEADROOM
            {
                continue;
            }
            let bx = blocker.area;
            let thick = if across_x { bx.size.x } else { bx.size.y };
            let low = if across_x {
                bx.position.x
            } else {
                bx.position.y
            };
            let high = if across_x { bx.end().x } else { bx.end().y };
            let from = if across_x {
                bx.position.y
            } else {
                bx.position.x
            };
            let to = if across_x { bx.end().y } else { bx.end().x };
            if thick > WALL_THICK
                || (low + high) * 0.5 < edge - NEAR
                || (low + high) * 0.5 > edge + NEAR
                || to <= side.from
                || from >= side.to
            {
                continue;
            }
            side.walls.push(blocker.clone());
            let inner = if out > 0.0 { low } else { high };
            if face.is_nan() || out * (inner - face) < 0.0 {
                face = inner;
            }
        }
        if !face.is_nan() {
            side.face = face;
        }

        if let Some(indoors) = indoors {
            // Outside her shell, or in no room of hers: a void between her side and the
            // room's wall is her side's.
            let beyond = side.at(side.middle(), 1.2, -BEYOND);
            side.hull = !indoors(axes::point(beyond)) || !in_a_room(layout, of, beyond);
        }
        sides.push(side);
    }
    sides
}
