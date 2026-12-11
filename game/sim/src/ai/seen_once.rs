//! What every bot of a match makes alike of a snapshot — its crates and broken railings, its
//! seats carried into a piece's space, its seats turned into a frame — made once, by the first
//! bot to ask, and read by the rest (ADR 0089). Each is its inputs' alone: whoever makes it.

use crate::faces::Faces;
use crate::match_config::MatchConfig;
use crate::match_state::MatchState;
use crate::pieces::Pieces;
use crate::prop_state::PropState;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::snapshot_field::{SnapValue, Snapshot};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// The railings a snapshot has broken and its crates, and the arrays of the snapshot they were
/// worked out from: the same for every bot that reads those arrays, so read by them all.
#[derive(Debug)]
pub struct SeenFacts {
    pub broken: Vec<i32>,
    pub props: Vec<PropState>,
    railing_hp: Arc<Vec<f64>>,
    props_of: Arc<Vec<Arc<Snapshot>>>,
}

impl SeenFacts {
    /// A snapshot's facts, each crate made from its entry, or the crate `earlier` made of the very
    /// same entry: a laid saloon at rest is made once. A liner has hundreds, every tick.
    pub fn new(seen: &Snapshot, earlier: Option<&SeenFacts>) -> Self {
        let (railing_hp, props_of) = Self::arrays(seen);
        let broken = MatchState::broken_in(&railing_hp);
        let mut props = Vec::with_capacity(props_of.len());
        for (index, entry) in props_of.iter().enumerate() {
            let before = earlier.and_then(|earlier| {
                earlier
                    .props_of
                    .get(index)
                    .filter(|before| Arc::ptr_eq(before, entry))
                    .map(|_| earlier.props[index].clone())
            });
            props.push(before.unwrap_or_else(|| PropState::from_dict(entry)));
        }

        SeenFacts {
            broken,
            props,
            railing_hp,
            props_of,
        }
    }

    /// Whether these are a snapshot's: worked out from its own railing and crate arrays.
    pub fn of(&self, seen: &Snapshot) -> bool {
        let railings = matches!(seen.get("railing_hp"), Some(SnapValue::Amounts(hp)) if Arc::ptr_eq(hp, &self.railing_hp));
        let props = matches!(seen.get("props"), Some(SnapValue::Records(props)) if Arc::ptr_eq(props, &self.props_of));
        railings && props
    }

    /// A snapshot's railing and crate arrays, the lists themselves.
    fn arrays(seen: &Snapshot) -> (Arc<Vec<f64>>, Arc<Vec<Arc<Snapshot>>>) {
        let railing_hp = match seen.get("railing_hp") {
            Some(SnapValue::Amounts(hp)) => Arc::clone(hp),
            other => panic!("a snapshot's railing_hp: {other:?}"),
        };
        let props_of = match seen.get("props") {
            Some(SnapValue::Records(props)) => Arc::clone(props),
            other => panic!("a snapshot's props: {other:?}"),
        };
        (railing_hp, props_of)
    }
}

/// The arrays a snapshot's facts are of: two keys are one where the lists are the very same.
struct FactsOf(Arc<Vec<f64>>, Arc<Vec<Arc<Snapshot>>>);

impl PartialEq for FactsOf {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) && Arc::ptr_eq(&self.1, &other.1)
    }
}

/// A snapshot seen from a piece under a pose: the very same snapshot, pose and piece.
struct SeenFrom(Arc<Snapshot>, Arc<ShipPose>, i32);

impl PartialEq for SeenFrom {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) && Arc::ptr_eq(&self.1, &other.1) && self.2 == other.2
    }
}

/// A snapshot's seats in a frame: the very same snapshot and frame.
struct FramedIn(Arc<Snapshot>, i32);

impl PartialEq for FramedIn {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) && self.1 == other.1
    }
}

/// One thing per key, kept while its snapshot's tick is within reach of the latest asked of
/// (a key holds what it names, so no address comes round again while it is kept). Asked side
/// by side, one asker makes a key's thing and the rest wait for it.
struct Once<K, V> {
    kept: Mutex<VecDeque<Kept<K, V>>>,
    made: AtomicU64,
}

/// A key, the tick of its snapshot, and the place its thing is made in.
struct Kept<K, V> {
    key: K,
    tick: i32,
    place: Arc<OnceLock<V>>,
}

impl<K: PartialEq, V: Clone> Once<K, V> {
    fn new() -> Self {
        Once {
            kept: Mutex::new(VecDeque::new()),
            made: AtomicU64::new(0),
        }
    }

