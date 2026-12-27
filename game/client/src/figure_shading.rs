//! How a figure's materials are lit (ADR 0039); skin and hair carry their terms in the tangent.

use drawing::figure_look::{self, FigureLook, Figured, Matter};
use drawing::maths::linear;
use glam::{IVec3, Vec2, Vec3};
use shoal_asset::figure::{Figure, FigurePart};
use shoal_render::{Cloth, Eye, Folds, Hair, Pattern, Shading, Skin, TextureHandle, Vertex, Weave};
use std::collections::{BTreeMap, HashMap};
use std::f32::consts::{PI, TAU};

use crate::straps::Clothes;

/// Metres a thinness of 1/e stands for (shading_models.wgsl's SKIN_THIN_METRES).
pub const THIN_METRES: f32 = 0.01;

/// Metres: past it the skin is thick.
const THIN_REACH: f32 = 0.04;

/// Metres inside the corner, so the ray does not meet the corner's own faces.
const THIN_START: f32 = 0.0005;

/// Ways looked along from a thin part's far face, and metres each must be free of flesh.
const OPEN_WAYS: usize = 20;
const OPEN_REACH: f32 = 0.10;
/// Shares of them free: a hollow of the head (a mouth, a socket), and an ear's back.
const OPENS: [f32; 2] = [0.12, 0.45];

/// Metres over a moustache's top (under the nose).
const MOUSTACHE_ROOT: f32 = 0.02;

/// Measured off `assets/textures/figure_eyes`, both eyes on it.
pub const EYES: Eye = Eye {
    irises: [Vec2::new(0.706, 0.296), Vec2::new(0.291, 0.708)],
    iris_radius: 0.112,
    limbus: 0.55,
    iris: None,
};

/// Metres to a unit of uv over the face, and where its nose's tip lies on every figure's map.
const FACE_SCALE: f32 = 1.36;
const NOSE: Vec2 = Vec2::new(0.8794, 0.5186);

/// Hairs to a metre of a beard: coarser than life, as a head's drawn strands are.
const FUR: f32 = 950.0;
/// Across a lock, about a centimetre of them.
const LOCK_HAIRS: f32 = 18.0;

/// How much of what its texture shows is raised.
const RELIEF: f32 = 1.0;

/// Metres about a hair's foot the skin is darkened, and how many feet leave none of it bare.
const ROOTED: f32 = 0.005;
const ROOTS_WHOLE: f32 = 42.0;
/// What locks lie on: how much of it hides skin, feet to its square metre, and how far about each.
const SHEET_THERE: f32 = 0.2;
const SHEET_ROOTS: f32 = 140_000.0;
const SHEET_ROOTED: f32 = 0.012;
/// Of the hair's own colour, the skin's under it.
const ROOTS_DARK: f32 = 0.55;

/// Metres down the face from the nose's tip (x), and to either side of it (y, never negative).
pub fn face_at(uv: [f32; 2]) -> Vec2 {
    let off = (Vec2::from(uv) - NOSE) * FACE_SCALE;
    Vec2::new(off.x, off.y.abs())
}

/// Where a jaw is bearded, in `face_at`'s metres.
pub struct BeardLine {
    /// Before the ear, down the jaw, under the chin, each with half its width there.
    jaw: [(Vec2, f32); 5],
    /// Metres it thins out over, up the cheek and down the throat.
    edge: [f32; 2],
}

pub const BEARD_LINE: BeardLine = BeardLine {
    jaw: [
        (Vec2::new(-0.046, 0.161), 0.001),
        (Vec2::new(0.002, 0.151), 0.005),
        (Vec2::new(0.048, 0.116), 0.012),
        (Vec2::new(0.082, 0.062), 0.018),
        (Vec2::new(0.092, 0.0), 0.019),
    ],
    edge: [0.016, 0.026],
};

impl BeardLine {
    /// 0 bare, 1 thick.
    pub fn grows(&self, uv: [f32; 2]) -> f32 {
        // The body's map has other skin past the face's own piece.
        if uv[0] < 0.6 || uv[1] < 0.2 || uv[1] > 0.84 {
            return 0.0;
        }
        let at = face_at(uv);
        let on_jaw = self
            .jaw
            .windows(2)
            .map(|line| {
                let ((from, narrow), (to, broad)) = (line[0], line[1]);
                let along = to - from;
                let share = ((at - from).dot(along) / along.length_squared()).clamp(0.0, 1.0);
                let nearest = from + along * share;
                let edge = self.edge[usize::from(at.x > nearest.x)];
                let past = at.distance(nearest) - (narrow + (broad - narrow) * share);
                1.0 - (past / edge).clamp(0.0, 1.0)
            })
            .fold(0.0, f32::max);
        // The chin up to the lower lip.
        let chin = ((at - Vec2::new(0.078, 0.0)) / Vec2::new(0.022, 0.036)).length();
        let on_chin = 1.0 - ((chin - 0.8) / 0.4).clamp(0.0, 1.0);
        on_jaw.max(on_chin)
    }
}

/// The upper lip, drooping to past the corners of the mouth; 0 bare, 1 thick.
pub fn moustache(uv: [f32; 2]) -> f32 {
    let at = face_at(uv);
    let droop = 0.0165 + 7.0 * at.y * at.y;
    let off = Vec2::new((at.x - droop) / 0.0085, at.y / 0.037);
    if uv[0] < 0.6 {
        return 0.0;
    }
    1.0 - ((off.length() - 0.65) / 0.45).clamp(0.0, 1.0)
}

/// What is shaven or grown over, so darker.
fn bristles(uv: [f32; 2]) -> f32 {
    BEARD_LINE.grows(uv).max(moustache(uv) * 0.9)
}

/// Where the wind reddens a face: nose, cheeks and ears.
fn flushes(uv: [f32; 2]) -> f32 {
    let at = face_at(uv);
    [
        (Vec2::new(-0.004, 0.0), 0.016, 0.9),
        (Vec2::new(-0.006, 0.078), 0.030, 0.75),
        (Vec2::new(-0.040, 0.194), 0.030, 0.8),
    ]
    .into_iter()
    .map(|(middle, wide, most)| most * (-(at.distance(middle) / wide).powi(2)).exp())
    .fold(0.0, f32::max)
}

