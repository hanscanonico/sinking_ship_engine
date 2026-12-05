//! Her pieces as a match stands on them (§5b.3, "Pieces"; D6, SH33): one per piece of her the
//! schedule has (SinkSchedule.PieceCount) — the whole ship first, her own layout and Surfaces;
//! each piece she breaks into her layout cut to its stretch (Cut), its decks torn back tear
//! metres from every cut (SeaPhysics), so a body at a torn end falls. A piece's space is her
//! ship space, set in the world by the piece's own pose (ShipPose.OfPiece): a body lives in the
//! space of the piece under it, and one that leaves its piece's stretch in the air or the sea
//! and is over another piece's is carried across through the world (Carry). Each piece is asked
//! as the whole ship is — its Faces, its Surfaces per frame, the one door to every spatial
//! question on it (D13) — built the first time it is. A piece's layout numbers its railings and
//! ladders its own way: Rail() turns one of its railings into hers.
//!
//! Ported from the C# `Pieces.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::faces::Faces;
use crate::player_state::PlayerState;
use crate::prop_state::PropState;
use crate::rect2::Rect2;
use crate::shape_stock::ShapeStock;
use crate::shared::Shared;
use crate::ship_layout::ShipLayout;
use crate::ship_pose::ShipPose;
use crate::sink_schedule::SinkSchedule;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_structure::ShipStructure;
use crate::snapshot_field::Snapshot;
use crate::vec2::Vec2;
use indexmap::IndexMap;
use std::sync::Arc;

/// A piece's layout cut from hers, and the railing of hers each of its railings is.
#[derive(Clone, Debug)]
struct CutPiece {
    pub layout: Arc<ShipLayout>,
    pub rails: Vec<i32>,
}

impl CutPiece {
    pub fn new(layout: Arc<ShipLayout>, rails: Vec<i32>) -> Self {
        todo!()
    }
}

/// Her pieces as a match stands on them (§5b.3, "Pieces"; D6, SH33): one per piece of her the schedule has (SinkSchedule.PieceCount) — the whole ship first, her own layout and Surfaces; each piece she breaks into her layout cut to its stretch (Cut), its decks torn back tear metres from every cut (SeaPhysics), so a body at a torn end falls. A piece's space is her ship space, set in the world by the piece's own pose (ShipPose.OfPiece): a body lives in the space of the piece under it, and one that leaves its piece's stretch in the air or the sea and is over another piece's is carried across through the world (Carry). Each piece is asked as the whole ship is — its Faces, its Surfaces per frame, the one door to every spatial question on it (D13) — built the first time it is. A piece's layout numbers its railings and ladders its own way: Rail() turns one of its railings into hers.
pub struct Pieces {
    layout: Arc<ShipLayout>,
    schedule: Arc<SinkSchedule>,
    keep_deg: f64,
    turns: bool,
    tear: f64,
    /// Her own span along her; per piece built so far, its layout, Faces and the railings of hers each of its railings is.
    ends: Vec2,
    layouts: IndexMap<i32, Arc<ShipLayout>>,
    faces: IndexMap<i32, Shared<Faces>>,
    rails: IndexMap<i32, Vec<i32>>,
    /// Per piece, the last pose honoured and the same with its failed railings numbered among the piece's (Renumbered).
    posed_from: IndexMap<i32, Option<Arc<ShipPose>>>,
    posed: IndexMap<i32, Arc<ShipPose>>,
    /// Per piece, the railings of hers the match had broken when it last numbered them among its own, and those numbers (Gone).
    gone_from: IndexMap<i32, Vec<i32>>,
    gone: IndexMap<i32, Vec<i32>>,
    /// Where each piece's layout, solids and frames are kept for every reader of the match (ShapeStock); none for pieces of their own.
    stock: Option<Arc<ShapeStock>>,
}

impl Pieces {
    /// A stretch narrower than this, in metres, is none.
    pub const SLIVER: f64 = 1e-6;

    /// The pieces of a layout a schedule has, the whole ship's faces given; each piece's faces keeping to keepDeg and turning as turns says (Faces), its decks torn back as the sea's constants say (the Godot game reads its data's), its shapes kept in a stock when given.
    /// C# defaults: stock = null.
    pub fn new(
        layout: Arc<ShipLayout>,
        schedule: Arc<SinkSchedule>,
        whole: Shared<Faces>,
        keep_deg: f64,
        turns: bool,
        sea: Arc<SeaPhysics>,
        stock: Option<Arc<ShapeStock>>,
    ) -> Self {
        todo!()
    }

    /// How many pieces of her there are, whole ship first.
    pub fn count(&self) -> i32 {
        todo!()
    }

