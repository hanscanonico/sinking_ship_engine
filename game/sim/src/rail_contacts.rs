//! A railing holds a body on the side it came from: one its centre crossed this tick too.

use crate::geometry2d::Geometry2D;
use crate::plane_shapes::PlaneShapes;
use crate::rect2::Rect2;
use crate::surfaces;
use crate::surfaces::{Contact, RailBody, RailReach, Surfaces};
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use crate::ShipRailing;

pub struct RailContacts;

impl RailContacts {
    /// All of them as it stands on `on`, before Surfaces.RailContacts takes one per direction.
    pub fn standing(
        s: &Surfaces,
        body: &RailBody,
        on: i32,
        came: Vec2,
        contacts: &mut Vec<surfaces::Contact>,
    ) {
        stand(
            s,
            on,
            body.ship_point,
            Reach {
                round: body.radius,
                half: Vec2::ZERO,
                bevel: body.bevel,
                came,
            },
            body.step,
            body.railing_height,
            Some(contacts),
        );
    }

    /// As `standing`, of a box of inner half `half`.
    pub fn standing_wide(
        s: &Surfaces,
        body: &RailBody,
        half: Vec2,
        contacts: &mut Vec<surfaces::Contact>,
    ) {
        stand(
            s,
            body.surface,
            body.ship_point,
            Reach {
                round: body.radius,
                half,
                bevel: body.bevel,
                came: Vec2::INF,
            },
            body.step,
            body.railing_height,
            Some(contacts),
        );
    }

    /// Stops at the first.
    pub fn any_standing(
        s: &Surfaces,
        surface: i32,
        ship_point: Vec3,
        radius: f64,
        step: f64,
        railing_height: f64,
    ) -> bool {
        let round = Reach {
            round: radius,
            half: Vec2::ZERO,
            bevel: 0.0,
            came: Vec2::INF,
        };
        stand(s, surface, ship_point, round, step, railing_height, None)
    }

    /// Those of the surfaces it left and stands over, and any its centre crossed; one per direction.
    pub fn walked(
        s: &Surfaces,
        body: &RailBody,
        came_from: Vec2,
        _into: Option<&[surfaces::Contact]>,
    ) -> Vec<surfaces::Contact> {
        let RailBody {
            ship_point,
            surface,
            step,
            near,
            ..
        } = *body;
        let mut contacts = crossed(s, came_from, body);
        let mut held: Vec<i32> = contacts.iter().map(|contact| contact.railing).collect();
        let now = s.under(ship_point, step, Surfaces::NONE);
        let ons: &[i32] = if now != surface {
            &[now, surface]
        } else {
            &[surface]
        };
        for &on in ons {
            let mut met = Vec::new();
            Self::standing(s, body, on, came_from, &mut met);
            for contact in &met {
                if !held.contains(&contact.railing) {
                    contacts.push(contact.clone());
                }
            }

            for contact in &met {
                held.push(contact.railing);
            }
        }

        if near {
            others(s, body, came_from, &held, &mut contacts);
        }

        PlaneShapes::deepest_per_direction(contacts)
    }
}

/// Railings at its height not yet holding it, whichever platform's: each from the side it is on.
fn others(s: &Surfaces, body: &RailBody, came: Vec2, held: &[i32], contacts: &mut Vec<Contact>) {
    let point = Vec2::new(body.ship_point.x, body.ship_point.z);
    let feet = body.ship_point.y;
    let out = Vec2::new(body.radius, body.radius);
    let box_ = Rect2::new(point - out, out * 2.0);
    let rails = s
        .rail_grid
        .near_shared(box_, feet - body.railing_height, feet + body.step);
    for &index in rails.iter() {
        if s.rail_gone[index as usize] == 1 || held.contains(&index) {
            continue;
        }

        let railing = &s.railings[index as usize];
        let deck = s.platforms[railing.platform as usize].height;
        if deck > feet + body.step || feet >= deck + body.railing_height {
            continue;
        }

        let side = (point - railing.from).dot(s.rail_normals[index as usize]);
        let reach = RailReach {
            radius: body.radius,
            bevel: body.bevel,
            came,
        };
        contacts.extend(s.rail_contact(index, point, reach, side < 0.0));
    }
}