pub fn shading_of(matter: Matter) -> Shading {
    match matter {
        Matter::Skin => Shading::Skin(Skin {
            relief: RELIEF,
            ..Skin::default()
        }),
        Matter::Hair => Shading::Hair(Hair::default()),
        Matter::Eye => Shading::Eye(EYES),
        Matter::Wool => Shading::Cloth(Cloth::WOOL),
        Matter::Cotton => Shading::Cloth(Cloth::COTTON),
        Matter::Linen => Shading::Cloth(Cloth::LINEN),
        Matter::Silk => Shading::Cloth(Cloth::SILK),
        Matter::Felt => Shading::Cloth(Cloth::FELT),
        Matter::Plain => Shading::Standard,
    }
}

/// Twilled cotton, its uv in metres.
pub fn sash() -> Shading {
    Shading::Cloth(Cloth {
        weave: Weave {
            threads: 1.0 / 0.0011,
            twill: true,
            relief: 0.5,
            ..Weave::NONE
        },
        ..Cloth::COTTON
    })
}

/// `metres` to a unit of the part's uv; none where its map is too stretched to weave on.
pub fn dressed(
    look: &FigureLook,
    slot: &str,
    metres: Option<f32>,
    folds: Option<TextureHandle>,
) -> Shading {
    let matter = figure_look::matter_of(slot);
    match (shading_of(matter), metres) {
        (Shading::Skin(skin), _) => Shading::Skin(Skin {
            flush: look.flush,
            stubble: look.stubble(),
            roots: (look.in_locks()).then(|| linear(look.hair).truncate() * ROOTS_DARK),
            ..skin
        }),
        (Shading::Eye(eye), _) => Shading::Eye(Eye {
            iris: Some(look.iris.truncate()),
            ..eye
        }),
        (Shading::Hair(hair), _) if slot == figure_look::BEARD => Shading::Hair(Hair {
            fur: FUR * FACE_SCALE,
            ..hair
        }),
        (Shading::Hair(hair), _) if slot == figure_look::LOCKS => Shading::Hair(Hair {
            locks: LOCK_HAIRS,
            ..hair
        }),
        // Lashes too: cut out, they are ticks, and a brow is its darkest line alone.
        (Shading::Hair(hair), _) if slot == "Brows" => Shading::Hair(Hair {
            sheer: true,
            ..hair
        }),
        (Shading::Cloth(cloth), metres) => Shading::Cloth(Cloth {
            weave: Weave {
                folds: folds.map(|map| Folds { map, deep: 1.0 }),
                ..metres.map_or(Weave::NONE, |m| weave_of(look, slot, matter, m))
            },
            ..cloth
        }),
        (as_is, _) => as_is,
    }
}

fn weave_of(look: &FigureLook, slot: &str, matter: Matter, metres: f32) -> Weave {
    let woven = look.woven(slot);
    let knitted = matches!(slot, figure_look::KNITTED | figure_look::MUFFLER);
    // Metres a thread, whether twilled, how coarse.
    let (thread, twill, relief) = match matter {
        Matter::Wool if knitted => (0.0062, false, 1.0),
        Matter::Wool => (0.0011, true, 0.6),
        Matter::Cotton => (0.0011, false, 0.6),
        Matter::Linen => (0.0010, false, 0.5),
        Matter::Silk => (0.0009, true, 0.3),
        _ => (f32::INFINITY, false, 0.0),
    };
    Weave {
        threads: metres / thread,
        twill,
        relief,
        pattern: match woven.figured {
            _ if knitted => Pattern::Knit,
            _ if slot.starts_with(figure_look::GREATCOAT) => Pattern::Tailored,
            _ if slot == figure_look::LIFEBELT => Pattern::Quilted,
            Figured::Plain => Pattern::Plain,
            Figured::Pinstripe => Pattern::Pinstripe,
            Figured::Stripe => Pattern::Stripe,
            Figured::Herringbone => Pattern::Herringbone,
            Figured::Check => Pattern::Check,
            Figured::Spots => Pattern::Spots,
        },
        repeats: metres / woven.repeat.max(1e-3),
        contrast: woven.contrast,
        folds: None,
    }
}

/// Metres to a unit of its uv, the middle of its faces' by area; none where u and v differ much.
pub fn metres_a_unit(part: &FigurePart) -> Option<f32> {
    let mut faces: Vec<[f32; 3]> = Vec::new();
    for t in part.indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| &part.vertices[i as usize].base);
        let side = |to: &Vertex| {
            let along = Vec3::from(to.pos) - Vec3::from(a.pos);
            (along, Vec2::from(to.uv) - Vec2::from(a.uv))
        };
        let ((e1, d1), (e2, d2)) = (side(b), side(c));
        let det = d1.perp_dot(d2);
        if det.abs() < 1e-12 {
            continue;
        }
        let u = (e1 * d2.y - e2 * d1.y) / det;
        let v = (e2 * d1.x - e1 * d2.x) / det;
        faces.push([u.length(), v.length(), e1.cross(e2).length()]);
    }
    let half = faces.iter().map(|f| f[2]).sum::<f32>() * 0.5;
    let mut middle = |of: usize| {
        faces.sort_by(|a, b| a[of].total_cmp(&b[of]));
        let mut sum = 0.0;
        let at = faces.iter().find(|f| {
            sum += f[2];
            sum >= half
        });
        at.map(|f| f[of])
    };
    let (u, v) = (middle(0)?, middle(1)?);
    (u.max(v) < 2.0 * u.min(v)).then(|| (u * v).sqrt())
}

fn matter_of_part(figure: &Figure, part: &FigurePart) -> Matter {
    part.material
        .and_then(|m| figure.materials.get(m))
        .map_or(Matter::Plain, |m| figure_look::matter_of(&m.name))
}

/// Where hair stands in the skin: each lock's foot, and for many of them what they all lie on.
struct Roots(HashMap<IVec3, Vec<Foot>>);

