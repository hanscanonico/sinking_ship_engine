//! The water pouring through her openings as drawn: transparent unit meshes, no depth write.

use crate::maths::GRAVITY_F64 as GRAVITY;
use crate::pocket_plan::{self, Bubbles, PocketPlan};
use crate::pour_body::Body;
use crate::pour_plan::{Burst, Crossing, PourPlan, Sheet, FROTH_LIFT, SEA};
use crate::water_flow::Landing;
use sim::aabb::Aabb;
use sim::ship_pose::ShipPose;
use sim::vec3::Vec3;
use std::sync::Arc;

pub(crate) const BURSTS: usize = 4;
pub(crate) const BURST_SECONDS: f32 = 2.2;
/// Down its fall, so it can arc.
pub const ROWS: usize = 10;
/// Linear RGB.
pub const POCKET_COLOUR: [f32; 3] = [0.42, 0.78, 0.82];
pub const POCKET_LUMENS: f32 = 160.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Fall,
    Patch,
}

/// In her ship space; local x, y, z as `right`, `up`, `forward`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub shape: Shape,
    /// -1 for a burst or a pocket's bubbles.
    pub opening: i32,
    pub at: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub forward: Vec3,
    pub size: Vec3,
    /// 0 a fall, 1 froth.
    pub kind: f32,
    pub extent: [f32; 2],
    pub strength: f32,
    /// A fall's arc out along its local z; a round jet's crossing along x.
    pub thrown: Vec3,
    /// 0…1; -1 for none.
    pub burst: f32,
    /// Fragments outside it are discarded.
    pub room: Aabb,
    /// Not on `LAYER_INSIDE`.
    pub outdoor: bool,
}

/// Landings feed the water's spread (`WaterFlow`, ADR 0055).
#[derive(Clone, Debug, Default)]
pub struct Pours {
    pub placed: Vec<Placed>,
    pub landings: Vec<Landing>,
    pub bodies: Vec<Body>,
}

pub struct InnerPours {
    plan: PourPlan,
    pockets: Option<PocketPlan>,
    blown: Vec<Burst>,
    bubbles: Vec<Bubbles>,
    bursts: [Option<(Burst, f32)>; BURSTS],
    next_burst: usize,
    pouring: Vec<bool>,
    frame: Pours,
    clock: f32,
    drawn: Option<(Arc<ShipPose>, Vec<f64>, Vec3, f64)>,
}

impl InnerPours {
    pub fn new(plan: PourPlan, pockets: Option<PocketPlan>) -> InnerPours {
        InnerPours {
            pouring: vec![false; plan.openings().len()],
            plan,
            pockets,
            blown: Vec::new(),
            bubbles: Vec::new(),
            bursts: [None; BURSTS],
            next_burst: 0,
            frame: Pours::default(),
            clock: 0.0,
            drawn: None,
        }
    }

    pub fn pours(&self) -> &Pours {
        &self.frame
    }

    pub fn pouring(&self, index: usize) -> bool {
        self.pouring[index]
    }

    /// Levels are the cells' water at world heights.
    pub fn show(
        &mut self,
        levels: &[f64],
        then: &Arc<ShipPose>,
        now: &Arc<ShipPose>,
        up: Vec3,
        rise: f64,
        seconds: f32,
    ) -> &Pours {
        self.frame.placed.clear();
        self.frame.landings.clear();
        self.frame.bodies.clear();
        self.clock += seconds;
        self.blown.clear();
        self.plan.find(then, now, levels, up, rise, &mut self.blown);
        self.pouring.iter_mut().for_each(|p| *p = false);
        let wet = self.plan.wet().to_vec();
        for index in wet {
            if let Some(sheet) = self
                .plan
                .plan(index, levels, now, up, rise, &mut self.blown)
            {
                hang(&mut self.frame, index, &sheet, self.clock);
                self.pouring[index] = true;
            }
        }

        self.drawn = Some((Arc::clone(now), levels.to_vec(), up, rise));
        if let Some(pockets) = self.pockets.as_mut() {
            self.bubbles.clear();
            pockets.find(now, levels, up, rise, &mut self.bubbles, &mut self.blown);
            let wide = pocket_plan::LEAK;
            for bubbles in &self.bubbles {
                self.frame.placed.push(flat(
                    bubbles.at,
                    up,
                    wide,
                    pocket_plan::LEAK_STRENGTH as f32,
                    -1.0,
                    bubbles.room,
                    bubbles.outdoor,
                ));
            }
        }

        for at in 0..self.blown.len() {
            let burst = self.blown[at];
            self.bursts[self.next_burst] = Some((burst, 0.0));
            self.next_burst = (self.next_burst + 1) % BURSTS;
        }

        self.age(levels, up, rise, seconds);
        &self.frame
    }

