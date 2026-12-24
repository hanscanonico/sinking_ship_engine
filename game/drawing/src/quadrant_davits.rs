//! Welin's quadrant davits at her boats' ends, their falls and the span between their heads.

use crate::axes;
use crate::fittings::{stand, Coats, Fittings, Kit, MadeFast};
use crate::paint::Finish;
use crate::rig_fittings::{self, Line};
use crate::ship_looks;
use glam::{Mat4, Vec3 as GVec3};
use sim::ship_layout::ShipLayout;
use sim::vec3::Vec3;

pub const DAVIT: &str = "welin_davit";
pub const BLOCK: &str = "fall_block";

/// In from a boat's end: as near as its bows leave the arm room.
pub const ENDS: f64 = 0.12;

/// tools/models/boatdeck.py's measures: across, away from its boat; in from the deck's edge; up.
pub const HEAD: [f64; 3] = [0.0, 1.8, 3.93];
pub const HEAD_BLOCK: [f64; 3] = [-0.2, 1.8, 3.36];
/// Where the fall comes onto its post's sheave.
pub const LEAD: [f64; 3] = [-0.5, 3.08, 1.125];
pub const TOE: f64 = 3.12;
/// The lower block's top over the ring it hooks.
pub const BLOCK_TALL: f64 = 0.36;

/// Across from the davit to the ring in its boat.
const RING: f64 = -0.52;
/// The ring's middle over the box of a boat stowed.
const RING_UP: f64 = 0.02;
/// Its falls' parts: so far apart across the blocks, in two rows so far from their middle.
const PARTS: [f64; 3] = [-0.049, 0.0, 0.049];
const ROWS: [f64; 2] = [-0.044, 0.044];
const FALL: f64 = 0.023;
const SPAN: f64 = 0.016;
/// Of the span's length, how far its middle hangs.
const SPAN_HANGS: f64 = 0.045;

/// A boat stowed: its middle and half its length along her, its keel in from the deck's edge.
#[derive(Clone, Copy, Debug)]
pub struct Stowed {
    pub middle: f64,
    pub half: f64,
    pub deck: f64,
    pub edge: f64,
    pub side: f64,
    pub keel_in: f64,
    pub tall: f64,
}

/// At a boat's end, the boat toward its -X; its head is over the keel, wherever that puts its foot.
#[derive(Clone, Copy, Debug)]
pub struct Davit {
    pub foot: Vec3,
    pub side: f64,
    pub end: f64,
    /// The boat's ring over the deck.
    pub ring: f64,
}

pub fn has(kit: &dyn Kit) -> bool {
    kit.has(DAVIT) && kit.has(BLOCK)
}

pub fn hers(layout: &ShipLayout) -> bool {
    ship_looks::of(&layout.resource_name).quadrant_davits
}

pub fn pair(boat: &Stowed) -> [Davit; 2] {
    [-1.0, 1.0].map(|end| Davit {
        foot: Vec3::new(
            boat.middle + end * (boat.half - ENDS),
            boat.deck,
            boat.edge + boat.side * (HEAD[1] - boat.keel_in),
        ),
        side: boat.side,
        end,
        ring: boat.tall + RING_UP,
    })
}

impl Davit {
    pub fn at(&self, [across, inboard, up]: [f64; 3]) -> Vec3 {
        self.foot + Vec3::new(self.end * across, up, -self.side * inboard)
    }

    fn axes(&self) -> [GVec3; 2] {
        [
            axes::BOW * self.end as f32,
            axes::point_of(0.0, 0.0, -self.side),
        ]
    }

    pub fn stands(&self) -> Mat4 {
        let [across, inward] = self.axes();
        stand(axes::point(self.foot), across, inward, GVec3::Y)
    }

    pub fn ring(&self) -> Vec3 {
        self.at([RING, HEAD[1], self.ring])
    }

    /// In line with the falls it hangs by.
    pub fn block(&self) -> Mat4 {
        let [across, inward] = self.axes();
        let ring = axes::point(self.ring());
        let up = (axes::point(self.at(HEAD_BLOCK)) - ring).normalize();
        let across = (across - up * across.dot(up)).normalize();
        stand(ring, across, inward, up)
    }

    /// The parts of its purchase, and the hauling part from its head to its post.
    pub fn falls(&self) -> Vec<[Vec3; 2]> {
        let block = self.block();
        let [across, up, inward] = [0, 1, 2].map(|axis| block.col(axis).truncate());
        let ring = block.w_axis.truncate();
        let mut falls = Vec::new();
        for part in PARTS {
            for row in ROWS {
                let foot = ring
                    + up * (BLOCK_TALL - 0.01) as f32
                    + across * part as f32
                    + inward * row as f32;
                let [x, inboard, y] = HEAD_BLOCK;
                let head = self.at([x + part, inboard + row, y]);
                let foot = Vec3::new(foot.x as f64, foot.y as f64, foot.z as f64);
                falls.push([head, foot]);
            }
        }
        let [x, inboard, y] = HEAD_BLOCK;
        let hauled = [x + PARTS[0], inboard + ROWS[1] * 2.0, y + 0.1];
        falls.push([self.at(hauled), self.at(LEAD)]);
        falls
    }
}

pub fn span(pair: &[Davit; 2]) -> Line<'static> {
    let [from, to] = pair.map(|davit| davit.at(HEAD));
    Line {
        sag: rig_fittings::hang(from, to, SPAN_HANGS),
        ..Line::new(from, to, SPAN, rig_fittings::WIRE)
    }
}

pub fn dress(fittings: &mut Fittings, boat: &Stowed) {
    let pair = pair(boat);
    for davit in &pair {
        fittings.add(DAVIT, davit.stands(), false);
        fittings.add(BLOCK, davit.block(), false);
        for [from, to] in davit.falls() {
            let line = Line::new(from, to, FALL, rig_fittings::ROPE);
            run(
                fittings,
                &line,
                Coats::recoated(&[(Finish::Canvas, Finish::Hemp)]),
            );
        }
    }
    run(fittings, &span(&pair), Coats::default());
}

fn run(fittings: &mut Fittings, line: &Line, coats: Coats) {
    let to = MadeFast {
        ends: [line.from, line.to].map(|end| end.x as f32),
        funnel: None,
    };
    for place in rig_fittings::places(line) {
        fittings.add_made_fast(line.part, place, to, coats.clone());
    }
}