#[derive(Clone, Copy)]
struct Foot {
    at: Vec3,
    many: f32,
    /// Metres about it.
    rooted: f32,
}

impl Roots {
    fn cell(at: Vec3) -> IVec3 {
        (at / (2.0 * SHEET_ROOTED)).floor().as_ivec3()
    }

    /// Of heads whose hair is in locks, once `along_locks` has turned their v the right way up.
    fn of(figure: &Figure) -> Roots {
        let mut cells: HashMap<IVec3, Vec<Foot>> = HashMap::new();
        let mut stands = |foot: Foot| cells.entry(Roots::cell(foot.at)).or_default().push(foot);
        for part in &figure.parts {
            if !figure_look::is_head_in_locks(&part.name) {
                continue;
            }
            // In the locks' own order: in a hash's, what they sum to would differ in its last bits.
            let mut feet: BTreeMap<i32, (f32, Vec3)> = BTreeMap::new();
            for (v, area) in part.vertices.iter().zip(areas(part)) {
                let ([u, along], at) = (v.base.uv, Vec3::from(v.base.pos));
                if along >= 0.0 {
                    let foot = feet.entry(u.floor() as i32).or_insert((along, at));
                    if along < foot.0 {
                        *foot = (along, at);
                    }
                } else if u.fract() > SHEET_THERE {
                    stands(Foot {
                        at,
                        many: SHEET_ROOTS * area,
                        rooted: SHEET_ROOTED,
                    });
                }
            }
            for (_, at) in feet.into_values() {
                stands(Foot {
                    at,
                    many: 1.0,
                    rooted: ROOTED,
                });
            }
        }
        Roots(cells)
    }

    /// 0 bare, 1 all hair.
    fn at(&self, at: Vec3) -> f32 {
        let middle = Roots::cell(at);
        let mut many = 0.0;
        for k in 0..27 {
            let beside = IVec3::new(k % 3, k / 3 % 3, k / 9) - 1;
            for foot in self.0.get(&(middle + beside)).into_iter().flatten() {
                many += foot.many * (-(foot.at.distance(at) / foot.rooted).powi(2)).exp();
            }
        }
        (many / ROOTS_WHOLE).min(1.0)
    }
}

/// Square metres: by corner, its share of the faces it is in.
fn areas(part: &FigurePart) -> Vec<f32> {
    let mut areas = vec![0.0; part.vertices.len()];
    for face in part.indices.as_chunks::<3>().0 {
        let corners = face.map(|at| at as usize);
        let [a, b, c] = corners.map(|at| Vec3::from(part.vertices[at].base.pos));
        for at in corners {
            areas[at] += (b - a).cross(c - a).length() / 6.0;
        }
    }
    areas
}

/// Skin given its thinness and hair combed; how many parts were readied.
pub fn ready(figure: &mut Figure) -> usize {
    let matters: Vec<Matter> = figure
        .parts
        .iter()
        .map(|part| matter_of_part(figure, part))
        .collect();
    let mut readied = 0;
    for (part, matter) in figure.parts.iter_mut().zip(&matters) {
        let slot = part
            .material
            .and_then(|m| figure.materials.get(m))
            .map_or("", |m| m.name.as_str());
        match matter {
            Matter::Skin => thin_skin(part),
            Matter::Hair => {
                if slot == figure_look::LOCKS {
                    along_locks(part);
                } else {
                    comb(part, root_of(slot, part));
                }
            }
            Matter::Wool | Matter::Cotton | Matter::Linen | Matter::Silk => {
                grain(part, slot);
                continue;
            }
            _ => continue,
        }
        readied += 1;
    }
    let roots = Roots::of(figure);
    for (part, matter) in figure.parts.iter_mut().zip(&matters) {
        if *matter != Matter::Skin {
            continue;
        }
        for v in &mut part.vertices {
            let blood = flushes(v.base.uv) - roots.at(v.base.pos.into());
            v.base.uv1 = Vertex::uv1_from([bristles(v.base.uv), 0.5 + 0.5 * blood]);
        }
    }
    readied
}

/// Metres out to an armhole, and how high a sleeve lies, arms out as figures are bound.
const ARMHOLE: f32 = 0.185;
const SLEEVES_OVER: f32 = 1.2;
/// Shares of an island out along an arm over which it is a sleeve, and under which a body.
const SLEEVE_WHOLE: f32 = 0.6;
const BODY_WHOLE: f32 = 0.3;
/// Cosine under which two halves cut alike are one piece.
const CUT_ALIKE: f32 = 0.97;
/// Times a face takes the piece two of its neighbours share, so no pattern breaks face by face.
const PIECE_ROUNDS: usize = 6;

fn as_their_neighbours<L: Copy + PartialEq>(mut labels: Vec<L>, indices: &[u32]) -> Vec<L> {
    let faces = indices.as_chunks::<3>().0;
    let sides_of =
        |&[a, b, c]: &[u32; 3]| [[a, b], [b, c], [c, a]].map(|[p, q]| [p.min(q), p.max(q)]);
    let mut sides: HashMap<[u32; 2], Vec<usize>> = HashMap::new();
    for (at, face) in faces.iter().enumerate() {
        for side in sides_of(face) {
            sides.entry(side).or_default().push(at);
        }
    }
    let beside: Vec<Vec<usize>> = faces
        .iter()
        .enumerate()
        .map(|(at, face)| {
            let met = sides_of(face).into_iter().flat_map(|side| &sides[&side]);
            met.copied().filter(|&other| other != at).collect()
        })
        .collect();
    for _ in 0..PIECE_ROUNDS {
        labels = (0..labels.len())
            .map(|at| {
                let near: Vec<L> = beside[at].iter().map(|&other| labels[other]).collect();
                let shared = near
                    .iter()
                    .find(|&&one| near.iter().filter(|&&other| other == one).count() >= 2);
                shared.copied().unwrap_or(labels[at])
            })
            .collect();
    }
    labels
}

/// Metres a limb's middle is told by.
const LIMB_STEP: f32 = 0.05;
const LIMB_STEPS: usize = 24;

/// Where a limb's middle lies across it, by how far along it: metres times area, and the area.
#[derive(Clone, Copy, Default)]
struct Limb([Vec3; LIMB_STEPS]);

