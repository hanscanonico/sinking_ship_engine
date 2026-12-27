//! The broken looks of her portholes and windows, shown once the pose has them given way.

use crate::fittings::Fittings;
use glam::Mat4;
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

/// Set down apart under its opening's name, for BrokenGlass.
pub(crate) fn broken(
    fittings: &mut Fittings,
    opening: &ShipOpening,
    part: &'static str,
    place: Mat4,
    inside: bool,
) {
    if breaks(opening) && fittings.kit().has(part) {
        fittings.apart(&opening.name).add(part, place, inside);
    }
}