    fn age(&mut self, levels: &[f64], up: Vec3, rise: f64, seconds: f32) {
        for slot in self.bursts.iter_mut() {
            let Some((blown, age)) = slot.as_mut() else {
                continue;
            };

            *age += seconds;
            if *age >= BURST_SECONDS {
                *slot = None;
                continue;
            }

            let height = if blown.cell >= 0 && (blown.cell as usize) < levels.len() {
                levels[blown.cell as usize]
            } else {
                blown.level
            } + FROTH_LIFT;
            let on = blown.at + up * (height - (up.dot(blown.at) + rise));
            self.frame.placed.push(flat(
                on,
                up,
                blown.width,
                1.0,
                *age / BURST_SECONDS,
                crate::pour_plan::ANYWHERE,
                false,
            ));
        }
    }

    /// Where the sea's light hangs in the eye's pocket and how far it reaches (`PocketPlan::lit`).
    pub fn light_pocket(&self, eye: Vec3) -> Option<(Vec3, f64)> {
        let pockets = self.pockets.as_ref()?;
        let (pose, levels, up, rise) = self.drawn.as_ref()?;
        pockets.lit(pose, levels, *up, *rise, eye)
    }

    /// For a replay sought.
    pub fn clear(&mut self) {
        self.bursts = [None; BURSTS];
    }
}

/// m/s.
pub fn falling_speed(fall: f64) -> f64 {
    (2.0 * GRAVITY * fall.max(0.0)).sqrt().max(LANDS_LEAST)
}

/// m/s: it crosses its throw in the time it takes to fall.
pub fn thrown_speed(thrown: f64, fall: f64) -> f64 {
    thrown.abs() / (2.0 * fall.max(0.05) / GRAVITY).sqrt()
}

/// Metres: a pour falling less is a line drawn over the waves before it.
pub const SLIVER: f64 = 0.12;
const STEEPEST: f64 = 0.4;

/// m/s.
pub(crate) const LANDS_LEAST: f64 = 0.5;

