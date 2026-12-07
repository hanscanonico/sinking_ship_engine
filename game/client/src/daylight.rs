//! The day let into her rooms through their openings, and their own light bounced round them
//! (ADR 0045; `drawing::room_daylight`, its client glue): each frame the rooms nearest the eye
//! and their openings open at her pose, each room's box and each opening's rectangle set in the
//! world on the piece of her the room is on (`Renderer::set_rooms`). Shoal lights a face inside
//! her by them in place of the sky's dimmed irradiance: what each opening sends it, the sky
//! through it or the next room's lining, and its room's lining's radiosity from all that comes
//! in (the sky, the sun through what faces it, its lamps). This replaces the spot a pane stood
//! at (ADR 0034's `WindowDaylight` glue): a pane is one opening among the rest.

use drawing::fittings::Pane;
use drawing::room_daylight::RoomDaylight;
use glam::Mat4;
use shoal_render::{Aperture, Beyond, Camera, Renderer, RoomLight};
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use std::sync::Arc;

pub struct Daylight {
    rooms: RoomDaylight,
}

impl Daylight {
    pub fn new(layout: &Arc<ShipLayout>, panes: Vec<Pane>) -> Self {
        Self {
            rooms: RoomDaylight::new(layout, panes),
        }
    }

    /// How many rooms and openings she has.
    pub fn count(&self) -> (usize, usize) {
        (self.rooms.boxes().len(), self.rooms.openings().len())
    }

    /// This frame's rooms and openings, `ship` her matrix as drawn, `piece` the matrix of the
    /// piece of her at a length along her.
    pub fn lights(
        &self,
        pose: &ShipPose,
        ship: Mat4,
        piece: impl Fn(f32) -> Mat4,
        camera: &Camera,
    ) -> (Vec<RoomLight>, Vec<Aperture>) {
        let eye = ship.inverse().transform_point3(camera.position);
        let (shown, openings) = self.rooms.show(pose, eye);
        let on: Vec<Mat4> = shown
            .iter()
            .map(|room| piece((room.min.x + room.max.x) * 0.5))
            .collect();
        let rooms = shown
            .iter()
            .zip(&on)
            .map(|(room, on)| RoomLight {
                place: *on * Mat4::from_translation((room.min + room.max) * 0.5),
                half: (room.max - room.min) * 0.5,
                albedo: room.albedo,
            })
            .collect();
        let apertures = openings
            .iter()
            .map(|opening| {
                let on = on[opening.room];
                Aperture {
                    room: opening.room,
                    corner: on.transform_point3(opening.corner),
                    along: on.transform_vector3(opening.along),
                    up: on.transform_vector3(opening.up),
                    beyond: opening.beyond.map_or(Beyond::Open, Beyond::Room),
                    through: opening.through,
                }
            })
            .collect();
        (rooms, apertures)
    }
}

/// None: no rooms lit (no match shown).
pub fn none(r: &mut Renderer) {
    r.set_rooms(&[], &[]);
}
