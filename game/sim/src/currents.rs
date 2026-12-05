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
//! Ported from the C# `Currents.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::brawl_rules::BrawlRules;
use crate::match_config::MatchConfig;
use crate::rect2::Rect2;
use crate::ship_pose::ShipPose;
use crate::sink_schedule::SinkSchedule;
use crate::sinking::ship_opening;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_structure::ShipStructure;
use crate::spatial_index::SpatialIndex;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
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
        todo!()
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
        todo!()
    }

    /// The currents of a piece of a config's match, under a schedule: null without a structure — no cells, no openings, nothing moves.
    pub fn of_piece(
        config: &Arc<MatchConfig>,
        schedule: &Arc<SinkSchedule>,
        piece: i32,
    ) -> Option<Currents> {
        todo!()
    }

    /// Its openings among a pose's passages (ShipPose.Passages), in passage order: per one, the opening, its passage's place among them, its first side, its second — a cell, or -1 for the sea — as the currents match them (WaterFronts).
    pub fn joined(&self, passages: &[String]) -> Vec<Joining> {
        todo!()
    }

    /// The current, x/z in ship space, at a point — a body's feet or a crate's underside, in the water — under a pose, this piece's.
    pub fn at(&mut self, pose: &Arc<ShipPose>, point: Vec3) -> Vec2 {
        todo!()
    }

    /// The fastest the water anywhere in an area — across her plane, this piece's ship space — can carry a body under a pose, this piece's (ContactWatch): x the fastest u0 of an opening whose current reaches into it, the most any sum of currents there goes (At); y the fastest a hole's pour landing in it can hit the deck — u0 and a fall of its lower cell's diagonal — which throws a body under it at current_wade_share of that (Falls, Movement). Bounds, not answers: the sim never asks it.
    pub fn fastest_in(&mut self, pose: &Arc<ShipPose>, area: Rect2) -> Vec2 {
        todo!()
    }

    /// The holes in a floor water falls through under a pose, this piece's: each of FallsThrough passing at least current_least_flow, the water over it standing higher than under it.
    pub fn pours(&mut self, pose: &Arc<ShipPose>) -> Vec<Pour> {
        todo!()
    }
}
