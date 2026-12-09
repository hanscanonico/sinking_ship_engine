//! The water moving round her openings (#616, D12): the flow the bake found through each
//! (ShipPose.Flows, m³ a second, either way) drives a current about it — drawn in on the side
//! whose water stands higher and thrown out as a jet on the other — that carries a swimmer,
//! pushes a wader and drifts a prop afloat (Movement, Hazards). One per piece of her, of that
//! piece's structure, read under that piece's pose (ShipPose.OfPiece); its points that piece's
//! ship space. Nothing here is match state: every answer is the pose's and the point's, so a
//! snapshot and the digest hold none of it (D5). Through an opening passing Q the water goes at
//! u0 = Q / A_wet, A_wet its flow area — as far as it is open — times the share of it under the
//! water upstream (the whole of a hole in a floor), never faster than √(2 g Δh) across it.
//! Upstream, at a body r from its nearest point with the water h deep there, it is drawn in:
//! through a wall at Q / (π r h), a half-plane's sink spread over the depth; into a hole in a
//! floor at Q / (2 π r h), from every side; from the open sea into her at Q / (2 π r²), a
//! hemisphere's sink — each at most u0. Downstream a wall opening b wide throws a jet along its
//! normal: u0 · min(1, √(5 b / d)) at d out on its axis, nothing outside a half-width of b / 2 + 0.1 d; a hole in a floor throws none sideways. The sky over her decks is her outside as
//! the sea is (SinkOpenings): a deckhouse's door or window under the sea in the plunge draws
//! the sea in as a gash does. An opening that seeps rather than pours (Leak, FloorGaps, Vent)
//! and one passing less than current_least_flow move nothing. Every opening within
//! current_reach adds in passage order (D4), the sum at most the fastest u0 among them; under
//! current_least it is none. Her openings are kept on a grid (SpatialIndex) by how far their
//! currents reach, built once: a point asks only those whose reach it is in, and an opening's
//! u0 is found once a pose, the first time a point near it asks. Water falling through a hole
//! in a floor — a stairwell's, a hatch's — from the side over it lands on the deck below:
//! Pours() names each one pouring so (Falls, #631).
//!
//! Ported from the C# `Currents.cs`.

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
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Water falling through a hole in a floor onto the deck below (Pours): the hole, the m³ a second through it, how fast it goes through — u0 — and the side under it, a cell or -1 for the sea.
#[derive(Clone, Debug)]
pub struct Pour {
    pub opening: ShipOpening,
    pub flow: f64,
    pub speed: f64,
    pub lower: i32,
}

/// One of its openings among a pose's passages (Joined): the opening, its passage's place among them, its first side and its second — a cell, or -1 for the sea.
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

