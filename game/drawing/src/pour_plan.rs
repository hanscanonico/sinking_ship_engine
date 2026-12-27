//! Water pouring through her openings, drawn as sheets and froth; presentation only, ship space.

use crate::shell_lining;
use sim::aabb::Aabb;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sim_math::SimMath;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::sinking::ship_structure::ShipStructure;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// How far under its highest corner a pour's side may stand and still be drawn over its bottom.
pub const SHOWS: f64 = 0.02;
/// The least difference across an opening that pours, m; also the fall of a solid sheet.
pub const POURS: f64 = 0.03;
pub(crate) const FLOOD: f64 = 1.0;
/// m³ a second per metre of width at which a pour is a solid sheet.
pub const FLOW_FULL: f64 = 2.0;
pub const THINNEST: f64 = 0.15;
pub const OFF_WALL: f64 = 0.12;
pub const OFF_SHELL: f64 = 0.4;
pub const MOST_THROW: f64 = 1.6;
/// Through a side stove in: her rooms are cut to, so it lands on what stands in its way.
const BURST_THROW: f64 = 5.5;
/// How much of its width a leaking opening's trickle is.
pub const TRICKLE: f64 = 0.12;
/// How far over its foot a shut opening's leak is forced through, m.
pub const SEAM: f64 = 0.3;
pub(crate) const LANDING_LEAST: f64 = 0.5;
pub(crate) const LANDING_MOST: f64 = 1.1;
pub(crate) const LANDING_WIDER: f64 = 0.4;
pub const FROTH_LIFT: f64 = 0.015;
pub(crate) const BURST_WIDTH: f64 = 1.4;
pub(crate) const BURST_IN: f64 = 0.4;
/// How far under both poses' heights an opening's middle may stand on the ship drawn between them.
pub(crate) const TICK_SLACK: f64 = 0.05;
/// The sea or the sky, as a side's cell.
pub const SEA: i32 = -1;
pub const ANYWHERE: Aabb = Aabb::new(Vec3::new(-1e9, -1e9, -1e9), Vec3::new(2e9, 2e9, 2e9));

/// A second sheet across a pour: through a hole in a deck, or edge-on for a round jet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Crossing {
    #[default]
    None,
    Deck,
    Round,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sheet {
    pub middle: Vec3,
    pub across: Vec3,
    pub up: Vec3,
    /// Points into the side it falls into.
    pub normal: Vec3,
    pub width: f64,
    pub tall: f64,
    /// Metres out along `normal` by its foot.
    pub thrown: f64,
    /// Metres deep as it comes out of a side stove in: a body of water, not a sheet over a lip.
    pub deep: f64,
    pub strength: f64,
    pub outdoor: bool,
    pub crossing: Crossing,
    pub cross_width: f64,
    pub lands: Vec3,
    pub landing_across: f64,
    pub landing_along: f64,
    pub room: Aabb,
    /// The water it brings, m³ a second (none known: -1), for its spread (ADR 0055).
    pub flow: f64,
    pub lands_in: i32,
}

/// Air out of a cell as its water reaches an opening's top, or out of a freed pocket.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burst {
    pub cell: i32,
    pub at: Vec3,
    pub level: f64,
    pub width: f64,
}

impl Burst {
    pub fn new(cell: i32, at: Vec3, level: f64, width: f64) -> Burst {
        Burst {
            cell,
            at,
            level,
            width,
        }
    }
}

pub struct PourPlan {
    structure: Arc<ShipStructure>,
    openings: Vec<ShipOpening>,
    sides: Vec<i32>,
    floors: Vec<f64>,
    spans: Vec<Aabb>,
    rooms: Vec<Aabb>,
    centres: Vec<Vec3>,
    reaches: Vec<f64>,
    drawn: Vec<bool>,
    shut: Vec<bool>,
    off_shell: Vec<f64>,
    opened: Vec<bool>,
    last_heads: Vec<f64>,
    wet: Vec<usize>,
    wet_then: Option<Arc<ShipPose>>,
    wet_now: Option<Arc<ShipPose>>,
    /// The poses' passage list last seen (by address), and each opening's place in it (-1: none).
    flow_names: Option<(usize, usize)>,
    flow_at: Vec<i32>,
    up: Vec3,
    rise: f64,
}

