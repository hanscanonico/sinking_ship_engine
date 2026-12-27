//! A leaf holds a body like a wall but pushes it aside, never along the doorway. Ship metres.

use crate::aabb::Aabb;
use crate::rect2::Rect2;
use crate::ship_layout::ShipLayout;
use crate::ship_lift::ShipLift;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::sinking::ship_opening::ShipOpening;
use crate::surfaces;
use crate::surfaces::Contact;
use crate::vec2::Vec2;

/// Her watertight doors as far across as the pose says (ShipPose.DoorsShut), then her lifts' gates.
#[derive(Clone, Debug, Default)]
pub struct DoorLeaves {
    /// Per door; `axes` is the axis its doorway is flat across, 0 x or 2 z.
    names: Vec<String>,
    axes: Vec<i32>,
    planes: Vec<f64>,
    jambs: Vec<f64>,
    widths: Vec<f64>,
    sills: Vec<f64>,
    heads: Vec<f64>,
    shut: Vec<f64>,
    /// Per gate, numbered on from her doors: its lift and its landing.
    gates: Vec<(usize, usize)>,
}

impl DoorLeaves {
    pub fn new(layout: &ShipLayout) -> Self {
        let mut leaves = DoorLeaves::default();
        let openings = layout.structure.iter().flat_map(|her| &her.openings);
        for opening in openings.filter(|opening| opening.shuts_at_hit) {
            let axis = opening.facing() as usize;
            let along = if axis == 0 { 2 } else { 0 };
            leaves.names.push(opening.name.clone());
            leaves.axes.push(axis as i32);
            leaves.planes.push(opening.centre[axis]);
            leaves
                .jambs
                .push(opening.centre[along] - (opening.size[along] * 0.5));
            leaves.widths.push(opening.size[along]);
            leaves.sills.push(opening.centre.y - (opening.size.y * 0.5));
            leaves.heads.push(opening.centre.y + (opening.size.y * 0.5));
            leaves.shut.push(0.0);
        }

        for (index, lift) in layout.lifts.iter().enumerate() {
            if layout.car_of(lift).is_some() {
                leaves.add_gates(index, lift);
            }
        }

        leaves
    }

    fn add_gates(&mut self, index: usize, lift: &ShipLift) {
        let (from, to) = (lift.from, lift.to);
        let across_x = from.x == to.x;
        for (landing, &deck) in lift.landings.iter().enumerate() {
            self.names.push(lift.name.clone());
            self.axes.push(if across_x { 0 } else { 2 });
            self.planes.push(if across_x { from.x } else { from.y });
            self.jambs.push(if across_x { from.y } else { from.x });
            self.widths.push((to - from).length());
            self.sills.push(deck);
            self.heads.push(deck + lift.gate_height);
            self.shut.push(1.0);
            self.gates.push((index, landing));
        }
    }

    pub fn honour(&mut self, pose: &ShipPose) {
        for door in 0..self.names.len() {
            self.shut[door] = self.shut_at(pose, door);
        }
    }

    /// `shut_in` by its number; a gate is shut in a pose that has no lifts.
    pub fn shut_at(&self, pose: &ShipPose, door: usize) -> f64 {
        let doors = self.names.len() - self.gates.len();
        if door < doors {
            return Self::shut_in(pose, &self.names[door]);
        }

        let (lift, landing) = self.gates[door - doors];
        pose.lifts
            .get(lift)
            .map_or(1.0, |lift| lift.gate_shut(landing))
    }

    pub fn count(&self) -> i32 {
        self.names.len() as i32
    }

    /// `door` numbered among her openings that shut at the hit, then her lifts' gates.
    pub fn shut_of(&self, door: i32) -> f64 {
        self.shut[door as usize]
    }

    pub fn shut_all(&self) -> &[f64] {
        &self.shut
    }

    /// The line its leaf slides along (x/z), jamb to jamb: all it reaches is a circle over it.
    pub fn doorway(&self, door: i32) -> Rect2 {
        let door = door as usize;
        if self.axes[door] == 0 {
            return Rect2::from_xywh(self.planes[door], self.jambs[door], 0.0, self.widths[door]);
        }

        Rect2::from_xywh(self.jambs[door], self.planes[door], self.widths[door], 0.0)
    }

    /// Zero where it has given way (ShipPose.Opened).
    pub fn shut_in(pose: &ShipPose, door: &str) -> f64 {
        if let Some(&failed) = pose.opened.get(door) {
            if failed >= 2 {
                return 0.0;
            }
        }

        pose.doors_shut.get(door).copied().unwrap_or(0.0)
    }

