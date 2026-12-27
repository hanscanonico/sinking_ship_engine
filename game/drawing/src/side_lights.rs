//! Her ports and outside windows as the sea at her side mirrors them (ADR 0168).

use crate::her_measures::BOOT_ABOVE;
use crate::livery::{ShipLivery, PORT_RADIUS};
use crate::{axes, house_windows};
use glam::Vec3;
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};

/// Metres of her side a cabin's lights go by, and the share a curtained one's still throw.
const CABIN: f32 = 7.0;
const CURTAINED: f32 = 0.15;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SideLight {
    /// In her ship space.
    pub at: Vec3,
    /// Square metres of glass.
    pub area: f32,
}

/// Those on her sides; the ones facing fore and aft light no water beside her.
pub fn of(layout: &ShipLayout) -> Vec<SideLight> {
    let Some(structure) = layout.structure.as_deref() else {
        return Vec::new();
    };
    let outside = |o: &&ShipOpening| {
        let out = |j: &String| j == ShipOpening::SEA || j == ShipOpening::SKY;
        o.facing() == 2 && o.joins.iter().any(out)
    };
    let port_area = std::f32::consts::PI * PORT_RADIUS * PORT_RADIUS;
    let mut lights = Vec::new();
    for opening in structure.openings.iter().filter(outside) {
        match opening.kind {
            OpeningKind::Porthole => {
                let ports = house_windows::ports(layout, opening);
                lights.extend(ports.iter().map(|port| SideLight {
                    at: axes::point(port.centre),
                    area: port_area,
                }));
            }
            OpeningKind::Window => lights.push(SideLight {
                at: axes::point(opening.centre),
                area: (opening.size.x * opening.size.y) as f32,
            }),
            _ => {}
        }
    }
    let traced = crate::traced_lights::others(layout);
    lights.extend(traced.iter().map(|light| SideLight {
        at: axes::point(light.centre),
        area: match light.kind {
            OpeningKind::Porthole => port_area,
            _ => (light.size.x * light.size.y) as f32,
        },
    }));
    let told = |o: &ShipOpening| o.kind == OpeningKind::Porthole;
    if !structure.openings.iter().any(told) {
        let boot = (structure.waterline_y + BOOT_ABOVE) as f32;
        for row in &ShipLivery::of(layout).ports {
            for side in [-1, 1] {
                if row.side == 0 || row.side == side {
                    lights.extend(row.ports.iter().map(|&[u, v]| SideLight {
                        at: Vec3::new(u, boot + v, side as f32),
                        area: port_area,
                    }));
                }
            }
        }
    }
    lights.iter_mut().for_each(|light| {
        light.area *= drawn_curtains(light.at);
    });
    lights
}

/// Her cabins are not all as bright: lit alike, their streaks on the sea run into one sheet.
fn drawn_curtains(at: Vec3) -> f32 {
    let cabin = (at.x / CABIN).floor();
    let told = (cabin * 12.9898 + at.z.signum() * 78.233).sin() * 43758.547;
    let share = told - told.floor();
    CURTAINED + (2.0 - 2.0 * CURTAINED) * share * share * 1.5
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lights(ship: &str) -> Vec<SideLight> {
        of(&bots::config(ship, 1, 4).ship)
    }

    #[test]
    fn a_liner_is_lit_all_along_both_sides() {
        let lights = lights("titanic");
        for side in [-1.0, 1.0] {
            let xs = lights
                .iter()
                .filter(|l| l.at.z * side > 0.0)
                .map(|l| l.at.x);
            let (aft, fore) = xs.fold((f32::MAX, f32::MIN), |(a, f), x| (a.min(x), f.max(x)));
            assert!(fore - aft > 180.0, "{aft} to {fore}");
        }
    }

    #[test]
    fn a_freighters_holds_show_no_light() {
        let lights = lights("freighter");
        assert!(lights.iter().any(|l| l.at.x < -60.0), "her engine house");
        assert!(lights.iter().any(|l| l.at.x > 60.0), "her forecastle house");
        assert!(!lights.iter().any(|l| l.at.x.abs() < 60.0), "her holds");
    }
}
