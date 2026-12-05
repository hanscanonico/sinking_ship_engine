//! Every face of the ship's boxes as a surface (§5b.3, D6, D8, SH32): the tops and undersides
//! of her decks, both sides of every wall and blocker, and the outside of her hull. Every face
//! in the data is square to one of her axes, so "up in the ship" is the axis nearest the
//! world's up, and the match moves along it: in that axis's frame — its up the frame's y, its
//! plane the frame's x/z — the faces turned up are floors, the faces turned down ceilings, the
//! rest walls, and a doorway in a face now a floor is a hole. Each frame's ship is a layout of
//! her solids as boxes, its floors slabs over them, asked through a Surfaces of its own — the
//! same door, its searches run along that axis. Her own layout is the frame of her decks,
//! unchanged. Stairs are floors only there, and railings, ladders and crates stand only there.
//! The watertight doors she shuts at the hit stand in every other frame as they do on her decks
//! (DoorLeaves): each leaf a box as far across its doorway as the pose has it, none once it has
//! given way. The frame changes only once the floor it has tilts past brace_holds_to — the top
//! of the band where nobody walks (BrawlRules) — and then to the axis nearest up: a ship
//! lolling at 45° does not flip a match between two frames, and a brace holds where it is
//! through the band.
//!
//! Ported from the C# `Faces.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::aabb::Aabb;
use crate::basis::Basis;
use crate::player_state::PlayerState;
use crate::shape_stock::ShapeStock;
use crate::shared::Shared;
use crate::ship_layout::ShipLayout;
use crate::ship_pose::ShipPose;
use crate::sinking::cell_map::CellMap;
use crate::sinking::ship_opening::ShipOpening;
use crate::snapshot_field::Snapshot;
use crate::surfaces::Surfaces;
use crate::vec3::Vec3;
use indexmap::IndexMap;
use std::sync::Arc;

/// Which of her directions points up: her deck (upright), her keel (upside down), her starboard or port side (on her beam ends), her bow or her stern (on end).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Up {
    #[default]
    Deck = 0,
    Keel = 1,
    Starboard = 2,
    Port = 3,
    Bow = 4,
    Stern = 5,
}

impl Up {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 6;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<Up> {
        match value {
            0 => Some(Up::Deck),
            1 => Some(Up::Keel),
            2 => Some(Up::Starboard),
            3 => Some(Up::Port),
            4 => Some(Up::Bow),
            5 => Some(Up::Stern),
            _ => None,
        }
    }
}

/// A frame as it is built: its layout and the Surfaces built over it.
pub struct Frame {
    pub layout: Arc<ShipLayout>,
    pub surfaces: Shared<Surfaces>,
}

impl Frame {
    pub fn new(layout: Arc<ShipLayout>, surfaces: Shared<Surfaces>) -> Self {
        todo!()
    }
}

/// Every face of the ship's boxes as a surface (§5b.3, D6, D8, SH32): the tops and undersides of her decks, both sides of every wall and blocker, and the outside of her hull. Every face in the data is square to one of her axes, so "up in the ship" is the axis nearest the world's up, and the match moves along it: in that axis's frame — its up the frame's y, its plane the frame's x/z — the faces turned up are floors, the faces turned down ceilings, the rest walls, and a doorway in a face now a floor is a hole. Each frame's ship is a layout of her solids as boxes, its floors slabs over them, asked through a Surfaces of its own — the same door, its searches run along that axis. Her own layout is the frame of her decks, unchanged. Stairs are floors only there, and railings, ladders and crates stand only there. The watertight doors she shuts at the hit stand in every other frame as they do on her decks (DoorLeaves): each leaf a box as far across its doorway as the pose has it, none once it has given way. The frame changes only once the floor it has tilts past brace_holds_to — the top of the band where nobody walks (BrawlRules) — and then to the axis nearest up: a ship lolling at 45° does not flip a match between two frames, and a brace holds where it is through the band.
pub struct Faces {
    layout: Arc<ShipLayout>,
    deck: Shared<Surfaces>,
    /// The tilt a frame's floor keeps it to, in degrees (BrawlRules.brace_holds_to), and whether a match turns from her decks at all (SeaPhysics.capsized_movement).
    keep_deg: f64,
    turns: bool,
    /// Her solids in ship space, as boxes: her decks as slabs, her blockers and her hull's plates.
    solids: Vec<Aabb>,
    /// The watertight doors the ship shuts at the hit, in her structure's order.
    doors: Vec<ShipOpening>,
    /// Per frame, built the first time it is asked for: its Surfaces and its layout, built again when a leaf has moved, and how far each door was shut in them; its cells.
    surfaces: IndexMap<i32, Shared<Surfaces>>,
    layouts: IndexMap<i32, Arc<ShipLayout>>,
    shut: IndexMap<i32, Vec<f64>>,
    cells: IndexMap<i32, Arc<CellMap>>,
    /// The stock its solids and frames are kept in for every reader of the match, and the piece of her it is (ShapeStock); none for faces of their own.
    stock: Option<Arc<ShapeStock>>,
    piece: i32,
}

impl Faces {
    /// How many ways up there are.
    pub const UP_COUNT: i32 = 6;

