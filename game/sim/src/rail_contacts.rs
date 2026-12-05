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
//! Ported from the C# `RailContacts.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::surfaces;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;

/// Surfaces' working of the railings that hold back a body on its feet (Surfaces.RailContacts, D6): standing on a surface, and walking there this tick from where it stood. Surfaces stays the only door: it alone asks these, handing itself in, and they read Surfaces' own lists as Surfaces keeps them, as ObstacleContacts does. A railing holds a body whatever surface it stepped from, on the side it came from (#592). A body reads the railings of the surface it stands on; one that walked onto another this tick reads that one's too, and any railing whose span its centre crossed holds it back on the side its centre came from. On main a body stepping from a landing past a stair's side railing onto the deck the railing belongs to met it there, from the deck's side, and was pushed on out through it.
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
        contacts: &[surfaces::Contact],
    ) {
        todo!()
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
        todo!()
    }

    /// Every railing that holds back a circle of a radius on its feet that has walked this tick from cameFrom (x/z) to a point, off a surface: those it meets standing on the surface and on the surface it stands over now, within a step — that one's, where both hold it by one railing — and every railing whose span its centre crossed on the way (Crossed), in their stead. One per direction. Made in into when it is given, emptied first.
    /// C# defaults: into = null.
    pub fn walked(
        s: &mut Surfaces,
        ship_point: Vec3,
        came_from: Vec2,
        radius: f64,
        surface: i32,
        step: f64,
        railing_height: f64,
        into: Option<&[surfaces::Contact]>,
    ) -> Vec<surfaces::Contact> {
        todo!()
    }
}
