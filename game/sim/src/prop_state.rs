//! One prop of hers as the match has it (SH10, #273): a crate of cargo, a lifebuoy, … Every
//! field is in the snapshot (D5): what the prop is — its kind, size, mass and grip — is the
//! layout's ShipProp at the same index.
//!
//! Ported from the C# `PropState.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ship_layout::ShipLayout;
use crate::snapshot_field;
use crate::snapshot_field::Snapshot;
use crate::snapshot_field::SnapshotField;
use crate::vec3::Vec3;
use std::sync::Arc;

/// Lost: gone into the sea, for the rest of the match. Floating: lifted off its floor by its cell's water, riding on it (Hazards). Hung: on the railing span its layout entry names, until a Grab press takes it or the span goes. Held: in its holder's hands. Appended, so the others keep their numbers in the snapshot. Hung or held, it is not in the world: no surface, no blocker, nothing a shove lands on, and it meets nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum PropBody {
    #[default]
    Grounded = 0,
    Airborne = 1,
    Lost = 2,
    Floating = 3,
    Hung = 4,
    Held = 5,
}

impl PropBody {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 6;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<PropBody> {
        match value {
            0 => Some(PropBody::Grounded),
            1 => Some(PropBody::Airborne),
            2 => Some(PropBody::Lost),
            3 => Some(PropBody::Floating),
            4 => Some(PropBody::Hung),
            5 => Some(PropBody::Held),
            _ => None,
        }
    }
}

/// One prop of hers as the match has it (SH10, #273): a crate of cargo, a lifebuoy, … Every field is in the snapshot (D5): what the prop is — its kind, size, mass and grip — is the layout's ShipProp at the same index.
#[derive(Clone, Debug)]
pub struct PropState {
    /// Its index in ShipLayout.Props.
    pub prop: i32,
    /// Ship-local; y is its underside's height.
    pub pos: Vec3,
    pub vel: Vec3,
    pub body: PropBody,
    /// What it stands on — afloat, the floor under it.
    pub surface: i32,
    /// The seat whose shove last sent it, or -1.
    pub shoved_by: i32,
    /// The tick that shove landed on, or -1.
    pub shoved_at: i32,
    /// The seat holding it, or -1: the one truth of who holds what — what a seat holds is asked of the props, never kept on the seat. Held, its pos rides at its holder's feet.
    pub holder: i32,
    /// The entry ToDict() last made, or FromDict() made it of, and the fields it holds: handed out again while every field is as it was, so a crate at rest is one entry from snapshot to snapshot — and from a host's to a client's (WireCodec) — what a reader passes over by its being the very same object. A snapshot's entries are never edited once made.
    entry: Arc<Snapshot>,
    made_body: i32,
    made_pos: Vec3,
    made_vel: Vec3,
    made_surface: i32,
    made_shoved_by: i32,
    made_shoved_at: i32,
    made_holder: i32,
}

impl PropState {
    /// What ToDict() carries, one row per key in its order (SnapshotField).
    /// C#: `static readonly IReadOnlyList<SnapshotField.Row> Fields`.
    pub fn fields() -> &'static [snapshot_field::Row] {
        todo!()
    }

    /// C# defaults: index = 0.
    pub fn new(index: i32) -> Self {
        todo!()
    }

    pub fn is_lost(&self) -> bool {
        todo!()
    }

    /// Whether it is loose in the world — standing, falling or afloat — rather than hung, held or lost: what the cargo step moves and Surfaces may stand.
    pub fn is_loose(&self) -> bool {
        todo!()
    }

    /// Whether a Grab press may take a prop standing so: lying on a deck, afloat at hand, or hung on its span (GrabReach) — never one in the air, held or lost.
    pub fn within_grasp(state: PropBody) -> bool {
        todo!()
    }

    /// The prop a seat holds in a snapshot — a ToDict() of a match's — or -1: asked only of holdable (GrabReach.holdable_of), the props a hand may hold, when given.
    /// C# defaults: holdable = null.
    pub fn held_in(snapshot: &Snapshot, seat: i32, holdable: Option<&[i32]>) -> i32 {
        todo!()
    }

    /// Every prop of a layout where it starts: at rest on the deck, or hung on the railing its entry names.
    pub fn from_layout(layout: &Arc<ShipLayout>) -> Vec<PropState> {
        todo!()
    }

    /// The crates a snapshot holds of some indices, each at its index, every other null: the few a question asks of, never made of the many.
    pub fn some_of(snapshot: &Snapshot, indices: &[i32]) -> Vec<Option<PropState>> {
        todo!()
    }

    /// The crates a snapshot holds: each of kept — the crates a match had till now — whose entry is the snapshot's own as it stands, every other made anew and put in made too.
    /// C# defaults: kept = null, made = null.
    pub fn from_snapshot(
        snapshot: &Snapshot,
        kept: Option<&[PropState]>,
        made: Option<&[PropState]>,
    ) -> Vec<PropState> {
        todo!()
    }

    pub fn to_dict(&mut self) -> Snapshot {
        todo!()
    }

    /// The crate an entry holds, which hands that very entry out while it stays so.
    pub fn from_dict(entry: &Snapshot) -> PropState {
        todo!()
    }
}