    /// Her hull's outside, as boxes cut from her sections (est.): bands this tall up her side from her keel to her deck edge, each a plate this thick inside her shell; the deck edge is the highest outline point within EdgeShare of her widest; bands within Same of each other in breadth are one plate.
    pub const BAND: f64 = 0.25;

    pub const PLATE: f64 = 0.1;

    pub const EDGE_SHARE: f64 = 0.95;

    pub const SAME: f64 = 0.05;

    /// A watertight door's leaf, shut across its doorway, as a box this thick.
    pub const LEAF_THICKNESS: f64 = 0.05;

    /// The faces of a layout, whose own frame the deck answers for, with the watertight doors the ship shuts at the hit. A frame keeps to keepDeg of tilt; without turns a match stands on her decks. Given a stock, its solids and frames are a piece's there, built by whoever asks first.
    /// C# defaults: stock = null, piece = 0.
    pub fn new(
        layout: Arc<ShipLayout>,
        deck: Shared<Surfaces>,
        keep_deg: f64,
        turns: bool,
        stock: Option<Arc<ShapeStock>>,
        piece: i32,
    ) -> Self {
        todo!()
    }

    /// The frame a match on her stands in under a pose, having stood in another (UpAfter, as her keep and her stage say).
    pub fn up_at(&self, pose: &Arc<ShipPose>, current: i32) -> i32 {
        todo!()
    }

    /// The frame a match stands in under a pose, having stood in another: that one while its floor is tilted no further than keepDeg from level, else the axis nearest the world's up — ties to the first of Up's order.
    pub fn up_after(pose: &Arc<ShipPose>, current: i32, keep_deg: f64) -> i32 {
        todo!()
    }

    /// Her axis that is a frame's up, in ship space.
    pub fn axis(up: i32) -> Vec3 {
        todo!()
    }

    /// The rotation from ship space to a frame's: square to her axes, so a point's numbers are only moved and turned in sign — nothing is rounded.
    pub fn to_frame(up: i32) -> Basis {
        todo!()
    }

    pub fn to_ship(up: i32) -> Basis {
        todo!()
    }

    /// A pose as a frame reads it: the same ship and water, its points in that frame — its heights along that up, its gravity turned into it, its slope that of the frame's floors. Her funnels' falls stay her decks': their strips are laid on them (FallenFunnels), so no other frame meets one.
    pub fn framed(&mut self, pose: &Arc<ShipPose>, up: i32) -> Arc<ShipPose> {
        todo!()
    }

    /// The Surfaces of a frame: her own for her decks', else her solids' and the watertight doors' leaves as far across as a pose has them (DoorLeaves.ShutIn) — built again only once a leaf has moved; without a pose, as last built. A jammed door, or one before the hit, the pose has open.
    /// C# defaults: pose = null.
    pub fn surfaces(&mut self, up: i32, pose: Option<&Arc<ShipPose>>) -> Shared<Surfaces> {
        todo!()
    }

    /// Keeps a frame with each door so far shut in the stock, as Surfaces() builds it there: a ShapeWarmer's, ahead of any reader.
    pub fn stock_frame(&mut self, up: i32, shut: &[f64]) {
        todo!()
    }

    /// A frame with each door so far shut, as Surfaces() builds it: its layout and a Surfaces of its own over it — a reader's to keep (Adopt).
    pub fn frame_of(&mut self, up: i32, shut: &[f64]) -> Frame {
        todo!()
    }

    /// Takes a layout and a Surfaces (FrameOf) as a frame with each door so far shut, as if Surfaces() had built them.
    pub fn adopt(&mut self, up: i32, shut: &[f64], layout: &Arc<ShipLayout>, surfaces: &Surfaces) {
        todo!()
    }

    /// Whether a frame is built with each door so far shut.
    pub fn holds(&self, up: i32, shut: &[f64]) -> bool {
        todo!()
    }

    /// How far each watertight door is shut under a pose (DoorLeaves.ShutIn), as Surfaces() builds a frame's leaves: all open without a pose.
    pub fn shut_of(&self, pose: Option<&Arc<ShipPose>>) -> Vec<f64> {
        todo!()
    }

    /// Whether every door, so far shut (ShutOf), stands at rest, open or shut: a frame kept in the stock.
    pub fn at_rest(shut: &[f64]) -> bool {
        todo!()
    }

    /// Her layout in a frame: her own for her decks', else that of the frame's Surfaces as last built (Surfaces).
    pub fn layout(&mut self, up: i32) -> Arc<ShipLayout> {
        todo!()
    }

    /// Moves a player's points from ship space into a frame's.
    pub fn into(player: &PlayerState, up: i32) {
        todo!()
    }

    /// Moves a player's points from a frame's into ship space.
    pub fn out_of(player: &PlayerState, up: i32) {
        todo!()
    }

    /// A snapshot with its seats' points in a frame — the one a seat of it stands in (MatchState.UpOf): what a reader that asks that frame's Surfaces about them reads — a bot's view, the HUD's crosshair. Itself on her decks.
    pub fn framed_snapshot(snapshot: &Snapshot, up: i32) -> Arc<Snapshot> {
        todo!()
    }
}
