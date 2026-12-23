//! A railing in an oak-lined hall drawn as a balustrade: oak rail, newels, iron grilles.

use crate::axes;
use crate::mesh_builder::MeshBuilder;
use crate::paint::ShipPaint;
use crate::public_fittings::{self, Style};
use glam::Vec3;
use sim::ship_layout::ShipLayout;
use sim::ship_railing::ShipRailing;
use sim::ship_room::ShipRoom;
use std::f32::consts::TAU;

/// A newel's side, how far it stands over the rail, its cap and its plinth.
const NEWEL: f32 = 0.11;
const NEWEL_OVER: f32 = 0.08;
const CAP: f32 = 0.15;
const CAP_THICK: f32 = 0.03;
const PLINTH: f32 = 0.14;
const PLINTH_HIGH: f32 = 0.12;

/// The handrail's cap and the neck under it.
const RAIL_WIDE: f32 = 0.09;
const RAIL_THICK: f32 = 0.04;
const NECK_WIDE: f32 = 0.055;
const NECK_THICK: f32 = 0.03;

/// An iron bar's side, and the bottom bar's height over the deck.
const BAR: f32 = 0.016;
const FOOT: f32 = 0.09;

/// A grille's bay, about: an oval between two uprights, a gilt boss at its middle.
const BAY: f32 = 0.42;
const OVAL_STEPS: usize = 16;
const BOSS: f32 = 0.075;
const COLLAR: f32 = 0.03;
/// Of the oval's half height, from its middle.
const COLLAR_AT: f32 = 0.62;

/// How near a room's floor a railing's deck lies to stand in it.
const ON_FLOOR: f64 = 0.3;
const ROOM_SLACK: f64 = 0.2;

pub fn is_one(layout: &ShipLayout, railing: &ShipRailing) -> bool {
    rooms_of(layout, railing).any(|room| {
        matches!(
            public_fittings::style_named(&room.name),
            Style::Landing | Style::Entrance
        )
    })
}

/// The rooms a railing stands in: none for one on her open decks.
pub(crate) fn rooms_of<'a>(
    layout: &'a ShipLayout,
    railing: &ShipRailing,
) -> impl Iterator<Item = &'a ShipRoom> {
    let deck = layout.platforms[railing.platform as usize].height;
    let middle = (railing.from + railing.to) * 0.5;
    layout.rooms.iter().filter(move |room| {
        (room.floor_height - deck).abs() < ON_FLOOR && room.area.grow(ROOM_SLACK).has_point(middle)
    })
}

pub fn draw(mesh: &mut MeshBuilder, layout: &ShipLayout, index: usize, railing_height: f64) {
    let railing = &layout.railings[index];
    let deck = layout.platforms[railing.platform as usize].height;
    let from = axes::point_of(railing.from.x, deck, railing.from.y);
    let to = axes::point_of(railing.to.x, deck, railing.to.y);
    let length = (to - from).length();
    if length < 1e-4 {
        return;
    }
    let along = (to - from) / length;
    let up = Vec3::Y;
    let across = along.cross(up);
    let high = railing_height as f32;
    let oak = ShipPaint::Joinery.index();
    let iron = ShipPaint::Steel.index();
    let gilt = ShipPaint::Gilt.index();
    let boxed = |mesh: &mut MeshBuilder, paint, middle: Vec3, long: f32, wide: f32, tall: f32| {
        mesh.block(
            paint,
            middle,
            across * (wide * 0.5),
            up * (tall * 0.5),
            along * (long * 0.5),
        );
    };

    let newel = high + NEWEL_OVER;
    for end in [from, to] {
        boxed(mesh, oak, end + up * (newel * 0.5), NEWEL, NEWEL, newel);
        boxed(
            mesh,
            oak,
            end + up * (PLINTH_HIGH * 0.5),
            PLINTH,
            PLINTH,
            PLINTH_HIGH,
        );
        boxed(
            mesh,
            oak,
            end + up * (newel + CAP_THICK * 0.5),
            CAP,
            CAP,
            CAP_THICK,
        );
    }

    let inner = length - NEWEL;
    if inner < BAR * 4.0 {
        return;
    }
    let middle = (from + to) * 0.5;
    let rail = high - RAIL_THICK * 0.5;
    boxed(mesh, oak, middle + up * rail, inner, RAIL_WIDE, RAIL_THICK);
    let top = high - RAIL_THICK - NECK_THICK;
    let neck = top + NECK_THICK * 0.5;
    boxed(mesh, oak, middle + up * neck, inner, NECK_WIDE, NECK_THICK);
    for bar in [top - BAR * 0.5, FOOT + BAR * 0.5] {
        boxed(mesh, iron, middle + up * bar, inner, BAR * 1.5, BAR);
    }

    let (low, head) = (FOOT + BAR, top - BAR);
    let (waist, tall) = ((low + head) * 0.5, (head - low) * 0.5);
    let bays = ((inner / BAY).round() as usize).max(1);
    let bay = inner / bays as f32;
    let start = from + along * (NEWEL * 0.5) + up * waist;
    for at in 0..bays {
        if at > 0 {
            let upright = start + along * (bay * at as f32);
            boxed(mesh, iron, upright, BAR, BAR, tall * 2.0);
        }
        let centre = start + along * (bay * (at as f32 + 0.5));
        let wide = bay * 0.5 - BAR;
        let on = |step: usize| {
            let angle = step as f32 * TAU / OVAL_STEPS as f32;
            centre + along * (angle.cos() * wide) + up * (angle.sin() * tall)
        };
        for step in 0..OVAL_STEPS {
            mesh.rod(iron, on(step), on(step + 1), BAR * 0.85, 5);
        }
        boxed(mesh, iron, centre, BAR * 0.8, BAR * 0.8, tall * 2.0);
        let half = BOSS * 0.5;
        mesh.block(
            gilt,
            centre,
            across * (BAR * 0.75),
            (up + along).normalize() * half,
            (up - along).normalize() * half,
        );
        for side in [-1.0, 1.0] {
            let collar = centre + up * (side * tall * COLLAR_AT);
            boxed(mesh, gilt, collar, COLLAR, COLLAR, COLLAR);
        }
    }
}
