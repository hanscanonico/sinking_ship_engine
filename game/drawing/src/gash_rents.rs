//! The rents the iceberg tore in her plating along the gash (Unity's `GashRents`, the Godot
//! game's BreachFx rents): each a dark hole, ragged along its top and bottom and pinched to
//! nothing at its ends, ringed by a torn lip of bare steel, lying on a room's lining or on her
//! hull from the strike on (`GashPlanner`'s Rent cues). The lip and the sea behind the hole
//! light themselves faintly, so a dark room still shows the wound. Each is a small mesh of its
//! own in her ship space, made once as it is torn, under the piece of her it lies in.
//!
//! Unity held a MeshRenderer per rent and two coats made from her steel's paint; here each
//! rent is a `MeshBuilder` of two paints — `LIP` (her torn plate) and `HOLE` (the sea behind
//! it) — and what the client needs to hang and coat it.
//!
//! **Client glue.** At load, make two coats from her steel's paint: the lip `BARE_STEEL`,
//! metallic 0.6, smoothness 0.45, its scan kept, glowing `LIP_GLOW` nits; the hole `HOLE_SEA`,
//! no metal, smoothness `HOLE_SMOOTHNESS`, no maps, glowing `HOLE_GLOW` nits (colours are
//! Unity's, sRGB: take each to linear for the glow). For each `Rent` cue `SinkingFx` plays,
//! `lay` it, and (re)upload the mesh of the slot it returns: no shadow, on `LAYER_INSIDE` when
//! the rent is `inside` and the open-air layer when not; a rent `kept_from_sea` is drawn in the
//! sea's excluder too (`LAYER_NO_SEA`), as her lining is, or the ocean shows through its hole.
//! Once she is in pieces, hang each shown rent under the piece of her its `x` lies along
//! (`fx_pieces::along`). A seek back past the strike `clear`s it.

use crate::axes;
use crate::fx_cue::FxCue;
use crate::mesh_builder::MeshBuilder;
use glam::Vec2 as UvVec;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

/// How many rents are drawn at once, at most.
pub const MOST: usize = 24;

/// The lip is this much bigger than the hole it rings, and the hole stands this far off it, in
/// metres, so the lip never hides it.
pub const LIP: f64 = 1.3;
pub const LIFT: f64 = 0.02;

/// How many points round each of a rent's torn edges.
pub const TEARS: i32 = 30;

/// The hole's dark sea and the lip's bare steel (the Godot game's, sRGB), and how brightly
/// each lights itself, in nits.
pub const HOLE_SEA: [f32; 3] = [0.051, 0.133, 0.161];
pub const BARE_STEEL: [f32; 3] = [0.3, 0.29, 0.28];
pub const LIP_GLOW: f32 = 0.08;
pub const HOLE_GLOW: f32 = 0.8;

/// How smooth the sea behind the hole is: wet, catching the light of the room.
pub const HOLE_SMOOTHNESS: f32 = 0.9;

/// A rent's two paints: her torn plate (Unity's submesh 0) and the dark sea behind the hole and
/// in the sprung rivets' holes (submesh 1).
pub const PLATE: usize = 0;
pub const HOLE: usize = 1;
pub const PAINTS: usize = 2;

/// How far a petal stands out at its tip, at least and at most, as a share of the rent's
/// height there; a rent on her hull, OUTWARD of that.
pub(crate) const PETAL_LEAST: f64 = 0.12;
pub(crate) const PETAL_MOST: f64 = 0.32;
pub(crate) const OUTWARD: f64 = 0.3;

/// How far each petal's lip curls over past its tip, at least and at most, in metres; how
/// thick her plate is.
pub(crate) const CURL_LEAST: f64 = 0.015;
pub(crate) const CURL_MOST: f64 = 0.05;
pub(crate) const PLATE_THICKNESS: f64 = 0.014;

/// Her rivets along a tear's foot: how far apart, how far out from the torn edge, how big, how
/// proud; about one in SPRUNG is sprung.
pub(crate) const RIVET_SPAN: f64 = 0.075;
pub(crate) const RIVET_OUT: f64 = 0.035;
pub(crate) const RIVET_RADIUS: f64 = 0.011;
pub(crate) const RIVET_HEAD: f64 = 0.008;
pub(crate) const SPRUNG: f64 = 3.0;

