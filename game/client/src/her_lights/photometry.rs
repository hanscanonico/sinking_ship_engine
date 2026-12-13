//! Her lamps' light in one place: their colour, their glass's nits, her mains' share.

use drawing::ship_lamps;
use glam::Vec3;
use shoal_render::{kelvin, lumens_to_candela};
use sim::sinking::ship_power::Power;
use std::f32::consts::PI;

/// Under this share of her mains' light a lamp's glass glows as on her emergency power.
pub const MAINS_DIM: f32 = 0.4;

pub fn lamp_colour() -> Vec3 {
    kelvin(ship_lamps::KELVIN)
}

/// Her lamps' colour off her rooms' lining, as her panes, ports and glow show it.
pub fn lined() -> Vec3 {
    lamp_colour() * drawing::lit_panes::LINING
}

/// A lamp's share of its light on her emergency power.
pub fn emergency_share() -> f32 {
    ship_lamps::EMERGENCY_LUMENS / ship_lamps::LUMENS
}

/// Nits: candelas over `area` square metres of glass.
pub fn nits(lumens: f32, area: f32) -> f32 {
    lumens_to_candela(lumens) / area
}

pub fn disc(radius: f32) -> f32 {
    PI * radius * radius
}

/// A lamp's glass of `area` on her emergency power, then on her generator.
pub fn lamp_glass(area: f32) -> [Vec3; 2] {
    let warm = lamp_colour();
    [
        warm * ship_lamps::EMERGENCY * nits(ship_lamps::EMERGENCY_LUMENS, area),
        warm * nits(ship_lamps::LUMENS, area),
    ]
}

/// No more than her emergency's while her mains sag under MAINS_DIM, none once they are out.
pub fn shown_power(power: Power, mains: f32) -> Power {
    if mains <= 0.0 {
        Power::Dark
    } else if mains < MAINS_DIM {
        power.min(Power::Emergency)
    } else {
        power
    }
}

/// Nits through a port of her shell once the day has gone, as her lit panes'.
pub fn port_glow() -> Vec3 {
    lined() * drawing::lit_panes::NITS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glass_glows_as_her_mains_allow() {
        assert_eq!(shown_power(Power::Main, 1.0), Power::Main);
        assert_eq!(shown_power(Power::Main, 0.3), Power::Emergency);
        assert_eq!(shown_power(Power::Emergency, 0.3), Power::Emergency);
        assert_eq!(shown_power(Power::Main, 0.0), Power::Dark);
        let [emergency, generator] = lamp_glass(disc(0.1));
        assert!(generator.max_element() > 10.0 * emergency.max_element());
        assert!(emergency.x > emergency.y, "red on her emergency power");
        let candela = ship_lamps::LUMENS / (4.0 * PI);
        assert!((nits(ship_lamps::LUMENS, 2.0) - candela / 2.0).abs() < 1e-3);
    }
}
