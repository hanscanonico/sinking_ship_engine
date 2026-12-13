//! What her body leaves to the kit's models; drawn by both, each would stand twice.

use crate::fittings::Kit;
use crate::{
    boat_fittings, cabin_fittings, deck_fittings, furniture_fittings, gear_fittings,
    lower_fittings, machinery, machinery_fittings, service_fittings, ship_drawing, stair_fittings,
    vent_fittings,
};
use sim::ship_layout::ShipLayout;
use std::collections::HashSet;
use std::sync::Arc;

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
        let has = |part: &str| kit.is_some_and(|kit| kit.has(part));
        KitSays {
            kit: kit.is_some(),
            stairs: !has(stair_fittings::TREAD),
            boats: has(boat_fittings::BOAT) && has(boat_fittings::DAVIT),
            vents: kit.is_some_and(vent_fittings::has),
            furniture: kit.is_some_and(furniture_fittings::has),
            gear: kit.is_some_and(gear_fittings::has),
            decks: kit.is_some_and(deck_fittings::has),
            machinery: kit
                .is_some_and(|kit| machinery_fittings::has(kit) && lower_fittings::has(kit)),
        }
    }

    /// Blocker indices the models draw and her body leaves out; None where the kit draws none.
    pub fn furnished(&self, layout: &Arc<ShipLayout>) -> Option<HashSet<usize>> {
        if !self.furniture && !self.gear && !self.decks && !self.machinery {
            return None;
        }

        let mut found = HashSet::new();
        let survey = crate::survey::Survey::new(layout);
        if self.furniture {
            found.extend(
                furniture_fittings::furnished(layout)
                    .into_iter()
                    .enumerate()
                    .filter_map(|(index, furnished)| furnished.then_some(index)),
            );
            found.extend(cabin_fittings::drawn(&survey));
            found.extend(service_fittings::drawn(&survey));
        }

        if self.gear {
            found.extend(gear_fittings::drawn(layout));
        }

        // Sorted indoors or out as Fittings::new sorts, so the boxes left out are the models'.
        let indoors = (self.decks || self.machinery)
            .then(|| ship_drawing::indoors(layout))
            .flatten();
        let indoors = indoors
            .as_deref()
            .map(|indoors| indoors as &dyn Fn(glam::Vec3) -> bool);
        if self.decks {
            found.extend(deck_fittings::drawn(layout, indoors));
        }

        if self.machinery {
            found.extend(machinery::drawn(layout, indoors));
            found.extend(lower_fittings::drawn(layout, survey.kinds()));
        }

        Some(found)
    }
}
