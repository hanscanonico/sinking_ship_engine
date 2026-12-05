//! Surfaces' working of what holds a body back in the deck plane (Surfaces.ObstacleContacts,
//! D6). Surfaces stays the only door: it alone asks this, handing itself in, and this reads
//! Surfaces' own lists as Surfaces keeps them, holding nothing of its own. (In the Godot game
//! it is an object that also keeps the mirror of a Surfaces in the game's extension, made the
//! first time it is asked for and told of every change Surfaces.honour() makes — native() and
//! honoured(); with no extension there is nothing to keep, and its GDScript working is these
//! functions.)
//!
//! Ported from the C# `ObstacleContacts.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::surfaces;
use crate::surfaces::Surfaces;
use crate::vec3::Vec3;

/// Surfaces' working of what holds a body back in the deck plane (Surfaces.ObstacleContacts, D6). Surfaces stays the only door: it alone asks this, handing itself in, and this reads Surfaces' own lists as Surfaces keeps them, holding nothing of its own. (In the Godot game it is an object that also keeps the mirror of a Surfaces in the game's extension, made the first time it is asked for and told of every change Surfaces.honour() makes — native() and honoured(); with no extension there is nothing to keep, and its GDScript working is these functions.)
pub struct ObstacleContacts;

impl ObstacleContacts {
    /// Surfaces.ObstacleContacts of a Surfaces: made in into when it is given, emptied first, else in a list of its own.
    /// C# defaults: into = null.
    pub fn contacts(
        surfaces: &Surfaces,
        ship_point: Vec3,
        radius: f64,
        body_height: f64,
        step: f64,
        except_prop: i32,
        crawl_height: f64,
        crawl_reach: f64,
        there: bool,
        into: Option<&[surfaces::Contact]>,
    ) -> Vec<surfaces::Contact> {
        todo!()
    }

    /// Whether anything holds the body back at all: Contacts(...).Count != 0, to the last case, with nothing made and asked no further than the first that must.
    pub fn any(
        surfaces: &Surfaces,
        ship_point: Vec3,
        radius: f64,
        body_height: f64,
        step: f64,
        except_prop: i32,
        crawl_height: f64,
        crawl_reach: f64,
        there: bool,
    ) -> bool {
        todo!()
    }
}
