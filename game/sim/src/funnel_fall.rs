//! Lands across a strip as long as it stood tall; match data, never in a snapshot. Ship metres.

use crate::ship_layout::ShipLayout;
use crate::sim_math::SimMath;
use crate::sinking::ship_fitting::ShipFitting;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct FunnelFall {
    pub fitting: ShipFitting,
    /// A unit in her deck's plane, x then z.
    pub along: Vec2,
    /// Its creak begins.
    pub warned_at: i32,
    pub falls_at: i32,
    pub lands_at: i32,
}

impl FunnelFall {
    /// Metres between samples of the strip: under the narrowest railing's reach.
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

    /// 0 standing, 1 landed; the tick fractional, as a view reads between ticks.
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

    /// Feet within its reach: from the deck it stands on down as far as it stands tall.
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

    /// Its crushes that are the highest surface under its strip somewhere, each once.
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

    /// Ascending; each railing within its reach the strip crosses from its foot, as a body's circle.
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