impl PourPlan {
    /// With her layout, a pour in from the sea hangs off the room's lining (`shell_lining`).
    pub fn new(
        structure: Arc<ShipStructure>,
        passages: &[ShipOpening],
        failing: &[ShipOpening],
        layout: Option<&ShipLayout>,
    ) -> PourPlan {
        let openings: Vec<ShipOpening> = passages.iter().chain(failing).cloned().collect();
        let count = openings.len();
        let mut plan = PourPlan {
            structure,
            sides: vec![SEA; count * 2],
            floors: vec![0.0; count * 2],
            spans: vec![Aabb::default(); count],
            rooms: vec![Aabb::default(); count * 2],
            centres: vec![Vec3::ZERO; count],
            reaches: vec![0.0; count],
            drawn: vec![false; count],
            shut: vec![false; count],
            off_shell: vec![OFF_SHELL; count],
            opened: vec![false; count],
            last_heads: vec![f64::NEG_INFINITY; count * 2],
            wet: Vec::new(),
            wet_then: None,
            wet_now: None,
            flow_names: None,
            flow_at: Vec::new(),
            up: Vec3::UP,
            rise: 0.0,
            openings,
        };
        for index in 0..count {
            let opening = plan.openings[index].clone();
            plan.shut[index] = index >= passages.len();
            plan.opened[index] = !plan.shut[index];
            for side in 0..2 {
                let cell = if side < opening.joins.len() {
                    plan.structure.cell_named(&opening.joins[side])
                } else {
                    SEA
                };
                plan.sides[index * 2 + side] = cell;
                plan.floors[index * 2 + side] = if cell == SEA {
                    f64::NEG_INFINITY
                } else {
                    plan.structure.cells[cell as usize].low.y
                };
            }

            plan.spans[index] = Aabb::new(opening.centre - opening.size * 0.5, opening.size);
            plan.centres[index] = opening.centre;
            plan.reaches[index] = opening.size.length() * 0.5 + TICK_SLACK;
            plan.drawn[index] = drawn(&opening);
            for side in 0..2 {
                plan.rooms[index * 2 + side] = room_of(
                    &plan.structure,
                    plan.sides[index * 2 + side],
                    plan.spans[index],
                );
            }

            let inside = if plan.sides[index * 2] != SEA {
                plan.sides[index * 2]
            } else {
                plan.sides[index * 2 + 1]
            };
            if let Some(layout) = layout {
                if inside != SEA && opening.facing() == 2 {
                    let inward = plan.middle_of(inside, 2) - opening.centre.z;
                    plan.off_shell[index] =
                        OFF_SHELL.max(shell_lining::depth(layout, &opening, inward) + OFF_WALL);
                }
            }
        }

        plan
    }

    /// The passages', then those shut until they fail.
    pub fn openings(&self) -> &[ShipOpening] {
        &self.openings
    }

    pub fn wet(&self) -> &[usize] {
        &self.wet
    }

    pub fn off_shell_of(&self, index: usize) -> f64 {
        self.off_shell[index]
    }

    pub fn room(&self, index: usize, side: usize) -> Aabb {
        self.rooms[index * 2 + side]
    }

    pub fn side(&self, index: usize, side: usize) -> i32 {
        self.sides[index * 2 + side]
    }