impl Limb {
    fn step(&self, at: f32) -> Vec3 {
        self.0[(at.max(0.0) as usize).min(LIMB_STEPS - 1)]
    }

    fn passes(&mut self, along: f32, across: Vec2, area: f32) {
        let at = ((along / LIMB_STEP) as usize).min(LIMB_STEPS - 1);
        self.0[at] += (across * area).extend(area);
    }

    fn middle(&self, along: f32) -> Vec2 {
        let at = along / LIMB_STEP - 0.5;
        let low = at.floor();
        let near = self.step(low).lerp(self.step(low + 1.0), at - low);
        near.truncate() / near.z.max(1e-9)
    }
}

/// The map a garment is laid out on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Worn {
    Body,
    Legs,
    /// None that is painted: a cap, a tie, a starched front, a skirt whose pleats are its own.
    Plain,
}

fn worn_as(slot: &str) -> Worn {
    match slot.split_once('.').map_or(slot, |(_, part)| part) {
        "Coat" | "Bodice" | "Shirt" | "Waistcoat" => Worn::Body,
        "Trousers" => Worn::Legs,
        _ => Worn::Plain,
    }
}

/// As coat.wgsl's: metres round a body, a sleeve and a leg, and what a quarter of uv1 holds.
const TRUNK_ROUND: f32 = 1.037;
const SLEEVE_ROUND: f32 = 0.36;
const LEG_ROUND: f32 = 0.4;
const WORN_WIDE: f32 = 2.4;
const WORN_HIGH: f32 = 2.0;

/// Where a garment's corners lie on it, round it and along it (coat.wgsl, `garment_at`).
struct LaidOut {
    worn: Worn,
    /// Left and right.
    limbs: [Limb; 2],
}

impl LaidOut {
    fn new(worn: Worn, faces: impl Iterator<Item = ([Vec3; 3], bool)>) -> LaidOut {
        let mut limbs = [Limb::default(); 2];
        for ([a, b, c], sleeve) in faces {
            let middle = (a + b + c) / 3.0;
            let (along, across) = match worn {
                Worn::Body if sleeve => (middle.x.abs(), Vec2::new(middle.y, middle.z)),
                Worn::Legs => (middle.y, Vec2::new(middle.x.abs(), middle.z)),
                _ => continue,
            };
            let area = (b - a).cross(c - a).length();
            limbs[usize::from(middle.x < 0.0)].passes(along, across, area);
        }
        LaidOut { worn, limbs }
    }

    fn marks(&self, corners: [Vec3; 3], sleeve: bool) -> [[u16; 2]; 3] {
        let middle = corners.iter().sum::<Vec3>() / 3.0;
        let right = middle.x < 0.0;
        let limb = &self.limbs[usize::from(right)];
        let (of, round) = match self.worn {
            Worn::Body if sleeve => (1.0, SLEEVE_ROUND),
            Worn::Body => (0.0, TRUNK_ROUND),
            Worn::Legs => (2.0, LEG_ROUND),
            Worn::Plain => return [Vertex::uv1_from([0.875, 0.5]); 3],
        };
        // Its turn from a sleeve's top or a body's front, and metres out along it or up.
        let lies = |at: Vec3| match self.worn {
            Worn::Body if sleeve => {
                let off = Vec2::new(at.y, at.z) - limb.middle(at.x.abs());
                (off.y.atan2(off.x), at.x.abs())
            }
            Worn::Legs => {
                let off = Vec2::new(at.x.abs(), at.z) - limb.middle(at.y);
                (off.x.atan2(off.y), at.y)
            }
            _ => (at.x.atan2(at.z), at.y),
        };
        let (about, _) = lies(middle);
        let further = if of > 0.0 && right { 2.0 * round } else { 0.0 };
        corners.map(|at| {
            let (turn, along) = lies(at);
            // Every corner on its face's side of where the map ends.
            let turn = about + (turn - about + PI).rem_euclid(TAU) - PI;
            let across = (turn / TAU * round + further) / WORN_WIDE;
            Vertex::uv1_from([(of + 0.5 + across) / 4.0, along / WORN_HIGH])
        })
    }
}

/// As figure_detail.wgsl's: of tangent w past 1, what tells a radian.
const HANG_TURNS: f32 = 0.06;

