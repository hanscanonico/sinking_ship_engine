//! Where her loose things move: a lamp's kept shadow holds them where they were (ADR 0377).

use drawing::loose_view;
use glam::Vec3;
use sim::snapshot_field::{SnapValue, Snapshot};
use std::sync::Arc;

struct Known {
    entry: Arc<Snapshot>,
    moving: bool,
}

/// What each loose thing was as last shown.
#[derive(Default)]
pub struct Stirred {
    known: Vec<Option<Known>>,
}

fn props(snapshot: &Snapshot) -> Option<&[Arc<Snapshot>]> {
    match snapshot.get("props") {
        Some(SnapValue::Records(entries)) => Some(&entries[..]),
        _ => None,
    }
}

impl Stirred {
    /// The places, in her ship space, of those moving and of those come to rest since.
    pub fn places(&mut self, then: &Snapshot, now: &Snapshot, alpha: f64) -> Vec<Vec3> {
        let (Some(were), Some(are)) = (props(then), props(now)) else {
            return Vec::new();
        };
        let time = loose_view::time_of(then, now, alpha);
        self.known.resize_with(are.len(), || None);
        let mut places = Vec::new();
        for (index, (known, is)) in self.known.iter_mut().zip(are).enumerate() {
            let was = were.get(index).unwrap_or(is);
            let moving = !Arc::ptr_eq(was, is) || !loose_view::settled(is, time);
            let changed = match known {
                Some(known) => known.moving || !Arc::ptr_eq(&known.entry, is),
                None => false,
            };
            if moving || changed {
                // Where it was last shown too: a slow frame, or a seek, steps over the way between.
                let shown = known.as_ref().map(|known| &known.entry);
                for entry in shown.into_iter().chain([was, is]) {
                    if let Some(SnapValue::Vec3(pos)) = entry.get("pos") {
                        places.push(drawing::axes::point(*pos));
                    }
                }
            } else if known.is_some() {
                continue;
            }
            *known = Some(Known {
                entry: Arc::clone(is),
                moving,
            });
        }
        places
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(tick: i32, chairs: &[&Arc<Snapshot>]) -> Snapshot {
        let chairs = chairs.iter().map(|&chair| Arc::clone(chair)).collect();
        let mut shown = Snapshot::new();
        shown.insert("tick".into(), SnapValue::Int(tick));
        shown.insert("props".into(), SnapValue::Records(Arc::new(chairs)));
        shown
    }

    fn chair(x: f64) -> Arc<Snapshot> {
        let mut chair = Snapshot::new();
        chair.insert("pos".into(), SnapValue::Vec3(sim::Vec3::new(x, 0.0, 0.0)));
        Arc::new(chair)
    }

    #[test]
    fn a_chair_stirs_the_light_as_it_moves_and_once_as_it_comes_to_rest() {
        let (still, from, to) = (chair(5.0), chair(0.0), chair(1.0));
        let before = shown(1, &[&still, &from]);
        let after = shown(2, &[&still, &to]);
        let mut stirred = Stirred::default();
        let mut along = |then: &Snapshot, now: &Snapshot, alpha: f64| {
            let places = stirred.places(then, now, alpha);
            let mut along: Vec<i32> = places.iter().map(|at| at.x as i32).collect();
            along.sort_unstable();
            along.dedup();
            along
        };
        assert!(along(&before, &before, 1.0).is_empty(), "at rest");
        assert_eq!(along(&before, &after, 0.5), [0, 1], "as it moves");
        assert_eq!(along(&before, &after, 0.9), [0, 1]);
        assert_eq!(along(&after, &after, 0.5), [1], "at rest");
        assert!(along(&after, &after, 0.9).is_empty(), "once");
        // Sought elsewhere, or moved within a slow frame: where it was shown, and where it is.
        assert_eq!(along(&before, &before, 0.0), [0, 1]);
    }
}