fn hang(frame: &mut Pours, index: usize, sheet: &Sheet, clock: f32) {
    let body = Body::of(index, sheet, clock).map(|mut body| {
        body.land(|_| None);
        body
    });
    if sheet.flow > 0.0 && sheet.lands_in != SEA {
        frame.landings.push(Landing {
            cell: sheet.lands_in,
            at: body.map_or(sheet.lands, |body| body.foot()),
            flow: sheet.flow,
            speed: falling_speed(sheet.tall),
        });
    }

    if sheet.tall < SLIVER {
        return;
    }

    let strength = sheet.strength as f32;
    let forward = sheet.normal;
    let right = lookat_right(forward, sheet.up);
    if let Some(body) = body {
        frame.bodies.push(body);
    } else {
        frame.placed.push(Placed {
            shape: Shape::Fall,
            opening: index as i32,
            at: sheet.middle,
            right,
            up: sheet.up,
            forward,
            size: Vec3::new(sheet.width, sheet.tall, 1.0),
            kind: 0.0,
            extent: [sheet.width as f32, sheet.tall as f32],
            strength,
            thrown: Vec3::new(0.0, 0.0, sheet.thrown),
            burst: -1.0,
            room: sheet.room,
            outdoor: sheet.outdoor,
        });
    }

    if sheet.crossing != Crossing::None {
        let forward = sheet.across;
        let right = lookat_right(forward, sheet.up);
        let wide = sheet.cross_width;
        let mut thrown = Vec3::ZERO;
        if sheet.crossing == Crossing::Round {
            // Arcing out as the jet does: along its own x, out of the opening or into it.
            let outward = if right.dot(sheet.normal) >= 0.0 {
                1.0
            } else {
                -1.0
            };
            thrown = Vec3::new(
                outward * (sheet.thrown / sheet.cross_width.max(0.05)),
                0.0,
                0.0,
            );
        }

        frame.placed.push(Placed {
            shape: Shape::Fall,
            opening: index as i32,
            at: sheet.middle,
            right,
            up: sheet.up,
            forward,
            size: Vec3::new(wide, sheet.tall, 1.0),
            kind: 0.0,
            extent: [wide as f32, sheet.tall as f32],
            strength,
            thrown,
            burst: -1.0,
            room: sheet.room,
            outdoor: sheet.outdoor,
        });
    }

    frame.placed.push(Placed {
        shape: Shape::Patch,
        opening: index as i32,
        at: sheet.lands,
        right,
        up: sheet.up,
        forward: sheet.normal,
        size: Vec3::new(sheet.landing_across, 1.0, sheet.landing_along),
        kind: 1.0,
        extent: [sheet.landing_across as f32, sheet.landing_along as f32],
        strength,
        thrown: Vec3::ZERO,
        burst: -1.0,
        room: sheet.room,
        outdoor: sheet.outdoor,
    });
}

/// Metres off a pour the drawn water is read at: past the wall it is in.
const BESIDE: f64 = 0.45;

/// Down a stairwell her water runs on the steps (`FloodField`): no sheet hangs through them.
pub fn off_the_stairs(placed: &mut Vec<Placed>, on_stair: impl Fn(Vec3) -> bool) {
    let mut runs = Vec::new();
    for fall in placed.iter().filter(|fall| fall.shape == Shape::Fall) {
        let crosses = [-0.3, 0.0, 0.3].iter().any(|share| {
            let at = fall.at + fall.right * (fall.size.x * share);
            on_stair(at) || on_stair(at + fall.forward * BESIDE)
        });
        if fall.opening >= 0 && !fall.outdoor && crosses {
            runs.push(fall.opening);
        }
    }
    placed.retain(|sheet| !runs.contains(&sheet.opening));
}

/// Her cells' water may step at an opening where her decks' drawn water runs level (ADR 0172).
pub fn cut_to_drawn(placed: &mut Vec<Placed>, over: impl Fn(Vec3) -> Option<f32>) {
    let mut drowned = Vec::new();
    placed.retain_mut(|sheet| match sheet.shape {
        _ if sheet.opening < 0 || sheet.outdoor => true,
        Shape::Patch => !drowned.contains(&sheet.opening),
        Shape::Fall => {
            let tall = sheet.size.y;
            let top = sheet.at + sheet.up * (tall * 0.5);
            let sides = [1.0, -1.0].map(|sign| beside(sheet, top, sign, &over));
            let [Some(one), Some(other)] = sides else {
                return true;
            };
            let from = one.max(other).min(0.0);
            let to = one.min(other).max(-tall);
            // The drawn face slopes down a step between two waters by itself.
            let least = if one.min(other).is_finite() {
                STEEPEST
            } else {
                SLIVER
            };
            if from - to < least {
                drowned.push(sheet.opening);
                return false;
            }
            sheet.at = top + sheet.up * ((from + to) * 0.5);
            sheet.size.y = from - to;
            sheet.extent[1] = sheet.size.y as f32;
            sheet.thrown = sheet.thrown * (sheet.size.y / tall).sqrt();
            true
        }
    });
}