/// Marks in tangent w the way each piece hangs on its own map, in uv1 where on the garment it lies.
pub fn grain(part: &mut FigurePart, slot: &str) {
    if !part.morphs.is_empty() {
        return;
    }
    let mut island: Vec<u32> = (0..part.vertices.len() as u32).collect();
    fn root(island: &mut [u32], mut at: u32) -> u32 {
        while island[at as usize] != at {
            island[at as usize] = island[island[at as usize] as usize];
            at = island[at as usize];
        }
        at
    }
    for t in part.indices.as_chunks::<3>().0 {
        for pair in [[t[0], t[1]], [t[1], t[2]]] {
            let [a, b] = pair.map(|i| root(&mut island, i));
            island[a.max(b) as usize] = a.min(b);
        }
    }
    let out_at_arm = |middle: Vec3| middle.x.abs() > ARMHOLE && middle.y > SLEEVES_OVER;
    // An island's area, and how much of it is out along an arm.
    let mut cut: HashMap<u32, Vec2> = HashMap::new();
    for t in part.indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| Vec3::from(part.vertices[i as usize].base.pos));
        let area = (b - a).cross(c - a).length();
        let sleeve = f32::from(u8::from(out_at_arm((a + b + c) / 3.0)));
        *cut.entry(root(&mut island, t[0])).or_default() += Vec2::new(area, area * sleeve);
    }
    // By island, whether a sleeve, and side.
    let mut pieces: Vec<((u32, bool, bool), Vec2)> = Vec::new();
    let mut hangs: HashMap<(u32, bool, bool), Vec2> = HashMap::new();
    for t in part.indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| part.vertices[i as usize].base);
        let [pa, pb, pc] = [a, b, c].map(|v| Vec3::from(v.pos));
        let middle = (pa + pb + pc) / 3.0;
        let island = root(&mut island, t[0]);
        let of = cut[&island];
        // Cut out as a sleeve or as a body whole; only a coat in one piece is parted at the armhole.
        let sleeve = match of.y / of.x.max(1e-12) {
            share if share > SLEEVE_WHOLE => true,
            share if share < BODY_WHOLE => false,
            _ => out_at_arm(middle),
        };
        let left = middle.x > 0.0;
        let piece = (island, sleeve, left);
        let down = match (sleeve, left) {
            (true, true) => Vec3::X,
            (true, false) => Vec3::NEG_X,
            _ => Vec3::NEG_Y,
        };
        let (e1, e2) = (pb - pa, pc - pa);
        let (d1, d2) = (
            Vec2::from(b.uv) - Vec2::from(a.uv),
            Vec2::from(c.uv) - Vec2::from(a.uv),
        );
        let face = e1.cross(e2);
        let area = face.length_squared();
        if area < 1e-16 {
            pieces.push((piece, Vec2::ZERO));
            continue;
        }
        let along = down - face * (face.dot(down) / area);
        let (s1, s2) = (
            along.cross(e2).dot(face) / area,
            e1.cross(along).dot(face) / area,
        );
        let own = (d1 * s1 + d2 * s2).normalize_or_zero() * area.sqrt();
        pieces.push((piece, own));
        *hangs.entry(piece).or_default() += own;
    }
    // The cut seldom runs just down the middle: each face goes with the half that hangs its way.
    for ((island, sleeve, left), own) in &mut pieces {
        let of = |left: bool| {
            hangs
                .get(&(*island, *sleeve, left))
                .copied()
                .unwrap_or_default()
        };
        let nearer = |left: bool| own.dot(of(left).normalize_or_zero());
        if !*sleeve && nearer(!*left) > nearer(*left) + 0.3 * own.length() {
            *left = !*left;
        }
    }
    let labels = pieces.iter().map(|(piece, _)| *piece).collect();
    let labels = as_their_neighbours(labels, &part.indices);
    for ((piece, _), label) in pieces.iter_mut().zip(labels) {
        *piece = label;
    }
    let hang = |piece: (u32, bool, bool)| {
        let (island, sleeve, left) = piece;
        let own = hangs.get(&piece).copied().unwrap_or_default();
        let other = hangs
            .get(&(island, sleeve, !left))
            .copied()
            .unwrap_or_default();
        let alike = own.normalize_or_zero().dot(other.normalize_or_zero()) > CUT_ALIKE;
        let both = if alike { own + other } else { own };
        both.normalize_or(Vec2::Y)
    };
    let corners = |t: &[u32; 3]| t.map(|i| Vec3::from(part.vertices[i as usize].base.pos));
    let faces = part.indices.as_chunks::<3>().0.iter().zip(&pieces);
    let laid = LaidOut::new(
        worn_as(slot),
        faces.clone().map(|(t, piece)| (corners(t), piece.0 .1)),
    );
    let marks: Vec<[[u16; 2]; 3]> = faces
        .map(|(t, piece)| laid.marks(corners(t), piece.0 .1))
        .collect();
    let mut marked: HashMap<(u32, [u16; 2], u32), u32> = HashMap::new();
    let mut taken = vec![false; part.vertices.len()];
    let faces = part.indices.as_chunks_mut::<3>().0.iter_mut();
    for ((t, piece), marks) in faces.zip(&pieces).zip(marks) {
        let way = hang(piece.0);
        let carries = 1.0 + HANG_TURNS * way.x.atan2(way.y).rem_euclid(TAU);
        for (i, mark) in t.iter_mut().zip(marks) {
            let was = *i;
            *i = *marked
                .entry((was, mark, carries.to_bits()))
                .or_insert_with(|| {
                    let mut v = part.vertices[was as usize];
                    v.base.uv1 = mark;
                    v.base.tangent[3] = carries.copysign(v.base.tangent[3]);
                    if std::mem::replace(&mut taken[was as usize], true) {
                        part.vertices.push(v);
                        part.vertices.len() as u32 - 1
                    } else {
                        part.vertices[was as usize] = v;
                        was
                    }
                });
        }
    }
}

/// Of the ways out from here, how many meet no flesh: 0 as few as in a hollow, 1 enough.
fn opens(flesh: &Clothes, at: Vec3, out: Vec3) -> f32 {
    let (aside, along) = out.any_orthonormal_pair();
    let from = at + out * THIN_START;
    // The straightest first, no more of them than it takes: most skin has air behind it.
    let mut free = (0..OPEN_WAYS).rev().filter(|&k| {
        let turn = k as f32 * 2.399_963;
        let ahead = (k as f32 + 0.5) / OPEN_WAYS as f32;
        let round = aside * turn.cos() + along * turn.sin();
        let way = out * ahead + round * (1.0 - ahead * ahead).sqrt();
        !flesh.meets(from, way, OPEN_REACH)
    });
    let enough = (OPENS[1] * OPEN_WAYS as f32).ceil() as usize;
    let open = free.by_ref().take(enough).count() as f32 / OPEN_WAYS as f32;
    ((open - OPENS[0]) / (OPENS[1] - OPENS[0])).clamp(0.0, 1.0)
}

/// Tangent w = 2 + exp(-thickness / THIN_METRES), less in a hollow or before one: a mouth's lining.
pub fn thin_skin(part: &mut FigurePart) {
    let flesh = Clothes::new(&[&*part]);
    let thin: Vec<f32> = part
        .vertices
        .iter()
        .map(|v| {
            let at = Vec3::from(v.base.pos);
            let Some(normal) = Vec3::from(v.base.normal).try_normalize() else {
                return 0.0;
            };
            let from = at - normal * THIN_START;
            flesh
                .cast(from, -normal, THIN_REACH, Some(false))
                .map_or(0.0, |found| {
                    let far = flesh.point(&found).0;
                    let open = opens(&flesh, far, -normal).min(opens(&flesh, at, normal));
                    (-far.distance(at) / THIN_METRES).exp() * open
                })
        })
        .collect();
    for (v, thin) in part.vertices.iter_mut().zip(thin) {
        v.base.tangent[3] = 2.0 + thin;
    }
}

