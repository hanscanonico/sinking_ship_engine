//! The poles her flags fly from.

use crate::deck_light_places::is_helm;
use crate::end_deck::{span, EndDeck};
use crate::ship_looks::{self, Trade};
use crate::{axes, her_walls, house_windows, masts};
use glam::Vec3 as GVec3;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;

pub const STAFF_TALL: f64 = 2.6;
pub const MAST_TALL: f64 = 4.2;
pub const YARD_UP: f64 = 3.1;
pub const YARD_HALF: f64 = 1.3;

/// A pole flags fly from: its foot, the way it leans, and its size over its model's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pole {
    pub foot: GVec3,
    pub up: GVec3,
    pub size: f32,
}

impl Pole {
    /// `up` in the model's metres.
    pub fn at(&self, up: f64) -> GVec3 {
        self.foot + self.up * (up as f32 * self.size)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Poles {
    pub ensign: Option<Pole>,
    pub jack: Option<Pole>,
    /// On her wheelhouse, where she has no mast to hoist a signal on.
    pub signal: Option<Pole>,
}

/// Aft from upright, degrees.
pub(crate) const RAKE: f64 = 12.0;

/// In from her deck's end.
pub(crate) const STAFF_IN: f64 = 0.22;

/// A staff grows with her: the model's on a tug of 25 m, twice that on a liner.
fn staff_size(layout: &ShipLayout) -> f32 {
    let (low, high) = span(layout);
    ((high - low) as f32 / 110.0).clamp(0.85, 2.1)
}

pub fn poles(layout: &ShipLayout, indoors: Option<&dyn Fn(GVec3) -> bool>) -> Poles {
    if ship_looks::of(&layout.resource_name).trade == Trade::None {
        return Poles::default();
    }
    let size = staff_size(layout);
    let staff = |toward: f64| {
        let deck = EndDeck::of(layout, indoors, toward)?;
        let end = deck.end(toward);
        let x = end - toward * STAFF_IN;
        let (port, starboard) = deck.across(x)?;
        let rake = RAKE.to_radians();
        let lean = toward * rake.sin();
        Some(Pole {
            foot: axes::point_of(x, deck.height, (port + starboard) * 0.5),
            up: axes::point_of(lean, rake.cos(), 0.0),
            size,
        })
    };
    let masted = !masts::masts(layout).is_empty();
    Poles {
        ensign: staff(-1.0),
        // A bowsprit stands where a sailing ship's jack would.
        jack: (!masts::under_sail(layout)).then(|| staff(1.0)).flatten(),
        signal: helm_roof(layout).filter(|_| !masted).map(|roof| Pole {
            foot: axes::point_of(
                roof.area.position.x + roof.area.size.x * 0.3,
                roof.top,
                roof.area.get_center().y,
            ),
            up: GVec3::Y,
            size: 1.0,
        }),
    }
}

/// How high the walls round a room stand, where she has any.
pub(crate) fn walls_top(layout: &ShipLayout, room: &ShipRoom) -> Option<f64> {
    let round = room.area.grow(0.4);
    layout
        .blockers
        .iter()
        .filter(|b| {
            her_walls::is_wall(b)
                && (b.bottom - room.floor_height).abs() < 0.1
                && round.encloses(b.area)
        })
        .map(|b| b.top)
        .max_by(f64::total_cmp)
}

pub(crate) fn helm_roof(layout: &ShipLayout) -> Option<Roof> {
    let helm = layout.rooms.iter().find(|room| is_helm(layout, room))?;
    Some(Roof {
        area: helm.area,
        top: walls_top(layout, helm)? + house_windows::ROOF_THICK as f64,
    })
}

pub(crate) struct Roof {
    pub(crate) area: Rect2,
    pub(crate) top: f64,
}
