//! Her funnels' smoke, each puff a function of the time alone (ADR 0162).

use crate::axes;
use crate::sail_rig;
use crate::ship_looks::{self, Trade};
use crate::spars;
use crate::sprites::{wind, Sprite, SpriteLook};
use glam::{Vec2, Vec3};
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_fitting::FittingKind;

#[derive(Clone, Debug, PartialEq)]
pub struct Plume {
    /// In her ship space.
    pub mouth: Vec3,
    pub radius: f32,
    /// The fitting that falls (`ShipPose::falls`), where hers does.
    pub funnel: Option<String>,
}

/// Seconds a puff lasts, and between two from one funnel.
pub const LIFE: f32 = 8.0;
const PITCH: f32 = 0.22;
/// How much longer it is seen for each m/s she steams at, laid out behind her.
const TRAILS: f32 = 0.09;
/// Metres it climbs for each it is laid behind her.
const LOFTS: f32 = 0.11;
/// Metres a second the wind carries it at, once it has it.
pub const DRIFT: f32 = 3.6;
const CARRIED_IN: f32 = 1.4;
const RISEN_IN: f32 = 2.4;
const THICKEST: f32 = 0.62;
/// Linear: coal smoke at the mouth, and thinned out.
const DARK: Vec3 = Vec3::new(0.055, 0.05, 0.046);
const PALE: Vec3 = Vec3::new(0.24, 0.235, 0.23);
/// A puff starts as wide as this many of its funnel's radii.
const WIDE: f32 = 2.6;

/// The Titanic's aftermost funnel drew no boilers, only her galleys' air.
const DRAWING: usize = 3;

pub fn plumes(layout: &ShipLayout) -> Vec<Plume> {
    let trade = ship_looks::of(&layout.resource_name).trade;
    if trade == Trade::None {
        return Vec::new();
    }
    let fittings = layout.structure.as_ref().map(|s| s.fittings.as_slice());
    let mut plumes: Vec<Plume> = layout
        .blockers
        .iter()
        .filter(|b| b.shape == BlockerShape::Cylinder && sail_rig::is_funnel(layout, b))
        .map(|funnel| Plume {
            mouth: spars::funnel(layout, funnel).map_or(
                axes::point_of(funnel.centre.x, funnel.top, funnel.centre.y),
                |drawn| axes::point(drawn.axis.at(drawn.top)),
            ),
            radius: funnel.radius as f32,
            funnel: fittings
                .unwrap_or_default()
                .iter()
                .find(|f| f.kind == FittingKind::Funnel && (f.base.x - funnel.centre.x).abs() < 0.5)
                .map(|f| f.name.clone()),
        })
        .collect();
    plumes.sort_by(|a, b| b.mouth.x.total_cmp(&a.mouth.x));
    if trade == Trade::Liner {
        plumes.truncate(DRAWING);
    }
    plumes
}

/// Billows a side of their picture, and its pixels a side.
pub const BILLOWS: u32 = 2;
pub const PICTURE_SIZE: usize = 256;

fn lattice(x: i32, y: i32, stream: u32) -> f32 {
    crate::maths::unit(stream, (x as i64) << 16 ^ (y as i64 & 0xffff)) as f32
}

fn noise(p: Vec2, stream: u32) -> f32 {
    let (cell, within) = (p.floor(), p.fract_gl());
    let s = within * within * (Vec2::splat(3.0) - 2.0 * within);
    let at = |x: i32, y: i32| lattice(cell.x as i32 + x, cell.y as i32 + y, stream);
    let row = |y: i32| at(0, y) + (at(1, y) - at(0, y)) * s.x;
    row(0) + (row(1) - row(0)) * s.y
}

pub(crate) fn billowed(p: Vec2, stream: u32) -> f32 {
    (0..4).fold(0.0, |sum, octave| {
        let scale = (1 << octave) as f32;
        sum + (noise(p * scale, stream + octave) - 0.5) / scale
    })
}

