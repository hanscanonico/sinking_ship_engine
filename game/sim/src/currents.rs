//! Currents from the baked flows (ShipPose.Flows, m³/s), one per piece; not match state.

use crate::brawl_rules::BrawlRules;
use crate::match_config::MatchConfig;
use crate::rect2::Rect2;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::sink_schedule::SinkSchedule;
use crate::sinking::ship_opening;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_structure::ShipStructure;
use crate::spatial_index::SpatialIndex;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use indexmap::{IndexMap, IndexSet};
use std::sync::Arc;

/// Water falling through a floor's hole; `flow` in m³/s, `speed` u0, `lower` -1 for the sea.
#[derive(Clone, Debug)]
pub struct Pour {
    pub opening: ShipOpening,
    pub flow: f64,
    pub speed: f64,
    pub lower: i32,
}

/// Sides are a cell, or -1 for the sea.
#[derive(Clone, Debug)]
pub struct Joining {
    pub opening: ShipOpening,
    pub passage: i32,
    pub first: i32,
    pub second: i32,
}

impl Joining {
    pub fn new(opening: &ShipOpening, passage: i32, first: i32, second: i32) -> Self {
        Joining {
            opening: opening.clone(),
            passage,
            first,
            second,
        }
    }
}

#[derive(Clone, Copy)]
struct Nearest {
    near: Vec3,
    toward: Vec2,
    away: f64,
}

/// Through an opening the water goes at u0 = Q / A_wet, never faster than √(2 g Δh).
pub struct Currents {
    rules: Option<Arc<BrawlRules>>,
    gravity: f64,
    openings: Vec<ShipOpening>,
    /// Two per opening: a cell, or -1 for the sea.
    sides: Vec<i32>,
    /// From the first side to the second along the opening's axis, +1 or -1.
    onward: Vec<f64>,
    /// Where a floor hole's pour may land (the cell under it); empty for any other opening.
    landing: Vec<Rect2>,
    drop: Vec<f64>,
    names: Vec<String>,
    used: Vec<i32>,
    passage: Vec<i32>,
    index: Option<SpatialIndex>,
    reaches: Vec<Rect2>,
    pose: Option<Arc<ShipPose>>,
    /// u0 per used opening: NaN until first asked, 0 for none.
    speed: Vec<f64>,
    upstream: Vec<u8>,
    holes: Vec<i32>,
    /// Used openings that are sides stove in.
    stove_in: Vec<i32>,
    pours: Vec<Pour>,
    poured: Option<Arc<ShipPose>>,
}

impl Currents {
    /// Feet on a floor's top belong to the space over it already: the cell is looked for this high.
    pub const LIFT: f64 = 0.05;

    /// Metres: a film over a floor would draw at any speed.
    pub const SHALLOWEST: f64 = 0.05;

    /// Metres.
    pub const AT_IT: f64 = 0.01;

    /// In current_reach.
    pub const GRID_SHARE: f64 = 0.5;

    /// Metres a jet slackens over, half in and half out at its sides, and at the end of its reach.
    pub const SLACKENS: f64 = 0.8;
    pub const SPENT: f64 = 3.0;