/// The water moving round her openings (#616, D12): the flow the bake found through each (ShipPose.Flows, m³ a second, either way) drives a current about it — drawn in on the side whose water stands higher and thrown out as a jet on the other — that carries a swimmer, pushes a wader and drifts a prop afloat (Movement, Hazards). One per piece of her, of that piece's structure, read under that piece's pose (ShipPose.OfPiece); its points that piece's ship space. Nothing here is match state: every answer is the pose's and the point's, so a snapshot and the digest hold none of it (D5). Through an opening passing Q the water goes at u0 = Q / A_wet, A_wet its flow area — as far as it is open — times the share of it under the water upstream (the whole of a hole in a floor), never faster than √(2 g Δh) across it. Upstream, at a body r from its nearest point with the water h deep there, it is drawn in: through a wall at Q / (π r h), a half-plane's sink spread over the depth; into a hole in a floor at Q / (2 π r h), from every side; from the open sea into her at Q / (2 π r²), a hemisphere's sink — each at most u0. Downstream a wall opening b wide throws a jet along its normal: u0 · min(1, √(5 b / d)) at d out on its axis, nothing outside a half-width of b / 2 + 0.1 d; a hole in a floor throws none sideways. The sky over her decks is her outside as the sea is (SinkOpenings): a deckhouse's door or window under the sea in the plunge draws the sea in as a gash does. An opening that seeps rather than pours (Leak, FloorGaps, Vent) and one passing less than current_least_flow move nothing. Every opening within current_reach adds in passage order (D4), the sum at most the fastest u0 among them; under current_least it is none. Her openings are kept on a grid (SpatialIndex) by how far their currents reach, built once: a point asks only those whose reach it is in, and an opening's u0 is found once a pose, the first time a point near it asks. Water falling through a hole in a floor — a stairwell's, a hatch's — from the side over it lands on the deck below: Pours() names each one pouring so (Falls, #631).
pub struct Currents {
    rules: Option<Arc<BrawlRules>>,
    gravity: f64,
    /// The openings that may pour, each once by name; per one its two sides — a cell of the structure, or -1 for the sea — and the way along its axis from its first side to its second, +1 or -1.
    openings: Vec<ShipOpening>,
    sides: Vec<i32>,
    onward: Vec<f64>,
    /// Per opening, for a hole in a floor water may fall through (FallsThrough): where across her plane its pour may land — the cell under it, x/z — and the farthest it may fall there, that cell's diagonal; an empty rectangle and 0 for any other.
    landing: Vec<Rect2>,
    drop: Vec<f64>,
    /// The passages' names the openings were last matched against (ShipPose.Passages), and, in passage order, those of the openings that are among them, by index, with their passages; and the grid of their reaches, numbered in that order, with each one's reach.
    names: Vec<String>,
    used: Vec<i32>,
    passage: Vec<i32>,
    index: Option<SpatialIndex>,
    reaches: Vec<Rect2>,
    /// Per used opening, under the pose last asked about: the speed through it — u0; NaN until first asked, 0 for none — and its upstream side, 0 or 1.
    pose: Option<Arc<ShipPose>>,
    speed: Vec<f64>,
    upstream: Vec<u8>,
    /// The used openings in a floor water may fall through (FallsThrough), and those pouring under the pose last asked about (Pours), and that pose.
    holes: Vec<i32>,
    pours: Vec<Pour>,
    poured: Option<Arc<ShipPose>>,
}

impl Currents {
    /// How far over a point its cell is looked for: a wader's feet stand on its floor's top, which belongs to the space over it already, and a crate's underside likewise.
    pub const LIFT: f64 = 0.05;

    /// The shallowest water a sink's speed is spread over, in metres: a film over a floor would draw at any speed, which u0 caps anyway.
    pub const SHALLOWEST: f64 = 0.05;

    /// A body nearer an opening than this, in metres, is at it: no way to it but through it.
    pub const AT_IT: f64 = 0.01;

    /// The side of the grid's squares, in current_reach: an opening's reach covers a few.
    pub const GRID_SHARE: f64 = 0.5;