/// Straight alpha, sRGB: round heads of smoke, ragged at their edges, shaded in their folds.
pub fn picture() -> Vec<[u8; 4]> {
    let tile = PICTURE_SIZE / BILLOWS as usize;
    let mut pixels = Vec::with_capacity(PICTURE_SIZE * PICTURE_SIZE);
    for y in 0..PICTURE_SIZE {
        for x in 0..PICTURE_SIZE {
            let stream = 31 + 8 * (y / tile * BILLOWS as usize + x / tile) as u32;
            let within = Vec2::new((x % tile) as f32 + 0.5, (y % tile) as f32 + 0.5);
            let p = within / tile as f32 * 2.0 - 1.0;
            let off = p.length() + 0.42 * billowed(p * 2.6, stream);
            let there = ((0.86 - off) / 0.62).clamp(0.0, 1.0);
            let edge = ((1.0 - p.length()) / 0.12).clamp(0.0, 1.0);
            let alpha = there * there * (3.0 - 2.0 * there) * edge;
            let fold = (0.84 + 0.42 * billowed(p * 4.0 + 7.0, stream + 4)).clamp(0.5, 1.0);
            let byte = |v: f32| (v * 255.0).round() as u8;
            pixels.push([byte(fold), byte(fold), byte(fold), byte(alpha)]);
        }
    }
    pixels
}

fn eased(seconds: f32, over: f32) -> f32 {
    seconds - over * (1.0 - (-seconds / over).exp())
}

/// In [0, 1), the same for a puff however often it is drawn.
fn share(puff: i64, stream: u32) -> f32 {
    crate::maths::unit(stream, puff) as f32
}

impl Plume {
    /// Its puffs from its `mouth` in the world; `past` is the wind her own way makes, m/s.
    pub fn puffs(
        &self,
        mouth: Vec3,
        past: Vec3,
        (seconds, strength): (f32, f32),
        out: &mut Vec<Sprite>,
    ) {
        if strength <= 0.01 {
            return;
        }
        let latest = (seconds / PITCH).floor() as i64;
        let blown = wind() * DRIFT + past;
        let life = LIFE * (1.0 + past.length() * TRAILS);
        let draught = 1.3 + 0.9 * self.radius;
        for puff in latest - (life / PITCH) as i64..=latest {
            let age = seconds - puff as f32 * PITCH;
            if !(0.0..life).contains(&age) {
                continue;
            }
            let part = |stream: u32| share(puff, stream) * 2.0 - 1.0;
            let lively = 1.0 + 0.25 * part(1);
            let rise = draught * lively * RISEN_IN * (1.0 - (-age / RISEN_IN).exp())
                + LOFTS * past.length() * age;
            let strays = Vec3::new(part(2), 0.6 * part(3), part(4)) * self.radius.max(0.5);
            let gone = age / life;
            let at = mouth
                + Vec3::Y * rise
                + blown * (1.0 + 0.07 * part(1)) * eased(age, CARRIED_IN)
                + strays * (0.25 + 1.6 * gone);
            let size = self.radius * WIDE + age * (0.42 + 0.34 * self.radius) * lively;
            let there = (age / 0.35).min(1.0) * (1.0 - gone).powf(1.4);
            out.push(Sprite {
                at,
                size,
                rotation: part(5) * std::f32::consts::PI + 0.12 * part(6) * age,
                colour: DARK
                    .lerp(PALE, gone.sqrt())
                    .extend(THICKEST * there * strength),
                fade: 1.0,
                look: SpriteLook::Smoke,
                stretch: None,
                lying: None,
                frame: Some((share(puff, 7) * (BILLOWS * BILLOWS) as f32) as u32),
                inside: false,
            });
        }
    }
}

/// How hard her fires draw, easing to what they are asked over a few seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draught(f32);

impl Default for Draught {
    fn default() -> Draught {
        Draught(1.0)
    }
}

impl Draught {
    const OUT_IN: f32 = 6.0;
    const FELLED_IN: f32 = 1.5;