    /// They move no water a body feels.
    pub const SEEPS: &'static [ship_opening::OpeningKind] = &[
        ship_opening::OpeningKind::Leak,
        ship_opening::OpeningKind::FloorGaps,
        ship_opening::OpeningKind::Vent,
    ];

    pub const FALLS_THROUGH: &'static [ship_opening::OpeningKind] = &[
        ship_opening::OpeningKind::Stairwell,
        ship_opening::OpeningKind::Hatch,
    ];

    /// `more`: a hit's openings, its walls' panels.
    pub fn new(
        rules: Option<Arc<BrawlRules>>,
        structure: Arc<ShipStructure>,
        more: Option<Vec<ShipOpening>>,
        gravity: f64,
    ) -> Self {
        let mut currents = Currents {
            rules,
            gravity,
            openings: Vec::new(),
            sides: Vec::new(),
            onward: Vec::new(),
            landing: Vec::new(),
            drop: Vec::new(),
            names: Vec::new(),
            used: Vec::new(),
            passage: Vec::new(),
            index: None,
            reaches: Vec::new(),
            pose: None,
            speed: Vec::new(),
            upstream: Vec::new(),
            holes: Vec::new(),
            stove_in: Vec::new(),
            pours: Vec::new(),
            poured: None,
        };
        let mut named: IndexSet<String> = IndexSet::new();
        let mut all = structure.openings.clone();
        if let Some(more) = more {
            all.extend(more);
        }

        for opening in all {
            if named.contains(&opening.name)
                || Self::SEEPS.contains(&opening.kind)
                || opening.joins.len() != 2
            {
                continue;
            }

            if opening.facing() == -1 {
                continue;
            }

            let first = side_of(&structure, &opening.joins[0]);
            let second = side_of(&structure, &opening.joins[1]);
            if first == -2 || second == -2 || first == second {
                continue;
            }

            named.insert(opening.name.clone());
            currents.sides.push(first);
            currents.sides.push(second);
            let axis = opening.facing() as usize;
            let onward = if second != -1 {
                SimMath::sign(middle(&structure, second, axis) - opening.centre[axis])
            } else {
                -SimMath::sign(middle(&structure, first, axis) - opening.centre[axis])
            };
            currents
                .onward
                .push(if onward != 0.0 { onward } else { 1.0 });
            let lower = if onward < 0.0 { second } else { first };
            if axis == 1 && Self::FALLS_THROUGH.contains(&opening.kind) && lower != -1 {
                let box_ = &structure.cells[lower as usize];
                currents.landing.push(Rect2::from_xywh(
                    box_.low.x,
                    box_.low.z,
                    box_.high.x - box_.low.x,
                    box_.high.z - box_.low.z,
                ));
                currents.drop.push((box_.high - box_.low).length());
            } else {
                currents.landing.push(Rect2::from_xywh(0.0, 0.0, 0.0, 0.0));
                currents.drop.push(0.0);
            }

            currents.openings.push(opening);
        }

        currents
    }

    pub fn of_piece(
        config: &Arc<MatchConfig>,
        schedule: &Arc<SinkSchedule>,
        piece: i32,
    ) -> Option<Currents> {
        let structure = if piece == 0 {
            config.ship.structure.clone()?
        } else {
            schedule.structure_of(piece)
        };
        let mut more = Vec::new();
        if let Some(damage) = schedule.damage() {
            more.extend(damage.openings.iter().cloned());
        }

        more.extend(schedule.failing().iter().cloned());
        Some(Currents::new(
            Some(Arc::clone(&config.rules)),
            structure,
            Some(more),
            config.sea().gravity,
        ))
    }

    /// In passage order, matched as the currents match them (WaterFronts).
    pub fn joined(&self, passages: &[String]) -> Vec<Joining> {
        let mut at: IndexMap<&str, usize> = IndexMap::new();
        for (index, opening) in self.openings.iter().enumerate() {
            at.insert(&opening.name, index);
        }

        let mut found = Vec::new();
        for (passage, name) in passages.iter().enumerate() {
            if let Some(&index) = at.get(name.as_str()) {
                found.push(Joining::new(
                    &self.openings[index],
                    passage as i32,
                    self.sides[index * 2],
                    self.sides[(index * 2) + 1],
                ));
            }
        }

        found
    }

    /// x/z in ship space, at a body's feet or a crate's underside.
    pub fn at(&mut self, pose: &Arc<ShipPose>, point: Vec3) -> Vec2 {
        if pose.flows.is_empty() || self.openings.is_empty() || pose.levels.is_empty() {
            return Vec2::ZERO;
        }

        self.ready_for(pose);
        if self.used.is_empty() {
            return Vec2::ZERO;
        }

        let found = self.index.as_ref().expect("an index of the passages").near(
            Rect2::new(Vec2::new(point.x, point.z), Vec2::ZERO),
            f64::NEG_INFINITY,
            f64::INFINITY,
        );
        if found.is_empty() {
            return Vec2::ZERO;
        }

        let rules = Arc::clone(self.rules.as_ref().expect("the rules a current is felt by"));
        let cell = pose.cell_at(point + (Vec3::UP * Self::LIFT));
        let mut depth = -1.0;
        let mut sum = Vec2::ZERO;
        let mut fastest: f64 = 0.0;
        for used in found {
            let index = self.used[used as usize] as usize;

            // Asked first: only an opening beside the point's cell moves it.
            if cell != self.sides[index * 2] && cell != self.sides[(index * 2) + 1] {
                continue;
            }

            let through = self.through(pose, used);
            if through <= 0.0 {
                continue;
            }

            let opening = &self.openings[index];
            let half = opening.size * 0.5;
            let near = opening.centre + (point - opening.centre).clamp(-half, half);
            let toward = Vec2::new(near.x - point.x, near.z - point.z);
            let away = toward.length();
            if away > rules.current_reach {
                continue;
            }

            let up = self.upstream[used as usize] as usize;
            let axis = opening.facing() as usize;

            let onward = self.onward_from(index, up);
            let past = (point[axis] - opening.centre[axis]) * onward;
            let mut moved = Vec2::ZERO;
            if cell == self.sides[(index * 2) + up] && (axis == 1 || past < 0.0) {
                if depth < 0.0 && cell != -1 {
                    let floor = pose.cells.as_ref().expect("her cells").floor_of(cell);
                    depth = SimMath::max(pose.water_height(point) - floor, Self::SHALLOWEST);
                }

                let nearest = Nearest { near, toward, away };
                moved = self.drawn(pose, used, cell, point, nearest, depth);
            } else if cell == self.sides[(index * 2) + 1 - up] && axis != 1 && past > 0.0 {
                moved = jet(opening, axis, onward, through, past, point, &rules);
            }

            if moved != Vec2::ZERO {
                sum = sum + moved;
                fastest = SimMath::max(fastest, through);
            }
        }

        sum = sum.limit_length(fastest);
        if sum.length() >= rules.current_least {
            sum
        } else {
            Vec2::ZERO
        }
    }

    /// Not for the sim: x the fastest current u0 into the area, y the fastest pour landing in it.
    pub fn fastest_in(&mut self, pose: &Arc<ShipPose>, area: Rect2) -> Vec2 {
        if pose.flows.is_empty() || self.openings.is_empty() || pose.levels.is_empty() {
            return Vec2::ZERO;
        }

        self.ready_for(pose);
        let mut most_x: f64 = 0.0;
        let mut most_y: f64 = 0.0;
        if self.used.is_empty() {
            return Vec2::ZERO;
        }

        let near = self.index.as_ref().expect("an index of the passages").near(
            area,
            f64::NEG_INFINITY,
            f64::INFINITY,
        );
        for used in near {
            if !self.reaches[used as usize].intersects(area, true) {
                continue;
            }

            let through = self.through(pose, used);
            if through <= 0.0 {
                continue;
            }

            most_x = SimMath::max(most_x, through);
            let drop = self.drop[self.used[used as usize] as usize];
            if drop > 0.0 {
                most_y = SimMath::max(
                    most_y,
                    SimMath::sqrt((through * through) + (2.0 * self.gravity * drop)),
                );
            }
        }

        Vec2::new(most_x, most_y)
    }

    /// Which way along its axis water goes through it from its side `up`.
    fn onward_from(&self, index: usize, up: usize) -> f64 {
        if up == 0 {
            self.onward[index]
        } else {
            -self.onward[index]
        }
    }

    /// m/s of the water thrown out of a side stove in, on a body `height` tall in its way, wet or dry.
    pub fn jet_on(&mut self, pose: &Arc<ShipPose>, feet: Vec3, height: f64) -> Vec2 {
        if pose.flows.is_empty() || self.openings.is_empty() || pose.levels.is_empty() {
            return Vec2::ZERO;
        }

        self.ready_for(pose);
        if self.stove_in.is_empty() {
            return Vec2::ZERO;
        }

        let rules = Arc::clone(self.rules.as_ref().expect("the rules a current is felt by"));
        let cell = pose.cell_at(feet + (Vec3::UP * Self::LIFT));
        let mut hardest = Vec2::ZERO;
        for at in 0..self.stove_in.len() {
            let used = self.stove_in[at];
            let index = self.used[used as usize] as usize;
            let through = self.through(pose, used);
            let up = self.upstream[used as usize] as usize;
            if through <= 0.0 || cell != self.sides[(index * 2) + 1 - up] {
                continue;
            }

            let opening = &self.openings[index];
            let axis = opening.facing() as usize;
            let onward = self.onward_from(index, up);
            let out = (feet[axis] - opening.centre[axis]) * onward;
            if out <= 0.0 {
                continue;
            }

            // Its water falls as it flies: over a head by the wall, about the shins farther out.
            let flies = out / through;
            let middle = opening.centre.y - (0.5 * self.gravity * flies * flies);
            let half = opening.size.y * 0.5;
            let low = SimMath::max(middle - half, feet.y);
            let struck = SimMath::min(middle + half, feet.y + height) - low;
            let share = SimMath::clamp(struck / SimMath::min(opening.size.y, height), 0.0, 1.0);
            let sent = jet(opening, axis, onward, through, out, feet, &rules) * share;
            if sent.length() > hardest.length() {
                hardest = sent;
            }
        }

        hardest
    }

    pub fn pours(&mut self, pose: &Arc<ShipPose>) -> Vec<Pour> {
        if let Some(poured) = &self.poured {
            if Arc::ptr_eq(poured, pose) {
                return self.pours.clone();
            }
        }

        self.poured = Some(Arc::clone(pose));
        self.pours = Vec::new();
        if pose.flows.is_empty() || self.openings.is_empty() || pose.levels.is_empty() {
            return Vec::new();
        }

        self.ready_for(pose);
        for hole in self.holes.clone() {
            let through = self.through(pose, hole);
            let index = self.used[hole as usize] as usize;
            let upper = if self.onward[index] > 0.0 { 1 } else { 0 };
            if through <= 0.0 || self.upstream[hole as usize] != upper {
                continue;
            }

            self.pours.push(Pour {
                opening: self.openings[index].clone(),
                flow: pose.flows[self.passage[hole as usize] as usize],
                speed: through,
                lower: self.sides[(index * 2) + 1 - upper as usize],
            });
        }

        self.pours.clone()
    }

    /// From the sea a hemisphere's sink, else one spread over the depth; never faster than u0.
    fn drawn(
        &self,
        pose: &ShipPose,
        used: i32,
        side: i32,
        point: Vec3,
        nearest: Nearest,
        depth: f64,
    ) -> Vec2 {
        let Nearest { near, toward, away } = nearest;
        if away <= Self::AT_IT {
            return Vec2::ZERO;
        }

        let through = self.speed[used as usize];
        let flow = pose.flows[self.passage[used as usize] as usize];
        let speed = if side == -1 {
            let r = point.distance_to(near);
            flow / (SimMath::TAU * r * r)
        } else {
            let opening = &self.openings[self.used[used as usize] as usize];
            let size = opening.size;
            let ours = self.rules.as_ref().is_some_and(|r| r.foot_round > 0.0);
            // Ours: into a floor's hole it comes over the whole rim, not to a point at its edge.
            let across = match (opening.facing() == 1, ours) {
                (true, true) => (SimMath::TAU * away) + (2.0 * (size.x + size.z)),
                (true, false) => SimMath::TAU * away,
                _ => SimMath::PI * away,
            };
            flow / (across * depth)
        };
        toward / away * SimMath::min(speed, through)
    }

    /// Found the first time a point near it asks; 0 for one passing too little.
    fn through(&mut self, pose: &ShipPose, used: i32) -> f64 {
        let at = used as usize;
        if !self.speed[at].is_nan() {
            return self.speed[at];
        }

        self.speed[at] = 0.0;
        let flow = pose.flows[self.passage[at] as usize];
        let rules = self.rules.as_ref().expect("the rules a current is felt by");
        if flow < rules.current_least_flow {
            return 0.0;
        }

        let index = self.used[at] as usize;
        let opening = &self.openings[index];
        let first = level(pose, self.sides[index * 2]);
        let second = level(pose, self.sides[(index * 2) + 1]);
        self.upstream[at] = if first >= second { 0 } else { 1 };
        let high = SimMath::max(first, second);
        let bottom = opening.centre - (Vec3::UP * opening.size.y * 0.5);
        let mut share = 1.0;
        if opening.facing() != 1 {
            let top = pose.height_of(high, opening.centre);
            share = SimMath::clamp((top - bottom.y) / opening.size.y, 0.0, 1.0);
        }

        let mut open = 1.0 - pose.doors_shut.get(&opening.name).copied().unwrap_or(0.0);
        let mut area = opening.flow_area();
        let failed = pose.opened.get(&opening.name).copied().unwrap_or(0);
        if failed == 2 {
            open = 1.0;
        } else if failed == 1 && opening.leak_area > 0.0 {
            area = opening.leak_area;
            open = 1.0;
        }

        let wet = area * share * open;
        let head = high - SimMath::max(SimMath::min(first, second), pose.world_height(bottom));
        if wet <= 0.0 || head <= 0.0 {
            return 0.0;
        }

        self.speed[at] = SimMath::min(flow / wet, SimMath::sqrt(2.0 * self.gravity * head));
        self.speed[at]
    }

    fn ready_for(&mut self, pose: &Arc<ShipPose>) {
        // A pose never changes: the same one skips comparing every name (ADR 0055).
        if let Some(kept) = &self.pose {
            if Arc::ptr_eq(kept, pose) {
                return;
            }
        }

        // C#'s ReferenceEquals on the list; equal names match the same openings.
        if pose.passages != self.names {
            self.match_passages(pose.passages.clone());
            self.pose = None;
        }

        if let Some(kept) = &self.pose {
            if Arc::ptr_eq(kept, pose) {
                return;
            }
        }

        self.pose = Some(Arc::clone(pose));
        self.speed.fill(f64::NAN);
    }

    fn match_passages(&mut self, passages: Vec<String>) {
        self.used.clear();
        self.passage.clear();
        self.holes.clear();
        self.stove_in.clear();
        let mut at: IndexMap<&str, usize> = IndexMap::new();
        for (index, opening) in self.openings.iter().enumerate() {
            at.insert(&opening.name, index);
        }

        for (passage, name) in passages.iter().enumerate() {
            if let Some(&index) = at.get(name.as_str()) {
                if self.openings[index].facing() == 1
                    && Self::FALLS_THROUGH.contains(&self.openings[index].kind)
                {
                    self.holes.push(self.used.len() as i32);
                }

                let burst = self.openings[index].kind == ship_opening::OpeningKind::Burst;
                if burst && self.openings[index].facing() != 1 {
                    self.stove_in.push(self.used.len() as i32);
                }

                self.used.push(index as i32);
                self.passage.push(passage as i32);
            }
        }

        self.names = passages;
        self.speed.resize(self.used.len(), 0.0);
        self.upstream.resize(self.used.len(), 0);
        let reach = self
            .rules
            .as_ref()
            .expect("the rules a current is felt by")
            .current_reach;
        let mut areas = Vec::new();
        let mut bounds = Rect2::from_xywh(0.0, 0.0, 0.0, 0.0);
        for used in 0..self.used.len() {
            let index = self.used[used] as usize;
            let opening = &self.openings[index];
            let low = opening.centre - (opening.size * 0.5);
            let mut area =
                Rect2::from_xywh(low.x, low.z, opening.size.x, opening.size.z).grow(reach);
            if self.drop[index] > 0.0 {
                area = area.merge(self.landing[index]);
            }

            areas.push(area);
            bounds = if used == 0 { area } else { bounds.merge(area) };
        }

        let mut index = SpatialIndex::new(
            bounds,
            reach * Self::GRID_SHARE,
            Vec2::ZERO,
            f64::INFINITY,
            f64::INFINITY,
        );
        for (used, area) in areas.iter().enumerate() {
            index.insert(used as i32, *area, f64::NEG_INFINITY, f64::INFINITY);
        }

        self.index = Some(index);
        self.reaches = areas;
    }
}

