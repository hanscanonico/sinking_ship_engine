//! A prop as the match has it; what it is (kind, size, mass, grip) is the layout's ShipProp.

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

/// Appended only: snapshots keep the numbers. Hung or held, it is out of the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum PropBody {
    #[default]
    Grounded = 0,
    Airborne = 1,
    Lost = 2,
    /// Lifted off its floor by its cell's water (Hazards).
    Floating = 3,
    /// On its layout entry's railing span, until a Grab press takes it or the span goes.
    Hung = 4,
    Held = 5,
}

impl PropBody {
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

#[derive(Clone, Debug)]
pub struct PropState {
    /// Index in ShipLayout.Props.
    pub prop: i32,
    /// Ship-local; y is its underside's height.
    pub pos: Vec3,
    pub vel: Vec3,
    pub body: PropBody,
    /// Afloat, the floor under it.
    pub surface: i32,
    pub shoved_by: i32,
    pub shoved_at: i32,
    /// The one truth of who holds what: never kept on the seat. Held, pos rides at its feet.
    pub holder: i32,
    /// 0 upright; fallen over toward her x 1, back along it 2, her z 3, back 4 (ADR 0302).
    pub fell: i32,
    pub fell_at: i32,
    /// Handed out again while no field changed, so readers and the WireCodec skip a resting crate.
    entry: Arc<Snapshot>,
    made_body: i32,
    made_pos: Vec3,
    made_vel: Vec3,
    made_surface: i32,
    made_shoved_by: i32,
    made_shoved_at: i32,
    made_holder: i32,
    made_fell: i32,
}

/// What ToDict() carries, in its order (SnapshotField).
pub(crate) static PROP_FIELDS: [Row; 10] = [
    Row::new("prop", Kind::Int),
    Row::new("body", Kind::Int).keyed("state"),
    Row::new("pos", Kind::Lengths),
    Row::new("vel", Kind::Speeds),
    Row::new("surface", Kind::Int),
    Row::new("shoved_by", Kind::Int),
    Row::new("shoved_at", Kind::Int),
    Row::new("holder", Kind::Int),
    Row::new("fell", Kind::Int),
    Row::new("fell_at", Kind::Int),
];

impl PropState {
    pub fn fields() -> &'static [snapshot_field::Row] {
        &PROP_FIELDS
    }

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
            fell: 0,
            fell_at: -1,
            entry: Arc::new(Snapshot::new()),
            made_body: -1,
            made_pos: Vec3::ZERO,
            made_vel: Vec3::ZERO,
            made_surface: 0,
            made_shoved_by: 0,
            made_shoved_at: 0,
            made_holder: 0,
            made_fell: 0,
        }
    }

    pub fn is_lost(&self) -> bool {
        self.body == PropBody::Lost
    }

    /// What the cargo step moves and Surfaces may stand.
    pub fn is_loose(&self) -> bool {
        self.body == PropBody::Grounded
            || self.body == PropBody::Airborne
            || self.body == PropBody::Floating
    }

    /// Whether a Grab press may take a prop standing so (GrabReach).
    pub fn within_grasp(state: PropBody) -> bool {
        state == PropBody::Grounded || state == PropBody::Floating || state == PropBody::Hung
    }

    /// Or -1; asks only `holdable` (GrabReach.holdable_of) when given.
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

    /// Only the indices asked are made, each at its index; the rest stay None.
    pub fn some_of(snapshot: &Snapshot, indices: &[i32]) -> Vec<Option<PropState>> {
        let entries = field(snapshot, "props").as_records();
        let mut props: Vec<Option<PropState>> = vec![None; entries.len()];
        for &index in indices {
            props[index as usize] = Some(PropState::from_dict(&entries[index as usize]));
        }

        props
    }

    /// A `kept` crate whose entry is the snapshot's is reused; the rest are made, into `made`.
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
        entry.insert("fell".into(), SnapValue::Int(self.fell));
        entry.insert("fell_at".into(), SnapValue::Int(self.fell_at));
        self.keep(Arc::new(entry));
        self.entry.clone()
    }

    /// Keeps the entry, handed out again by ToDict() while the crate stays so.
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
        crate_.fell = int("fell");
        crate_.fell_at = int("fell_at");
        crate_.keep(entry.clone());
        crate_
    }

    fn current_entry(&self) -> Option<&Arc<Snapshot>> {
        if self.made_body == self.body as i32
            && self.made_pos == self.pos
            && self.made_vel == self.vel
            && self.made_surface == self.surface
            && self.made_holder == self.holder
            && self.made_fell == self.fell
            && self.made_shoved_by == self.shoved_by
            && self.made_shoved_at == self.shoved_at
        {
            Some(&self.entry)
        } else {
            None
        }
    }

    fn keep(&mut self, entry: Arc<Snapshot>) {
        self.entry = entry;
        self.made_body = self.body as i32;
        self.made_pos = self.pos;
        self.made_vel = self.vel;
        self.made_surface = self.surface;
        self.made_holder = self.holder;
        self.made_fell = self.fell;
        self.made_shoved_by = self.shoved_by;
        self.made_shoved_at = self.shoved_at;
    }
}
