//! Her lifts' cars and shafts as light boxes of their own, lit through their gates (ADR 0392).

use crate::lift_look::{self, Shaft, CEILING};
use crate::room_daylight::{lining_albedo, ShownOpening, ShownRoom};
use crate::room_lining;
use glam::Vec3;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;

pub(crate) struct LiftLight {
    /// Its number among her lifts.
    lift: usize,
    shaft: Shaft,
    /// The room's box before each landing's gate.
    before: Vec<Option<usize>>,
}

impl LiftLight {
    pub fn all(layout: &ShipLayout, box_at: impl Fn(Vec3) -> Option<usize>) -> Vec<LiftLight> {
        let shafts = lift_look::shafts(layout).into_iter().enumerate();
        shafts
            .filter_map(|(lift, shaft)| {
                let shaft = shaft?;
                let before = |landing| {
                    let [corner, along, up] = shaft.gateway(landing);
                    box_at(corner + 0.5 * (along + up) + shaft.outward * 0.5)
                };
                Some(LiftLight {
                    lift,
                    before: (0..shaft.landings.len()).map(before).collect(),
                    shaft,
                })
            })
            .collect()
    }

    pub fn holds(&self, at: sim::vec3::Vec3) -> bool {
        self.shaft.holds(at)
    }

    pub fn distance(&self, eye: Vec3) -> f32 {
        let (min, max) = self.shaft.stretch(self.shaft.foot, self.shaft.head);
        (min - eye).max(eye - max).max(Vec3::ZERO).length()
    }

    /// Its pit's floor.
    pub fn foot(&self) -> f32 {
        self.shaft.foot as f32
    }

    /// Its car's size, inside.
    pub fn size(&self) -> Vec3 {
        let (min, max) = self.shaft.stretch(0.0, CEILING);
        max - min
    }

    /// One gate's, square metres.
    pub fn gate_area(&self) -> f32 {
        let [_, along, up] = self.shaft.gateway(0);
        along.cross(up).length()
    }

    /// Each gate a room stands before: that room's box, the landing, the gate's middle.
    pub fn ways(&self) -> impl Iterator<Item = (usize, usize, Vec3)> + '_ {
        (self.before.iter().enumerate()).filter_map(|(landing, &before)| {
            let [corner, along, up] = self.shaft.gateway(landing);
            Some((before?, landing, corner + 0.5 * (along + up)))
        })
    }

    /// The share of light, and of sound, a landing's gate lets through as it stands.
    pub fn lets(&self, pose: &ShipPose, landing: usize) -> f32 {
        let shut = (pose.lifts.get(self.lift)).map_or(1.0, |car| car.gate_shut(landing) as f32);
        1.0 + (self.shaft.make.lets - 1.0) * shut
    }

    /// Its car's, then its shaft's round it: the lit pass takes the first that holds a face.
    pub fn boxes(&self, pose: &ShipPose) -> [ShownRoom; 2] {
        let shaft = &self.shaft;
        let floor = (pose.lifts.get(self.lift)).map_or(shaft.landings[0], |car| car.floor);
        let boxed = |(min, max): (Vec3, Vec3), albedo: f32| ShownRoom {
            min,
            max,
            albedo,
            apart: true,
        };
        let (min, max) = shaft.stretch(shaft.foot, shaft.head);
        [
            boxed(shaft.stretch(floor, floor + CEILING), shaft.make.albedo),
            boxed((min, max), lining_albedo(&room_lining::SHAFT, min, max)),
        ]
    }

    /// Each landing's light through its gate, into the car stood there (`at`) or the shaft after it.
    pub fn gates(
        &self,
        pose: &ShipPose,
        at: usize,
        shown_as: impl Fn(usize) -> Option<usize>,
    ) -> Vec<ShownOpening> {
        let stood = pose.lifts.get(self.lift).and_then(|car| car.landing);
        (self.before.iter().enumerate())
            .filter_map(|(landing, &before)| {
                let [corner, along, up] = self.shaft.gateway(landing);
                Some(ShownOpening {
                    room: if stood == Some(landing) { at } else { at + 1 },
                    corner,
                    along,
                    up,
                    beyond: Some(shown_as(before?)?),
                    through: self.lets(pose, landing),
                    blend: 0.0,
                })
            })
            .collect()
    }
}