    /// Once per pair of poses (a tick): asked again of the same two, it does nothing.
    pub fn find(
        &mut self,
        then: &Arc<ShipPose>,
        now: &Arc<ShipPose>,
        levels: &[f64],
        up: Vec3,
        rise: f64,
        bursts: &mut Vec<Burst>,
    ) {
        let same = |held: &Option<Arc<ShipPose>>, pose: &Arc<ShipPose>| {
            held.as_ref().is_some_and(|held| Arc::ptr_eq(held, pose))
        };
        if same(&self.wet_then, then) && same(&self.wet_now, now) {
            return;
        }

        self.wet_then = Some(Arc::clone(then));
        self.wet_now = Some(Arc::clone(now));
        self.up = up;
        self.rise = rise;
        self.wet.clear();
        let row_then = then.transform.basis.row1;
        let row_now = now.transform.basis.row1;
        let rise_then = then.transform.origin.y;
        let rise_now = now.transform.origin.y;
        for index in 0..self.openings.len() {
            if !self.opened[index] {
                match now.opened.get(&self.openings[index].name) {
                    Some(failed) if *failed != 0 => self.opened[index] = true,
                    _ => continue,
                }
            }

            if !self.drawn[index] {
                continue;
            }

            let first = self.sides[index * 2];
            let second = self.sides[index * 2 + 1];
            let first_then = self.level_of(then, first);
            let first_now = self.level_of(now, first);
            let second_then = self.level_of(then, second);
            let second_now = self.level_of(now, second);
            let centre = self.centres[index];
            let middle_then = row_then.dot(centre) + rise_then;
            let middle_now = row_now.dot(centre) + rise_now;
            let lowest = middle_then.min(middle_now) - self.reaches[index];
            let highest = middle_then.max(middle_now) + self.reaches[index];
            let pours = first_then.max(second_then).max(first_now.max(second_now)) > lowest + SHOWS
                && (first_then - second_then)
                    .abs()
                    .max((first_now - second_now).abs())
                    >= POURS
                && first_then.min(second_then).min(first_now.min(second_now)) < highest - POURS;
            let crosses = (first != SEA
                && first_then.max(first_now) >= lowest
                && first_then.min(first_now) <= highest)
                || (second != SEA
                    && second_then.max(second_now) >= lowest
                    && second_then.min(second_now) <= highest);
            if pours || crosses {
                self.wet.push(index);
                continue;
            }

            let head_first = head(levels, first);
            let head_second = head(levels, second);
            let last_first = self.last_heads[index * 2];
            let last_second = self.last_heads[index * 2 + 1];
            if last_first != f64::NEG_INFINITY
                && ((first != SEA && last_first < highest && head_first >= lowest)
                    || (second != SEA && last_second < highest && head_second >= lowest))
            {
                let top = self.reach(self.spans[index]).y;
                self.blow(index, head_first, head_second, top, bursts);
            } else {
                self.last_heads[index * 2] = head_first;
                self.last_heads[index * 2 + 1] = head_second;
            }
        }
    }

    /// `levels` are the cells' world heights; the sea stands at 0.
    pub fn plan(
        &mut self,
        index: usize,
        levels: &[f64],
        pose: &ShipPose,
        up: Vec3,
        rise: f64,
        bursts: &mut Vec<Burst>,
    ) -> Option<Sheet> {
        self.up = up;
        self.rise = rise;
        let opening = self.openings[index].clone();
        let first = self.sides[index * 2];
        let second = self.sides[index * 2 + 1];
        let head_first = head(levels, first);
        let head_second = head(levels, second);
        let span = self.reach(self.spans[index]);
        let bottom = span.x;
        let top = span.y;
        if self.drawn[index] {
            self.blow(index, head_first, head_second, top, bursts);
        }

        if !self.drawn[index]
            || !self.opened[index]
            || head_first.max(head_second) <= bottom + SHOWS
        {
            return None;
        }

        let axis = opening.facing();
        let (open, seeping) = self.how_open(index, &opening, pose);

        let high = if head_first >= head_second { 0 } else { 1 };
        let low = 1 - high;
        let (head_high, head_low) = if high == 0 {
            (head_first, head_second)
        } else {
            (head_second, head_first)
        };
        let (side_high, side_low) = if high == 0 {
            (first, second)
        } else {
            (second, first)
        };

        let under = Vec3::new(
            opening.centre.x,
            self.floors[index * 2 + low],
            opening.centre.z,
        );
        let floor_under = if side_low == SEA {
            f64::NEG_INFINITY
        } else {
            self.height(under)
        };
        if open <= 0.0 || head_high <= bottom + SHOWS || head_high - head_low < POURS {
            return None;
        }

        let mut from = head_high.min(top);
        let to = head_low.max(floor_under);
        let flow = self.flow_of(index, pose);
        let strength = strength(head_high - to, flow, width_of(&opening));
        let mut centre = opening.centre;
        let width;
        let mut across;
        let mut normal;
        if axis == 1 {
            // A hole in a deck pours only if the higher side is over it.
            if !self.over(side_high, opening.centre.y) {
                return None;
            }

            from = self.height(centre);
            let along = if opening.size.x >= opening.size.z {
                0
            } else {
                2
            };
            width = opening.size[along];
            across = unit(along);
            normal = unit(2 - along);
        } else if axis == 0 || axis == 2 {
            let along = if axis == 0 { 2 } else { 0 };
            width = opening.size[along] * open;
            across = unit(along);
            let way =
                SimMath::sign(self.middle_of(side_low, axis as usize) - centre[axis as usize]);
            normal = unit(axis as usize) * way;
            centre = centre
                + normal
                    * if side_high == SEA || stove_in(&opening) {
                        self.off_shell[index]
                    } else {
                        OFF_WALL
                    };

            if seeping {
                // Shut, no gap is drawn: it is forced through the seam at its foot, under its middle.
                from = from.min(bottom + SEAM);
            } else {
                // A sliding door's opening is what its leaf has not covered.
                centre = centre + across * (opening.size[along] * (1.0 - open) * 0.5);
            }
        } else {
            return None;
        }

        if from - to < POURS || width <= 0.0 || normal == Vec3::ZERO {
            return None;
        }

        let tall = from - to;

        // Torricelli's jet through a wall lands 2 √(head × fall) out.
        let stove = stove_in(&opening);
        let mut thrown = 0.0;
        if axis != 1 {
            let head = (head_high - (from + bottom.max(head_low)) * 0.5).max(0.0);
            let most = if stove { BURST_THROW } else { MOST_THROW };
            thrown = (2.0 * (head * tall).sqrt()).min(most);
        }

        let short_side = opening.size[most_along(normal)];
        across = self.flat(across);
        normal = self.flat(normal);

        normal = (normal - across * normal.dot(across)).normalized();
        let mut sheet = Sheet {
            middle: self.at_height(centre, (from + to) * 0.5),
            across,
            up: self.up,
            normal,
            width,
            tall,
            thrown,
            deep: if stove {
                (from - bottom.max(head_low)).max(0.0)
            } else {
                0.0
            },
            strength,
            outdoor: axis == 1 && side_high == SEA,
            crossing: Crossing::None,
            cross_width: 0.0,
            lands: self.at_height(centre + normal * thrown, to + FROTH_LIFT),
            landing_across: width + LANDING_WIDER,
            landing_along: LANDING_LEAST + (LANDING_MOST - LANDING_LEAST) * strength,
            room: self.rooms[index * 2 + if head_first >= head_second { 1 } else { 0 }],
            flow: if flow < 0.0 { -1.0 } else { flow.abs() },
            lands_in: side_low,
        };
        if axis == 1 {
            sheet.crossing = Crossing::Deck;
            sheet.cross_width = short_side;
            sheet.landing_along = short_side + LANDING_WIDER;
        } else if opening.kind == OpeningKind::Porthole {
            sheet.crossing = Crossing::Round;
            sheet.cross_width = width;
        }

        Some(sheet)
    }