/// A moustache from under the nose, brows from between them, a head of hair from its crown.
fn root_of(slot: &str, part: &FigurePart) -> Vec3 {
    let (low, high) = part.vertices.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), v| {
            let p = Vec3::from(v.base.pos);
            (low.min(p), high.max(p))
        },
    );
    let middle = (low + high) * 0.5;
    match figure_look::FigureLook::set_of(slot) {
        figure_look::MOUSTACHE => Vec3::new(middle.x, high.y + MOUSTACHE_ROOT, middle.z),
        "Brows" => middle,
        _ => Vec3::new(middle.x, high.y, middle.z),
    }
}

/// As `comb`, the way each lock's v grows, turned back from the file's upside-down.
fn along_locks(part: &mut FigurePart) {
    for v in &mut part.vertices {
        v.base.uv[1] = 1.0 - v.base.uv[1];
    }
    let mut ways = vec![Vec3::ZERO; part.vertices.len()];
    for face in part.indices.as_chunks::<3>().0 {
        let [a, b, c] = face.map(|at| &part.vertices[at as usize].base);
        let [p, q, r] = [a, b, c].map(|v| Vec3::from(v.pos));
        let out = (q - p).cross(r - p).normalize_or_zero();
        let grows = (r - q) * a.uv[1] + (p - r) * b.uv[1] + (q - p) * c.uv[1];
        for at in face {
            ways[*at as usize] += out.cross(grows);
        }
    }
    for (v, way) in part.vertices.iter_mut().zip(ways) {
        let normal = Vec3::from(v.base.normal).normalize_or(Vec3::Y);
        let strand = (way - normal * way.dot(normal)).try_normalize();
        let strand = strand.unwrap_or_else(|| normal.any_orthonormal_vector());
        // Under the locks v runs from -2 at the line to -1.
        let gone = v.base.uv[1] + if v.base.uv[1] < 0.0 { 2.0 } else { 0.0 };
        v.base.tangent = [strand.x, strand.y, strand.z, 3.0 - gone.clamp(0.0, 1.0)];
    }
}