/// -1 for the sea or the sky, -2 for none of hers.
fn side_of(structure: &ShipStructure, place: &str) -> i32 {
    if place == ShipOpening::SEA || place == ShipOpening::SKY {
        return -1;
    }

    let cell = structure.cell_named(place);
    if cell != -1 {
        cell
    } else {
        -2
    }
}

fn middle(structure: &ShipStructure, cell: i32, axis: usize) -> f64 {
    let box_ = &structure.cells[cell as usize];
    (box_.low[axis] + box_.high[axis]) * 0.5
}

/// Along the wall opening's normal, downstream; none beyond the reach or outside its spread.
fn jet(
    opening: &ShipOpening,
    axis: usize,
    onward: f64,
    through: f64,
    out: f64,
    point: Vec3,
    rules: &BrawlRules,
) -> Vec2 {
    if out > rules.current_reach {
        return Vec2::ZERO;
    }

    let along = if axis == 0 { 2 } else { 0 };
    let wide = opening.size[along];
    let beside = SimMath::abs(point[along] - opening.centre[along]) - ((wide * 0.5) + (0.1 * out));
    // Ours: it slackens over its sides and its end, where the reference's stops at once.
    let share = if rules.foot_round > 0.0 {
        let side = SimMath::clamp(0.5 - (beside / Currents::SLACKENS), 0.0, 1.0);
        let end = (rules.current_reach - out) / Currents::SPENT;
        side * SimMath::min(end, 1.0)
    } else if beside > 0.0 {
        0.0
    } else {
        1.0
    };
    if share <= 0.0 {
        return Vec2::ZERO;
    }

    let speed = share * through * SimMath::min(1.0, SimMath::sqrt(5.0 * wide / out));
    let normal = if axis == 0 {
        Vec2::new(onward, 0.0)
    } else {
        Vec2::new(0.0, onward)
    };
    normal * speed
}

fn level(pose: &ShipPose, side: i32) -> f64 {
    if side == -1 {
        0.0
    } else {
        pose.levels[side as usize]
    }
}
