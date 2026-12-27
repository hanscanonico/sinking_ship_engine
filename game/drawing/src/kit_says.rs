//! What her body leaves to the kit's models; drawn by both, each would stand twice.

use crate::body_parts::{Blockers, BodyPart, Takes};
use crate::drawn_apart::DrawnApart;
use crate::part_kit::Kit;
use crate::ship_drawing::BodyScope;
use crate::ship_fittings;
use crate::survey::Survey;
use sim::ship_layout::ShipLayout;
use std::collections::HashSet;
use std::sync::Arc;

fn takers(part: BodyPart) -> impl Iterator<Item = Takes> {
    ship_fittings::every()
        .filter_map(|family| family.takes)
        .filter(move |takes| takes.part == part)
}

/// Every family taking the part has its models, and one at least holds it back.
fn kit_draws(kit: &dyn Kit, part: BodyPart) -> bool {
    let mut held = false;
    for has in takers(part).filter_map(|takes| takes.has) {
        if !has(kit) {
            return false;
        }
        held = true;
    }
    held
}

/// `stairs`, `boats` and `vents` are ShipDrawing::body's arguments of those names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KitSays {
    pub kit: bool,
    pub stairs: bool,
    pub boats: bool,
    pub vents: bool,
    pub furniture: bool,
    pub gear: bool,
    pub decks: bool,
    pub machinery: bool,
}

impl KitSays {
    /// With no kit, her body draws it all.
    pub fn of(kit: Option<&dyn Kit>) -> KitSays {
        let draws = |part| kit.is_some_and(|kit| kit_draws(kit, part));
        KitSays {
            kit: kit.is_some(),
            stairs: !draws(BodyPart::Stairs),
            boats: draws(BodyPart::Boats),
            vents: draws(BodyPart::Vents),
            furniture: draws(BodyPart::Furniture),
            gear: draws(BodyPart::Gear),
            decks: draws(BodyPart::Decks),
            machinery: draws(BodyPart::Machinery),
        }
    }

    /// What of her, or of a piece of her, her body still draws.
    pub fn scope<'a>(
        &self,
        apart: Option<&'a DrawnApart>,
        furnished: Option<&'a HashSet<usize>>,
    ) -> BodyScope<'a> {
        BodyScope {
            apart,
            stairs: self.stairs,
            boats: self.boats,
            vents: self.vents,
            furnished,
        }
    }

    pub fn leaves(&self, part: BodyPart) -> bool {
        match part {
            BodyPart::Stairs => !self.stairs,
            BodyPart::Boats => self.boats,
            BodyPart::Vents => self.vents,
            BodyPart::Furniture => self.furniture,
            BodyPart::Gear => self.gear,
            BodyPart::Decks => self.decks,
            BodyPart::Machinery => self.machinery,
        }
    }

    /// Blocker indices the models draw and her body leaves out; None where the kit draws none.
    pub fn furnished(&self, layout: &Arc<ShipLayout>) -> Option<HashSet<usize>> {
        let drawn: Vec<fn(&Blockers) -> Vec<usize>> = ship_fittings::every()
            .filter_map(|family| family.takes)
            .filter(|takes| self.leaves(takes.part))
            .filter_map(|takes| takes.drawn)
            .collect();
        if drawn.is_empty() {
            return None;
        }
        let survey = Survey::new(layout);
        let blockers = Blockers::new(layout, &survey);
        Some(drawn.iter().flat_map(|drawn| drawn(&blockers)).collect())
    }
}