/// A body of water ends on the water drawn where it lands, its froth with it.
pub fn land_on_drawn(pours: &mut Pours, over: impl Fn(Vec3) -> Option<f32>) {
    let placed = &mut pours.placed;
    pours.bodies.retain_mut(|body| {
        let seen = body.land(&over);
        placed.retain_mut(|patch| {
            let its = patch.opening == body.opening && patch.shape == Shape::Patch;
            if its && seen {
                patch.at = body.foot() + body.up * FROTH_LIFT;
            }
            seen || !its
        });
        seen
    });
}

/// How high the drawn water stands over a pour's `top` on one side, -∞ dry, `None` undrawn.
fn beside(sheet: &Placed, top: Vec3, sign: f64, over: impl Fn(Vec3) -> Option<f32>) -> Option<f64> {
    // Some openings part two rooms' worth of cabins: read a metre apart, most fall in walls.
    let count = (sheet.size.x.ceil() as usize).clamp(3, 40);
    let off = sheet.forward * (sign * BESIDE);
    let reads = (0..count).filter_map(|k| {
        let share = (k as f64 + 0.5) / count as f64 - 0.5;
        over(top + sheet.right * (share * sheet.size.x) + off).map(f64::from)
    });
    let (mut sum, mut wet, mut dry) = (0.0, 0, 0);
    for read in reads {
        if read.is_finite() {
            sum += read;
            wet += 1;
        } else {
            dry += 1;
        }
    }
    match (wet, dry) {
        (0, 0) => None,
        (0, _) => Some(f64::NEG_INFINITY),
        _ => Some(sum / f64::from(wet)),
    }
}

fn flat(
    at: Vec3,
    up: Vec3,
    wide: f64,
    strength: f32,
    burst: f32,
    room: Aabb,
    outdoor: bool,
) -> Placed {
    // Unity's FromToRotation(up, up'): the shortest turn from her up to the world's.
    let forward = {
        let f = Vec3::new(0.0, 0.0, 1.0);
        let level = f - up * f.dot(up);
        if level.length_squared() > 1e-12 {
            level.normalized()
        } else {
            Vec3::new(1.0, 0.0, 0.0)
        }
    };
    Placed {
        shape: Shape::Patch,
        opening: -1,
        at,
        right: lookat_right(forward, up),
        up,
        forward,
        size: Vec3::new(wide, 1.0, wide),
        kind: 1.0,
        extent: [wide as f32, wide as f32],
        strength,
        thrown: Vec3::ZERO,
        burst,
        room,
        outdoor,
    }
}

/// Unity's `LookRotation` x, in the sim's right-handed axes: up × forward.
fn lookat_right(forward: Vec3, up: Vec3) -> Vec3 {
    let right = up.cross(forward);
    if right.length_squared() > 1e-12 {
        right.normalized()
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    }
}

/// A unit square upright in x and y, its top edge v 0, facing -z.
pub fn fall() -> (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) {
    let mut corners = Vec::with_capacity((ROWS + 1) * 2);
    let mut uv = Vec::with_capacity(corners.capacity());
    let mut triangles = Vec::with_capacity(ROWS * 6);
    for row in 0..=ROWS {
        let down = row as f32 / ROWS as f32;
        for side in 0..2 {
            corners.push([side as f32 - 0.5, 0.5 - down, 0.0]);
            uv.push([side as f32, down]);
        }

        if row < ROWS {
            let first = (row * 2) as u32;
            // Unity's order: its front face (b - a) x (c - a) is -z, as it is here (MeshBuilder).
            triangles.extend_from_slice(&[
                first,
                first + 1,
                first + 2,
                first + 1,
                first + 3,
                first + 2,
            ]);
        }
    }

    (corners, uv, triangles)
}

