//! The water pouring through her openings as drawn (Unity's `InnerPours`; the Godot game's
//! InnerWater pours, WaterSheet and InnerWaterSheets.keep): where `PourPlan` has an opening
//! pouring, a sheet hung across it falling along the world's down and arcing out, a second
//! across a hole in a deck or edge-on to a porthole's jet, and froth where it lands; the air a
//! cell blows out through an opening as its water reaches the top, a burst of bubbles on its
//! water; and her pockets' air (`PocketPlan`): bubbles over each pocket that leaks, a wider
//! burst where one goes free, and the sea's light cast up into the pocket the eye is in.
//!
//! Here what is drawn is data, a frame's `Pours`: each sheet a placed unit mesh (`fall`,
//! `patch`) with what its material is told — Unity's per-sheet `Pour.shadergraph` material.
//!
//! **Client glue.** At load, upload `fall()` and `patch()` once. Each frame call `show` with the
//! levels the frame draws, both poses, the ship as drawn (`up`, `rise`) and the frame's seconds,
//! then for each `Placed` in `pours().placed` draw its mesh at `at` turned to (`right`, `up`,
//! `forward`) and scaled by `size`, with the pour shader given `kind` (0 a fall, 1 froth),
//! `extent`, `strength`, `thrown` (a fall's arc out along its local z, a round jet's crossing
//! along x), `burst` (a burst's age 0…1, -1 for none) and `room` (fragments outside it are
//! discarded). Transparent, depth-write off, on `LAYER_INSIDE` unless `outdoor`. For
//! `light_pocket`, hang a `POCKET_COLOUR` light of `POCKET_LUMENS` at its point with its reach.

use crate::pocket_plan::{self, Bubbles, PocketPlan};
use crate::pour_plan::{Burst, Crossing, PourPlan, Sheet, FROTH_LIFT, SEA};
use crate::water_flow::Landing;
use sim::aabb::Aabb;
use sim::ship_pose::ShipPose;
use sim::vec3::Vec3;
use std::sync::Arc;

/// How many bursts of air break the water at once at most, and how long one takes, in seconds.
pub const BURSTS: usize = 4;
pub const BURST_SECONDS: f32 = 2.2;
/// How many rows a fall is cut into down its fall, so it can arc.
pub const ROWS: usize = 10;
/// How far a fall's bounds reach round it.
pub const REACH: f32 = 6.0;
/// The sea's light in a pocket: its colour (linear RGB) and lumens.
pub const POCKET_COLOUR: [f32; 3] = [0.42, 0.78, 0.82];
pub const POCKET_LUMENS: f32 = 160.0;

/// Which unit mesh a placed sheet is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// `fall()`: upright in its x and y, its top edge v 0, facing -z.
    Fall,
    /// `patch()`: flat in its x and z, facing up.
    Patch,
}

/// One sheet placed this frame, in her ship space: its unit mesh, where and how it is turned
/// (its local x, y, z as `right`, `up`, `forward`) and scaled, and what its material is told.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub shape: Shape,
    /// The opening it pours from, or -1 for a burst or a pocket's bubbles.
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
    pub thrown: Vec3,
    /// A burst's age, 0…1; -1 for none.
    pub burst: f32,
    pub room: Aabb,
    pub outdoor: bool,
}

