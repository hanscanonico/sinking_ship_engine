//! What a family of fittings takes from her body.

use crate::mesh_builder::IndoorsFn;
use crate::part_kit::Kit;
use crate::survey::Survey;
use sim::ship_layout::ShipLayout;
use std::cell::OnceCell;
use std::sync::Arc;

/// What her body draws as boxes until the kit's models draw it (ADR 0027).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyPart {
    Stairs,
    Boats,
    Vents,
    Furniture,
    Gear,
    Decks,
    Machinery,
}

/// What a family takes from her body once the kit has its models (ADR 0141).
#[derive(Clone, Copy)]
pub struct Takes {
    pub part: BodyPart,
    /// None where the family never holds the part back, only adds to what is left out.
    pub has: Option<fn(&dyn Kit) -> bool>,
    pub drawn: Option<fn(&Blockers) -> Vec<usize>>,
}

/// What a family's `drawn` reads to say which of her blockers its models stand in.
pub struct Blockers<'a> {
    pub layout: &'a Arc<ShipLayout>,
    pub survey: &'a Survey,
    indoors: OnceCell<Option<IndoorsFn>>,
}

impl<'a> Blockers<'a> {
    pub(crate) fn new(layout: &'a Arc<ShipLayout>, survey: &'a Survey) -> Blockers<'a> {
        Blockers {
            layout,
            survey,
            indoors: OnceCell::new(),
        }
    }

    /// Sorted indoors or out as Fittings::new sorts, so the boxes left out are the models'.
    pub fn indoors(&self) -> Option<&dyn Fn(glam::Vec3) -> bool> {
        self.indoors
            .get_or_init(|| crate::sorting::indoors(self.layout))
            .as_deref()
            .map(|indoors| indoors as &dyn Fn(glam::Vec3) -> bool)
    }
}