    /// A key's thing, made by `make` the first time it is asked for. A new key lets go of
    /// those whose tick is more than `back` from its own — by ticks, not by how many were
    /// made since, so that one made again never pushes out one a slower bot has yet to read.
    fn take(&self, key: K, tick: i32, back: i32, room: usize, make: impl FnOnce() -> V) -> V {
        // The list is held to find the key's place, never while its thing is made.
        let place = {
            let mut kept = self.kept.lock().expect("the things made once");
            let found = kept.iter().rev().find(|of| of.key == key);
            match found {
                Some(of) => Arc::clone(&of.place),
                None => {
                    kept.retain(|of| (of.tick - tick).abs() <= back);
                    while kept.len() >= room {
                        kept.pop_front();
                    }

                    let place = Arc::new(OnceLock::new());
                    kept.push_back(Kept {
                        key,
                        tick,
                        place: Arc::clone(&place),
                    });
                    place
                }
            }
        };
        let made = place.get_or_init(|| {
            self.made.fetch_add(1, Ordering::Relaxed);
            make()
        });
        made.clone()
    }

    /// The thing of the latest key that is made, if any.
    fn latest(&self) -> Option<V> {
        let kept = self.kept.lock().expect("the things made once");
        kept.iter().rev().find_map(|of| of.place.get().cloned())
    }
}

/// What the bots of one match make once of each snapshot they read, kept in her stock.
pub struct SeenOnce {
    /// The most ticks back any of the bots reads (BotFloors::reads_back): what is kept spans it.
    back: AtomicI32,
    facts: Once<FactsOf, Arc<SeenFacts>>,
    from: Once<SeenFrom, Arc<Snapshot>>,
    framed: Once<FramedIn, Arc<Snapshot>>,
}

impl SeenOnce {
    /// The key it is kept under in a match's ShapeStock.
    pub const KEY: &str = "seen-once";

    /// How many things of one tick's snapshot are kept at most — for each piece, each frame
    /// bots stand in — before the oldest is let go of, to be made again if asked.
    const AT_ONCE: usize = 16;

    fn new() -> Self {
        SeenOnce {
            back: AtomicI32::new(0),
            facts: Once::new(),
            from: Once::new(),
            framed: Once::new(),
        }
    }

    /// A match's, made by the first of her bots' floors to ask.
    pub fn of(config: &MatchConfig) -> Arc<SeenOnce> {
        config.shapes().take(Self::KEY, Self::new)
    }

    /// A bot reads snapshots so many ticks back: each is kept until the slowest has read it.
    pub fn reads_back(&self, ticks: i32) {
        self.back.fetch_max(ticks, Ordering::Relaxed);
    }

    /// A snapshot's broken railings and crates (SeenFacts), by its railing and crate arrays.
    pub fn facts(&self, seen: &Snapshot) -> Arc<SeenFacts> {
        let (railing_hp, props_of) = SeenFacts::arrays(seen);
        let (tick, back, room) = self.reach(seen);
        self.facts
            .take(FactsOf(railing_hp, props_of), tick, back, room, || {
                let earlier = self.facts.latest();
                Arc::new(SeenFacts::new(seen, earlier.as_deref()))
            })
    }

    /// A snapshot with every seat's points in a piece's space under a pose (Pieces::seen_from).
    pub fn seen_from(
        &self,
        snapshot: &Arc<Snapshot>,
        piece: i32,
        pose: &Arc<ShipPose>,
    ) -> Arc<Snapshot> {
        let key = SeenFrom(Arc::clone(snapshot), Arc::clone(pose), piece);
        let (tick, back, room) = self.reach(snapshot);
        self.from.take(key, tick, back, room, || {
            Pieces::seen_from(snapshot, piece, pose)
        })
    }

    /// A snapshot with its seats' points in a frame (Faces::framed_snapshot).
    pub fn framed(&self, seen: &Arc<Snapshot>, up: i32) -> Arc<Snapshot> {
        let key = FramedIn(Arc::clone(seen), up);
        let (tick, back, room) = self.reach(seen);
        self.framed
            .take(key, tick, back, room, || Faces::framed_snapshot(seen, up))
    }

    /// How many times each was made — facts, seats in a piece's space, seats in a frame — over
    /// every bot that asked: what a test counts.
    #[doc(hidden)]
    pub fn made(&self) -> (u64, u64, u64) {
        (
            self.facts.made.load(Ordering::Relaxed),
            self.from.made.load(Ordering::Relaxed),
            self.framed.made.load(Ordering::Relaxed),
        )
    }

    /// A snapshot's tick, how many ticks from it a snapshot is kept — as far back as the
    /// slowest bot reads — and how many things at most.
    fn reach(&self, snapshot: &Snapshot) -> (i32, i32, usize) {
        let tick = match snapshot.get("tick") {
            Some(SnapValue::Int(tick)) => *tick,
            other => panic!("a snapshot's tick: {other:?}"),
        };
        let back = SimMath::max_i32(self.back.load(Ordering::Relaxed), 0);
        (tick, back, (back as usize + 1) * Self::AT_ONCE)
    }
}