    /// From the jamb it slides from, sill to head, in ship space.
    pub fn leaf(door: &ShipOpening, shut: f64, thickness: f64) -> Aabb {
        let axis = door.facing() as usize;
        let along = if axis == 0 { 2 } else { 0 };
        let mut low = door.centre - (door.size * 0.5);
        let mut size = door.size;
        low = low.with(axis, door.centre[axis] - (thickness * 0.5));
        size = size.with(axis, thickness);
        size = size.with(along, door.size[along] * shut);
        Aabb::new(low, size)
    }

    /// For ObstacleContacts, gathering every contact a body meets.
    pub fn add_contacts(
        &self,
        point: Vec2,
        reach_up: f64,
        head: f64,
        radius: f64,
        into: &mut Vec<surfaces::Contact>,
    ) {
        self.reach(point, reach_up, head, radius, Some(into));
    }

    pub fn holds(&self, point: Vec2, reach_up: f64, head: f64, radius: f64) -> bool {
        self.reach(point, reach_up, head, radius, None)
    }

    /// With no `found` to fill, stops at the first leaf reaching the circle.
    fn reach(
        &self,
        point: Vec2,
        reach_up: f64,
        head: f64,
        radius: f64,
        mut found: Option<&mut Vec<Contact>>,
    ) -> bool {
        for door in 0..self.names.len() {
            if self.shut[door] <= 0.0 || reach_up >= self.heads[door] || head <= self.sills[door] {
                continue;
            }

            let across = (if self.axes[door] == 0 {
                point.x
            } else {
                point.y
            }) - self.planes[door];
            let along = if self.axes[door] == 0 {
                point.y
            } else {
                point.x
            };
            let off = self.off_leaf(door, along);
            if off >= radius {
                continue;
            }

            let reach = SimMath::sqrt((radius * radius) - (off * off));
            if SimMath::abs(across) >= reach {
                continue;
            }

            let Some(found) = found.as_deref_mut() else {
                return true;
            };

            let side = if across >= 0.0 { 1.0 } else { -1.0 };
            let normal = if self.axes[door] == 0 {
                Vec2::new(side, 0.0)
            } else {
                Vec2::new(0.0, side)
            };
            found.push(Contact::new(normal, reach - SimMath::abs(across), -1));
        }

        found.is_some_and(|found| !found.is_empty())
    }

    pub fn name_of(&self, door: i32) -> String {
        self.names[door as usize].clone()
    }

    /// Metres along its wall where a line crosses it.
    #[inline]
    fn along_at(&self, door: usize, start: Vec2, end: Vec2) -> Option<f64> {
        let axis = if self.axes[door] == 0 { 0 } else { 1 };
        let a = start[axis] - self.planes[door];
        let b = end[axis] - self.planes[door];
        (a * b <= 0.0 && a != b).then(|| start.lerp(end, a / (a - b))[1 - axis])
    }

    /// `crossed` with the leaf all the way across: a line this says no to no shut ever crosses.
    pub fn may_cross(&self, door: i32, start: Vec2, end: Vec2, low: f64, high: f64) -> bool {
        let door = door as usize;
        if high <= self.sills[door] || low >= self.heads[door] {
            return false;
        }

        let Some(along) = self.along_at(door, start, end) else {
            return false;
        };
        along >= self.jambs[door] && along <= self.jambs[door] + self.widths[door]
    }

    pub fn crossed(&self, start: Vec2, end: Vec2, low: f64, high: f64) -> bool {
        self.crossed_before(self.names.len(), start, end, low, high)
    }

    /// `crossed`, seen through the bars of her lifts' gates.
    pub fn hides(&self, start: Vec2, end: Vec2, low: f64, high: f64) -> bool {
        let doors = self.names.len() - self.gates.len();
        self.crossed_before(doors, start, end, low, high)
    }

    fn crossed_before(&self, count: usize, start: Vec2, end: Vec2, low: f64, high: f64) -> bool {
        for door in 0..count {
            if self.shut[door] <= 0.0 || high <= self.sills[door] || low >= self.heads[door] {
                continue;
            }

            let Some(along) = self.along_at(door, start, end) else {
                continue;
            };
            if self.off_leaf(door, along) <= 0.0 {
                return true;
            }
        }

        false
    }

    /// Metres along its line from a point to its leaf, zero on it; a gate's two meet in the middle.
    fn off_leaf(&self, door: usize, along: f64) -> f64 {
        let (from, width) = (self.jambs[door], self.widths[door]);
        let (from, to) = if door < self.names.len() - self.gates.len() {
            (from, from + (width * self.shut[door]))
        } else {
            let leaf = width * self.shut[door] * 0.5;
            if along <= from + (width * 0.5) {
                (from, from + leaf)
            } else {
                (from + width - leaf, from + width)
            }
        };
        SimMath::max(SimMath::max(from - along, along - to), 0.0)
    }
}
