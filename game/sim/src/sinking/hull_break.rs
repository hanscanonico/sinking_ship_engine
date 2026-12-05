//! Breaking (§5b.1, "Bending and breaking"; §5b.3, "Pieces"; SH33): the physics' last stage,
//! over the pieces SinkStepper steps — a whole ship is one. A piece's bending at each of its
//! weak spots (WeakSpot; HullGirder.ShareAt) is measured against the share of her strength the
//! spot keeps, and at 1 a hinge starts there: the first spot to reach it, the most overloaded
//! of those that reach it in one step. Over hinge_seconds the hinge loses all but hinge_keeps
//! of that strength; overloaded still against what it keeps then, or once it is, the piece
//! parts there into two, each its own stepper over its own cut of her structure
//! (PieceStructure) — its own sections, cells, mass, attitude and bending check — carrying on
//! from the piece's state: the same second, attitude and motion; each cell's water, a cell cut
//! in two sharing it by the volume each half holds at its level; its air the same way; what had
//! given way and what had fallen. The piece away from her generator is dark from then on: the
//! break cuts the cables. The watertight walls the weak spot wrecks (WeakSpot.Wrecks) give way
//! as she parts there. Never more than most_pieces pieces, none shorter than shortest_piece of
//! her length (SeaPhysics, est.). Every threshold is a gap the bake lands a step on (Gaps),
//! never a draw (D4). Only +, −, ×, ÷ on 64-bit floats run here (R21).
//!
//! Ported from the C# `Sinking/HullBreak.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::sinking::bake_piece::BakePiece;
use crate::sinking::flood_state::FloodState;
use crate::sinking::hit_damage::HitDamage;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::weak_spot::WeakSpot;
use crate::vec2::Vec2;
use std::sync::Arc;

/// Breaking (§5b.1, "Bending and breaking"; §5b.3, "Pieces"; SH33): the physics' last stage, over the pieces SinkStepper steps — a whole ship is one. A piece's bending at each of its weak spots (WeakSpot; HullGirder.ShareAt) is measured against the share of her strength the spot keeps, and at 1 a hinge starts there: the first spot to reach it, the most overloaded of those that reach it in one step. Over hinge_seconds the hinge loses all but hinge_keeps of that strength; overloaded still against what it keeps then, or once it is, the piece parts there into two, each its own stepper over its own cut of her structure (PieceStructure) — its own sections, cells, mass, attitude and bending check — carrying on from the piece's state: the same second, attitude and motion; each cell's water, a cell cut in two sharing it by the volume each half holds at its level; its air the same way; what had given way and what had fallen. The piece away from her generator is dark from then on: the break cuts the cables. The watertight walls the weak spot wrecks (WeakSpot.Wrecks) give way as she parts there. Never more than most_pieces pieces, none shorter than shortest_piece of her length (SeaPhysics, est.). Every threshold is a gap the bake lands a step on (Gaps), never a draw (D4). Only +, −, ×, ÷ on 64-bit floats run here (R21).
#[derive(Clone, Debug)]
pub struct HullBreak {
    structure: Arc<ShipStructure>,
    damage: Arc<HitDamage>,
    sea: Arc<SeaPhysics>,
    spots: Vec<WeakSpot>,
    /// Where her hull starts and ends along her, and the shortest a piece may be, in metres.
    ends: Vec2,
    shortest: f64,
}

impl HullBreak {
    /// A share this close to 1, or a second this close to its time, has reached it: the bake's millimetre (SinkBake.Reached).
    pub const REACHED: f64 = 1e-3;

    /// The breaking of a structure after the hit that did some damage under the sea, or null where she cannot break: the stage off, or no weak spot to part at, or nothing measuring her bending.
    pub fn of(
        structure: &Arc<ShipStructure>,
        damage: &Arc<HitDamage>,
        sea: &Arc<SeaPhysics>,
    ) -> Option<HullBreak> {
        todo!()
    }

    pub fn new(
        structure: Arc<ShipStructure>,
        damage: Arc<HitDamage>,
        sea: Arc<SeaPhysics>,
    ) -> Self {
        todo!()
    }

    /// Where her hull starts and ends along her: the whole ship's span.
    pub fn ends(&self) -> Vec2 {
        todo!()
    }

    /// Where along her a weak spot stands.
    pub fn at(&self, spot: i32) -> f64 {
        todo!()
    }

    /// How many gaps it adds after each piece's own (BakePiece.GapsOf): one per weak spot of hers, then the hinge's time and its hold.
    pub fn count(&self) -> i32 {
        todo!()
    }

    /// How far a state of a piece spanning a span while she is in so many pieces stands from each threshold of the break — per weak spot, its bending reaching the spot's strength, while no hinge is forming and the spot may part; then the hinge's time running out, in seconds; then, once it has, the bending reaching what the hinge keeps — under 0 past it, infinity for none to come, nor for a hinge that may not part. It measures the state's bending into it.
    pub fn gaps(&self, piece: &BakePiece, span: Vec2, at: &FloodState, pieces: i32) -> Vec<f64> {
        todo!()
    }

    /// Follows a piece, spanning a span while she is in so many pieces, to its state now — its bending measured there (SinkFailures.Measure): starts a hinge at the weak spot first overloaded, the event added to the piece; or, its hinge run and still overloaded, gives the weak spot it parts at — while it may part there still (Parts): a hinge that would make one piece too many holds. -1 while it holds.
    pub fn follow(&self, piece: &mut BakePiece, span: Vec2, pieces: i32) -> i32 {
        todo!()
    }

    /// A piece, spanning a span, parted at the weak spot it hinged at: the piece aft of it, then the piece fore of it, numbered from an id on. The PARTED event goes to the piece; each wall the spot wrecks gives way in the piece that has it, its GAVE_WAY events that piece's, at the parting's second.
    pub fn split(&self, piece: &mut BakePiece, span: Vec2, aft_id: i32) -> Vec<BakePiece> {
        todo!()
    }
}