/// One rent laid in her plating.
pub struct Rent {
    /// Its plate and its hole, in her ship space (the drawing's axes).
    pub mesh: MeshBuilder,
    /// Where it lies along her, as torn.
    pub x: f64,
    /// Inside her, on a room's lining; else on her hull.
    pub inside: bool,
    /// Whether it is drawn: torn and not cleared since.
    pub shown: bool,
}

impl Rent {
    /// Inside her it is in the sea's excluder, as her lining is; on her hull the sea covers it
    /// once it is under.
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

    /// How many rents are torn in her.
    pub fn count(&self) -> usize {
        self.laid.min(MOST)
    }

    /// Every rent slot, each where it lies along her, as torn, and what draws it.
    pub fn torn(&self) -> &[Rent] {
        &self.torn
    }

    /// Lays the rent a cue tells of in her plating, there from now on: the oldest goes once
    /// MOST are torn. The slot it went into, whose mesh is new.
    pub fn lay(&mut self, cue: &FxCue) -> usize {
        let mesh = shape(cue.position, cue.end, cue.radius, cue.toward, cue.inside);
        let index = self.laid % MOST;
        self.laid += 1;
        let rent = Rent {
            mesh,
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

    /// Nothing torn: a replay sought back past the strike tears them again.
    pub fn clear(&mut self) {
        for rent in &mut self.torn {
            rent.shown = false;
        }

        self.laid = 0;
    }
}

/// A rent from a to b in her ship space (the sim's axes), half as tall either side of them,
/// facing toward: her torn plate (`PLATE`) — its edges round the hole bent out toward where it
/// faces in petals, each torn from the next, PLATE_THICKNESS thick, each lip curled over, and a
/// row of rivets along the tear's foot, some sprung — and the dark sea behind it (`HOLE`), with
/// the sprung rivets' holes. A rent inside her is bent in, as the sea burst it; one on her hull
/// only OUTWARD as far. Every face is drawn both ways, so it shows from either side.
pub fn shape(a: Vec3, b: Vec3, half: f64, toward: Vec3, inside: bool) -> MeshBuilder {
    let mut along = b - a;
    let up = Vec3::new(0.0, half * 2.0, 0.0);
    if along.cross(up).dot(toward) < 0.0 {
        along = along * -1.0;
    }

    let facing = along.cross(up).normalized();
    let centre = (a + b) * 0.5;
    let mut torn = Plating::new(centre, along, up, facing, along.length(), half);
    let bent = if inside { 1.0 } else { OUTWARD };

    // The petals of each edge, top and bottom: so many tears each, bent each its own.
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

/// A number in [0, 1) from another, the same every time.
fn hash(index: i32) -> f64 {
    crate::maths::unit(1, index as i64)
}

/// A rent's mesh as it is built, from points in a rent a unit long and a unit tall and how far
/// out of her side, in metres.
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

    /// A point of the rent: (along, up) in the unit rent, out of her side in metres.
    fn at(&self, place: Vec2, outward: f64) -> glam::Vec3 {
        axes::point(
            self.centre
                + (self.along * place.x)
                + (self.up * place.y)
                + (self.facing * (LIFT + outward)),
        )
    }

    /// Its place on the paint, in metres.
    fn uv(&self, place: Vec2, outward: f64) -> UvVec {
        UvVec::new(
            (place.x * self.length) as f32,
            ((place.y * self.half * 2.0) + outward) as f32,
        )
    }

    /// A petal of torn plate from tear to tear along one edge: from its foot on her side (the
    /// lip's tear) out to its tip (the hole's), bent out a share of the rent's height there,
    /// its lip curled over so far; a skin each side, PLATE_THICKNESS apart, its curled edge and
    /// its torn ends closed.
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

            // The lip curled over its tip: back toward its foot, and further out.
            let back = curl * pinch / (self.half * 2.0);
            place[column][3] = Vec2::new(tip.x, tip.y + if top { back } else { -back });
            outward[column][3] = out0 + (curl * pinch * 1.4);
        }

        for column in 0..columns - 1 {
            for row in 0..3 {
                self.quad(
                    place[column][row],
                    outward[column][row],
                    place[column + 1][row],
                    outward[column + 1][row],
                    place[column + 1][row + 1],
                    outward[column + 1][row + 1],
                    place[column][row + 1],
                    outward[column][row + 1],
                    true,
                );
            }

            // The plate's edge along its curled lip.
            self.quad(
                place[column][3],
                outward[column][3],
                place[column + 1][3],
                outward[column + 1][3],
                place[column + 1][3],
                outward[column + 1][3] - PLATE_THICKNESS,
                place[column][3],
                outward[column][3] - PLATE_THICKNESS,
                false,
            );
        }

        // Its torn ends: the plate's thickness along each, from its foot to its lip.
        for column in [0, columns - 1] {
            for row in 0..3 {
                self.quad(
                    place[column][row],
                    outward[column][row],
                    place[column][row + 1],
                    outward[column][row + 1],
                    place[column][row + 1],
                    (outward[column][row + 1] - PLATE_THICKNESS).max(0.0),
                    place[column][row],
                    (outward[column][row] - PLATE_THICKNESS).max(0.0),
                    false,
                );
            }
        }
    }