/// A circle's radius about a box's inner half; `bevel` and `came` as `RailReach`'s.
#[derive(Clone, Copy)]
struct Reach {
    round: f64,
    half: Vec2,
    bevel: f64,
    came: Vec2,
}

/// With no contacts to fill, whether one holds it.
fn stand(
    s: &Surfaces,
    surface: i32,
    ship_point: Vec3,
    Reach {
        round,
        half,
        bevel,
        came,
    }: Reach,
    step: f64,
    railing_height: f64,
    mut contacts: Option<&mut Vec<Contact>>,
) -> bool {
    let point = Vec2::new(ship_point.x, ship_point.z);
    // A box meets a rail by its reach square to the rail; a circle's is its radius.
    let reach = |index: i32| {
        let across = Surfaces::reach_across(half, s.rail_normals[index as usize]);
        RailReach {
            radius: round + across,
            bevel,
            came,
        }
    };
    if s.is_ramp(surface) {
        let out = Vec2::new(round, round) + half;
        let box_ = Rect2::new(point - out, out * 2.0);
        let feet = ship_point.y;
        let middle = s.areas[surface as usize].get_center();
        let near = s
            .rail_grid
            .near_shared(box_, feet - railing_height, feet + step);
        for &index in near.iter() {
            if s.rail_gone[index as usize] == 1 {
                continue;
            }

            let railing = &s.railings[index as usize];
            if !stands_beside(s, railing, (feet, step, railing_height)) {
                continue;
            }

            let side = (middle - railing.from).dot(s.rail_normals[index as usize]);
            if let Some(contact) = s.rail_contact(index, point, reach(index), side < 0.0) {
                let Some(contacts) = contacts.as_deref_mut() else {
                    return true;
                };

                contacts.push(contact);
            }
        }

        return false;
    }

    if surface < 0 || surface >= s.platform_count() {
        return false;
    }

    for &index in &s.platform_rails[surface as usize] {
        if s.rail_gone[index as usize] == 1 {
            continue;
        }

        if let Some(contact) = s.rail_contact(index, point, reach(index), false) {
            let Some(contacts) = contacts.as_deref_mut() else {
                return true;
            };

            contacts.push(contact);
        }
    }

    false
}

/// Each railing crossed holds the circle back on the side it came from.
fn crossed(s: &Surfaces, came_from: Vec2, body: &RailBody) -> Vec<Contact> {
    let RailBody {
        ship_point,
        radius,
        step,
        railing_height,
        bevel,
        ..
    } = *body;
    let mut contacts = Vec::new();
    let point = Vec2::new(ship_point.x, ship_point.z);
    if point == came_from {
        return contacts;
    }

    let feet = ship_point.y;
    let mut met: Vec<i32> = Vec::new();
    let along = s
        .rail_grid
        .along_shared(came_from, point, feet - railing_height, feet + step);
    for &index in along.iter() {
        if s.rail_gone[index as usize] == 1 || met.contains(&index) {
            continue;
        }

        met.push(index);
        let railing = &s.railings[index as usize];
        if !stands_beside(s, railing, (feet, step, railing_height)) {
            continue;
        }

        let normal_onto = s.rail_normals[index as usize];
        let was = (came_from - railing.from).dot(normal_onto);
        if was == 0.0 {
            continue;
        }

        if !Geometry2D::segment_intersects_segment(came_from, point, railing.from, railing.to) {
            continue;
        }

        let normal = if was > 0.0 { normal_onto } else { -normal_onto };
        let reach = RailReach {
            radius,
            bevel,
            came: came_from,
        };
        let depth = s.rail_reach(index, point, reach) - (point - railing.from).dot(normal);
        contacts.push(Contact::new(normal, depth, index));
    }

    contacts
}

/// Whether a railing `high` over its deck is at a body's height, its feet able to rise `step`.
#[inline]
fn stands_beside(s: &Surfaces, railing: &ShipRailing, (feet, step, high): (f64, f64, f64)) -> bool {
    let deck = s.platforms[railing.platform as usize].height;
    deck <= feet + step && feet < deck + high
}