    /// A piece's layout: hers cut to its stretch.
    pub fn layout(&mut self, piece: i32) -> Arc<ShipLayout> {
        todo!()
    }

    /// A piece's layout as it is drawn: Layout's, but for each area wholly within its stretch kept as hers to the bit (Cut, exact), so its fittings away from its cuts are hers exactly and drawn with her meshes. Made anew each time; the match never reads it.
    pub fn drawn(&self, piece: i32) -> Arc<ShipLayout> {
        todo!()
    }

    /// A piece's faces (Faces), its decks' frame its layout's own Surfaces.
    pub fn faces(&mut self, piece: i32) -> Shared<Faces> {
        todo!()
    }

    /// Takes faces, built over Layout(piece), as a piece's, unless its own are built: whether it took them.
    pub fn adopt(&mut self, piece: i32, faces: &Faces) -> bool {
        todo!()
    }

    /// The railing of hers that a railing of a piece's layout is.
    pub fn rail(&mut self, piece: i32, railing: i32) -> i32 {
        todo!()
    }

    /// Stands a piece's decks' Surfaces as a pose — the whole ship's, or the piece's own — has it at its tick (Surfaces.Honour): the piece's pose, its railings failed and those of hers broken by the match among its own numbers, and of the crates of the props those over its stretch. The whole ship, piece 0, may be handed only the crates changed since it last stood them, stood (Surfaces.Honour).
    /// C# defaults: stood = false.
    pub fn honour(
        &mut self,
        piece: i32,
        pose: &Arc<ShipPose>,
        broken: &[i32],
        props: &[PropState],
        stood: bool,
    ) {
        todo!()
    }

    /// Stands a crate alone on a piece's decks' Surfaces as Honour() stands it with the rest under a pose: there while it is over the piece's stretch — the whole ship takes every crate — and loose and solid. Told of one crate as it moves.
    pub fn stand(&mut self, piece: i32, pose: &Arc<ShipPose>, crate_: &PropState) {
        todo!()
    }

    /// The railings of a piece's layout that are among hers broken, by its own numbers: the list it last made while the same railings are broken, made again only when they change. Hers as they are for the whole ship.
    pub fn gone(&mut self, piece: i32, broken: &[i32]) -> Vec<i32> {
        todo!()
    }

    /// Of the pieces she is in, aft to fore, the one whose stretch holds an x along her, past its torn ends; -1 where none does: between two of them.
    pub fn piece_at(&self, standing: &[i32], x: f64) -> i32 {
        todo!()
    }

    /// The stretches PieceAt() reads of the pieces standing, in their order: for asking it of many points under one pose (PieceIn).
    pub fn walked(&self, standing: &[i32]) -> Vec<Vec2> {
        todo!()
    }

    /// PieceAt() of an x among the pieces standing, their stretches spans (Walked).
    pub fn piece_in(standing: &[i32], spans: &[Vec2], x: f64) -> i32 {
        todo!()
    }

    /// The part of an area (x/z) on a piece: cut to the stretch a body stands on (PieceAt), as the piece's layout cuts her rooms — all of it while she is whole.
    pub fn on_piece(&self, area: Rect2, piece: i32) -> Rect2 {
        todo!()
    }

    /// Carries a player, in a piece's space, into another's under a pose — the whole ship's: through the world, its points and velocities turned from one piece's pose to the other's, its fall measured on from the same height.
    pub fn carry(player: &mut PlayerState, from: i32, to: i32, pose: &Arc<ShipPose>) {
        todo!()
    }

    /// A snapshot with every seat's points in a piece's space, under a pose — the whole ship's: a seat on another piece carried there through the world, as it stands now, on no surface of this one. Itself while she is whole.
    pub fn seen_from(snapshot: &Snapshot, piece: i32, pose: &Arc<ShipPose>) -> Arc<Snapshot> {
        todo!()
    }

    /// A layout cut to a span along her, its structure the piece's (PieceStructure): every platform, ramp, wall and room cut at the span's ends and every deck torn back tear metres from an end that is a cut — not one of hers, ends — a stair cut keeping its slope; railings and ladders cut with their decks, each numbered among the piece's, rails filled with the railing of hers each is; a round blocker kept where its middle stands. Her crates and spawns all kept, numbered as hers. Exact keeps an area that lies wholly within the span as it was, where the Godot game, and so the match, works its numbers again (Drawn).
    /// C# defaults: exact = false.
    pub fn cut(
        layout: &Arc<ShipLayout>,
        structure: Option<&Arc<ShipStructure>>,
        span: Vec2,
        ends: Vec2,
        tear: f64,
        rails: &mut Vec<i32>,
        exact: bool,
    ) -> Arc<ShipLayout> {
        todo!()
    }
}
