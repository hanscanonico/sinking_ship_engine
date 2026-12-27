//! A room's four sides as its wall dressing reads them, so nothing hangs in a doorway.

use crate::axes;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

/// A wall is no thicker, and stands within NEAR of the room's edge to be its side's.
pub(crate) const WALL_THICK: f64 = 0.5;
pub const NEAR: f64 = 0.3;

/// The pitch along a side at which a wall behind a fitting is looked for.
pub const STEP: f64 = 0.1;

/// Past a side, the point asked whether it is inside her.
pub(crate) const BEYOND: f64 = 0.6;

/// In plan, from a fitting (EngineRoom.STAIR_REACH).
pub(crate) const STAIR_REACH: f64 = 0.8;

/// Under it nothing hangs proud of a wall more than a wall fitting does.
pub const HEADROOM: f64 = 1.85;

/// Her decks level with a floor, where they lie in `near`.
pub(crate) fn decks_on(layout: &ShipLayout, floor: f64, near: Rect2) -> Vec<Rect2> {
    let level = |p: &&sim::ship_platform::ShipPlatform| (p.height - floor).abs() < 0.05;
    layout
        .platforms
        .iter()
        .filter(|p| level(p) && p.area.intersects(near, false))
        .map(|p| p.area)
        .collect()
}

/// In plan, the rails that stand on a floor and the ladders' heads that open in it.
pub(crate) fn rails_on(layout: &ShipLayout, floor: f64) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
    let on_it = move |platform: i32| {
        let platform = layout.platforms.get(platform as usize);
        platform.is_some_and(|platform| (platform.height - floor).abs() < 0.1)
    };
    let railings = layout.railings.iter().filter(move |r| on_it(r.platform));
    let ladders = layout.ladders.iter().filter(move |l| on_it(l.platform));
    let railings = railings.map(|r| (r.from, r.to));
    railings.chain(ladders.map(|l| (l.from, l.to)))
}

#[derive(Clone, Debug)]
pub struct Side {
    pub room: usize,
    pub floor: f64,
    /// A unit vector of her plan along one of her axes.
    pub outward: Vec2,
    /// Outward turned a quarter: the room on its left looking out.
    pub along: Vec2,
    /// Her plan's coordinate along Along's axis.
    pub from: f64,
    pub to: f64,
    /// Along Outward's axis.
    pub face: f64,
    /// Her shell is beyond it, or a void inside her that is no room of hers.
    pub hull: bool,
    pub walls: Vec<ShipBlocker>,
}

impl Side {
    pub fn length(&self) -> f64 {
        self.to - self.from
    }

    pub fn middle(&self) -> f64 {
        (self.from + self.to) * 0.5
    }

    /// `off` is off the face into the room.
    pub fn at(&self, along: f64, up: f64, off: f64) -> Vec3 {
        let axis = Vec2::new(self.along.x.abs(), self.along.y.abs());
        let across = Vec2::new(self.outward.x.abs(), self.outward.y.abs());
        let plan = axis * along + across * self.face - self.outward * off;
        Vec3::new(plan.x, self.floor + up, plan.y)
    }

    /// Her shell backs all of a side she is beyond.
    pub(crate) fn backed(&self, from: f64, to: f64, low: f64, high: f64) -> bool {
        self.backed_within(from, to, low, high, 0.0)
    }

    /// As `backed`, a wall counted that lies up to `behind` past the face: a pier stands proud.
    pub(crate) fn backed_within(
        &self,
        from: f64,
        to: f64,
        low: f64,
        high: f64,
        behind: f64,
    ) -> bool {
        if self.hull {
            return true;
        }
        let count = (((to - from) / STEP).ceil() as i32).max(1);
        for index in 0..=count {
            let at = self.at(from + (to - from) * index as f64 / count as f64, 0.0, 0.0);
            let near = Vec2::new(at.x, at.z) + self.outward * (STEP * 0.5);
            let far = near + self.outward * behind;
            let reach = Rect2::new(
                Vec2::new(near.x.min(far.x), near.y.min(far.y)),
                Vec2::new((far.x - near.x).abs(), (far.y - near.y).abs()),
            );
            // Walls stacked behind the point must reach from low to high without a gap.
            let mut reached = self.floor + low;
            let mut grew = true;
            while grew && reached < self.floor + high - 0.01 {
                grew = false;
                for wall in &self.walls {
                    let area = wall.area.grow(0.01);
                    if wall.bottom <= reached + 0.01
                        && wall.top > reached + 0.01
                        && (area.has_point(near) || (behind > 0.0 && area.intersects(reach, true)))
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

    /// Stretches at least `least` long clear of any stair a climber would reach the fitting from.
    pub(crate) fn clear_of_stairs(
        &self,
        layout: &ShipLayout,
        from: f64,
        to: f64,
        height: f64,
        least: f64,
    ) -> Vec<(f64, f64)> {
        let top = self.floor + height;
        clear_runs((from, to), STEP, least, |along, _| {
            let at = self.at(along, 0.0, 0.0);
            let near = Rect2::new(Vec2::new(at.x, at.z), Vec2::ZERO).grow(STAIR_REACH);
            !layout.ramps.iter().any(|ramp| {
                if !ramp.area.intersects(near, false) {
                    return false;
                }
                let low = ramp.start_height.min(ramp.end_height);
                let high = ramp.start_height.max(ramp.end_height);
                low < top && high > top - HEADROOM
            })
        })
    }
}

/// The stretches `least` long or more that are `clear`, asked at metres and share of the way.
pub(crate) fn clear_runs(
    (from, to): (f64, f64),
    step: f64,
    least: f64,
    clear: impl Fn(f64, f64) -> bool,
) -> Vec<(f64, f64)> {
    let mut runs = Vec::new();
    let mut start = f64::NAN;
    let count = (((to - from) / step).ceil() as i32).max(1);
    let at = |index: i32| from + (to - from) * index as f64 / count as f64;
    for index in 0..=count {
        let clear = clear(at(index), index as f64 / count as f64);
        if clear && start.is_nan() {
            start = at(index);
        }
        if (!clear || index == count) && !start.is_nan() {
            let end = if clear { at(index) } else { at(index - 1) };
            if end - start >= least {
                runs.push((start, end));
            }
            start = f64::NAN;
        }
    }
    runs
}

/// Rooms told apart by name, area and floor: a neighbourhood's layout holds copies here.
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

/// Aft, forward, port, starboard (-x, +x, -z, +z); `of` may be a copy of the layout's room.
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

        // Walls through a body's height over its floor; its face is theirs toward the room.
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
            let (low, high) = bx.span(across_x);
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
            // A void between her side and the room's wall is her side's.
            let beyond = side.at(side.middle(), 1.2, -BEYOND);
            side.hull = !indoors(axes::point(beyond)) || !in_a_room(layout, of, beyond);
        }
        sides.push(side);
    }
    sides
}
