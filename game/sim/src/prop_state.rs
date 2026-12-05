//! One prop of hers as the match has it (SH10, #273): a crate of cargo, a lifebuoy, … Every
//! field is in the snapshot (D5): what the prop is — its kind, size, mass and grip — is the
//! layout's ShipProp at the same index.
//!
//! Ported from the C# `PropState.cs`.

use crate::ship_layout::ShipLayout;
use crate::snapshot_field;
use crate::snapshot_field::field;
use crate::snapshot_field::Kind;
use crate::snapshot_field::Row;
use crate::snapshot_field::SnapValue;
use crate::snapshot_field::Snapshot;
use crate::surfaces::Surfaces;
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

/// What ToDict() carries, one row per key in its order (SnapshotField).
pub(crate) static PROP_FIELDS: [Row; 8] = [
    Row::new("prop", Kind::Int),
    Row::new("body", Kind::Int).keyed("state"),
    Row::new("pos", Kind::Lengths),
    Row::new("vel", Kind::Speeds),
    Row::new("surface", Kind::Int),
    Row::new("shoved_by", Kind::Int),
    Row::new("shoved_at", Kind::Int),
    Row::new("holder", Kind::Int),
];

impl PropState {
    /// What ToDict() carries, one row per key in its order (SnapshotField).
    /// C#: `static readonly IReadOnlyList<SnapshotField.Row> Fields`.
    pub fn fields() -> &'static [snapshot_field::Row] {
        &PROP_FIELDS
    }

    /// C# defaults: index = 0.
    pub fn new(index: i32) -> Self {
        PropState {
            prop: index,
            pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            body: PropBody::Grounded,
            surface: Surfaces::NONE,
            shoved_by: -1,
            shoved_at: -1,
            holder: -1,
            entry: Arc::new(Snapshot::new()),
            made_body: -1,
            made_pos: Vec3::ZERO,
            made_vel: Vec3::ZERO,
            made_surface: 0,
            made_shoved_by: 0,
            made_shoved_at: 0,
            made_holder: 0,
        }
    }

    pub fn is_lost(&self) -> bool {
        self.body == PropBody::Lost
    }

    /// Whether it is loose in the world — standing, falling or afloat — rather than hung, held or lost: what the cargo step moves and Surfaces may stand.
    pub fn is_loose(&self) -> bool {
        self.body == PropBody::Grounded
            || self.body == PropBody::Airborne
            || self.body == PropBody::Floating
    }

    /// Whether a Grab press may take a prop standing so: lying on a deck, afloat at hand, or hung on its span (GrabReach) — never one in the air, held or lost.
    pub fn within_grasp(state: PropBody) -> bool {
        state == PropBody::Grounded || state == PropBody::Floating || state == PropBody::Hung
    }

    /// The prop a seat holds in a snapshot — a ToDict() of a match's — or -1: asked only of holdable (GrabReach.holdable_of), the props a hand may hold, when given.
    /// C# defaults: holdable = null.
    pub fn held_in(snapshot: &Snapshot, seat: i32, holdable: Option<&[i32]>) -> i32 {
        let entries = field(snapshot, "props").as_records();
        if let Some(holdable) = holdable.filter(|holdable| !holdable.is_empty()) {
            for &index in holdable {
                if field(&entries[index as usize], "holder").as_i32() == seat {
                    return index;
                }
            }

            return -1;
        }

        for entry in entries.iter() {
            if field(entry, "holder").as_i32() == seat {
                return field(entry, "prop").as_i32();
            }
        }

        -1
    }

    /// Every prop of a layout where it starts: at rest on the deck, or hung on the railing its entry names.
    pub fn from_layout(layout: &Arc<ShipLayout>) -> Vec<PropState> {
        let mut props = Vec::new();
        for (index, prop) in layout.props.iter().enumerate() {
            let mut crate_ = PropState::new(index as i32);
            crate_.pos = prop.pos;
            if prop.railing != -1 {
                crate_.body = PropBody::Hung;
            }

            props.push(crate_);
        }

        props
    }

    /// The crates a snapshot holds of some indices, each at its index, every other null: the few a question asks of, never made of the many.
    pub fn some_of(snapshot: &Snapshot, indices: &[i32]) -> Vec<Option<PropState>> {
        let entries = field(snapshot, "props").as_records();
        let mut props: Vec<Option<PropState>> = vec![None; entries.len()];
        for &index in indices {
            props[index as usize] = Some(PropState::from_dict(&entries[index as usize]));
        }

        props
    }

    /// The crates a snapshot holds: each of kept — the crates a match had till now — whose entry is the snapshot's own as it stands, every other made anew and put in made too.
    /// C# defaults: kept = null, made = null.
    ///
    /// C# asks `kept[index].ToDict()`, which makes a new entry where the crate has changed
    /// since its last; a new entry is never the snapshot's, so here the crate's kept entry is
    /// asked only while it is current (`current_entry`), and `kept` stays unchanged.
    pub fn from_snapshot(
        snapshot: &Snapshot,
        kept: Option<&[PropState]>,
        mut made: Option<&mut Vec<PropState>>,
    ) -> Vec<PropState> {
        let entries = field(snapshot, "props").as_records();
        let mut props = Vec::with_capacity(entries.len());
        for (index, entry) in entries.iter().enumerate() {
            let same = match kept {
                Some(kept) if index < kept.len() => kept[index]
                    .current_entry()
                    .is_some_and(|current| Arc::ptr_eq(current, entry)),
                _ => false,
            };
            if same {
                props.push(kept.expect("kept")[index].clone());
            } else {
                let crate_ = PropState::from_dict(entry);
                if let Some(made) = made.as_deref_mut() {
                    made.push(crate_.clone());
                }

                props.push(crate_);
            }
        }

        props
    }

    pub fn to_dict(&mut self) -> Arc<Snapshot> {
        if self.current_entry().is_some() {
            return self.entry.clone();
        }

        let mut entry = Snapshot::with_capacity(PROP_FIELDS.len());
        entry.insert("prop".into(), SnapValue::Int(self.prop));
        entry.insert("state".into(), SnapValue::Int(self.body as i32));
        entry.insert("pos".into(), SnapValue::Vec3(self.pos));
        entry.insert("vel".into(), SnapValue::Vec3(self.vel));
        entry.insert("surface".into(), SnapValue::Int(self.surface));
        entry.insert("shoved_by".into(), SnapValue::Int(self.shoved_by));
        entry.insert("shoved_at".into(), SnapValue::Int(self.shoved_at));
        entry.insert("holder".into(), SnapValue::Int(self.holder));
        self.keep(Arc::new(entry));
        self.entry.clone()
    }

    /// The crate an entry holds, which hands that very entry out while it stays so.
    pub fn from_dict(entry: &Arc<Snapshot>) -> PropState {
        let int = |key: &str| field(entry, key).as_i32();
        let mut crate_ = PropState::new(int("prop"));
        crate_.body = PropBody::from_i32(int("state")).expect("a prop's body");
        crate_.pos = field(entry, "pos").as_vec3();
        crate_.vel = field(entry, "vel").as_vec3();
        crate_.surface = int("surface");
        crate_.shoved_by = int("shoved_by");
        crate_.shoved_at = int("shoved_at");
        crate_.holder = int("holder");
        crate_.keep(entry.clone());
        crate_
    }

    /// The entry ToDict() hands out as the crate stands now, where it is the kept one.
    fn current_entry(&self) -> Option<&Arc<Snapshot>> {
        if self.made_body == self.body as i32
            && self.made_pos == self.pos
            && self.made_vel == self.vel
            && self.made_surface == self.surface
            && self.made_holder == self.holder
            && self.made_shoved_by == self.shoved_by
            && self.made_shoved_at == self.shoved_at
        {
            Some(&self.entry)
        } else {
            None
        }
    }

    /// An entry, of this crate as it stands, the one ToDict() hands out while it does.
    fn keep(&mut self, entry: Arc<Snapshot>) {
        self.entry = entry;
        self.made_body = self.body as i32;
        self.made_pos = self.pos;
        self.made_vel = self.vel;
        self.made_surface = self.surface;
        self.made_holder = self.holder;
        self.made_shoved_by = self.shoved_by;
        self.made_shoved_at = self.shoved_at;
    }
}
