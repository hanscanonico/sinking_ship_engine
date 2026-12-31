//! What the sea throws up where it strikes her side, as she goes or as she lies in it (ADR 0617).

use crate::hull_shape::HullShape;
use crate::maths::{lerp, smoothstep, unit, Draws, GRAVITY};
use crate::particles::{Drawn, Grain, Particle, ParticleSystem, Settings};
use crate::sprites::{clot_frame, Sprite, SpriteLook};
use crate::swell::Swell;
use glam::{Mat4, Vec2, Vec3, Vec4};
use sim::ship_layout::ShipLayout;

/// Metres along her between the places looked at, and from the eye past which nothing is thrown.
const SPACING: f32 = 1.25;
const RANGE: f32 = 55.0;
/// She lies over too far for her waterline to be where it was drawn: the cosine of 20 degrees.
const UPRIGHT: f32 = 0.94;
/// Metres either side of a place that her flare is taken over.
const FLARE: f32 = 2.0;
/// Metres aft it is a third as hard, and in how many steps of `FLARE` that is looked for.
const SPENT: f32 = 5.0;
const CARRIED: usize = 5;
/// m/s of her way she must meet it at to throw anything, and how much of it counts.
const LEAST: f32 = 0.55;
const MEETS: f32 = 0.75;
/// m/s a crest must rise up her at to slap, and how much of it counts.
const SLAPS: f32 = 0.2;
const RISES: f32 = 2.4;
/// Of a burst's strength, what her bow throws between two.
const SEETHES: f32 = 0.16;
/// m/s that throws no harder.
const HARDEST: f32 = 4.0;
/// Metres of the water going by that one burst is long, and it wanders in a still sea, m/s.
const BURST: f32 = 3.4;
const WANDERS: f32 = 0.7;
/// Metres.
const HEAPED: f32 = 0.3;

const CLOTS_MOST: usize = 1300;
const DROPS_MOST: usize = 4800;
/// A second, off a metre of her side struck at a metre a second.
const CLOTS: f32 = 60.0;
const DROPS: f32 = 340.0;

/// Linear, strength as alpha. Much bluer it was smoke beside the foam, much warmer it was dust.
const CLOT: Vec4 = Vec4::new(1.24, 1.27, 1.29, 0.74);
const DROP: Vec4 = Vec4::new(1.0, 1.0, 1.0, 0.9);
/// A clot's length along its way, of its width.
const LONG: f32 = 1.8;

const STATIONS: usize = 64;

/// Her side at the sea, station by station from aft to fore, in her ship space.
#[derive(Clone, Debug, PartialEq)]
pub struct Waterline {
    pub aft: f32,
    pub fore: f32,
    /// The height the sea stands at while she floats whole.
    pub at: f32,
    pub half_breadth: Vec<f32>,
    pub sheer: Vec<f32>,
}

impl Waterline {
    /// None without a structure or a hull.
    pub fn of(layout: &ShipLayout) -> Option<Waterline> {
        let at = layout.structure.as_ref()?.waterline_y;
        let shell = HullShape::of(layout);
        let (&aft, &fore) = (shell.stations.first()?, shell.stations.last()?);
        if fore <= aft {
            return None;
        }
        let along = (0..STATIONS).map(|k| aft + (fore - aft) * k as f64 / (STATIONS - 1) as f64);
        let (half_breadth, sheer) = along
            .map(|x| {
                let sheer = shell.sheer(x);
                let sheer = if sheer.is_finite() { sheer } else { at };
                (shell.widest(x, at, sheer) as f32, sheer as f32)
            })
            .unzip();
        Some(Waterline {
            aft: aft as f32,
            fore: fore as f32,
            at: at as f32,
            half_breadth,
            sheer,
        })
    }