/// Tangent along the strand from `root`; w = 2 + nearness to the root (1 at it, 0 furthest).
pub fn comb(part: &mut FigurePart, root: Vec3) {
    let furthest = part
        .vertices
        .iter()
        .map(|v| Vec3::from(v.base.pos).distance(root))
        .fold(0.0_f32, f32::max)
        .max(1e-4);
    for v in &mut part.vertices {
        let at = Vec3::from(v.base.pos);
        let normal = Vec3::from(v.base.normal).normalize_or(Vec3::Y);
        let along = |way: Vec3| (way - normal * way.dot(normal)).try_normalize();
        let strand = along(at - root)
            .or_else(|| along(Vec3::NEG_Y))
            .unwrap_or_else(|| normal.any_orthonormal_vector());
        let near = 1.0 - (at.distance(root) / furthest).clamp(0.0, 1.0);
        v.base.tangent = [strand.x, strand.y, strand.z, 2.0 + near];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shoal_render::SkinnedVertex;

    fn corner(pos: Vec3, normal: Vec3) -> SkinnedVertex {
        let mut v = SkinnedVertex::default();
        v.base.pos = pos.into();
        v.base.normal = normal.into();
        v.base.tangent = [1.0, 0.0, 0.0, 1.0];
        v.weights = [1.0, 0.0, 0.0, 0.0];
        v
    }

    fn part(vertices: Vec<SkinnedVertex>, indices: Vec<u32>) -> FigurePart {
        FigurePart {
            name: "Body".into(),
            vertices,
            indices,
            material: None,
            morphs: Vec::new(),
        }
    }

    /// A 4 cm square facing +Z at z = 0, over a 6 cm one facing -Z behind it.
    fn slab(thickness: f32) -> FigurePart {
        let mut vertices = Vec::new();
        for (z, normal, half) in [(0.0, Vec3::Z, 0.02), (-thickness, Vec3::NEG_Z, 0.03)] {
            for (x, y) in [(-half, -half), (half, -half), (half, half), (-half, half)] {
                vertices.push(corner(Vec3::new(x, y, z), normal));
            }
        }
        // Front wound to face +Z, back to face -Z.
        let indices = vec![0, 1, 2, 0, 2, 3, 4, 6, 5, 4, 7, 6];
        part(vertices, indices)
    }

    #[test]
    fn a_piece_is_marked_with_the_way_it_hangs_on_its_map() {
        // A square of a trunk laid on its side on the map, and one of a sleeve sharing an edge.
        let square = |x: f32, y: f32| {
            [(0.0, 0.0), (0.02, 0.0), (0.02, 0.02), (0.0, 0.02)].map(|(dx, dy)| {
                let mut v = corner(Vec3::new(x + dx, y + dy, 0.0), Vec3::Z);
                v.base.uv = [y + dy, x + dx];
                v
            })
        };
        let vertices = [square(0.05, 1.0), square(0.3, 1.4)].concat();
        let mut cloth = part(vertices, vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]);
        // One of them is laid the other way about on its map.
        cloth.vertices[5].base.tangent[3] = -1.0;
        grain(&mut cloth, "Suit.Coat");
        let hangs = |v: usize| {
            let turn = (cloth.vertices[v].base.tangent[3].abs() - 1.0) / HANG_TURNS;
            Vec2::new(turn.sin(), turn.cos())
        };
        assert!(hangs(0).distance(Vec2::NEG_X) < 1e-3, "{}", hangs(0));
        assert!(hangs(4).distance(Vec2::Y) < 1e-3, "{}", hangs(4));
        assert!(cloth.vertices[5].base.tangent[3] < 0.0 && cloth.vertices[4].base.tangent[3] > 0.0);
        assert_eq!(metres_a_unit(&cloth).map(f32::round), Some(1.0));
    }

    /// As coat.wgsl's `garment_at`: what it is there, metres round it, and along it.
    fn garment_at(v: &SkinnedVertex) -> (i32, Vec2) {
        let [x, y] = v.base.uv1_f32();
        let of = (x * 4.0).floor().min(3.0);
        let round = (x * 4.0 - of - 0.5) * WORN_WIDE;
        (of as i32, Vec2::new(round, y * WORN_HIGH))
    }

    #[test]
    fn a_sleeve_is_laid_out_round_and_along_its_arm() {
        const ROUND: u32 = 12;
        let mut vertices = Vec::new();
        for side in [1.0, -1.0] {
            for ring in 0..6 {
                for k in 0..ROUND {
                    let (sin, cos) = (k as f32 / ROUND as f32 * TAU).sin_cos();
                    let normal = Vec3::new(0.0, cos, sin);
                    let out = 0.25 + 0.05 * ring as f32;
                    vertices.push(corner(
                        normal * 0.06 + Vec3::new(side * out, 1.4, 0.02),
                        normal,
                    ));
                }
            }
        }
        let mut indices = Vec::new();
        for tube in 0..2 {
            for ring in 0..5 {
                for k in 0..ROUND {
                    let at = |ring: u32, k: u32| (tube * 6 + ring) * ROUND + k % ROUND;
                    let (a, b) = (at(ring, k), at(ring, k + 1));
                    let (c, d) = (at(ring + 1, k + 1), at(ring + 1, k));
                    indices.extend([a, b, c, a, c, d]);
                }
            }
        }
        let mut sleeves = part(vertices, indices);
        grain(&mut sleeves, "Suit.Coat");
        let apart = |a: f32, b: f32| ((a - b) / SLEEVE_ROUND + 0.5).rem_euclid(1.0) - 0.5;
        for v in &sleeves.vertices {
            let (of, at) = garment_at(v);
            let [x, y, z] = v.base.pos;
            assert_eq!(of, 1);
            assert!((at.y - x.abs()).abs() < 1e-3);
            let turn = (z - 0.02).atan2(y - 1.4) / TAU * SLEEVE_ROUND;
            assert!(apart(at.x, turn).abs() < 0.01, "{at} for {turn}");
            assert_eq!(at.x > SLEEVE_ROUND, x < 0.0, "{at} at {x}");
        }
        for t in sleeves.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| garment_at(&sleeves.vertices[i as usize]).1.x);
            let wide = a.max(b).max(c) - a.min(b).min(c);
            assert!(wide < 0.1, "a face across the map's end: {wide}");
        }
    }

    #[test]
    fn garments_are_laid_out_as_the_shader_reads_them() {
        let coat = include_str!("../../../shoal/shoal_render/src/shaders/coat.wgsl");
        for (name, metres) in [
            ("COAT_ROUND", TRUNK_ROUND),
            ("COAT_SLEEVE", SLEEVE_ROUND),
            ("WORN_LEG_ROUND", LEG_ROUND),
            ("WORN_WIDE", WORN_WIDE),
        ] {
            let told = format!("const {name}: f32 = {metres};");
            assert!(coat.contains(&told), "{told}");
        }
        assert!(coat.contains(&format!("const WORN_HIGH: f32 = {WORN_HIGH:.1};")));
        let detail = include_str!("../../../shoal/shoal_render/src/shaders/figure_detail.wgsl");
        assert!(detail.contains(&format!("const HANG_TURNS: f32 = {HANG_TURNS};")));
    }

    #[test]
    fn hair_grows_on_the_jaw_and_lip_alone() {
        let (nose, chin, cheek) = ([0.879, 0.5186], [0.942, 0.517], [0.869, 0.459]);
        assert!(BEARD_LINE.grows(chin) > 0.9);
        for bare in [nose, cheek] {
            assert_eq!(BEARD_LINE.grows(bare), 0.0);
            assert_eq!(moustache(bare), 0.0);
        }
        assert!(moustache([0.892, 0.5186]) > 0.9);
        assert!(flushes(nose) > 0.5 && flushes(chin) < 0.1);
    }

    #[test]
    fn thin_skin_is_marked_by_how_thin_it_is() {
        let mut ear = slab(0.005);
        thin_skin(&mut ear);
        let want = 2.0 + (-0.5_f32).exp();
        for v in &ear.vertices[..4] {
            assert!(
                (v.base.tangent[3] - want).abs() < 2e-3,
                "{}",
                v.base.tangent[3]
            );
        }
        let mut finger = slab(0.016);
        thin_skin(&mut finger);
        assert!(finger.vertices[0].base.tangent[3] < ear.vertices[0].base.tangent[3]);
        // Past the reach, or with no far face at all, it is thick.
        let mut thick = slab(0.06);
        thin_skin(&mut thick);
        let mut lone = slab(0.005);
        lone.indices.truncate(6);
        thin_skin(&mut lone);
        assert_eq!(thick.vertices[0].base.tangent[3], 2.0);
        assert_eq!(lone.vertices[0].base.tangent[3], 2.0);
    }

    #[test]
    fn a_lip_over_a_mouth_lets_no_light_through() {
        let mut lip = slab(0.005);
        let half = 0.04;
        let floor = |x: f32, y: f32| Vec3::new(x * half, y * half, -0.05);
        let round = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let mut wall = |corners: [Vec3; 4]| {
            let base = lip.vertices.len() as u32;
            let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
            lip.vertices
                .extend(corners.map(|at| corner(at, normal.normalize())));
            lip.indices
                .extend([0, 1, 2, 0, 2, 3].map(|index| base + index));
        };
        wall(round.map(|(x, y)| floor(x, y)));
        for k in 0..4 {
            let (a, b) = (round[k], round[(k + 1) % 4]);
            let (a, b) = (floor(a.0, a.1), floor(b.0, b.1));
            wall([a, b, b.with_z(-0.005), a.with_z(-0.005)]);
        }
        let lining = lip.vertices.len();
        let within = Vec3::new(0.0, 0.0, -0.005);
        lip.vertices.push(corner(within, Vec3::NEG_Z));
        thin_skin(&mut lip);
        assert_eq!(lip.vertices[0].base.tangent[3], 2.0);
        assert_eq!(lip.vertices[lining].base.tangent[3], 2.0);
    }

    #[test]
    fn hair_is_combed_out_from_its_root_over_its_surface() {
        // A cap of corners on a 10 cm ball, its crown at the top.
        let mut vertices = Vec::new();
        for ring in 1..6 {
            let tilt = ring as f32 * 0.25;
            for at in 0..8 {
                let turn = at as f32 * std::f32::consts::TAU / 8.0;
                let normal =
                    Vec3::new(tilt.sin() * turn.cos(), tilt.cos(), tilt.sin() * turn.sin());
                vertices.push(corner(normal * 0.1, normal));
            }
        }
        let mut hair = part(vertices, Vec::new());
        let crown = Vec3::new(0.0, 0.1, 0.0);
        comb(&mut hair, crown);
        for v in &hair.vertices {
            let t = Vec3::new(v.base.tangent[0], v.base.tangent[1], v.base.tangent[2]);
            let normal = Vec3::from(v.base.normal);
            assert!((t.length() - 1.0).abs() < 1e-4);
            assert!(t.dot(normal).abs() < 1e-4, "along the surface");
            assert!(t.y < 0.0, "down from the crown");
            assert!((2.0..=3.0).contains(&v.base.tangent[3]));
        }
        // Nearer the crown, nearer the root.
        assert!(hair.vertices[0].base.tangent[3] > hair.vertices[39].base.tangent[3]);
        assert!((hair.vertices[39].base.tangent[3] - 2.0).abs() < 1e-4);
    }

    #[test]
    fn a_lock_lies_from_its_root_to_its_tip() {
        // A strip 10 cm up a wall, its file's v upside down.
        let at = |x: f32, y: f32| {
            let mut v = corner(Vec3::new(x, y, 0.0), Vec3::Z);
            v.base.uv = [7.0 + x * 100.0, 1.0 - y * 10.0];
            v
        };
        let strip = vec![
            at(0.002, 0.0),
            at(0.008, 0.0),
            at(0.002, 0.1),
            at(0.008, 0.1),
        ];
        let mut lock = part(strip, vec![0, 1, 3, 0, 3, 2]);
        along_locks(&mut lock);
        for v in &lock.vertices {
            let [x, y, z, near] = v.base.tangent;
            assert!(Vec3::new(x, y, z).distance(Vec3::Y) < 1e-4);
            assert!((near - (3.0 - v.base.pos[1] * 10.0)).abs() < 1e-4);
            assert!((v.base.uv[1] - v.base.pos[1] * 10.0).abs() < 1e-5);
        }
    }

    #[test]
    fn a_corner_at_its_root_is_combed_down() {
        let mut hair = part(vec![corner(Vec3::ZERO, Vec3::Z)], Vec::new());
        comb(&mut hair, Vec3::ZERO);
        let t = hair.vertices[0].base.tangent;
        assert_eq!([t[0], t[1], t[2]], [0.0, -1.0, 0.0]);
        // Facing straight up, nothing is down the surface: any way along it.
        let mut flat = part(vec![corner(Vec3::ZERO, Vec3::Y)], Vec::new());
        comb(&mut flat, Vec3::ZERO);
        let t = flat.vertices[0].base.tangent;
        assert!(Vec3::new(t[0], t[1], t[2]).dot(Vec3::Y).abs() < 1e-4);
    }

    #[test]
    fn each_matter_is_lit_by_its_model() {
        assert!(matches!(shading_of(Matter::Skin), Shading::Skin(_)));
        assert!(matches!(shading_of(Matter::Hair), Shading::Hair(_)));
        assert_eq!(shading_of(Matter::Eye), Shading::Eye(EYES));
        assert_eq!(shading_of(Matter::Silk), Shading::Cloth(Cloth::SILK));
        assert_eq!(shading_of(Matter::Wool), Shading::Cloth(Cloth::WOOL));
        assert_eq!(shading_of(Matter::Plain), Shading::Standard);
    }

    #[test]
    fn the_thinness_is_measured_as_the_shader_reads_it() {
        let wgsl = include_str!("../../../shoal/shoal_render/src/shaders/shading_models.wgsl");
        assert!(wgsl.contains(&format!("const SKIN_THIN_METRES: f32 = {THIN_METRES};")));
    }

    #[test]
    fn the_figures_skin_and_hair_are_readied() {
        let (_, before) = &crate::people::tests::filed_figures()[0];
        let mut figure = before.clone();
        let readied = ready(&mut figure);
        assert!(readied >= 4, "{readied}");
        let mut thin = 0;
        for (part, was) in figure.parts.iter().zip(&before.parts) {
            let matter = matter_of_part(before, was);
            for (v, w) in part.vertices.iter().zip(&was.vertices) {
                match matter {
                    Matter::Skin | Matter::Hair => {
                        assert!((2.0..=3.0).contains(&v.base.tangent[3]), "{}", part.name);
                        thin += usize::from(matter == Matter::Skin && v.base.tangent[3] > 2.3);
                    }
                    _ => {
                        let (now, then) = (v.base.tangent, w.base.tangent);
                        assert_eq!(now[..3], then[..3], "{}", part.name);
                        assert_eq!(now[3] > 0.0, then[3] > 0.0, "{}", part.name);
                        assert!((1.0..1.5).contains(&now[3].abs()), "{}", part.name);
                    }
                }
            }
        }
        // Ears, fingers, the nose's wings and eyelids are thin.
        assert!(thin > 100, "{thin}");
    }

    #[test]
    fn skin_is_dark_where_hair_stands_in_it_and_nowhere_on_the_face() {
        for (name, filed) in crate::people::tests::filed_figures() {
            let mut figure = filed.clone();
            ready(&mut figure);
            let body = figure.parts.iter().find(|part| part.name == "Body");
            let mut dark = 0;
            for v in &body.expect("a body").vertices {
                let blood = v.base.uv1_f32()[1];
                dark += usize::from(blood < 0.15);
                if v.base.uv[0] > 0.6 && face_at(v.base.uv).length() < 0.045 {
                    assert!(blood > 0.499, "{name}: {blood} by the nose");
                }
                assert!(blood > 0.499 || v.base.pos[1] > 1.40, "{name}: {v:?}");
            }
            assert!(dark > 150, "{name}: {dark}");
        }
    }
}
