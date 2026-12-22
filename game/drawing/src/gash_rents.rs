//! The iceberg's rents along the gash: one small mesh each, made once as it is torn.

use crate::axes;
use crate::fx_cue::{FxCue, What};
use crate::mesh_builder::MeshBuilder;
use glam::Vec2 as UvVec;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

pub const MOST: usize = 24;

/// LIFT keeps the hole this far off the lip, in metres, so the lip never hides it.
pub const LIP: f64 = 1.3;
pub const LIFT: f64 = 0.02;

pub const TEARS: i32 = 30;

/// The Godot game's, sRGB; the glows in nits.
pub const HOLE_SEA: [f32; 3] = [0.051, 0.133, 0.161];
pub const BARE_STEEL: [f32; 3] = [0.3, 0.29, 0.28];
pub const LIP_GLOW: f32 = 0.08;
pub const HOLE_GLOW: f32 = 0.8;

/// Wet, catching the room's light.
pub const HOLE_SMOOTHNESS: f32 = 0.9;

/// Unity's submeshes: torn plate, then the dark sea behind the hole and sprung rivets.
pub const PLATE: usize = 0;
pub const HOLE: usize = 1;
pub const PAINTS: usize = 2;

/// Shares of the rent's height at the petal's tip; a rent on her hull bends OUTWARD of that.
pub(crate) const PETAL_LEAST: f64 = 0.12;
pub(crate) const PETAL_MOST: f64 = 0.32;
pub(crate) const OUTWARD: f64 = 0.3;
/// As many times as far, one blown open.
const BLOWN: f64 = 2.4;

/// Metres.
pub(crate) const CURL_LEAST: f64 = 0.015;
pub(crate) const CURL_MOST: f64 = 0.05;
pub(crate) const PLATE_THICKNESS: f64 = 0.014;

/// Metres; about one in SPRUNG is sprung.
pub(crate) const RIVET_SPAN: f64 = 0.075;
pub(crate) const RIVET_OUT: f64 = 0.035;
pub(crate) const RIVET_RADIUS: f64 = 0.011;
pub(crate) const RIVET_HEAD: f64 = 0.008;
pub(crate) const SPRUNG: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tear {
    pub from: Vec3,
    pub to: Vec3,
    pub half: f64,
    pub toward: Vec3,
    pub inside: bool,
    /// Its plate thrown wide into the room by what burst through it.
    pub blown: bool,
}

impl Tear {
    /// Some 15,000 triangles, a few milliseconds: so on any thread but the window's.
    pub fn mesh(&self) -> MeshBuilder {
        let bent = match (self.inside, self.blown) {
            (true, true) => BLOWN,
            (true, false) => 1.0,
            (false, _) => OUTWARD,
        };
        shaped(self.from, self.to, self.half, self.toward, bent)
    }
}

pub struct Rent {
    pub tear: Tear,
    pub x: f64,
    pub inside: bool,
    pub shown: bool,
}

impl Rent {
    /// Inside, in the sea's excluder as her lining is; on her hull the sea covers it once under.
    pub fn kept_from_sea(&self) -> bool {
        self.inside
    }
}

#[derive(Default)]
pub struct GashRents {
    torn: Vec<Rent>,
    laid: usize,
}

impl GashRents {
    pub fn new() -> GashRents {
        GashRents::default()
    }

    pub fn count(&self) -> usize {
        self.laid.min(MOST)
    }

    pub fn torn(&self) -> &[Rent] {
        &self.torn
    }

    /// The oldest goes once MOST are torn; returns the slot, whose mesh is new.
    pub fn lay(&mut self, cue: &FxCue) -> usize {
        let tear = Tear {
            from: cue.position,
            to: cue.end,
            half: cue.radius,
            toward: cue.toward,
            inside: cue.inside,
            blown: matches!(cue.what, What::Rent { blown: true }),
        };
        let index = self.laid % MOST;
        self.laid += 1;
        let rent = Rent {
            tear,
            x: (cue.position.x + cue.end.x) * 0.5,
            inside: cue.inside,
            shown: true,
        };
        if index >= self.torn.len() {
            self.torn.push(rent);
        } else {
            self.torn[index] = rent;
        }

        index
    }