    /// The kinds of opening that seep rather than pour: they move no water a body feels.
    pub const SEEPS: &'static [ship_opening::OpeningKind] = &[
        ship_opening::OpeningKind::Leak,
        ship_opening::OpeningKind::FloorGaps,
        ship_opening::OpeningKind::Vent,
    ];

    /// The kinds of opening in a floor whose water falls onto the deck below (Pours).
    pub const FALLS_THROUGH: &'static [ship_opening::OpeningKind] = &[
        ship_opening::OpeningKind::Stairwell,
        ship_opening::OpeningKind::Hatch,
    ];

    /// The currents of a structure's openings and more — a hit's, the panels of its walls — each of them that joins two of its cells or one and the sea, under the rules, water falling at a gravity (SeaPhysics).
    /// C# defaults: more = null, gravity = 9.81.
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
            pours: Vec::new(),
            poured: None,
        };
        let mut named: HashSet<String> = HashSet::new();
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

    /// The currents of a piece of a config's match, under a schedule: null without a structure — no cells, no openings, nothing moves.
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

    /// Its openings among a pose's passages (ShipPose.Passages), in passage order: per one, the opening, its passage's place among them, its first side, its second — a cell, or -1 for the sea — as the currents match them (WaterFronts).
    pub fn joined(&self, passages: &[String]) -> Vec<Joining> {
        let mut at: HashMap<&str, usize> = HashMap::new();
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

    /// The current, x/z in ship space, at a point — a body's feet or a crate's underside, in the water — under a pose, this piece's.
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

            // Only an opening with the point's cell on one side of it moves it (below): asked
            // first, the rest are passed over before any of their sums.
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

            // The way the water goes through it, and how far past it downstream the point is.
            let onward = if up == 0 {
                self.onward[index]
            } else {
                -self.onward[index]
            };
            let past = (point[axis] - opening.centre[axis]) * onward;
            let mut moved = Vec2::ZERO;
            if cell == self.sides[(index * 2) + up] && (axis == 1 || past < 0.0) {
                if depth < 0.0 && cell != -1 {
                    let floor = pose.cells.as_ref().expect("her cells").floor_of(cell);
                    depth = SimMath::max(pose.water_height(point) - floor, Self::SHALLOWEST);
                }

                moved = self.drawn(pose, used, cell, point, near, toward, away, depth);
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

    /// The fastest the water anywhere in an area — across her plane, this piece's ship space — can carry a body under a pose, this piece's (ContactWatch): x the fastest u0 of an opening whose current reaches into it, the most any sum of currents there goes (At); y the fastest a hole's pour landing in it can hit the deck — u0 and a fall of its lower cell's diagonal — which throws a body under it at current_wade_share of that (Falls, Movement). Bounds, not answers: the sim never asks it.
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

    /// The holes in a floor water falls through under a pose, this piece's: each of FallsThrough passing at least current_least_flow, the water over it standing higher than under it.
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

    /// How fast the water is drawn in toward an opening at a point upstream of it, on a side
    /// (-1, the sea): from the sea a hemisphere's sink, else a sink spread over the depth —
    /// round a hole in a floor, half round a wall's opening — never faster than through it.
    #[allow(clippy::too_many_arguments)]
    fn drawn(
        &self,
        pose: &ShipPose,
        used: i32,
        side: i32,
        point: Vec3,
        near: Vec3,
        toward: Vec2,
        away: f64,
        depth: f64,
    ) -> Vec2 {
        if away <= Self::AT_IT {
            return Vec2::ZERO;
        }

        let through = self.speed[used as usize];
        let flow = pose.flows[self.passage[used as usize] as usize];
        let speed = if side == -1 {
            let r = point.distance_to(near);
            flow / (SimMath::TAU * r * r)
        } else {
            let spread = if self.openings[self.used[used as usize] as usize].facing() == 1 {
                SimMath::TAU
            } else {
                SimMath::PI
            };
            flow / (spread * away * depth)
        };
        toward / away * SimMath::min(speed, through)
    }

    /// How fast the water goes through a passage under a pose, found the first time a point
    /// near it asks: its flow over its wet area, as far as it is open and under the water
    /// upstream, never faster than the head across it lets it; 0 for one passing too little.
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

    /// Readies the passages a pose has — matched afresh when they are others — and forgets
    /// every speed found under another pose.
    fn ready_for(&mut self, pose: &Arc<ShipPose>) {
        // The pose readied last, asked again: its passages are those matched for it (a pose is
        // never changed), so nothing is to be done — without comparing every name, which a
        // drawing asking at many points would pay for each time (ADR 0055).
        if let Some(kept) = &self.pose {
            if Arc::ptr_eq(kept, pose) {
                return;
            }
        }

        // C#'s ReferenceEquals on the pose's list: here its names, the same to the letter,
        // match the same openings.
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

    /// The passages' openings that currents run through, each's reach kept on a grid.
    fn match_passages(&mut self, passages: Vec<String>) {
        self.used.clear();
        self.passage.clear();
        self.holes.clear();
        let mut at: HashMap<&str, usize> = HashMap::new();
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

/// The cell a name joins, -1 for the sea or the sky, -2 for none of hers.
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

/// A cell's middle along an axis.
fn middle(structure: &ShipStructure, cell: i32, axis: usize) -> f64 {
    let box_ = &structure.cells[cell as usize];
    (box_.low[axis] + box_.high[axis]) * 0.5
}

/// The jet a wall's opening throws out along its normal, to a point so far out downstream:
/// none beyond the reach or outside its spread.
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
    if SimMath::abs(point[along] - opening.centre[along]) > (wide * 0.5) + (0.1 * out) {
        return Vec2::ZERO;
    }

    let speed = through * SimMath::min(1.0, SimMath::sqrt(5.0 * wide / out));
    let normal = if axis == 0 {
        Vec2::new(onward, 0.0)
    } else {
        Vec2::new(0.0, onward)
    };
    normal * speed
}

/// A side's water: a cell's level, the sea's 0.
fn level(pose: &ShipPose, side: i32) -> f64 {
    if side == -1 {
        0.0
    } else {
        pose.levels[side as usize]
    }
}
