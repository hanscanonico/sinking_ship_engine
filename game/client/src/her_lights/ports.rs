//! What glows as her ports are lit (ADR 0043): her shell's livery and the finishes behind ports.

use super::{photometry, Emission};
use drawing::paint::Finish;
use glam::Vec3;
use shoal_render::MaterialHandle;
use sim::sinking::ship_power::Power;

/// A change of `ports_lit` too small to rewrite her shell's materials for.
pub const PORTS_SETTLED: f32 = 0.01;

/// Against a lit port of her shell (`photometry::port_glow`).
pub const CURTAINED_GLOW: f32 = 0.35;
pub const BLIND_GLOW: f32 = 0.9;

/// A filament lamp in a well glass, lit.
pub const DECK_LAMP_NITS: f32 = 2500.0;

/// A dome's milk glass, the lamps over it lit.
pub const DOME_NITS: f32 = 60.0;

/// Stained glass, the lamps behind it lit: the smoking room's glowed after dark.
pub const STAINED_NITS: f32 = 45.0;

/// A small lamp's silk shade, its bulb lit under it.
pub const SHADE_NITS: f32 = 70.0;

/// Glow lit (linear RGB, nits); emission is `ports_lit` times it.
pub fn with_her_ports() -> [(Finish, Vec3); 8] {
    let port = photometry::port_glow();
    let filament = photometry::lamp_colour();
    let stained = |tint: Vec3| filament * tint * STAINED_NITS;
    [
        (Finish::Curtained, port * CURTAINED_GLOW),
        (Finish::Blind, port * BLIND_GLOW),
        (Finish::DeckLamp, filament * DECK_LAMP_NITS),
        (Finish::Milk, filament * DOME_NITS),
        (Finish::PaleGlass, stained(Vec3::new(1.0, 0.86, 0.58))),
        (Finish::AmberGlass, stained(Vec3::new(1.0, 0.36, 0.06))),
        (Finish::SeaGlass, stained(Vec3::new(0.10, 0.42, 0.52))),
        (
            Finish::RoseSilk,
            filament * Vec3::new(1.0, 0.42, 0.4) * SHADE_NITS,
        ),
    ]
}

/// As `lit_panes::glow`, on the share of her cells lit (`lit` empty: all of them).
pub fn ports_lit(sun_degrees: f32, lit: &[u8]) -> f32 {
    let day = drawing::window_daylight::nits(sun_degrees);
    let dark = drawing::lit_panes::glow(day) / drawing::lit_panes::NITS;
    let share = if lit.is_empty() {
        1.0
    } else {
        let emergency = photometry::emergency_share();
        lit.iter()
            .map(|&power| match Power::from_i32(power as i32) {
                Some(Power::Main) => 1.0,
                Some(Power::Emergency) => emergency,
                _ => 0.0,
            })
            .sum::<f32>()
            / lit.len() as f32
    };
    dark * share
}

pub struct Ports {
    /// Her shell's paints, `ShipPaint::Hull` and `HullBottom`: their livery block is lit.
    shell: [MaterialHandle; 2],
    /// `KitGpu::lit_with_her_ports`.
    behind: Vec<(MaterialHandle, Vec3)>,
    /// Below zero before any.
    written: f32,
    dark: [f32; 2],
}

impl Ports {
    pub fn new(shell: [MaterialHandle; 2], behind: Vec<(MaterialHandle, Vec3)>) -> Ports {
        Ports {
            shell,
            behind,
            written: -1.0,
            dark: [0.0; 2],
        }
    }

    /// Written again only past PORTS_SETTLED, or as other metres along her are `dark`.
    pub fn lit(&mut self, lit: f32, dark: [f32; 2]) -> Vec<Emission> {
        if (lit - self.written).abs() < PORTS_SETTLED && dark == self.dark {
            return Vec::new();
        }
        (self.written, self.dark) = (lit, dark);
        let shell = self
            .shell
            .iter()
            .map(|&paint| Emission::Ports(paint, lit, dark));
        let behind = self
            .behind
            .iter()
            .map(|&(material, glow)| Emission::Glow(material, glow * lit));
        shell.chain(behind).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn her_ports_glow_at_night_as_her_lamps_are_lit() {
        assert_eq!(ports_lit(40.0, &[]), 0.0);
        let night = ports_lit(-20.0, &[]);
        assert!((night - 1.0).abs() < 1e-6, "{night}");
        assert!((ports_lit(-20.0, &[2, 0]) - 0.5).abs() < 1e-6);
        let emergency = ports_lit(-20.0, &[1]);
        assert!(emergency > 0.0 && emergency < 0.5);
    }

    #[test]
    fn what_glows_behind_her_ports_is_dark_by_day_and_warm_lit() {
        for (finish, glow) in with_her_ports() {
            assert!(glow.min_element() > 0.0, "{finish:?}");
            assert_eq!(glow.x > glow.z, finish != Finish::SeaGlass, "{finish:?}");
        }
        let mut ports = Ports::new(
            [
                MaterialHandle::placeholder(1),
                MaterialHandle::placeholder(2),
            ],
            vec![(MaterialHandle::placeholder(3), Vec3::ONE)],
        );
        let whole = [0.0; 2];
        let lit = ports.lit(0.0, whole);
        assert_eq!(lit.len(), 3, "written at once, dark");
        assert!(matches!(lit[2], Emission::Glow(_, glow) if glow == Vec3::ZERO));
        assert!(ports.lit(0.005, whole).is_empty(), "settled");
        assert!(matches!(
            ports.lit(1.0, whole)[0],
            Emission::Ports(_, 1.0, _)
        ));
        let failed = ports.lit(1.0, [-20.0, 4.0]);
        assert!(
            matches!(failed[0], Emission::Ports(_, _, [-20.0, 4.0])),
            "a stretch out"
        );
        assert!(ports.lit(1.0, [-20.0, 4.0]).is_empty(), "settled");
    }
}