    /// A replay sought back past the strike tears them again.
    pub fn clear(&mut self) {
        for rent in &mut self.torn {
            rent.shown = false;
        }

        self.laid = 0;
    }
}

/// In the sim's axes, a deck's facing up; its petals `bent` times as far as a gash's inside her.
fn shaped(a: Vec3, b: Vec3, half: f64, toward: Vec3, bent: f64) -> MeshBuilder {
    let mut along = b - a;
    let up = if toward.y.abs() > 0.5 {
        Vec3::new(0.0, 0.0, half * 2.0)
    } else {
        Vec3::new(0.0, half * 2.0, 0.0)
    };
    if along.cross(up).dot(toward) < 0.0 {
        along = along * -1.0;
    }

    let facing = along.cross(up).normalized();
    let centre = (a + b) * 0.5;
    let mut torn = Plating::new(centre, along, up, facing, along.length(), half);

    for edge in 0..2 {
        let mut from = 0;
        let mut petal = 0;
        while from < TEARS {
            let span = 2 + (hash((petal * 7) + (edge * 31)) * 3.0) as i32;
            let to = TEARS.min(from + span);
            let bend = bent
                * (PETAL_LEAST
                    + ((PETAL_MOST - PETAL_LEAST) * hash((petal * 13) + (edge * 17) + 5)));
            let curl = bent
                * (CURL_LEAST + ((CURL_MOST - CURL_LEAST) * hash((petal * 5) + (edge * 11) + 3)));
            torn.petal(from, to, edge == 1, bend, curl);
            from = to;
            petal += 1;
        }
    }

    torn.rivets();
    torn.hole();
    torn.mesh
}

fn hash(index: i32) -> f64 {
    crate::maths::unit(1, index as i64)
}

/// From points in a rent a unit long and a unit tall, out of her side in metres.
struct Plating {
    centre: Vec3,
    along: Vec3,
    up: Vec3,
    facing: Vec3,
    length: f64,
    half: f64,
    mesh: MeshBuilder,
}

impl Plating {
    fn new(centre: Vec3, along: Vec3, up: Vec3, facing: Vec3, length: f64, half: f64) -> Plating {
        Plating {
            centre,
            along,
            up,
            facing,
            length: length.max(1e-6),
            half: half.max(1e-6),
            mesh: MeshBuilder::new(PAINTS),
        }
    }

    /// (along, up) in the unit rent, out of her side in metres.
    fn at(&self, place: Vec2, outward: f64) -> glam::Vec3 {
        axes::point(
            self.centre
                + (self.along * place.x)
                + (self.up * place.y)
                + (self.facing * (LIFT + outward)),
        )
    }

    /// In metres.
    fn uv(&self, place: Vec2, outward: f64) -> UvVec {
        UvVec::new(
            (place.x * self.length) as f32,
            ((place.y * self.half * 2.0) + outward) as f32,
        )
    }

    /// A skin each side, PLATE_THICKNESS apart, closed at its curled edge and torn ends.
    fn petal(&mut self, from: i32, to: i32, top: bool, bend: f64, curl: f64) {
        let columns = (to - from + 1) as usize;
        let mut place = vec![[Vec2::new(0.0, 0.0); 4]; columns];
        let mut outward = vec![[0.0f64; 4]; columns];
        for column in 0..columns {
            let index = from + column as i32;
            let (foot_bottom, foot_top) = tear(index, LIP);
            let (tip_bottom, tip_top) = tear(index, 1.0);
            let foot = if top { foot_top } else { foot_bottom };
            let tip = if top { tip_top } else { tip_bottom };
            let tall = (tip_top.y - tip_bottom.y) * self.half * 2.0;
            let out0 = bend * tall;
            let pinch = (std::f64::consts::PI * index as f64 / TEARS as f64).sin();
            place[column][0] = foot;
            outward[column][0] = 0.0;
            place[column][1] = foot + ((tip - foot) * 0.5);
            outward[column][1] = out0 * 0.3;
            place[column][2] = tip;
            outward[column][2] = out0;

            let back = curl * pinch / (self.half * 2.0);
            place[column][3] = Vec2::new(tip.x, tip.y + if top { back } else { -back });
            outward[column][3] = out0 + (curl * pinch * 1.4);
        }

        for column in 0..columns - 1 {
            for row in 0..3 {
                self.quad(
                    [
                        (place[column][row], outward[column][row]),
                        (place[column + 1][row], outward[column + 1][row]),
                        (place[column + 1][row + 1], outward[column + 1][row + 1]),
                        (place[column][row + 1], outward[column][row + 1]),
                    ],
                    true,
                );
            }

            self.quad(
                [
                    (place[column][3], outward[column][3]),
                    (place[column + 1][3], outward[column + 1][3]),
                    (
                        place[column + 1][3],
                        outward[column + 1][3] - PLATE_THICKNESS,
                    ),
                    (place[column][3], outward[column][3] - PLATE_THICKNESS),
                ],
                false,
            );
        }

        for column in [0, columns - 1] {
            for row in 0..3 {
                self.quad(
                    [
                        (place[column][row], outward[column][row]),
                        (place[column][row + 1], outward[column][row + 1]),
                        (
                            place[column][row + 1],
                            (outward[column][row + 1] - PLATE_THICKNESS).max(0.0),
                        ),
                        (
                            place[column][row],
                            (outward[column][row] - PLATE_THICKNESS).max(0.0),
                        ),
                    ],
                    false,
                );
            }
        }
    }

