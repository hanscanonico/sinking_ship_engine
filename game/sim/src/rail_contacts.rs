//! Surfaces' working of the railings that hold back a body on its feet. A railing holds a body
//! on the side it came from, whatever surface it stepped from: one whose span the body's
//! centre crossed this tick holds it too.

use crate::geometry2d::Geometry2D;
use crate::plane_shapes::PlaneShapes;
use crate::rect2::Rect2;
use crate::surfaces;
use crate::surfaces::{Contact, RailBody, Surfaces};
use crate::vec2::Vec2;
use crate::vec3::Vec3;

/// Surfaces' working of the railings that hold back a body on its feet (Surfaces.RailContacts).
pub struct RailContacts;

impl RailContacts {
    /// Into the contacts, every railing that holds back a circle of a radius on its feet on a surface, centred on a point, as Surfaces.RailContacts reads them before taking them one per direction.
    pub fn standing(
        s: &Surfaces,
        surface: i32,
        ship_point: Vec3,
        radius: f64,
        step: f64,
        railing_height: f64,
        contacts: &mut Vec<surfaces::Contact>,
    ) {
        stand(
            s,
            surface,
            ship_point,
            radius,
            step,
            railing_height,
            Some(contacts),
        );
    }

    /// Whether any railing holds back that circle standing there: what Standing finds is not none, asked no further than the first.
    pub fn any_standing(
        s: &Surfaces,
        surface: i32,
        ship_point: Vec3,
        radius: f64,
        step: f64,
        railing_height: f64,
    ) -> bool {
        stand(s, surface, ship_point, radius, step, railing_height, None)
    }

    /// Every railing holding back a circle on its feet that walked this tick from `came_from` to a
    /// point: those of the surface it stood on and the one it stands over now, and any whose span
    /// its centre crossed. One per direction.
    pub fn walked(
        s: &Surfaces,
        body: &RailBody,
        came_from: Vec2,
        _into: Option<&[surfaces::Contact]>,
    ) -> Vec<surfaces::Contact> {
        let RailBody {
            ship_point,
            radius,
            surface,
            step,
            railing_height,
        } = *body;
        let mut contacts = crossed(s, came_from, ship_point, radius, step, railing_height);
        let mut held: Vec<i32> = contacts.iter().map(|contact| contact.railing).collect();
        let now = s.under(ship_point, step, Surfaces::NONE);
        let ons: &[i32] = if now != surface {
            &[now, surface]
        } else {
            &[surface]
        };
        for &on in ons {
            let mut met = Vec::new();
            Self::standing(s, on, ship_point, radius, step, railing_height, &mut met);
            for contact in &met {
                if !held.contains(&contact.railing) {
                    contacts.push(contact.clone());
                }
            }

            for contact in &met {
                held.push(contact.railing);
            }
        }

        PlaneShapes::deepest_per_direction(contacts)
    }
}

/// Standing's working, into contacts; with none to fill, whether one holds it.
fn stand(
    s: &Surfaces,
    surface: i32,
    ship_point: Vec3,
    radius: f64,
    step: f64,
    railing_height: f64,
    mut contacts: Option<&mut Vec<Contact>>,
) -> bool {
    let point = Vec2::new(ship_point.x, ship_point.z);
    if s.is_ramp(surface) {
        let box_ = Rect2::new(
            point - Vec2::new(radius, radius),
            Vec2::new(radius, radius) * 2.0,
        );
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
            let deck = s.platforms[railing.platform as usize].height;
            if deck > feet + step || feet >= deck + railing_height {
                continue;
            }

            let side = (middle - railing.from).dot(s.rail_normals[index as usize]);
            if let Some(contact) = s.rail_contact(index, point, radius, side < 0.0) {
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

        if let Some(contact) = s.rail_contact(index, point, radius, false) {
            let Some(contacts) = contacts.as_deref_mut() else {
                return true;
            };

            contacts.push(contact);
        }
    }

    false
}

/// Every railing whose span a centre walking straight from `came_from` to a point crosses, its
/// deck within reach of the feet: each holds the circle back on the side it came from.
fn crossed(
    s: &Surfaces,
    came_from: Vec2,
    ship_point: Vec3,
    radius: f64,
    step: f64,
    railing_height: f64,
) -> Vec<Contact> {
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
        let deck = s.platforms[railing.platform as usize].height;
        if deck > feet + step || feet >= deck + railing_height {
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
        let depth = radius - (point - railing.from).dot(normal);
        contacts.push(Contact::new(normal, depth, index));
    }

    contacts
}
