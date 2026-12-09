//! What her body leaves to the kit's models (Unity's `DrawingWork.Says` and `Furnished`), read
//! off the kit: whether her stairs are drawn by her body (no tread in the kit) or by their
//! models, and her boats, vents, furniture, gear, open decks' fittings and machinery the same.
//! Her body is then drawn with `Bodywork::of(layout, apart, says.stairs, says.boats, says.vents,
//! says.furnished(layout).as_ref(), ..)`.
//!
//! Drawn with the kit and as her body's boxes too, each of them stood twice: her stairs' block-out
//! treads and sheet stringers through the models' treads, and her flights' side rails — the
//! stepped boxes the sim holds a body on a stair with — as white slabs taller than a man down
//! the side of every open stair, a ziggurat of them over her decks seen from outboard; her
//! boats, vents, winches and machinery inside boxes of her house's white or her dark steel.

use crate::fittings::Kit;
use crate::{
    boat_fittings, cabin_fittings, deck_fittings, furniture_fittings, gear_fittings,
    lower_fittings, machinery, machinery_fittings, service_fittings, ship_drawing, stair_fittings,
    vent_fittings,
};
use sim::ship_layout::ShipLayout;
use std::collections::HashSet;
use std::sync::Arc;

/// What a kit has, as her body reads it. Each of `stairs`, `boats` and `vents` is the
/// argument of that name to ShipDrawing::body: her stairs drawn by her body, her boats and her
/// vents left out of it.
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
    /// What a kit has; with none, her body draws it all.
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

    /// The boxes of a layout its models draw, which her body leaves out, by index among her
    /// blockers: her rooms' furniture (with the cabins' upper berths and the baths' pools), her
    /// gear, what stands on her open decks, her machinery and her lower spaces' boxes. None
    /// where the kit draws none of them.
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

        // Sorted indoors or out as her fittings are (Fittings::new's), so the boxes left out
        // are those the models stand in.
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
