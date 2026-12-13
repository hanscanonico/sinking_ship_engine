//! The broken looks of her portholes and windows, shown once the pose has them given way.

use sim::ship_pose::ShipPose;
use sim::sinking::ship_opening::{OpeningKind, OpeningStart, ShipOpening};
use std::collections::BTreeMap;

/// 1 is only leaking.
pub(crate) const GIVEN_WAY: i32 = 2;

pub fn breaks(opening: &ShipOpening) -> bool {
    (opening.kind == OpeningKind::Porthole || opening.kind == OpeningKind::Window)
        && opening.starts == OpeningStart::Shut
        && opening.can_fail()
}

pub struct BrokenGlass {
    /// Whether each is shown broken now.
    panes: BTreeMap<String, bool>,
    broken: usize,
    staged: bool,
    changed: Vec<String>,
    breaking: Vec<String>,
}

impl BrokenGlass {
    pub fn new<I: IntoIterator<Item = String>>(panes: I) -> BrokenGlass {
        BrokenGlass {
            panes: panes.into_iter().map(|name| (name, false)).collect(),
            broken: 0,
            staged: false,
            changed: Vec::new(),
            breaking: Vec::new(),
        }
    }

    pub fn count(&self) -> usize {
        self.panes.len()
    }

    pub fn broken(&self) -> usize {
        if self.staged {
            self.panes.len()
        } else {
            self.broken
        }
    }

    pub fn staged(&self) -> bool {
        self.staged
    }

    /// Once let go, every pane shows whole until the next pose shown.
    pub fn set_staged(&mut self, value: bool) {
        if value == self.staged {
            return;
        }

        self.staged = value;
        self.broken = 0;
        for shown in self.panes.values_mut() {
            *shown = value;
        }
    }

    pub fn is_broken(&self, opening: &str) -> bool {
        self.panes.get(opening).copied().unwrap_or(false)
    }

    /// An earlier pose (a replay sought back) mends; returns those mended, then those broken.
    pub fn show(&mut self, pose: &ShipPose) -> &[String] {
        self.changed.clear();
        if self.staged {
            return &self.changed;
        }

        self.breaking.clear();
        for (name, shown) in &mut self.panes {
            let given = pose
                .opened
                .get(name)
                .is_some_and(|&failed| failed >= GIVEN_WAY);
            if given == *shown {
                continue;
            }

            *shown = given;
            if given {
                self.broken += 1;
                self.breaking.push(name.clone());
            } else {
                self.broken -= 1;
                self.changed.push(name.clone());
            }
        }

        self.changed.append(&mut self.breaking);
        &self.changed
    }
}