    /// A four-cornered face of her plate, both ways; with under, its plate's other skin too,
    /// PLATE_THICKNESS in.
    #[allow(clippy::too_many_arguments)]
    fn quad(
        &mut self,
        a: Vec2,
        oa: f64,
        b: Vec2,
        ob: f64,
        c: Vec2,
        oc: f64,
        d: Vec2,
        od: f64,
        under: bool,
    ) {
        self.face(PLATE, a, oa, b, ob, c, oc);
        self.face(PLATE, a, oa, c, oc, d, od);
        if under {
            let ua = (oa - PLATE_THICKNESS).max(0.0);
            let ub = (ob - PLATE_THICKNESS).max(0.0);
            let uc = (oc - PLATE_THICKNESS).max(0.0);
            let ud = (od - PLATE_THICKNESS).max(0.0);
            self.face(PLATE, a, ua, b, ub, c, uc);
            self.face(PLATE, a, ua, c, uc, d, ud);
        }
    }

    /// A triangle drawn both ways, each its own flat normal.
    #[allow(clippy::too_many_arguments)]
    fn face(&mut self, layer: usize, a: Vec2, oa: f64, b: Vec2, ob: f64, c: Vec2, oc: f64) {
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

    /// The rivets along each tear's foot, RIVET_OUT beyond it on her side and RIVET_SPAN apart:
    /// a low head each, but about one in SPRUNG sprung — gone, its hole left dark, or half drawn
    /// out of it, standing proud on its shank.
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

    /// A rivet's head, a low cone of six sides, its top so proud; drawn half out, its shank
    /// under it.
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
            self.face(PLATE, p0, foot, p1, foot, q1, proud);
            self.face(PLATE, p0, foot, q1, proud, q0, proud);
            self.face(PLATE, q0, proud, q1, proud, at, proud + (RIVET_HEAD * 0.2));
            if foot > 0.0 {
                let (s0, s1) = (ring(a0, 0.45), ring(a1, 0.45));
                self.face(PLATE, s0, 0.0, s1, 0.0, s1, foot);
                self.face(PLATE, s0, 0.0, s1, foot, s0, foot);
            }
        }
    }

    /// A sprung rivet's hole: a dark disc of six sides on her side.
    fn disc(&mut self, at: Vec2, radius: f64) {
        let across = radius / self.length;
        let tall = radius / (self.half * 2.0);
        for side in 0..6 {
            let a0 = side as f64 * std::f64::consts::PI / 3.0;
            let a1 = (side + 1) as f64 * std::f64::consts::PI / 3.0;
            self.face(
                HOLE,
                at,
                0.001,
                Vec2::new(at.x + (a0.cos() * across), at.y + (a0.sin() * tall)),
                0.001,
                Vec2::new(at.x + (a1.cos() * across), at.y + (a1.sin() * tall)),
                0.001,
            );
        }
    }

    /// The dark sea behind the hole, filling the hole's tear from end to end.
    fn hole(&mut self) {
        for index in 0..TEARS {
            let (a0, a1) = tear(index, 1.0);
            let (b0, b1) = tear(index + 1, 1.0);
            self.face(HOLE, a0, 0.0, b0, 0.0, b1, 0.0);
            self.face(HOLE, a0, 0.0, b1, 0.0, a1, 0.0);
        }
    }
}

/// The index-th of TEARS + 1 points along a rent's bottom and top edges, grown times its size,
/// as (along, up) in a rent a unit long and a unit tall: ragged, the same every time. The
/// lip's edge is torn on its own, never the hole's again a size up, so the two never run as
/// one sawtooth.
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

/// A sharp notch torn into an edge at about one point in six, else nothing.
fn notch(index: i32) -> f64 {
    if hash(index) > 0.83 {
        0.1
    } else {
        0.0
    }
}
