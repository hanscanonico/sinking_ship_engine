//! The snapshots a client holds from its host (the Unity port's `SnapshotHistory`), oldest
//! first, kept for a second behind the newest — each with every seat, by id: one that lists
//! only some keeps the others as the one before had them. Between two, a tick is interpolated.

use crate::snapshot_entries::SnapshotEntries;
use sim::sim_math::SimMath;
use sim::snapshot_field::{field, SnapValue, Snapshot};
use sim::ticks::Ticks;
use std::sync::Arc;

pub struct SnapshotHistory {
    snapshots: Vec<Arc<Snapshot>>,
}

impl SnapshotHistory {
    /// How far behind the newest a snapshot is kept.
    pub const KEPT_TICKS: i32 = Ticks::RATE;

    /// A history that starts at a snapshot with every seat.
    pub fn new(first: Arc<Snapshot>) -> SnapshotHistory {
        SnapshotHistory {
            snapshots: vec![first],
        }
    }

    pub fn newest(&self) -> &Arc<Snapshot> {
        self.snapshots.last().expect("a history holds a snapshot")
    }

    /// Takes a snapshot in where its tick falls; true when it is the newest yet. One already
    /// held, or older than any kept, is ignored.
    pub fn add(&mut self, snapshot: &Arc<Snapshot>) -> bool {
        let tick = tick_of(snapshot);
        let mut index = self.snapshots.len();
        while index > 0 && tick_of(&self.snapshots[index - 1]) >= tick {
            if tick_of(&self.snapshots[index - 1]) == tick {
                return false;
            }

            index -= 1;
        }

        if index == 0 {
            return false;
        }

        let whole = Self::whole(snapshot, &self.snapshots[index - 1]);
        self.snapshots.insert(index, Arc::new(whole));
        let newer = index == self.snapshots.len() - 1;
        while tick_of(&self.snapshots[0]) < tick_of(self.newest()) - Self::KEPT_TICKS {
            self.snapshots.remove(0);
        }

        newer
    }

    /// The match at a tick as the host had it: that tick's snapshot, or the bodies and crates
    /// part of the way between the two either side, held at the oldest or newest outside them.
    /// A copy whose top level and seat list may be changed.
    pub fn at(&self, tick: i32) -> Snapshot {
        let mut before = &self.snapshots[0];
        let mut after = before;
        for snapshot in &self.snapshots {
            after = snapshot;
            if tick_of(snapshot) > tick {
                break;
            }

            before = snapshot;
        }

        let mut view = Snapshot::clone(before);
        let before_tick = tick_of(before);
        let span = tick_of(after) - before_tick;
        if span <= 0 || tick <= before_tick {
            return view;
        }

        let alpha = f64::from(tick - before_tick) / f64::from(span);
        let seats = Self::between(
            records(before, "seats"),
            records(after, "seats"),
            alpha,
            false,
        );
        let props = Self::between(
            records(before, "props"),
            records(after, "props"),
            alpha,
            true,
        );
        view.insert("seats".into(), SnapValue::Records(Arc::new(seats)));
        view.insert("props".into(), SnapValue::Records(Arc::new(props)));
        view
    }

    /// A snapshot with every seat an earlier one has that it leaves out, in seat order.
    fn whole(snapshot: &Snapshot, earlier: &Snapshot) -> Snapshot {
        let mut seats = records(earlier, "seats").to_vec();
        for entry in records(snapshot, "seats").iter() {
            let seat = field(entry, "seat").as_i32();
            if seat >= 0 && (seat as usize) < seats.len() {
                seats[seat as usize] = Arc::clone(entry);
            }
        }

        let mut whole = snapshot.clone();
        whole.insert("seats".into(), SnapValue::Records(Arc::new(seats)));
        whole
    }

    /// Each entry of then — seats or crates, in now's order — alpha of the way to now's: where it
    /// is, how fast and where it faces; the rest as then has it. Where shared, one the two hold
    /// alike is then's own: a crate is read, never edited.
    fn between(
        then: &[Arc<Snapshot>],
        now: &[Arc<Snapshot>],
        alpha: f64,
        shared: bool,
    ) -> Vec<Arc<Snapshot>> {
        let mut entries = Vec::with_capacity(then.len());
        for (index, from) in then.iter().enumerate() {
            // A host's snapshot is read as hostile: one shorter than the last holds the rest still.
            let to = now.get(index).unwrap_or(from);
            if shared && SnapshotEntries::same(Some(from), Some(to)) {
                entries.push(Arc::clone(from));
                continue;
            }

            let mut entry = Snapshot::clone(from);
            let pos = field(from, "pos")
                .as_vec3()
                .lerp(field(to, "pos").as_vec3(), alpha);
            let vel = field(from, "vel")
                .as_vec3()
                .lerp(field(to, "vel").as_vec3(), alpha);
            entry.insert("pos".into(), SnapValue::Vec3(pos));
            entry.insert("vel".into(), SnapValue::Vec3(vel));
            if entry.contains_key("facing") {
                let facing = SimMath::lerp_angle(
                    field(from, "facing").as_f64(),
                    field(to, "facing").as_f64(),
                    alpha,
                );
                entry.insert("facing".into(), SnapValue::Double(facing));
            }

            entries.push(Arc::new(entry));
        }

        entries
    }
}

fn tick_of(snapshot: &Snapshot) -> i32 {
    field(snapshot, "tick").as_i32()
}

fn records<'a>(snapshot: &'a Snapshot, key: &str) -> &'a Arc<Vec<Arc<Snapshot>>> {
    field(snapshot, key).as_records()
}
