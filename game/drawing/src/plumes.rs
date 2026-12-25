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
/// Puffs let go in a `PITCH` once her own way lays them out: one alone reads as a bead.
const LAID_OUT: i64 = 5;
/// Metres a second at which all of them are there.
const LAID_OUT_AT: f32 = 6.0;
/// Of a puff's straying, what is left of it along the trail: it would open a gap there.
const STRAYS_ALONG: f32 = 0.2;
/// Seconds of a trail that one gust thickens and throws, by how much, and by how much of its size.
const GUST: f32 = 2.5;
const GUST_THICKENS: f32 = 1.0;
const GUST_THROWS: f32 = 0.5;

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

/// Slow, about none, the same for all let go at once: no finer than a puff, or it opens gaps.
fn gust(born: f32, stream: u32) -> f32 {
    let at = |scale: f32| Vec2::new(born / GUST * scale, stream as f32);
    noise(at(1.0), stream) - 0.5 + 0.5 * (noise(at(2.0), stream + 1) - 0.5)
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
        let pitch = PITCH / LAID_OUT as f32;
        let latest = (seconds / pitch).floor() as i64;
        let laid = (past.length() / LAID_OUT_AT).min(1.0);
        let astern = past.normalize_or_zero();
        let aside = astern.cross(Vec3::Y);
        let life = LIFE * (1.0 + past.length() * TRAILS);
        let draught = 1.3 + 0.9 * self.radius;
        for let_go in latest - (life / pitch) as i64..=latest {
            let (puff, after) = (let_go.div_euclid(LAID_OUT), let_go.rem_euclid(LAID_OUT));
            let born = let_go as f32 * pitch;
            let age = seconds - born;
            if !(0.0..life).contains(&age) || (after > 0 && laid <= 0.01) {
                continue;
            }
            let share = |stream: u32| share(puff, stream + 16 * after as u32);
            let part = |stream: u32| share(stream) * 2.0 - 1.0;
            let gust = |stream: u32| laid * gust(born, stream);
            let lively = 1.0 + 0.25 * part(1) * (1.0 - 0.6 * laid);
            let rise = draught * lively * RISEN_IN * (1.0 - (-age / RISEN_IN).exp())
                + LOFTS * past.length() * age;
            let strays = Vec3::new(part(2), 0.6 * part(3), part(4)) * self.radius.max(0.5);
            let strays = strays - astern * strays.dot(astern) * (1.0 - STRAYS_ALONG) * laid;
            let gone = age / life;
            let size = self.radius * WIDE + age * (0.42 + 0.34 * self.radius) * lively;
            let thrown = (Vec3::Y * gust(64) + aside * gust(72)) * GUST_THROWS * size;
            // Her own way carries every puff alike; only the wind has gusts.
            let blown = wind() * DRIFT * (1.0 + 0.07 * part(1)) + past;
            let at = mouth
                + Vec3::Y * rise
                + blown * eased(age, CARRIED_IN)
                + strays * (0.25 + 1.6 * gone)
                + thrown * gone.sqrt();
            let there = (age / 0.35).min(1.0) * (1.0 - gone).powf(1.4);
            let whole = (THICKEST * there * (1.0 + GUST_THICKENS * gust(80))).clamp(0.0, 0.95);
            // As dark together as one was alone.
            let among = 1.0 + laid * (LAID_OUT - 1) as f32;
            let each = 1.0 - (1.0 - whole).powf(1.0 / among);
            let comes = if after > 0 { laid } else { 1.0 };
            out.push(Sprite {
                at,
                size,
                rotation: part(5) * std::f32::consts::PI + 0.12 * part(6) * age,
                colour: DARK.lerp(PALE, gone.sqrt()).extend(each * comes * strength),
                fade: 1.0,
                look: SpriteLook::Smoke,
                stretch: None,
                lying: None,
                frame: Some((share(7) * (BILLOWS * BILLOWS) as f32) as u32),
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
        // One may drift past the next, never past one let go eight pitches after it.
        let after = 8 * LAID_OUT as usize;
        let leads = |run: &[Sprite]| run[0].at.x < run[after].at.x;
        assert!(puffs.windows(after + 1).all(leads), "in their order astern");
    }

    #[test]
    fn a_trail_laid_out_astern_has_no_beads() {
        let titanics = Plume {
            radius: 2.8,
            ..plume()
        };
        let mut worst = f32::MAX;
        for seconds in [60.0, 71.3, 83.9, 97.1] {
            let mut puffs = Vec::new();
            titanics.puffs(Vec3::ZERO, Vec3::NEG_X * 11.4, (seconds, 1.0), &mut puffs);
            let thick = |x: f32| -> f32 {
                let over = |s: &Sprite| (1.0 - (s.at.x - x).abs() / (0.3 * s.size)).max(0.0);
                puffs.iter().map(|s| s.colour.w * over(s)).sum()
            };
            // Metres astern, short of where it has thinned away.
            for step in 0..45 {
                let x = -20.0 - 2.0 * step as f32;
                let round = thick(x - 8.0).min(thick(x + 8.0));
                worst = worst.min(thick(x) / round.max(1e-6));
            }
        }
        assert!(worst > 0.6, "a gap between two beads, {worst:.2} of them");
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