/// So the spread (ADR 0055) draws round; odd, so no corner lies at the middle.
pub const FROTH_PIECES: usize = 5;

/// A unit square flat in x and z, facing up.
pub fn froth() -> (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) {
    let side = FROTH_PIECES + 1;
    let mut corners = Vec::with_capacity(side * side);
    let mut uv = Vec::with_capacity(side * side);
    let mut triangles = Vec::with_capacity(FROTH_PIECES * FROTH_PIECES * 6);
    for row in 0..side {
        for column in 0..side {
            let (u, v) = (
                column as f32 / FROTH_PIECES as f32,
                row as f32 / FROTH_PIECES as f32,
            );
            corners.push([u - 0.5, 0.0, v - 0.5]);
            uv.push([u, v]);
        }
    }

    for row in 0..FROTH_PIECES {
        for column in 0..FROTH_PIECES {
            let a = (row * side + column) as u32;
            let (b, c) = (a + 1, a + side as u32);
            // (a, c, b) and (b, c, d) face up.
            triangles.extend_from_slice(&[a, c, b, b, c, c + 1]);
        }
    }

    (corners, uv, triangles)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fall(opening: i32) -> Placed {
        Placed {
            shape: Shape::Fall,
            opening,
            at: Vec3::new(0.0, 1.5, 0.0),
            right: Vec3::new(1.0, 0.0, 0.0),
            up: Vec3::new(0.0, 1.0, 0.0),
            forward: Vec3::new(0.0, 0.0, 1.0),
            size: Vec3::new(1.0, 1.0, 1.0),
            kind: 0.0,
            extent: [1.0, 1.0],
            strength: 1.0,
            thrown: Vec3::ZERO,
            burst: -1.0,
            room: crate::pour_plan::ANYWHERE,
            outdoor: false,
        }
    }

    #[test]
    fn no_sheet_hangs_through_a_stair() {
        let mut placed = vec![fall(3), fall(4), fall(-1)];
        placed[1].at.x = 9.0;
        off_the_stairs(&mut placed, |at| at.x < 5.0);
        let left: Vec<i32> = placed.iter().map(|sheet| sheet.opening).collect();
        assert_eq!(left, [4, -1], "a burst is no fall of the stair's");
    }

    #[test]
    fn a_pour_shows_only_where_the_drawn_water_steps() {
        // Its top is at 2 m, its foot at 1 m.
        let cut = |high: f64, low: f64| {
            let patch = Placed {
                shape: Shape::Patch,
                ..fall(3)
            };
            let mut placed = vec![fall(3), patch];
            cut_to_drawn(&mut placed, |at| {
                Some((if at.z < 0.0 { high } else { low } - at.y) as f32)
            });
            placed
        };
        assert!(cut(1.95, 1.9).is_empty(), "level, and its froth gone too");
        assert!(cut(1.5, 1.45).is_empty(), "level, well under its cells'");
        let half = cut(1.9, 1.4);
        assert_eq!(half.len(), 2);
        assert!((half[0].size.y - 0.5).abs() < 1e-6);
        assert!((half[0].at.y - 1.65).abs() < 1e-6);
        let onto_dry = cut(2.0, f64::NEG_INFINITY);
        assert!((onto_dry[0].size.y - 1.0).abs() < 1e-6);
        let mut off = vec![fall(3)];
        cut_to_drawn(&mut off, |_| None);
        assert_eq!(off, vec![fall(3)]);
    }

    #[test]
    fn a_boundary_across_her_is_read_where_water_is_drawn() {
        let mut wide = vec![Placed {
            size: Vec3::new(28.0, 1.0, 1.0),
            ..fall(3)
        }];
        // A corridor 1.5 m wide near one end; cabins' walls for the rest.
        cut_to_drawn(&mut wide, |at| {
            ((at.x + 9.0).abs() < 0.75).then_some((1.5 - at.y) as f32)
        });
        assert!(wide.is_empty());
    }
}