    /// Its share open, and whether it only leaks.
    fn how_open(&self, index: usize, opening: &ShipOpening, pose: &ShipPose) -> (f64, bool) {
        let mut open = 1.0 - pose.doors_shut.get(&opening.name).copied().unwrap_or(0.0);
        let failed = pose.opened.get(&opening.name).copied().unwrap_or(0);
        let mut seeping = false;
        if failed == 2 {
            open = 1.0;
        } else if failed == 1 {
            let leaf = if self.shut[index] { 0.0 } else { open };
            seeping = leaf < TRICKLE;
            open = leaf.max(TRICKLE);
        } else if self.shut[index] {
            open = 0.0;
        }
        (open, seeping)
    }

    pub fn height(&self, point: Vec3) -> f64 {
        self.up.dot(point) + self.rise
    }

    pub(crate) fn at_height(&self, point: Vec3, height: f64) -> Vec3 {
        point + self.up * (height - self.height(point))
    }

    pub fn reach(&self, aabb: Aabb) -> Vec2 {
        reach(aabb, self.up, self.rise)
    }

    /// A burst on each side whose water has reached the opening's top since last told.
    fn blow(
        &mut self,
        index: usize,
        head_first: f64,
        head_second: f64,
        top: f64,
        bursts: &mut Vec<Burst>,
    ) {
        for side in 0..2 {
            let last = self.last_heads[index * 2 + side];
            let head = if side == 0 { head_first } else { head_second };
            self.last_heads[index * 2 + side] = head;
            let cell = self.sides[index * 2 + side];
            if cell == SEA || last == f64::NEG_INFINITY || !(last < top && head >= top) {
                continue;
            }

            let opening = &self.openings[index];
            let mut at = opening.centre;
            let axis = opening.facing() as usize;
            if axis == 0 || axis == 2 {
                let way = SimMath::sign(self.middle_of(cell, axis) - at[axis]);
                at = at + unit(axis) * (way * BURST_IN);
            }

            bursts.push(Burst::new(cell, at, head, BURST_WIDTH));
        }
    }

