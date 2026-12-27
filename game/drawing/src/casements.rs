//! Her halls' windows seen from inside, each drawn once before the lights of her side it covers.

use crate::casement_places::{
    Casement, Look, ARCHED, CASEMENT, CURTAINS, DEEP, GLASS_UNDER, GLASS_WIDE, LEADED, STAINED,
    STAINED_THROUGH,
};
use crate::fittings::{Coats, Fittings, Pane as Daylit};
use crate::paint::Finish;
use crate::port_parts::{self, PROUD, WINDOW_BROKEN};
use crate::room_style::{self, Style};
use crate::stands::{cross, stand_scaled};
use crate::{axes, broken_glass, room_lining};
use glam::Vec3 as GVec3;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::sinking::ship_opening::ShipOpening;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::BTreeMap;
use std::sync::Arc;

const PARTS: [&str; 6] = [CASEMENT, CURTAINS, ARCHED, LEADED, STAINED[0], STAINED[1]];

/// What the open air sees of a hall's window, as her builders' profile draws each room's.
fn outer_of(room: &ShipRoom, look: Look) -> Option<&'static str> {
    match (look, room_style::style_of(room)) {
        (Look::Arched, _) | (_, Style::Reading) => Some(port_parts::ARCH),
        (Look::Stained, _) | (Look::Curtained, Style::Lounge) => Some(port_parts::TALL),
        _ => None,
    }
}

/// What a window hung in a hall stands before.
#[derive(Default)]
struct Behind {
    glazed: Option<Finish>,
    /// Of its lights' glass, where the day shines through it.
    area: f64,
    lights: Vec<ShipOpening>,
}

/// Her halls' windows as `port_fittings` comes to the lights behind each.
pub(crate) struct Hung {
    casements: Vec<Casement>,
    behind: BTreeMap<usize, Behind>,
}

impl Hung {
    /// None hung where a door's leaf lies open over one, or the kit lacks them.
    pub(crate) fn of(fittings: &Fittings) -> Hung {
        let mut casements = Vec::new();
        if PARTS.iter().all(|part| fittings.kit().has(part)) {
            let survey = Arc::clone(fittings.survey());
            let indoors = fittings.indoors();
            let indoors = indoors.as_ref().map(|i| &**i as &dyn Fn(GVec3) -> bool);
            casements.extend_from_slice(survey.casements(indoors));
        }
        casements.retain(|each| {
            let half = each.look.reach().half * each.wide;
            let (normal, face) = (each.normal(), Vec2::new(each.centre.x, each.centre.z));
            let across = Vec2::new(normal.y, -normal.x);
            let corner = face - across * half;
            let area = sim::rect2::Rect2::new(corner, Vec2::ZERO)
                .expand(face + across * half + normal * DEEP);
            !fittings.leaves().iter().any(|leaf| {
                each.centre.y > leaf.sill
                    && each.centre.y < leaf.sill + crate::door_fittings::TALLEST
                    && leaf.lies.intersects(area, false)
            })
        });
        Hung {
            casements,
            behind: BTreeMap::new(),
        }
    }

    /// Whether a light at a point of a wall's face is behind one, which then shows its day.
    pub(crate) fn takes(
        &mut self,
        light: &ShipOpening,
        face: Vec3,
        looks: Vec3,
        glazed: Option<Finish>,
    ) -> bool {
        let covering = |each: &Casement| each.covers(face, looks);
        let Some(at) = self.casements.iter().position(covering) else {
            return false;
        };
        let behind = self.behind.entry(at).or_default();
        behind.glazed = behind.glazed.or(glazed);
        if glazed.is_some() {
            behind.area += light.size.x.max(light.size.z) * light.size.y;
        }
        if !behind.lights.iter().any(|other| other.name == light.name) {
            behind.lights.push(light.clone());
        }
        true
    }

    /// What stands outside before a light one hangs behind, by a point of the wall's inner face.
    pub(crate) fn outer(
        &self,
        layout: &ShipLayout,
        face: Vec3,
        looks: Vec3,
    ) -> Option<&'static str> {
        let each = self
            .casements
            .iter()
            .find(|each| each.covers(face, looks))?;
        outer_of(&layout.rooms[each.room], each.look)
    }

    pub(crate) fn draw(self, fittings: &mut Fittings) {
        for (at, behind) in self.behind {
            draw(fittings, &self.casements[at], &behind);
        }
    }
}

fn draw(fittings: &mut Fittings, casement: &Casement, behind: &Behind) {
    let normal = casement.normal();
    let outward = axes::point_of(normal.x, 0.0, normal.y);
    let at = axes::point(casement.centre) + outward * PROUD;
    let across = cross(outward, GVec3::Y);
    let look = casement.look;
    let (wide, high) = (casement.wide as f32, casement.high as f32);
    let place = stand_scaled(at, across, outward, GVec3::Y, GVec3::new(wide, 1.0, high));
    let wood = room_lining::wood_of(&fittings.layout().rooms[casement.room]);
    // Obscured glass, the lamps between it and the ports lit through dinner.
    let leaded = (look == Look::Leaded).then_some(Finish::Milk);
    fittings.add_coated(
        look.part(casement.nth),
        place,
        true,
        Coats {
            painted: Some(wood.unwrap_or(Finish::White)),
            glazed: behind.glazed.map(|day| leaded.unwrap_or(day)),
            ..Coats::default()
        },
    );
    if look == Look::Curtained {
        fittings.add(CURTAINS, place, true);
    }
    let wide = GLASS_WIDE as f32 * wide;
    let tall = look.glass_high() as f32 * high;
    let up = GVec3::Y * (tall * 0.5 - GLASS_UNDER as f32 * high);
    let shards = GVec3::new(wide / port_parts::WIDE, 1.0, tall / port_parts::HIGH);
    let shards = stand_scaled(at + up, across, outward, GVec3::Y, shards);
    for light in &behind.lights {
        broken_glass::broken(fittings, light, WINDOW_BROKEN, shards, true);
    }
    if behind.glazed.is_some() {
        // Leaded glass lets in what the ports behind it do.
        let through = match look {
            Look::Leaded => behind.area as f32 / wide,
            Look::Stained => tall * STAINED_THROUGH,
            _ => tall,
        };
        fittings.daylit.push(Daylit {
            at: at + up,
            inward: outward,
            wide,
            high: through.min(tall),
        });
    }
}
