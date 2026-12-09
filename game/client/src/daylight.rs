//! The day let into her rooms through their openings, and their light bounced round them
//! (ADR 0045, `drawing::room_daylight`): each frame the rooms nearest the eye and their openings
//! are set in the world on their piece of her (`Renderer::set_rooms`). A pane is one opening.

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