    /// m³ a second, or -1 where the pose has none.
    fn flow_of(&mut self, index: usize, pose: &ShipPose) -> f64 {
        if pose.flows.is_empty() {
            return -1.0;
        }

        let names = (pose.passages.as_ptr() as usize, pose.passages.len());
        if self.flow_names != Some(names) {
            self.flow_names = Some(names);
            self.flow_at = self
                .openings
                .iter()
                .map(|opening| {
                    pose.passages
                        .iter()
                        .position(|name| *name == opening.name)
                        .map_or(-1, |at| at as i32)
                })
                .collect();
        }

        let found = self.flow_at[index];
        if found != -1 && (found as usize) < pose.flows.len() {
            pose.flows[found as usize]
        } else {
            -1.0
        }
    }

    /// A pose that keeps no cells has them dry, at their floors.
    fn level_of(&self, pose: &ShipPose, cell: i32) -> f64 {
        if cell == SEA {
            return 0.0;
        }

        match pose.levels.get(cell as usize) {
            Some(level) => *level,
            None => pose.world_height(self.structure.cells[cell as usize].low),
        }
    }

    fn over(&self, side: i32, at: f64) -> bool {
        side == SEA || self.structure.cells[side as usize].low.y >= at - 0.01
    }

    fn middle_of(&self, side: i32, axis: usize) -> f64 {
        if side == SEA {
            return 1e3;
        }

        let cell = &self.structure.cells[side as usize];
        (cell.low[axis] + cell.high[axis]) * 0.5
    }

    fn flat(&self, direction: Vec3) -> Vec3 {
        (direction - self.up * direction.dot(self.up)).normalized()
    }
}

pub fn drawn(opening: &ShipOpening) -> bool {
    let kind = opening.kind;
    kind != OpeningKind::Gash
        && kind != OpeningKind::FloorGaps
        && kind != OpeningKind::Leak
        && !open_top(opening)
}

pub fn stove_in(opening: &ShipOpening) -> bool {
    opening.kind == OpeningKind::Burst && opening.facing() != 1
}

/// A well open to the sky: the sea comes aboard over its edges, never down through its sky.
pub fn open_top(opening: &ShipOpening) -> bool {
    opening.kind == OpeningKind::Open && opening.joins.iter().any(|j| j == ShipOpening::SKY)
}

/// The cell's box grown to the opening's span; everywhere for the sea.
pub fn room_of(structure: &ShipStructure, cell: i32, span: Aabb) -> Aabb {
    if cell == SEA {
        return ANYWHERE;
    }

    let flood = &structure.cells[cell as usize];
    // A span's size is as its opening was written: a screen's runs down from its top.
    let low = span.position.min(span.end());
    let high = span.position.max(span.end());
    let from = flood.low.min(low);
    let to = flood.high.max(high);
    Aabb::new(from, to - from)
}

/// `THINNEST`…1, from the flow per width; from the fall where the pose has no flow (below 0).
pub fn strength(drop: f64, flow: f64, width: f64) -> f64 {
    if flow < 0.0 {
        return SimMath::clamp(drop / FLOOD, THINNEST, 1.0);
    }

    SimMath::clamp(flow / (width.max(0.1) * FLOW_FULL), THINNEST, 1.0)
}

pub fn width_of(opening: &ShipOpening) -> f64 {
    let axis = opening.facing();
    if axis == 1 {
        return opening.size.x.max(opening.size.z);
    }

    opening.size[if axis == 0 { 2 } else { 0 }]
}

/// A box's lowest and highest world heights, from the world's up in her axes (CellSurface.reach).
pub fn reach(aabb: Aabb, up: Vec3, rise: f64) -> Vec2 {
    let (mut low, mut high) = (rise, rise);
    let end = aabb.end();
    for axis in 0..3 {
        let a = up[axis] * aabb.position[axis];
        let b = up[axis] * end[axis];
        low += a.min(b);
        high += a.max(b);
    }

    Vec2::new(low, high)
}

fn head(levels: &[f64], cell: i32) -> f64 {
    if cell == SEA {
        0.0
    } else {
        levels
            .get(cell as usize)
            .copied()
            .unwrap_or(f64::NEG_INFINITY)
    }
}

fn most_along(direction: Vec3) -> usize {
    let (x, y, z) = (direction.x.abs(), direction.y.abs(), direction.z.abs());
    if x >= y && x >= z {
        0
    } else if y >= z {
        1
    } else {
        2
    }
}

fn unit(axis: usize) -> Vec3 {
    match axis {
        0 => Vec3::new(1.0, 0.0, 0.0),
        1 => Vec3::UP,
        _ => Vec3::new(0.0, 0.0, 1.0),
    }
}