    fn read(&self, values: &[f32], x: f32) -> f32 {
        let last = values.len().saturating_sub(1);
        let along = ((x - self.aft) / (self.fore - self.aft).max(1e-3)).clamp(0.0, 1.0);
        let step = along * last as f32;
        let from = (step as usize).min(last.saturating_sub(1));
        let get = |k: usize| values.get(k).copied().unwrap_or(0.0);
        lerp(get(from), get(from + 1), step - from as f32)
    }

    /// In her ship space, inside her shell.
    fn holds(&self, at: Vec3) -> bool {
        (self.aft..=self.fore).contains(&at.x)
            && at.z.abs() < self.read(&self.half_breadth, at.x)
            && at.y < self.read(&self.sheer, at.x)
    }

    /// Metres `at` lies out from the widest she is thereabouts; below nothing within her.
    fn out(&self, at: Vec3) -> f32 {
        let wide = [-FLARE, 0.0, FLARE].map(|by| self.read(&self.half_breadth, at.x + by));
        let off_ends = (self.aft - at.x).max(at.x - self.fore);
        (at.z.abs() - wide.into_iter().fold(0.0, f32::max)).max(off_ends)
    }

    fn places(&self) -> usize {
        ((self.fore - self.aft) / SPACING).max(0.0) as usize
    }
}

/// The sea she lies in this frame.
#[derive(Clone, Copy, Debug)]
pub struct Sea<'a> {
    pub swell: &'a Swell,
    pub time: f32,
    /// Metres it has gone by her.
    pub gone: Vec2,
}