    /// At once where no time passes, as in a still; sooner once its funnel is `down`.
    pub fn step(&mut self, seconds: f32, lit: bool, down: bool) -> f32 {
        let wanted = if lit && !down { 1.0 } else { 0.0 };
        let most = match seconds {
            0.0 => 1.0,
            _ if down => seconds / Self::FELLED_IN,
            _ => seconds / Self::OUT_IN,
        };
        self.0 += (wanted - self.0).clamp(-most, most);
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plume() -> Plume {
        Plume {
            mouth: Vec3::ZERO,
            radius: 0.6,
            funnel: None,
        }
    }

    #[test]
    fn a_plume_rises_and_goes_down_the_wind_growing() {
        let mut puffs = Vec::new();
        plume().puffs(Vec3::ZERO, Vec3::ZERO, (100.0, 1.0), &mut puffs);
        assert!(puffs.len() > 20 && puffs.len() < 45, "{}", puffs.len());
        let far = |s: &Sprite| s.at.dot(wind());
        let (young, old) = puffs.iter().fold((&puffs[0], &puffs[0]), |(a, b), s| {
            (
                if far(s) < far(a) { s } else { a },
                if far(s) > far(b) { s } else { b },
            )
        });
        assert!(far(old) > 15.0 && old.at.y > 2.0, "{:?}", old.at);
        assert!(old.size > 2.0 * young.size);
        assert!(puffs
            .iter()
            .all(|s| s.colour.w <= THICKEST && s.frame < Some(BILLOWS * BILLOWS)));
    }

    #[test]
    fn at_her_full_way_it_is_laid_out_far_astern() {
        let past = Vec3::NEG_X * 11.4;
        let mut puffs = Vec::new();
        plume().puffs(Vec3::ZERO, past, (100.0, 1.0), &mut puffs);
        let oldest = puffs.first().expect("puffs in the air");
        assert!(oldest.at.x < -100.0, "{}", oldest.at);
        // One may drift past the next, never past the eighth after it.
        let leads = |run: &[Sprite]| run[0].at.x < run[8].at.x;
        assert!(puffs.windows(9).all(leads), "in their order astern");
    }

    #[test]
    fn a_puff_moves_smoothly_from_frame_to_frame() {
        let (mut then, mut now) = (Vec::new(), Vec::new());
        plume().puffs(Vec3::ZERO, Vec3::ZERO, (50.0, 1.0), &mut then);
        plume().puffs(Vec3::ZERO, Vec3::ZERO, (50.016, 1.0), &mut now);
        let moved = then
            .iter()
            .filter(|s| now.iter().any(|n| n.at.distance(s.at) < 0.15))
            .count();
        assert!(moved + 1 >= then.len(), "{moved} of {}", then.len());
    }

    #[test]
    fn a_billow_is_thick_in_its_middle_and_clear_at_its_tiles_edge() {
        let picture = picture();
        let tile = PICTURE_SIZE / BILLOWS as usize;
        for billow in 0..(BILLOWS * BILLOWS) as usize {
            let corner = billow / 2 * tile * PICTURE_SIZE + billow % 2 * tile;
            let alpha = |x: usize, y: usize| picture[corner + y * PICTURE_SIZE + x][3];
            assert!(alpha(tile / 2, tile / 2) > 160, "billow {billow}");
            for k in 0..tile {
                assert!(alpha(k, 0) < 8 && alpha(0, k) < 8, "billow {billow}");
            }
        }
    }

    #[test]
    fn her_fires_out_the_smoke_thins_to_none() {
        let mut draught = Draught::default();
        assert!(draught.step(1.0, false, false) > 0.5);
        for _ in 0..10 {
            draught.step(1.0, false, false);
        }
        assert_eq!(draught.step(1.0, false, false), 0.0);
        assert_eq!(draught.step(0.0, true, false), 1.0, "a still");
        draught.step(1.0, true, true);
        assert_eq!(draught.step(1.0, true, true), 0.0, "its funnel down");
        let mut puffs = Vec::new();
        plume().puffs(Vec3::ZERO, Vec3::ZERO, (9.0, 0.0), &mut puffs);
        assert!(puffs.is_empty());
    }
}