    /// Both ways; with `under`, its plate's other skin too, PLATE_THICKNESS in.
    fn quad(&mut self, corners: [(Vec2, f64); 4], under: bool) {
        let [(a, oa), (b, ob), (c, oc), (d, od)] = corners;
        self.face(PLATE, [(a, oa), (b, ob), (c, oc)]);
        self.face(PLATE, [(a, oa), (c, oc), (d, od)]);
        if under {
            let ua = (oa - PLATE_THICKNESS).max(0.0);
            let ub = (ob - PLATE_THICKNESS).max(0.0);
            let uc = (oc - PLATE_THICKNESS).max(0.0);
            let ud = (od - PLATE_THICKNESS).max(0.0);
            self.face(PLATE, [(a, ua), (b, ub), (c, uc)]);
            self.face(PLATE, [(a, ua), (c, uc), (d, ud)]);
        }
    }

    /// Drawn both ways, each its own flat normal.
    fn face(&mut self, layer: usize, corners: [(Vec2, f64); 3]) {
        let [(a, oa), (b, ob), (c, oc)] = corners;
        let pa = self.at(a, oa);
        let pb = self.at(b, ob);
        let pc = self.at(c, oc);
        let normal = (pb - pa).cross(pc - pa);
        if normal.length_squared() < 1e-14 {
            return;
        }

        let normal = normal.normalize();
        let (ua, ub, uc) = (self.uv(a, oa), self.uv(b, ob), self.uv(c, oc));
        self.mesh
            .curved(layer, [pa, pb, pc], [normal; 3], [ua, ub, uc]);
        self.mesh
            .curved(layer, [pa, pc, pb], [-normal; 3], [ua, uc, ub]);
    }

    /// A sprung one gone, its hole left dark, or half drawn out, proud on its shank.
    fn rivets(&mut self) {
        let span = RIVET_SPAN / self.length;
        let count = (1.0 / span).floor() as i32;
        for edge in 0..2 {
            for at in 1..count {
                let x = (at as f64 * span) - 0.5;
                let share = (x / LIP) + 0.5;
                if share <= 0.04 || share >= 0.96 {
                    continue;
                }

                let index = share * TEARS as f64;
                let whole = (TEARS - 1).min(index.floor() as i32);
                let (b0, t0) = tear(whole, LIP);
                let (b1, t1) = tear(whole + 1, LIP);
                let between = index - whole as f64;
                let foot = if edge == 1 {
                    t0.y + ((t1.y - t0.y) * between)
                } else {
                    b0.y + ((b1.y - b0.y) * between)
                };
                if foot.abs() * self.half * 2.0 < 0.04 {
                    continue;
                }

                let side = if edge == 1 { 1.0 } else { -1.0 };
                let spot = Vec2::new(x, foot + (side * RIVET_OUT / (self.half * 2.0)));
                let which = (at * 3) + (edge * 101);
                let sprung = hash(which) * SPRUNG < 1.0;
                if sprung && hash(which + 1) < 0.5 {
                    self.disc(spot, RIVET_RADIUS * 0.8);
                    continue;
                }

                self.head(spot, if sprung { RIVET_HEAD * 3.0 } else { RIVET_HEAD });
            }
        }
    }