/// A place on her side, struck.
#[derive(Clone, Copy, Debug)]
struct Struck {
    at: Vec3,
    out: Vec3,
    along: Vec3,
    hard: f32,
    /// 0 at a burst's rim to 1 at its middle, where it stands highest.
    bursts: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Thrown {
    Clot,
    Drop,
}

const ALL: [(Thrown, f32); 2] = [(Thrown::Clot, CLOTS), (Thrown::Drop, DROPS)];

pub struct SideSpray {
    grains: [ParticleSystem; 2],
    random: Draws,
    owed: [f32; 2],
    /// Metres the sea stood at each place, port then starboard, when last looked at.
    stood: Vec<Option<f32>>,
}

fn system(most: usize, drawn: Drawn, seed: u64) -> ParticleSystem {
    ParticleSystem::new(Settings {
        gravity: GRAVITY,
        seed,
        ..Settings::new(most, drawn)
    })
}

/// 0 to 1, smooth along `at`.
fn noise(stream: u32, at: f32) -> f32 {
    let from = at.floor();
    let share = at - from;
    let eased = share * share * (3.0 - 2.0 * share);
    let value = |k: i64| unit(stream, k) as f32;
    lerp(value(from as i64), value(from as i64 + 1), eased)
}

impl SideSpray {
    pub fn new(seed: u64) -> SideSpray {
        let streak = Drawn::Stretch {
            velocity_scale: 0.012,
            length_scale: 1.0,
        };
        SideSpray {
            grains: [
                system(CLOTS_MOST, Drawn::Billboard, seed ^ 0x51DE),
                system(DROPS_MOST, streak, seed ^ 0xD20B),
            ],
            random: Draws::new(seed ^ 0xB0A7),
            owed: [0.0; 2],
            stood: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        self.grains.iter_mut().for_each(ParticleSystem::clear);
        self.stood.clear();
    }

    pub fn count(&self) -> usize {
        self.grains.iter().map(ParticleSystem::count).sum()
    }

    /// What is in the air flies on; `her` is none once she is not whole, and nothing more is thrown.
    pub fn step(
        &mut self,
        her: Option<(&Waterline, Mat4)>,
        sea: &Sea<'_>,
        eye: Vec3,
        seconds: f32,
    ) {
        for grains in &mut self.grains {
            grains.advance(seconds);
        }
        let Some((line, ship)) = her.filter(|(_, ship)| ship.y_axis.y > UPRIGHT) else {
            self.stood.clear();
            return;
        };
        if seconds <= 0.0 {
            return;
        }
        self.land(line, ship);
        self.stood.resize(2 * line.places(), None);
        for k in 0..self.stood.len() {
            let Some(struck) = self.struck(line, ship, sea, eye, seconds, k) else {
                continue;
            };
            for (kind, (thrown, rate)) in ALL.into_iter().enumerate() {
                self.owed[kind] += struck.hard * rate * SPACING * seconds;
                let due = self.owed[kind].floor();
                self.owed[kind] -= due;
                for _ in 0..due as usize {
                    self.throw(&struck, thrown, sea.swell.going);
                }
            }
        }
    }

    /// What comes down on her ends there: flown on, it would fall through her rooms.
    fn land(&mut self, line: &Waterline, ship: Mat4) {
        let to_ship = ship.inverse();
        for grain in self.grains.iter_mut().flat_map(|g| g.particles_mut()) {
            if line.holds(to_ship.transform_point3(grain.position)) {
                grain.remaining_lifetime = 0.0;
            }
        }
    }

    fn struck(
        &mut self,
        line: &Waterline,
        ship: Mat4,
        sea: &Sea<'_>,
        eye: Vec3,
        seconds: f32,
        k: usize,
    ) -> Option<Struck> {
        let places = line.places();
        let side = if k < places { -1.0 } else { 1.0 };
        let x = line.aft + (0.5 + (k % places) as f32) * SPACING;
        let wide = line.read(&line.half_breadth, x);
        let mut at = ship.transform_point3(Vec3::new(x, line.at, side * wide));
        if at.distance(eye) > RANGE {
            self.stood[k] = None;
            return None;
        }
        let high = sea.swell.height(Vec2::new(at.x, at.z), sea.time);
        let stood = self.stood[k].replace(high)?;
        let sheer = line.read(&line.sheer, x);
        if ship.transform_point3(Vec3::new(x, sheer, side * wide)).y < high {
            return None;
        }
        let going = Vec3::new(sea.swell.going.x, 0.0, sea.swell.going.y);
        let faces = |x: f32| {
            let ahead = line.read(&line.half_breadth, x + FLARE);
            let flare = (ahead - line.read(&line.half_breadth, x - FLARE)) / (2.0 * FLARE);
            let out = ship.transform_vector3(Vec3::new(-flare, 0.0, side));
            out.normalize_or_zero()
        };
        let out = faces(x);
        // What climbed her stem breaks along her shoulder, less of it the farther aft.
        let meets = (0..CARRIED)
            .map(|k| k as f32 * FLARE)
            .map(|ahead| (-going.dot(faces(x + ahead))).max(0.0) * (-ahead / SPENT).exp())
            .fold(0.0, f32::max);
        let rises = ((high - stood) / seconds).max(0.0);
        let push = (MEETS * meets - LEAST).max(0.0) + RISES * (rises - SLAPS).max(0.0);
        // It breaks on her in patches, which go by with the water, or wander where it lies still.
        let along = ship.transform_vector3(Vec3::X);
        let gone = along.dot(Vec3::new(sea.gone.x, 0.0, sea.gone.y)) - WANDERS * sea.time;
        let stream = if side < 0.0 { 71 } else { 72 };
        let patch = noise(stream, (x - gone) / BURST);
        let bursts = smoothstep(0.35, 0.95, patch);
        // Between them her bow still seethes.
        let seethes = SEETHES * smoothstep(1.0, 3.0, meets);
        let hard = push.min(HARDEST) * lerp(seethes, 1.0, bursts);
        // Her bow heaps the sea up under what she throws off it.
        at.y = high + HEAPED * (meets / 3.0).min(1.0);
        (hard > 0.03).then_some(Struck {
            at,
            out,
            along,
            hard,
            bursts,
        })
    }

    fn throw(&mut self, struck: &Struck, thrown: Thrown, going: Vec2) {
        let mut share = || self.random.share();
        let hard = struck.hard.sqrt();
        // A burst is one curtain, its fingers near of a height: thrown each its own way, it was puffs.
        let leaps = struck.bursts * lerp(0.45, 1.0, share().sqrt());
        let up = hard * lerp(1.0, 4.2, leaps);
        let out = hard * lerp(0.2, 1.3, share());
        let along = lerp(-0.5, 0.5, share());
        // It is thrown out of water going by her, and she drags at it.
        let carried = lerp(0.35, 0.8, share());
        let velocity = Vec3::Y * up
            + struck.out * out
            + struck.along * along
            + Vec3::new(going.x, 0.0, going.y) * carried;
        let flies = 2.0 * up / GRAVITY;
        let (size, life, slowed) = match thrown {
            // Weakly thrown it is small: one wide clot by itself is a ball of cotton.
            Thrown::Clot => (
                lerp(0.14, 0.4, share()) * (0.25 + 0.75 * hard).min(1.6),
                flies * lerp(0.75, 1.1, share()) + 0.12,
                1.0,
            ),
            Thrown::Drop => (
                lerp(0.006, 0.022, share().powi(3)),
                flies + lerp(0.05, 0.2, share()),
                1.12,
            ),
        };
        let strays = Vec3::new(share() - 0.5, share() - 0.5, share() - 0.5);
        let grain = Grain {
            position: struck.at
                + struck.along * (SPACING * (share() - 0.5))
                + struck.out * (0.12 + 0.3 * share()),
            velocity: velocity * slowed + strays * (0.7 * hard),
            size,
            life,
            rotation: Some(share() * 360.0),
            seed: None,
        };
        self.grains[thrown as usize].emit_one(grain);
    }

    /// From within her, only what is clear of her plates: a card at them would show on her walls.
    pub fn sprites(&self, her: Option<(&Waterline, Mat4)>, eye: Vec3, out: &mut Vec<Sprite>) {
        let within = her
            .map(|(line, ship)| (line, ship.inverse()))
            .filter(|(line, to_ship)| line.holds(to_ship.transform_point3(eye)));
        let shows = |sprite: &Sprite| {
            within.is_none_or(|(line, to_ship)| {
                let reach = sprite.stretch.map_or(sprite.size, |along| along.length());
                line.out(to_ship.transform_point3(sprite.at)) > 0.5 * reach.max(sprite.size)
            })
        };
        for (thrown, _) in ALL {
            let grains = &self.grains[thrown as usize];
            let settings = grains.settings();
            let drawn = grains.particles().iter().map(|grain| match thrown {
                Thrown::Clot => clot(grain),
                Thrown::Drop => {
                    let look = SpriteLook::Froth;
                    let mut drop = Sprite::of(grain, settings, None, None, DROP, look, false);
                    drop.frame = Some(grain.random_seed % 4);
                    drop
                }
            });
            out.extend(drawn.filter(shows));
        }
    }
}

/// White water that opens into mist as it flies.
fn clot(grain: &Particle) -> Sprite {
    let age = grain.age();
    let size = grain.start_size * lerp(0.7, 2.1, age.sqrt());
    // The way it was thrown, which its picture flies up: by the way it goes, it would turn over.
    let flown = grain.start_lifetime - grain.remaining_lifetime;
    let thrown = (grain.velocity + Vec3::Y * GRAVITY * flown) * Vec3::new(0.5, 1.0, 0.5);
    let along = thrown.normalize_or(Vec3::Y) * size * LONG;
    Sprite {
        at: grain.position,
        size,
        rotation: grain.rotation.to_radians(),
        colour: CLOT,
        fade: (age / 0.08).min(1.0) * (1.0 - age).powf(0.9),
        look: SpriteLook::Clot,
        stretch: Some(along),
        lying: None,
        frame: Some(clot_frame(grain.random_seed as usize, 0.95 * age)),
        inside: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 40 m long, 8 m wide, drawn in to a stem over her last 10.
    fn line() -> Waterline {
        Waterline {
            aft: -20.0,
            fore: 20.0,
            at: 0.0,
            half_breadth: vec![4.0, 4.0, 4.0, 4.0, 0.0],
            sheer: vec![2.0; 5],
        }
    }

    fn thrown(going: f32, ship: Mat4) -> SideSpray {
        let swell = Swell {
            going: Vec2::new(-going, 0.0),
            ..Swell::default()
        };
        let mut spray = SideSpray::new(7);
        for tick in 0..90 {
            let time = tick as f32 / 30.0;
            let sea = Sea {
                swell: &swell,
                time,
                gone: swell.going * time,
            };
            let line = line();
            spray.step(
                Some((&line, ship)),
                &sea,
                Vec3::new(0.0, 5.0, 12.0),
                1.0 / 30.0,
            );
        }
        spray
    }

    #[test]
    fn a_liner_at_her_best_way_never_fills_what_may_be_up() {
        let spray = thrown(12.0, Mat4::IDENTITY);
        let most = [CLOTS_MOST, DROPS_MOST];
        for (grains, most) in spray.grains.iter().zip(most) {
            assert!(grains.count() < most, "{} up", grains.count());
        }
    }

    #[test]
    fn a_still_ship_in_a_still_sea_throws_nothing() {
        assert_eq!(thrown(0.0, Mat4::IDENTITY).count(), 0);
    }

    #[test]
    fn her_bow_throws_it_out_and_up_and_her_straight_side_none() {
        let spray = thrown(6.0, Mat4::IDENTITY);
        let grains = spray.grains.iter().flat_map(|g| g.particles());
        let places: Vec<Vec3> = grains.map(|grain| grain.position).collect();
        assert!(places.len() > 50, "{}", places.len());
        // Her side is straight aft of 10; it breaks along her shoulder and flies on aft.
        assert!(places.iter().all(|at| at.x > -5.0), "none off her side");
        assert!(places.iter().any(|at| at.y > 0.4), "some of it leaps");
        assert!(places.iter().any(|at| at.z > 0.0) && places.iter().any(|at| at.z < 0.0));
        let line = line();
        let in_her =
            |at: &&Vec3| at.y < 2.0 && at.z.abs() + 0.4 < line.read(&line.half_breadth, at.x);
        assert_eq!(places.iter().filter(in_her).count(), 0, "it ends on her");
    }

    #[test]
    fn from_within_her_none_of_it_reaches_through_her_plates() {
        let (spray, line) = (thrown(6.0, Mat4::IDENTITY), line());
        let drawn = |eye: Vec3| {
            let mut out = Vec::new();
            spray.sprites(Some((&line, Mat4::IDENTITY)), eye, &mut out);
            out
        };
        let (outside, within) = (drawn(Vec3::new(0.0, 5.0, 12.0)), drawn(Vec3::Y));
        assert_eq!(outside.len(), spray.count());
        assert!(within.len() < outside.len());
        for sprite in within {
            assert!(
                sprite.at.z.abs() - 0.5 * sprite.size > line.read(&line.half_breadth, sprite.at.x)
            );
        }
    }

    #[test]
    fn a_ship_lying_over_or_drowned_throws_nothing() {
        assert_eq!(thrown(6.0, Mat4::from_rotation_x(0.5)).count(), 0);
        let under = Mat4::from_translation(Vec3::NEG_Y * 3.0);
        assert_eq!(thrown(6.0, under).count(), 0);
    }

    #[test]
    fn what_was_thrown_comes_down_once_she_is_not_whole() {
        let mut spray = thrown(6.0, Mat4::IDENTITY);
        let swell = Swell::default();
        let sea = Sea {
            swell: &swell,
            time: 0.0,
            gone: Vec2::ZERO,
        };
        for _ in 0..90 {
            spray.step(None, &sea, Vec3::ZERO, 1.0 / 30.0);
        }
        assert_eq!(spray.count(), 0);
    }
}
