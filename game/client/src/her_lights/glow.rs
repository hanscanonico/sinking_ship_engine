//! Her lit ports and lamps seen from without at night, as one line of light (ADR 0042, 0099).

use crate::photometry;
use drawing::dusk;
use glam::{Mat4, Vec3};
use shoal_render::Lighting;
use sim::ship_layout::ShipLayout;

/// Metres over her decks' mean height: about her ports' middles over their floors.
const ABOVE_DECK: f32 = 1.2;

/// Metres over the sea her glow's line must stand to glow at all.
pub const OVER_SEA: f32 = 0.2;

/// In her ship space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlowLine {
    pub aft: Vec3,
    pub fore: Vec3,
    /// Deck area a metre of her length carries, square metres.
    pub floor: f32,
}

impl GlowLine {
    /// At her decks' area-weighted mean height plus ABOVE_DECK.
    pub fn of(layout: &ShipLayout) -> Option<GlowLine> {
        let mut weight = 0.0;
        let mut height = 0.0;
        let (mut aft, mut fore) = (f64::MAX, f64::MIN);
        for p in &layout.platforms {
            let area = p.area.size.x * p.area.size.y;
            weight += area;
            height += area * p.height;
            aft = aft.min(p.area.position.x);
            fore = fore.max(p.area.end().x);
        }
        if weight <= 0.0 || fore <= aft {
            return None;
        }
        let y = (height / weight) as f32 + ABOVE_DECK;
        Some(GlowLine {
            aft: Vec3::new(aft as f32, y, 0.0),
            fore: Vec3::new(fore as f32, y, 0.0),
            floor: (weight / (fore - aft)) as f32,
        })
    }

    /// Her share of the Titanic's light a metre: her deck a metre over `dusk::GLOW_FLOOR`.
    pub fn share(&self) -> f32 {
        (self.floor / dusk::GLOW_FLOOR).min(1.0)
    }

    /// Each end on the piece of her it lies on (`piece`, by x), cut where it goes under the sea.
    pub fn placed(&self, piece: impl Fn(f32) -> Mat4) -> Option<(Vec3, Vec3)> {
        let a = piece(self.aft.x).transform_point3(self.aft);
        let b = piece(self.fore.x).transform_point3(self.fore);
        match (a.y > OVER_SEA, b.y > OVER_SEA) {
            (true, true) => Some((a, b)),
            (false, false) => None,
            (true, false) => Some((a, a + (b - a) * ((a.y - OVER_SEA) / (a.y - b.y)))),
            (false, true) => Some((b + (a - b) * ((b.y - OVER_SEA) / (b.y - a.y)), b)),
        }
    }
}

/// Her long glow at night, in the world: no line once it is under the sea or her lamps are out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glow {
    pub line: Option<(Vec3, Vec3)>,
    pub lumens: Vec3,
}

impl Glow {
    /// `lit`: the share of her lamps that burn and their mains' light together.
    pub fn of(line: Option<(Vec3, Vec3)>, lit: f32) -> Glow {
        let dark = Glow {
            line: None,
            lumens: Vec3::ZERO,
        };
        let Some((from, to)) = line else {
            return dark;
        };
        let length = from.distance(to);
        if lit <= 0.0 || length <= 0.0 {
            return dark;
        }
        Glow {
            line: Some((from, to)),
            lumens: photometry::lined() * (dusk::GLOW_LUMENS * length * lit),
        }
    }

    pub fn lights(&self, light: &mut Lighting) {
        light.glow = Vec3::ZERO;
        if let Some((from, to)) = self.line {
            light.glow_from = from;
            light.glow_to = to;
            light.glow_radius = dusk::GLOW_REACH;
            light.glow = self.lumens;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn her_glow_runs_her_length_over_her_decks_and_is_cut_at_the_sea() {
        let layout = bots::config("titanic", 1, 4).ship.clone();
        let line = GlowLine::of(&layout).expect("her decks");
        let ends = layout
            .platforms
            .iter()
            .map(|p| (p.area.position.x, p.area.end().x));
        let (aft, fore) = ends.fold((f64::MAX, f64::MIN), |(a, f), (x, end)| {
            (a.min(x), f.max(end))
        });
        let length = (fore - aft) as f32;
        assert!((line.fore.x - line.aft.x - length).abs() < 1e-3);
        // Her ship space has its own zero: afloat, she is lifted by her waterline's depth.
        let lift = -crate::waterline::waterline(&layout);
        assert!(line.aft.y + lift > ABOVE_DECK, "over her decks");
        let resting = Mat4::from_translation(Vec3::Y * lift);
        let afloat = line.placed(|_| resting).expect("afloat");
        assert_eq!(
            afloat,
            (line.aft + Vec3::Y * lift, line.fore + Vec3::Y * lift)
        );
        let down =
            |x: f32| Mat4::from_translation(Vec3::Y * (lift - 60.0 * (x - line.aft.x) / length));
        let (a, b) = line.placed(down).expect("her stern still out");
        assert!((b.y - OVER_SEA).abs() < 1e-3 && a.y > OVER_SEA, "{a} {b}");
        assert_eq!(
            line.placed(|_| Mat4::from_translation(Vec3::Y * (lift - 100.0))),
            None
        );

        assert_eq!(line.share(), 1.0, "the Titanic's own light");
        let tug = GlowLine::of(&bots::config("tug", 1, 4).ship).expect("her decks");
        assert!((0.05..0.12).contains(&tug.share()), "{}", tug.share());

        let mut light = Lighting::default();
        Glow::of(Some(afloat), 1.0).lights(&mut light);
        let lumens = light.glow.x.max(light.glow.y).max(light.glow.z);
        assert!(lumens > dusk::GLOW_LUMENS * length * 0.5, "{lumens}");
        assert_eq!(light.glow_from, afloat.0);
        Glow::of(Some(afloat), 0.0).lights(&mut light);
        assert_eq!(light.glow, Vec3::ZERO, "dark once her lamps are out");
    }
}
