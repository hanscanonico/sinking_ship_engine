//! The glass the sinking can break (Unity's `BrokenGlass`; SH31, the Godot game's
//! BrokenGlass): every porthole and window of hers that starts shut and can give way
//! (SinkFailures) has its broken look set down apart over each of its fittings
//! (`port_fittings`, under the opening's name), shown once the pose has the opening given way
//! (`ShipPose::opened` at `GIVEN_WAY`) — the glass gone but for jagged shards round its rim. The
//! water pouring in through it is `InnerPours`'. Presentation only (D5): it reads the pose.
//!
//! **Client glue.** At load, make a `BrokenGlass` over the names of the broken looks the
//! fittings set apart, each hidden. Each frame call `show` with the pose drawn and set each
//! apart's visibility from `is_broken` (or apply only the names `show` returns as changed).
//! `set_staged(true)` shows every pane broken whatever the pose (the capture run's pictures).

use sim::ship_pose::ShipPose;
use sim::sinking::ship_opening::{OpeningKind, OpeningStart, ShipOpening};
use std::collections::{BTreeMap, BTreeSet};

/// What `ShipPose::opened` has for an opening given way: 1 is only leaking.
pub const GIVEN_WAY: i32 = 2;

/// Whether the sinking can break an opening's glass: a porthole or a window, shut as she is
/// built, that can leak or give way.
pub fn breaks(opening: &ShipOpening) -> bool {
    (opening.kind == OpeningKind::Porthole || opening.kind == OpeningKind::Window)
        && opening.starts == OpeningStart::Shut
        && opening.can_fail()
}

pub struct BrokenGlass {
    /// Each opening with a broken look, and whether it is shown now.
    panes: BTreeMap<String, bool>,
    /// The openings shown broken, as the pose last shown had them.
    broken: BTreeSet<String>,
    staged: bool,
    changed: Vec<String>,
}

impl BrokenGlass {
    /// Over the broken looks of her panes by their openings' names, each hidden till shown.
    pub fn new<I: IntoIterator<Item = String>>(panes: I) -> BrokenGlass {
        BrokenGlass {
            panes: panes.into_iter().map(|name| (name, false)).collect(),
            broken: BTreeSet::new(),
            staged: false,
            changed: Vec::new(),
        }
    }

    /// How many openings have a broken look.
    pub fn count(&self) -> usize {
        self.panes.len()
    }

    /// How many are shown broken now.
    pub fn broken(&self) -> usize {
        if self.staged {
            self.panes.len()
        } else {
            self.broken.len()
        }
    }

    pub fn staged(&self) -> bool {
        self.staged
    }

    /// While set, every pane that can break is shown broken whatever the pose has; once let go,
    /// every pane is shown whole until the next pose shown.
    pub fn set_staged(&mut self, value: bool) {
        if value == self.staged {
            return;
        }

        self.staged = value;
        self.broken.clear();
        for shown in self.panes.values_mut() {
            *shown = value;
        }
    }

    /// Whether an opening is shown broken now (staged or by the pose).
    pub fn is_broken(&self, opening: &str) -> bool {
        self.panes.get(opening).copied().unwrap_or(false)
    }

    /// Shows each pane a pose has given way broken, and every other whole: a pose earlier than
    /// the last shown — a replay sought back — mends what it had not yet broken. The openings
    /// whose look changed.
    pub fn show(&mut self, pose: &ShipPose) -> &[String] {
        self.changed.clear();
        if self.staged {
            return &self.changed;
        }

        let given = |name: &str| {
            pose.opened
                .get(name)
                .is_some_and(|&failed| failed >= GIVEN_WAY)
        };
        let mended: Vec<String> = self
            .broken
            .iter()
            .filter(|name| !given(name))
            .cloned()
            .collect();
        for name in mended {
            self.broken.remove(&name);
            if let Some(shown) = self.panes.get_mut(&name) {
                *shown = false;
            }

            self.changed.push(name);
        }

        for (name, &failed) in &pose.opened {
            if failed >= GIVEN_WAY && !self.broken.contains(name) {
                if let Some(shown) = self.panes.get_mut(name) {
                    *shown = true;
                    self.broken.insert(name.clone());
                    self.changed.push(name.clone());
                }
            }
        }

        &self.changed
    }
}