/// A frame's pours: the sheets placed, and where each pour bringing a known flow lands on her
/// water, for its spread (`WaterFlow`, ADR 0055).
#[derive(Clone, Debug, Default)]
pub struct Pours {
    pub placed: Vec<Placed>,
    pub landings: Vec<Landing>,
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
            drawn: None,
        }
    }

    pub fn plan(&self) -> &PourPlan {
        &self.plan
    }

    /// The frame last shown.
    pub fn pours(&self) -> &Pours {
        &self.frame
    }

    /// Whether an opening poured in the frame last shown.
    pub fn pouring(&self, index: usize) -> bool {
        self.pouring[index]
    }

    /// Draws her pours a share of the way between two poses: the cells' water at the world
    /// heights levels has, on the ship as drawn, a frame's seconds on from the last.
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
        self.blown.clear();
        self.plan.find(then, now, levels, up, rise, &mut self.blown);
        self.pouring.iter_mut().for_each(|p| *p = false);
        let wet = self.plan.wet().to_vec();
        for index in wet {
            if let Some(sheet) = self
                .plan
                .plan(index, levels, now, up, rise, &mut self.blown)
            {
                hang(&mut self.frame, index, &sheet);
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
                    -1,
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

    /// Ages the bursts of air on the water by a frame, each gone once broken, and keeps each on
    /// its water.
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
                -1,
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

    /// The light cast up into the pocket a point of hers is in, as last shown (`PocketPlan::lit`):
    /// where it hangs and how far it reaches; none anywhere else.
    pub fn light_pocket(&self, eye: Vec3) -> Option<(Vec3, f64)> {
        let pockets = self.pockets.as_ref()?;
        let (pose, levels, up, rise) = self.drawn.as_ref()?;
        pockets.lit(pose, levels, *up, *rise, eye)
    }

    /// Forgets the bursts going: a replay sought.
    pub fn clear(&mut self) {
        self.bursts = [None; BURSTS];
    }
}

/// How fast water that has fallen so far comes down, in m/s, at the least `LANDS_LEAST`.
pub fn falling_speed(fall: f64) -> f64 {
    (2.0 * GRAVITY * fall.max(0.0)).sqrt().max(LANDS_LEAST)
}

/// Gravity, for how fast a pour falls; and the slowest it comes down where it lands, in m/s.
pub const GRAVITY: f64 = 9.81;
pub const LANDS_LEAST: f64 = 0.5;

/// Hangs opening index's pour, its crossing and its landing as the sheet has them.
fn hang(frame: &mut Pours, index: usize, sheet: &Sheet) {
    if sheet.flow > 0.0 && sheet.lands_in != SEA {
        frame.landings.push(Landing {
            cell: sheet.lands_in,
            at: sheet.lands,
            flow: sheet.flow,
            speed: falling_speed(sheet.tall),
        });
    }

    let strength = sheet.strength as f32;
    let forward = sheet.normal;
    let right = lookat_right(forward, sheet.up);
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

/// A patch laid flat on the water (its up the world's), so wide each way.
#[allow(clippy::too_many_arguments)]
fn flat(
    opening: i32,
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
        opening,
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

/// The local x of a turn whose z looks along `forward` with its y as near `up` as may be
/// (Unity's `LookRotation`), as a proper turn in the sim's right-handed axes: up × forward.
fn lookat_right(forward: Vec3, up: Vec3) -> Vec3 {
    let right = up.cross(forward);
    if right.length_squared() > 1e-12 {
        right.normalized()
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    }
}

/// A pour's sheet: a unit square upright in its x and y, its top edge v 0, cut into `ROWS` down
/// its fall so it can arc; its corners (x, y, z), uvs and triangles, facing -z.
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

/// How many pieces each way a patch of froth is cut into, so the spread its corners carry
/// (ADR 0055) is drawn round and not as a square's: odd, so no corner lies at its middle.
pub const FROTH_PIECES: usize = 5;

/// A patch of froth cut `FROTH_PIECES` each way: a unit square flat in its x and z, facing up,
/// its uv 0…1 across it; its corners, uvs and triangles.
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
            // As `patch`'s: (a, c, b) and (b, c, d) face up.
            triangles.extend_from_slice(&[a, c, b, b, c, c + 1]);
        }
    }

    (corners, uv, triangles)
}

/// A patch of froth: a unit square flat in its x and z, facing up.
pub fn patch() -> (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) {
    (
        vec![
            [-0.5, 0.0, -0.5],
            [0.5, 0.0, -0.5],
            [-0.5, 0.0, 0.5],
            [0.5, 0.0, 0.5],
        ],
        vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]],
        vec![0, 2, 1, 1, 2, 3],
    )
}
