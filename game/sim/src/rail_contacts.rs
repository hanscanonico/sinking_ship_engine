//! Surfaces' working of the railings that hold back a body on its feet (Surfaces.RailContacts,
//! D6): standing on a surface, and walking there this tick from where it stood. Surfaces stays
//! the only door: it alone asks these, handing itself in, and they read Surfaces' own lists as
//! Surfaces keeps them, as ObstacleContacts does. A railing holds a body whatever surface it
//! stepped from, on the side it came from (#592). A body reads the railings of the surface it
//! stands on; one that walked onto another this tick reads that one's too, and any railing
//! whose span its centre crossed holds it back on the side its centre came from. On main a body
//! stepping from a landing past a stair's side railing onto the deck the railing belongs to met
//! it there, from the deck's side, and was pushed on out through it.
//!
//! Ported from the C# `RailContacts.cs`.

use crate::geometry2d::Geometry2D;
use crate::plane_shapes::PlaneShapes;
use crate::rect2::Rect2;
use crate::surfaces;
use crate::surfaces::{Contact, Surfaces};
use crate::vec2::Vec2;
use crate::vec3::Vec3;

/// Surfaces' working of the railings that hold back a body on its feet (Surfaces.RailContacts, D6).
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

    /// Every railing that holds back a circle of a radius on its feet that has walked this tick from cameFrom (x/z) to a point, off a surface: those it meets standing on the surface and on the surface it stands over now, within a step — that one's, where both hold it by one railing — and every railing whose span its centre crossed on the way (Crossed), in their stead. One per direction. Made in into when it is given, emptied first.
    ///
    /// Here always a list of its own; `into` is not written to.
    pub fn walked(
        s: &Surfaces,
        ship_point: Vec3,
        came_from: Vec2,
        radius: f64,
        surface: i32,
        step: f64,
        railing_height: f64,
        _into: Option<&[surfaces::Contact]>,
    ) -> Vec<surfaces::Contact> {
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

/// Every railing whose span a centre walking straight from cameFrom (x/z) to a point crosses, its deck no more than a step over the feet nor railingHeight or more under them, as on a stair beside it: each holding a circle of a radius back on the side of its line the centre came from, however far past the line the centre is.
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