    fn head(&mut self, at: Vec2, proud: f64) {
        let across = RIVET_RADIUS / self.length;
        let tall = RIVET_RADIUS / (self.half * 2.0);
        let foot = proud - RIVET_HEAD;
        let ring = |angle: f64, share: f64| {
            Vec2::new(
                at.x + (angle.cos() * across * share),
                at.y + (angle.sin() * tall * share),
            )
        };
        for side in 0..6 {
            let a0 = side as f64 * std::f64::consts::PI / 3.0;
            let a1 = (side + 1) as f64 * std::f64::consts::PI / 3.0;
            let (p0, p1) = (ring(a0, 1.0), ring(a1, 1.0));
            let (q0, q1) = (ring(a0, 0.5), ring(a1, 0.5));
            self.face(PLATE, [(p0, foot), (p1, foot), (q1, proud)]);
            self.face(PLATE, [(p0, foot), (q1, proud), (q0, proud)]);
            self.face(
                PLATE,
                [(q0, proud), (q1, proud), (at, proud + (RIVET_HEAD * 0.2))],
            );
            if foot > 0.0 {
                let (s0, s1) = (ring(a0, 0.45), ring(a1, 0.45));
                self.face(PLATE, [(s0, 0.0), (s1, 0.0), (s1, foot)]);
                self.face(PLATE, [(s0, 0.0), (s1, foot), (s0, foot)]);
            }
        }
    }

    fn disc(&mut self, at: Vec2, radius: f64) {
        let across = radius / self.length;
        let tall = radius / (self.half * 2.0);
        for side in 0..6 {
            let a0 = side as f64 * std::f64::consts::PI / 3.0;
            let a1 = (side + 1) as f64 * std::f64::consts::PI / 3.0;
            self.face(
                HOLE,
                [
                    (at, 0.001),
                    (
                        Vec2::new(at.x + (a0.cos() * across), at.y + (a0.sin() * tall)),
                        0.001,
                    ),
                    (
                        Vec2::new(at.x + (a1.cos() * across), at.y + (a1.sin() * tall)),
                        0.001,
                    ),
                ],
            );
        }
    }

    fn hole(&mut self) {
        for index in 0..TEARS {
            let (a0, a1) = tear(index, 1.0);
            let (b0, b1) = tear(index + 1, 1.0);
            self.face(HOLE, [(a0, 0.0), (b0, 0.0), (b1, 0.0)]);
            self.face(HOLE, [(a0, 0.0), (b1, 0.0), (a1, 0.0)]);
        }
    }
}

/// The lip's edge is torn on its own, so lip and hole never run as one sawtooth.
pub fn tear(index: i32, grown: f64) -> (Vec2, Vec2) {
    let i = index as f64;
    let along = i / TEARS as f64;
    let x = (along - 0.5) * grown;
    let pinch = (along * std::f64::consts::PI).sin();
    // Torn plate, not a sawtooth: the edge wanders slowly, with a sharp notch here and there.
    let ragged = 0.7
        + (0.16 * ((i * 0.73) + 0.7).sin())
        + (0.06 * ((i * 1.9) + 1.9).sin())
        + notch(index * 3);
    let ragged_too = 0.7
        + (0.16 * ((i * 0.57) + 2.1).sin())
        + (0.06 * ((i * 1.6) + 0.4).sin())
        + notch((index * 3) + 1);
    let torn = (grown - 1.0) * (0.45 + (0.55 * ((i * 0.9) + 1.3).sin().abs()));
    let torn_too = (grown - 1.0) * (0.45 + (0.55 * ((i * 0.7) + 0.2).sin().abs()));
    let half = 0.5 * pinch;
    (
        Vec2::new(x, -half * (ragged + torn)),
        Vec2::new(x, half * (ragged_too + torn_too)),
    )
}

fn notch(index: i32) -> f64 {
    if hash(index) > 0.83 {
        0.1
    } else {
        0.0
    }
}
