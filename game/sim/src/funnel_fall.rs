//! One funnel's fall as a match plays it (§5b.1, SH31): the physics lets it go (SinkTimeline's
//! FunnelFalling) and the schedule places it on the match's ticks — its creak from when it is
//! warned, its fall from when its stays let it go, until it lands a fall's time later along
//! Along, the world's down as it stood in her deck's plane. It lands across a strip: from its
//! foot along that way as long as it stands tall, as wide as it is. What the strip lands on — a
//! roof too light to take it, the railings it crosses — is Surfaces' to say (LandsOn, Crosses,
//! D13); a body in it on its landing tick is knocked down, a rule (Hazards, D12). Match data
//! like the timeline it is read from, never in a snapshot (D5). Ship-local metres (D6).
//!
//! Ported from the C# `FunnelFall.cs`.

use crate::ship_layout::ShipLayout;
use crate::sim_math::SimMath;
use crate::sinking::ship_fitting::ShipFitting;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// One funnel's fall as a match plays it (§5b.1, SH31): the physics lets it go (SinkTimeline's FunnelFalling) and the schedule places it on the match's ticks — its creak from when it is warned, its fall from when its stays let it go, until it lands a fall's time later along Along, the world's down as it stood in her deck's plane. It lands across a strip: from its foot along that way as long as it stands tall, as wide as it is. What the strip lands on — a roof too light to take it, the railings it crosses — is Surfaces' to say (LandsOn, Crosses, D13); a body in it on its landing tick is knocked down, a rule (Hazards, D12). Match data like the timeline it is read from, never in a snapshot (D5). Ship-local metres (D6).
#[derive(Clone, Debug)]
pub struct FunnelFall {
    pub fitting: ShipFitting,
    /// The way it falls, in her deck's plane, x then z: a unit.
    pub along: Vec2,
    /// The ticks its creak begins, its fall begins and it lands.
    pub warned_at: i32,
    pub falls_at: i32,
    pub lands_at: i32,
}

impl FunnelFall {
    /// How far apart, in metres, the strip is sampled along it as Surfaces is asked what lies under it: under the narrowest railing's reach.
    pub const SAMPLE: f64 = 0.1;

    pub fn new(
        funnel: &ShipFitting,
        toward: Vec2,
        warned_tick: i32,
        falls_tick: i32,
        lands_tick: i32,
    ) -> Self {
        FunnelFall {
            fitting: funnel.clone(),
            along: toward,
            warned_at: warned_tick,
            falls_at: falls_tick,
            lands_at: lands_tick,
        }
    }

    /// How far it has fallen at a tick — fractional, as a view reads between ticks — 0 standing, 1 landed.
    pub fn fallen(&self, tick: f64) -> f64 {
        if tick <= self.falls_at as f64 {
            return 0.0;
        }

        if self.lands_at <= self.falls_at {
            return 1.0;
        }

        SimMath::clamp(
            (tick - self.falls_at as f64) / (self.lands_at - self.falls_at) as f64,
            0.0,
            1.0,
        )
    }

    /// Whether a body of a radius, its feet at a point, stands in the strip it lands across: its circle over the strip, its feet within the funnel's reach under its foot — from the deck it stands on down to as far below as it stands tall.
    pub fn covers(&self, feet: Vec3, radius: f64) -> bool {
        let base = self.fitting.base;
        if feet.y > base.y + self.fitting.radius || feet.y < base.y - self.fitting.height {
            return false;
        }

        let off = Vec2::new(feet.x - base.x, feet.z - base.z);
        let reach = off.dot(self.along);
        let aside = SimMath::abs((off.x * self.along.y) - (off.y * self.along.x));
        reach >= -radius
            && reach <= self.fitting.height + radius
            && aside <= self.fitting.radius + radius
    }

    /// The platforms of a layout it crushes as it lands, each once: those of the fitting's crushes that are, as the surfaces answer, the highest surface under its strip somewhere along it, from as high as its top stands.
    pub fn lands_on(&self, layout: &Arc<ShipLayout>, surfaces: &mut Surfaces) -> Vec<String> {
        let mut crushed: Vec<String> = Vec::new();
        if self.fitting.crushes.is_empty() {
            return crushed;
        }

        let base = self.fitting.base;
        let top = base.y + self.fitting.height;
        let count = SimMath::ceil_to_int(self.fitting.height / Self::SAMPLE);
        for at in 1..=count {
            let point = Vec2::new(base.x, base.z)
                + (self.along * (self.fitting.height * at as f64 / count as f64));
            let under = surfaces.landing(Vec3::new(point.x, top, point.y), Surfaces::NONE);
            if under == Surfaces::NONE || under >= layout.platforms.len() as i32 {
                continue;
            }

            let platform_name = &layout.platforms[under as usize].name;
            if self.fitting.crushes.contains(platform_name) && !crushed.contains(platform_name) {
                crushed.push(platform_name.clone());
            }
        }

        crushed
    }

    /// The railings it breaks as it lands, in ascending order: each whose span, standing so high on its deck within the funnel's reach under its foot, the strip crosses coming from its foot, as the surfaces meet a falling body's circle.
    pub fn crosses(&self, surfaces: &mut Surfaces, railing_height: f64) -> Vec<i32> {
        let mut broken: Vec<i32> = Vec::new();
        let base = self.fitting.base;
        let low = Vec3::new(base.x, base.y - self.fitting.height, base.z);
        let came_from = Vec2::new(base.x, base.z);
        let count = SimMath::ceil_to_int(self.fitting.height / Self::SAMPLE);
        for at in 1..=count {
            let point = came_from + (self.along * (self.fitting.height * at as f64 / count as f64));
            let contacts = surfaces.airborne_rail_contacts(
                Vec3::new(point.x, low.y, point.y),
                came_from,
                self.fitting.radius,
                self.fitting.height + self.fitting.radius,
                railing_height,
                None,
            );
            for contact in contacts {
                if contact.railing != -1 && !broken.contains(&contact.railing) {
                    broken.push(contact.railing);
                }
            }
        }

        broken.sort_unstable();
        broken
    }
}
