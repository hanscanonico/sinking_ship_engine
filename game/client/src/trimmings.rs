//! What the files lack, made as each is bound, +Z ahead: beards, belts, chains, folds (ADR 0163).

use crate::figure_shading::{face_at, moustache, BEARD_LINE};
use crate::straps::{outward, split, Clothes};
use drawing::figure_look::{self, FAR};
use glam::{Vec2, Vec3};
use shoal_asset::figure::{Figure, FigurePart, MorphTarget};
use shoal_asset::{MaterialLook, ModelMaterial};
use shoal_render::{MaterialFactors, SkinnedVertex, Vertex};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

/// Of skin under every outfit, so none comes through a shirt as a shoulder turns.
const TUCK: f32 = 0.012;
/// Under a lifebelt's straps too, which go with the breast while a shoulder goes with its arm.
const BELT_TUCK: f32 = 0.032;
/// Metres either side of the skin cloth is looked for, and a lifebelt over it.
const TUCK_REACH: f32 = 0.04;
const BELT_REACH: f32 = 0.09;

/// What a man may wear over his shoulders, each outfit whole.
const OUTFITS: [&[&str]; 4] = [
    &["HandVested", "HandFront", "HandBand", "HandWaistcoat"],
    &["Hand", "HandFront", "HandBand"],
    &["Jacket", "JacketFront", "JacketCollar"],
    &["Suit", "SuitFront", "SuitCollar"],
];

/// Metres a hair grows out at the chin, and the shells it is drawn in.
const SHORT: (f32, usize) = (0.011, 6);
const FULL: (f32, usize) = (0.040, 14);
const MOUSTACHE: (f32, usize) = (0.010, 7);
const FAR_SHELLS: usize = 4;
/// Metres long a hair hangs by its own weight; of its tip's weight, the neck's share at the chin.
const HANGS_AT: f32 = 0.042;
const TIPS_LAG: f32 = 0.10;

const FOLDS: f32 = 13.0;
/// Metres a skirt's folds stand out at its hem and at its waist.
const FOLD_HEM: f32 = 0.030;
const FOLD_WAIST: f32 = 0.003;

/// Metres out from the neck's middle a collar is looked for: short of a shoulder.
const NECK_ROOM: f32 = 0.115;

/// Metres the hair under a cap stands.
const SCALP: (f32, usize) = (0.007, 4);
/// Metres a style stands off the scalp at most; the eyes' height, and over it the ears' tops.
const SCALP_REACH: f32 = 0.016;
const BROW: f32 = 1.594;
const OVER_EARS: f32 = 0.015;
/// Metres ahead past which the skin under a style is bare brow.
const TEMPLE: f32 = 0.072;

const BELT_HIGH: f32 = 0.021;
/// Metres its middle lies off what it is fastened round, over that one's folds.
const BELT_OFF: f32 = 0.0035;
const BELT_STEPS: usize = 64;
const CHAIN_THICK: f32 = 0.0019;
/// Half a lens across and up, and metres it stands before the eye.
const LENS: Vec3 = Vec3::new(0.0215, 0.0185, 0.013);
const RIM: f32 = 0.0011;

/// After `straps::lay_braces` and `figure_shading::ready`, whose marks on the skin it reads.
pub fn lay(figure: &mut Figure) {
    let Some(body) = skin_of(figure, "Body") else {
        return;
    };
    let tucked = tuck(figure);
    scalps(figure);
    for (name, folds) in [(figure_look::SKIRT, 2), ("Skirt_LOD1", 1)] {
        for part in figure.parts.iter_mut().filter(|p| p.name == name) {
            fold(part, folds);
        }
    }
    let skin = figure.parts[body].clone();
    let far_skin = skin_of(figure, "Body_LOD1")
        .map_or(&skin, |at| &figure.parts[at])
        .clone();
    let flesh = Clothes::new(&[&skin]);
    let woman = figure.parts.iter().any(|p| p.name == figure_look::SKIRT);
    let mut made: Vec<(String, &str, FigurePart)> = Vec::new();
    let mut add = |name: &str, slot: &'static str, part: FigurePart| {
        made.push((name.to_owned(), slot, part));
    };
    if woman {
        let (band, buckle) = belt(&worn(figure, &[figure_look::SKIRT, figure_look::BLOUSE]));
        add(figure_look::BELT, figure_look::BELT, band);
        add(figure_look::BUCKLE, figure_look::BRASS, buckle);
        let (lace, brooch) = chemisette(&eased(&skin, &tucked), &flesh);
        add(figure_look::CHEMISETTE, figure_look::CHEMISETTE, lace);
        add(figure_look::BROOCH, figure_look::BRASS, brooch);
    } else {
        let names = &figure.skeleton.names;
        let neck = (figure.skeleton.joint_nodes.iter())
            .position(|&node| names[node].eq_ignore_ascii_case("neck_01"))
            .map(|joint| joint as u32);
        for (name, (length, shells)) in
            [(figure_look::BEARD, SHORT), (figure_look::FULL_BEARD, FULL)]
        {
            let far = format!("{name}{FAR}");
            for (name, on, shells) in [(name, &skin, shells), (&far, &far_skin, FAR_SHELLS)] {
                add(name, figure_look::BEARD, beard(on, neck, length, shells));
            }
        }
        // Not the film's own, in single hairs, whose name begins with it.
        figure
            .parts
            .retain(|p| p.name.strip_suffix(FAR).unwrap_or(&p.name) != figure_look::MOUSTACHE);
        let (length, shells) = MOUSTACHE;
        let far = format!("{}{FAR}", figure_look::MOUSTACHE);
        for (name, shells, on) in [
            (figure_look::MOUSTACHE, shells, &skin),
            (&far, FAR_SHELLS, &far_skin),
        ] {
            let grown = fur(
                on,
                shells,
                |v| moustache(v.base.uv),
                |v, grows| {
                    // Fuller toward its ends.
                    length * (0.55 + 0.45 * grows) * (0.8 + face_at(v.base.uv).y / 0.1)
                },
            );
            add(name, figure_look::BEARD, grown);
        }
        let vest = worn(figure, &["HandWaistcoat"]);
        add(figure_look::CHAIN, figure_look::BRASS, chain(&vest));
        let shirt = worn(figure, &["Hand", "HandFront", "HandBand"]);
        let mut collar = named(figure, &["HandBand"]);
        collar.push(&skin);
        let cloth = neckerchief(&shirt, &Clothes::new(&collar));
        add(figure_look::NECKERCHIEF, figure_look::NECKERCHIEF, cloth);
    }
    if let Some(eyes) = eyes_of(figure) {
        let rims = spectacles(eyes, &flesh);
        add(figure_look::SPECTACLES, figure_look::BRASS, rims);
    }
    for (name, slot, mut part) in made {
        if part.indices.is_empty() {
            continue;
        }
        part.name = name;
        part.material = Some(slot_of(figure, slot));
        figure.parts.push(part);
    }
}

/// The material of that slot, made if the figure has none.
fn slot_of(figure: &mut Figure, slot: &str) -> usize {
    if let Some(at) = figure.materials.iter().position(|m| m.name == slot) {
        return at;
    }
    let (metallic, roughness) = match slot {
        figure_look::BRASS => (1.0, 0.28),
        figure_look::BELT => (0.0, 0.42),
        _ => (0.0, 0.85),
    };
    figure.materials.push(ModelMaterial {
        name: slot.to_owned(),
        desc: MaterialFactors {
            metallic,
            roughness,
            casts_shadow: slot != figure_look::BEARD,
            ..MaterialFactors::default()
        },
        base_color: None,
        normal: None,
        orm: None,
        look: MaterialLook {
            tint_slot: Some(slot.to_owned()),
            skins: Vec::new(),
        },
    });
    figure.materials.len() - 1
}

fn slot_is(figure: &Figure, part: &FigurePart, slot: &str) -> bool {
    part.material
        .and_then(|m| figure.materials.get(m))
        .is_some_and(|m| m.name == slot)
}

fn skin_of(figure: &Figure, name: &str) -> Option<usize> {
    figure
        .parts
        .iter()
        .position(|p| p.name == name && slot_is(figure, p, figure_look::SKIN_SLOT))
}

fn named<'a>(figure: &'a Figure, names: &[&str]) -> Vec<&'a FigurePart> {
    figure
        .parts
        .iter()
        .filter(|p| names.contains(&p.name.as_str()))
        .collect()
}

fn worn(figure: &Figure, names: &[&str]) -> Clothes {
    Clothes::new(&named(figure, names))
}

pub(crate) fn bounds<'a>(vertices: impl Iterator<Item = &'a SkinnedVertex>) -> (Vec3, Vec3) {
    vertices.fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), v| {
            let p = Vec3::from(v.base.pos);
            (low.min(p), high.max(p))
        },
    )
}

/// The middles of the two eyes, right then left, at their fronts.
fn eyes_of(figure: &Figure) -> Option<[Vec3; 2]> {
    let eyes = figure
        .parts
        .iter()
        .find(|p| p.name == "Body" && slot_is(figure, p, "Eyes"))?;
    Some([-1.0f32, 1.0].map(|side| {
        let (low, high) = bounds(eyes.vertices.iter().filter(|v| v.base.pos[0] * side > 0.0));
        ((low + high) * 0.5).with_z(high.z)
    }))
}

/// Skin every outfit covers drawn in under it; how far each corner of the near skin went.
fn tuck(figure: &mut Figure) -> Vec<f32> {
    let blouse: &[&[&str]] = &[&[figure_look::BLOUSE]];
    let covers: Vec<Clothes> = OUTFITS
        .iter()
        .chain(blouse)
        .map(|names| named(figure, names))
        .filter(|parts| !parts.is_empty())
        .map(|parts| Clothes::new(&parts))
        .collect();
    let mut went = Vec::new();
    if covers.is_empty() {
        return went;
    }
    let belt = worn(figure, &[figure_look::LIFEBELT]);
    for name in ["Body_LOD1", "Body"] {
        let Some(at) = skin_of(figure, name) else {
            continue;
        };
        went = vec![0.0; figure.parts[at].vertices.len()];
        for (v, went) in figure.parts[at].vertices.iter_mut().zip(&mut went) {
            let p = Vec3::from(v.base.pos);
            let n = Vec3::from(v.base.normal).normalize_or(Vec3::Y);
            // Wrists stay: an eye looks down its own sleeves.
            if p.x.abs() > 0.25 || p.y < 1.2 {
                continue;
            }
            let covered = covers.iter().all(|cloth| {
                cloth
                    .cast(p + n * TUCK_REACH, -n, TUCK_REACH * 1.5, Some(true))
                    .is_some()
            });
            if covered {
                let belted = belt.cast(p + n * BELT_REACH, -n, BELT_REACH, Some(true));
                *went = if belted.is_some() { BELT_TUCK } else { TUCK };
                v.base.pos = (p - n * *went).into();
            }
        }
    }
    went
}

/// Short hair on the scalp where a style is cut away to go under a cap.
fn scalps(figure: &mut Figure) {
    let eyes = eyes_of(figure);
    for far in ["", FAR] {
        let Some(body) = skin_of(figure, &format!("Body{far}")) else {
            continue;
        };
        let brow = eyes.map_or(BROW, |[eye, _]| eye.y);
        for style in figure_look::HAIR_STYLES {
            let hair = worn(figure, &[style]);
            let cut = worn(figure, &[&format!("{style}{}", figure_look::CAPPED)]);
            let skin = &figure.parts[body];
            let mut grown = skin.clone();
            for v in &mut grown.vertices {
                let p = Vec3::from(v.base.pos);
                let n = Vec3::from(v.base.normal).normalize_or(Vec3::Y);
                let on = |hair: &Clothes| {
                    let found = hair.cast(p - n * 0.004, n, SCALP_REACH, None);
                    f32::from(u8::from(found.is_some()))
                };
                let over = f32::from(u8::from(p.y > brow + OVER_EARS && p.z < TEMPLE));
                v.base.uv1 = Vertex::uv1_from([on(&cut), on(&hair) * over]);
            }
            let (length, shells) = SCALP;
            let grows = |v: &SkinnedVertex| v.base.uv1_f32()[1];
            // Flat under what is left of the style.
            let long = |v: &SkinnedVertex, _| length * (1.0 - 0.85 * v.base.uv1_f32()[0]);
            let mut part = fur(&grown, shells, grows, long);
            if part.indices.is_empty() {
                continue;
            }
            part.name = format!("{style}{}{far}", figure_look::SCALP);
            part.material = Some(slot_of(figure, figure_look::BEARD));
            figure.parts.push(part);
        }
    }
}

/// Folds let down from the waist, over a mesh split finer to hold them.
fn fold(part: &mut FigurePart, splits: usize) {
    let cloth = Clothes::new(&[&*part]);
    let laid = part.vertices.len();
    for _ in 0..splits {
        (part.vertices, part.indices) = split(&part.vertices, &part.indices);
    }
    let (low, high) = bounds(part.vertices.iter());
    let middle = (low + high) * 0.5;
    for (at, v) in part.vertices.iter_mut().enumerate() {
        let p = Vec3::from(v.base.pos);
        if at >= laid {
            if let Some((found, _)) = cloth.nearest(p) {
                (v.joints, v.weights) = cloth.skin(&found);
            }
        }
        let round = (p.x - middle.x).atan2(p.z - middle.z);
        let down = ((high.y - p.y) / (high.y - low.y)).clamp(0.0, 1.0);
        // Uneven, as cloth hangs: the folds wander and some are deeper.
        let wander = 0.9 * (round * 2.0 + 0.7).sin() + 0.5 * (round * 5.0 + down * 1.1).sin();
        let deep = 0.72 + 0.28 * (round * 3.0 + 2.0).sin();
        let wave = 0.5 + 0.5 * (round * FOLDS + wander).cos();
        let out = (FOLD_WAIST + (FOLD_HEM - FOLD_WAIST) * down.powf(0.8)) * deep;
        let away = Vec3::from(v.base.normal).with_y(0.0).normalize_or_zero();
        v.base.pos = (p + away * out * wave).into();
    }
    part.morphs.clear();
    smooth(&mut part.vertices, &part.indices);
}

/// Normals made anew from the faces, over uv seams, but not over an edge turned past 70 degrees.
pub(crate) fn smooth(vertices: &mut [SkinnedVertex], indices: &[u32]) {
    let key = |p: [f32; 3]| p.map(|c| (c * 2e4).round() as i32);
    let mut faces: HashMap<[i32; 3], Vec<Vec3>> = HashMap::new();
    for t in indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| Vec3::from(vertices[i as usize].base.pos));
        let face = (b - a).cross(c - a);
        for &i in t {
            faces
                .entry(key(vertices[i as usize].base.pos))
                .or_default()
                .push(face);
        }
    }
    for v in vertices {
        let was = Vec3::from(v.base.normal).normalize_or(Vec3::Y);
        let sum: Vec3 = faces
            .get(&key(v.base.pos))
            .into_iter()
            .flatten()
            .filter(|face| face.normalize_or_zero().dot(was) > 0.34)
            .sum();
        let n = sum.normalize_or(was);
        let t = Vec3::from_slice(&v.base.tangent[..3]);
        let t = (t - n * n.dot(t)).normalize_or(n.any_orthonormal_vector());
        v.base.normal = n.into();
        v.base.tangent = [t.x, t.y, t.z, v.base.tangent[3]];
    }
}

/// One step of a thing swept along a way: an ellipse of half axes `across` and `out`.
#[derive(Clone, Copy)]
struct Ring {
    at: Vec3,
    across: Vec3,
    out: Vec3,
}

#[derive(Default)]
struct Made {
    vertices: Vec<SkinnedVertex>,
    indices: Vec<u32>,
}

impl Made {
    fn part(self) -> FigurePart {
        let indices = outward(&self.vertices, &self.indices);
        FigurePart {
            name: String::new(),
            vertices: self.vertices,
            indices,
            material: None,
            morphs: Vec::new(),
        }
    }

    /// Its uv in metres, along in y; each ring moves with what it lies on.
    fn sweep(&mut self, rings: &[Ring], sides: usize, closed: bool, on: &Clothes) {
        if rings.len() < 2 {
            return;
        }
        let first = self.vertices.len() as u32;
        let steps = rings.len() + usize::from(closed);
        let mut along = 0.0;
        for step in 0..steps {
            let ring = rings[step % rings.len()];
            if step > 0 {
                along += ring.at.distance(rings[step - 1].at);
            }
            let next = if closed {
                rings[(step + 1) % rings.len()]
            } else {
                rings[(step + 1).min(rings.len() - 1)]
            };
            let ahead = (next.at - ring.at).normalize_or(Vec3::Y);
            let (joints, weights) = skin_at(on, ring.at);
            let (a, b) = (ring.across.length(), ring.out.length());
            for side in 0..=sides {
                let turn = TAU * side as f32 / sides as f32;
                let (s, c) = turn.sin_cos();
                let normal =
                    ring.across * (c / (a * a).max(1e-12)) + ring.out * (s / (b * b).max(1e-12));
                self.vertices.push(SkinnedVertex {
                    base: Vertex {
                        pos: (ring.at + ring.across * c + ring.out * s).into(),
                        normal: normal.normalize_or(Vec3::Y).into(),
                        tangent: [ahead.x, ahead.y, ahead.z, 1.0],
                        uv: [turn * 0.5 * (a + b), along],
                        uv1: [0, 0],
                    },
                    joints,
                    weights,
                });
            }
        }
        let row = sides as u32 + 1;
        for step in 0..steps as u32 - 1 {
            for side in 0..sides as u32 {
                let a = first + step * row + side;
                self.indices
                    .extend_from_slice(&[a, a + 1, a + row, a + 1, a + row + 1, a + row]);
            }
        }
    }

    fn ball(&mut self, at: Vec3, half: Vec3, on: &Clothes) {
        const ROWS: usize = 8;
        let rings: Vec<Ring> = (0..=ROWS)
            .map(|row| {
                let (s, c) = (PI * row as f32 / ROWS as f32).sin_cos();
                let wide = s.max(0.02);
                Ring {
                    at: at + Vec3::Y * half.y * c,
                    across: Vec3::X * half.x * wide,
                    out: Vec3::Z * half.z * wide,
                }
            })
            .collect();
        let first = self.vertices.len();
        self.sweep(&rings, 12, false, on);
        for v in &mut self.vertices[first..] {
            let off = Vec3::from(v.base.pos) - at;
            v.base.normal = (off / (half * half)).normalize_or(Vec3::Y).into();
        }
    }
}

fn skin_at(on: &Clothes, at: Vec3) -> ([u32; 4], [f32; 4]) {
    on.nearest(at)
        .map_or(([0; 4], [1.0, 0.0, 0.0, 0.0]), |(found, _)| on.skin(&found))
}

/// Where a ray toward `to` first meets `on` from outside, and the way it faces there.
fn met(on: &Clothes, to: Vec3, from: Vec3) -> Option<(Vec3, Vec3)> {
    let way = (to - from).try_normalize()?;
    let found = on.cast(from, way, from.distance(to) * 1.2, Some(true))?;
    Some(on.point(&found))
}

/// The way outward `step` of `steps` round, from the front.
fn way_round(step: usize, steps: usize) -> Vec3 {
    let (s, c) = (TAU * step as f32 / steps as f32).sin_cos();
    Vec3::new(s, 0.0, c)
}

/// Round an upright line at `middle`: where rays from outside meet `on`, and their ways out.
fn round(on: &Clothes, middle: Vec3, steps: usize, lift: fn(Vec3) -> f32) -> Vec<(Vec3, Vec3)> {
    (0..steps)
        .filter_map(|step| {
            let way = way_round(step, steps);
            let to = middle + Vec3::Y * lift(way);
            met(on, to, to + way * NECK_ROOM).map(|(at, _)| (at, way))
        })
        .collect()
}

fn belt(waist: &Clothes) -> (FigurePart, FigurePart) {
    let middle = Vec3::new(0.0, 0.990, 0.02);
    let rings: Vec<Ring> = (0..BELT_STEPS)
        .filter_map(|step| {
            let way = way_round(step, BELT_STEPS);
            let out = |k: f32| {
                let to = middle + Vec3::Y * BELT_HIGH * k;
                met(waist, to, to + way * 0.5).map(|(at, _)| (at - middle).dot(way))
            };
            // Leant from the skirt's width to the blouse's, and over what stands out between.
            let (low, high) = (out(-1.0)?, out(0.9)?);
            let across = Vec3::Y * BELT_HIGH + way * ((high - low) * 0.5);
            let out = ((low + high) * 0.5).max(out(0.0)?);
            let off = (way - across * across.dot(way) / across.length_squared()).normalize();
            Some(Ring {
                at: middle + way * out + off * BELT_OFF,
                across,
                out: off * 0.0035,
            })
        })
        .collect();
    let (mut belt, mut buckle) = (Made::default(), Made::default());
    let Some(&ahead) = rings.first() else {
        return (belt.part(), buckle.part());
    };
    let off = ahead.out.normalize_or(Vec3::Z);
    let front = ahead.at + off * 0.005;
    // Up it, leant as the belt is.
    let up = ahead.across.normalize_or(Vec3::Y);
    belt.sweep(&rings, 8, true, waist);
    // Its lower edge by the skirt's bones there: borne whole, it cut into the cloth as she bends.
    for v in &mut belt.vertices {
        (v.joints, v.weights) = skin_at(waist, v.base.pos.into());
    }
    let frame: Vec<Ring> = (0..28)
        .map(|step| {
            let (s, c) = (TAU * step as f32 / 28.0).sin_cos();
            // A rectangle, its corners rounded off.
            let square = |x: f32| x.signum() * x.abs().powf(0.45);
            Ring {
                at: front + Vec3::X * square(c) * 0.022 + up * square(s) * 0.027,
                across: (Vec3::X * c + up * s) * 0.003,
                out: off * 0.0026,
            }
        })
        .collect();
    buckle.sweep(&frame, 6, true, waist);
    let tongue = [-1.0, 1.0].map(|k| Ring {
        at: front + Vec3::X * 0.021 * k + off * 0.001,
        across: up * 0.0018,
        out: off * 0.0018,
    });
    buckle.sweep(&tongue, 6, false, waist);
    (belt.part(), buckle.part())
}

/// A collar's top about the neck: lower at the front, under the chin.
fn neckline(way: Vec3) -> f32 {
    -0.020 * way.z
}

/// A high-necked lace front under her blouse, and the brooch at its throat.
fn chemisette(skin: &FigurePart, flesh: &Clothes) -> (FigurePart, FigurePart) {
    const LIFT: f32 = 0.0022;
    let neck = Vec3::new(0.0, 1.462, 0.035);
    let under = |v: &SkinnedVertex| {
        let p = Vec3::from(v.base.pos);
        let way = (p - neck).with_y(0.0).normalize_or_zero();
        p.x.abs() < 0.25 && p.y > 1.2 && p.y < neck.y + neckline(way)
    };
    let mut lace = shell(
        skin,
        |face| face.into_iter().all(under),
        |v, p, n| {
            // Laid out as it hangs, so its weave runs straight.
            v.base.uv = [p.x, p.y];
            v.base.uv1 = [0, 0];
            v.base.tangent = [1.0, 0.0, 0.0, 1.0];
            p + n * LIFT
        },
    );
    smooth(&mut lace.vertices, &lace.indices);
    let mut made = Made {
        vertices: lace.vertices,
        indices: lace.indices,
    };
    let top: Vec<Ring> = round(flesh, neck, 40, neckline)
        .into_iter()
        .enumerate()
        .map(|(at, (on, way))| Ring {
            at: on + way * 0.0025 - Vec3::Y * 0.002,
            across: Vec3::Y * 0.0075,
            // A frill: in and out round the throat.
            out: way * if at % 2 == 0 { 0.0042 } else { 0.0026 },
        })
        .collect();
    let mut brooch = Made::default();
    if let Some(front) = top.first().map(|ring| ring.at) {
        made.sweep(&top, 6, true, flesh);
        let at = front + Vec3::new(0.0, -0.017, 0.0025);
        brooch.ball(at, Vec3::new(0.0105, 0.0125, 0.0045), flesh);
    }
    (made.part(), brooch.part())
}

/// Her skin as lace lies on it: from what is bare it goes down slowly to where it is tucked in.
fn eased(skin: &FigurePart, deep: &[f32]) -> FigurePart {
    const SLOPE: f32 = 0.16;
    let about = |v: &SkinnedVertex| v.base.pos[0].abs() < 0.12 && v.base.pos[1] < 1.5;
    let bare: Vec<Vec3> = skin
        .vertices
        .iter()
        .zip(deep)
        .filter(|&(v, &deep)| deep == 0.0 && about(v))
        .map(|(v, _)| v.base.pos.into())
        .collect();
    let mut eased = skin.clone();
    for (v, &deep) in eased.vertices.iter_mut().zip(deep) {
        if deep > 0.0 {
            let n = Vec3::from(v.base.normal).normalize_or(Vec3::Y);
            let p = Vec3::from(v.base.pos) + n * deep;
            let far = bare.iter().map(|at| at.distance_squared(p));
            let far = far.fold(f32::MAX, f32::min).sqrt();
            v.base.pos = (p - n * deep.min(SLOPE * far)).into();
        }
    }
    eased
}

/// The faces `keep` takes, each corner put where `place` says.
fn shell(
    part: &FigurePart,
    keep: impl Fn([&SkinnedVertex; 3]) -> bool,
    place: impl Fn(&mut SkinnedVertex, Vec3, Vec3) -> Vec3,
) -> FigurePart {
    let mut at: HashMap<u32, u32> = HashMap::new();
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for t in part.indices.as_chunks::<3>().0 {
        if !keep(t.map(|i| &part.vertices[i as usize])) {
            continue;
        }
        for &i in t {
            let here = *at.entry(i).or_insert_with(|| {
                let mut v = part.vertices[i as usize];
                let p = Vec3::from(v.base.pos);
                let n = Vec3::from(v.base.normal).normalize_or(Vec3::Y);
                v.base.pos = place(&mut v, p, n).into();
                vertices.push(v);
                vertices.len() as u32 - 1
            });
            indices.push(here);
        }
    }
    let morphs = part
        .morphs
        .iter()
        .map(|morph| {
            let mut moved: Vec<(u32, usize)> = morph
                .vertices
                .iter()
                .enumerate()
                .filter_map(|(k, v)| at.get(v).map(|&here| (here, k)))
                .collect();
            moved.sort_unstable();
            MorphTarget {
                name: morph.name.clone(),
                default_weight: morph.default_weight,
                vertices: moved.iter().map(|m| m.0).collect(),
                positions: moved.iter().map(|m| morph.positions[m.1]).collect(),
                normals: moved
                    .iter()
                    .filter_map(|m| morph.normals.get(m.1).copied())
                    .collect(),
            }
        })
        .collect();
    FigurePart {
        name: String::new(),
        vertices,
        indices,
        material: None,
        morphs,
    }
}

/// How far round to the chin from the ear, 0 to 1.
fn to_chin(v: &SkinnedVertex) -> f32 {
    1.0 - (face_at(v.base.uv).y / 0.15).clamp(0.0, 1.0)
}

/// Hair on shells of the jaw's own skin, laid down along it, longest at the chin.
fn beard(skin: &FigurePart, neck: Option<u32>, length: f32, shells: usize) -> FigurePart {
    // Sparser by degrees to its edges and to the ear, where a fur whole at a third is a cut-out.
    let grows = |v: &SkinnedVertex| {
        let by_the_ear = 0.45 + 0.55 * (to_chin(v) / 0.3).min(1.0);
        BEARD_LINE.grows(v.base.uv).powf(1.8) * by_the_ear
    };
    let long = |v: &SkinnedVertex, grows: f32| {
        let chin = to_chin(v);
        // Never under a stubble's: a shell in the skin shows through it.
        (length * (0.14 + 0.86 * chin * chin) * grows.powf(0.8)).max(0.0015)
    };
    let lies = |v: &mut SkinnedVertex, n: Vec3, out: f32| {
        let chin = to_chin(v);
        if let Some(neck) = neck {
            lag(v, neck, TIPS_LAG * chin * out * out);
        }
        let down = Vec3::new(0.0, -1.0, 0.12);
        let along = down - n * down.dot(n);
        n * (0.45 + 0.35 * chin) * (1.0 - 0.45 * out) + along * out * 0.85
    };
    fur_laid(skin, shells, grows, long, lies)
}

/// Part of its weight given to a joint its own hangs from: a head thrown back leaves it behind.
fn lag(v: &mut SkinnedVertex, joint: u32, share: f32) {
    let least = (0..4).min_by(|&a, &b| v.weights[a].total_cmp(&v.weights[b]));
    let slot = (0..4).find(|&at| v.joints[at] == joint && v.weights[at] > 0.0);
    let Some(slot) = slot.or(least) else {
        return;
    };
    if v.joints[slot] != joint {
        (v.joints[slot], v.weights[slot]) = (joint, 0.0);
    }
    let whole = v.weights.iter().sum::<f32>().max(1e-6);
    for weight in &mut v.weights {
        *weight *= (1.0 - share) / whole;
    }
    v.weights[slot] += share;
}

fn fur(
    skin: &FigurePart,
    shells: usize,
    grows: impl Fn(&SkinnedVertex) -> f32,
    long: impl Fn(&SkinnedVertex, f32) -> f32,
) -> FigurePart {
    let stands = |v: &mut SkinnedVertex, n: Vec3, out: f32| {
        let hang = Vec3::new(0.0, -0.75, 0.15) * (out * long(v, grows(v)) / HANGS_AT);
        n * (1.0 - 0.35 * out) + hang
    };
    fur_laid(skin, shells, &grows, &long, stands)
}

/// `lies`: which way a hair goes from the skin, by how far out along it.
fn fur_laid(
    skin: &FigurePart,
    shells: usize,
    grows: impl Fn(&SkinnedVertex) -> f32,
    long: impl Fn(&SkinnedVertex, f32) -> f32,
    lies: impl Fn(&mut SkinnedVertex, Vec3, f32) -> Vec3,
) -> FigurePart {
    let mut all = Made::default().part();
    for layer in 0..shells {
        let out = (layer as f32 + 0.35) / shells as f32;
        let one = shell(
            skin,
            |face| face.into_iter().any(|v| grows(v) > 0.02),
            |v, p, n| {
                let grows = grows(v);
                let long = long(v, grows);
                let way = lies(v, n, out);
                let strand = (Vec3::NEG_Y * 0.8 + n * 0.4).normalize();
                v.base.tangent = [strand.x, strand.y, strand.z, 2.0 + (1.0 - out)];
                v.base.uv1 = Vertex::uv1_from([out, (grows * 1.15).min(1.0)]);
                p + way * (long * out)
            },
        );
        let first = all.vertices.len() as u32;
        all.vertices.extend(one.vertices);
        all.indices.extend(one.indices.iter().map(|i| i + first));
        for mut morph in one.morphs {
            for v in &mut morph.vertices {
                *v += first;
            }
            match all.morphs.iter_mut().find(|m| m.name == morph.name) {
                Some(whole) => {
                    whole.vertices.extend(morph.vertices);
                    whole.positions.extend(morph.positions);
                    whole.normals.extend(morph.normals);
                }
                None => all.morphs.push(morph),
            }
        }
    }
    all
}

/// Laid on what is ahead at each point of a way seen from the front; `half` by the share along.
fn hung(on: &Clothes, way: &[Vec2], half: impl Fn(f32) -> Vec2) -> Vec<Ring> {
    let points: Vec<(Vec3, Vec3)> = way
        .iter()
        .filter_map(|p| met(on, p.extend(0.0), p.extend(0.6)))
        .collect();
    (0..points.len())
        .map(|at| {
            let (p, n) = points[at];
            let before = points[at.saturating_sub(1)].0;
            let after = points[(at + 1).min(points.len() - 1)].0;
            let across = (after - before).cross(n).normalize_or(Vec3::X);
            let size = half(at as f32 / (points.len() - 1).max(1) as f32);
            Ring {
                at: p + n * size.y,
                across: across * size.x,
                out: n * size.y,
            }
        })
        .collect()
}

/// A double Albert: from a middle button down into each pocket.
fn chain(vest: &Clothes) -> FigurePart {
    let mut made = Made::default();
    for side in [-1.0f32, 1.0] {
        let way: Vec<Vec2> = (0..=44)
            .map(|step| {
                let t = step as f32 / 44.0;
                let sag = 0.030 * 4.0 * t * (1.0 - t);
                Vec2::new(side * 0.098 * t, 1.118 - 0.022 * t - sag)
            })
            .collect();
        let mut rings = hung(vest, &way, |_| Vec2::splat(CHAIN_THICK));
        for (at, ring) in rings.iter_mut().enumerate() {
            // Links: each other one seen on edge.
            ring.across *= if at % 2 == 0 { 1.25 } else { 0.55 };
        }
        made.sweep(&rings, 5, false, vest);
    }
    made.part()
}

/// Rolled round the neck, knotted at the throat, its two ends on the shirt.
fn neckerchief(shirt: &Clothes, collar: &Clothes) -> FigurePart {
    let mut made = Made::default();
    let neck = Vec3::new(0.0, 1.452, 0.025);
    let rings: Vec<Ring> = round(collar, neck, 56, |way| -0.026 * way.z)
        .into_iter()
        .enumerate()
        .map(|(at, (on, way))| {
            let turn = TAU * at as f32 / 56.0;
            let crease = 1.0 + 0.16 * (turn * 9.0).sin() + 0.10 * (turn * 17.0 + 1.0).sin();
            let lean = (Vec3::Y + way * 0.35).normalize();
            Ring {
                at: on + way * 0.004,
                across: lean * 0.0165 * (2.0 - crease),
                out: way * 0.0085 * crease,
            }
        })
        .collect();
    let Some(front) = rings.first().map(|r| r.at) else {
        return made.part();
    };
    made.sweep(&rings, 10, true, collar);
    let knot = front + Vec3::new(0.0, -0.010, 0.006);
    made.ball(knot, Vec3::new(0.015, 0.012, 0.011), collar);
    for (side, long) in [(-1.0f32, 0.105), (1.0, 0.088)] {
        let way: Vec<Vec2> = (0..=10)
            .map(|step| {
                let t = step as f32 / 10.0;
                Vec2::new(side * (0.006 + 0.040 * t), knot.y - 0.004 - long * t)
            })
            .collect();
        let rings = hung(shirt, &way, |t| {
            let wide = 0.008 + 0.022 * (t * 2.2).min(1.0);
            Vec2::new(wide * (1.0 - t.powi(6)).max(0.05), 0.0028)
        });
        made.sweep(&rings, 8, false, shirt);
    }
    made.part()
}

fn spectacles(eyes: [Vec3; 2], flesh: &Clothes) -> FigurePart {
    let mut made = Made::default();
    let lens = eyes.map(|eye| eye + Vec3::new(0.0, -0.003, LENS.z));
    for middle in lens {
        let rim: Vec<Ring> = (0..32)
            .map(|step| {
                let (s, c) = (TAU * step as f32 / 32.0).sin_cos();
                Ring {
                    at: middle + Vec3::new(c * LENS.x, s * LENS.y, 0.0),
                    across: Vec3::new(c, s, 0.0) * RIM,
                    out: Vec3::Z * RIM,
                }
            })
            .collect();
        made.sweep(&rim, 6, true, flesh);
        let side = middle.x.signum();
        let hinge = middle + Vec3::new(side * LENS.x, 0.004, 0.0);
        let arm: Vec<Ring> = (0..=10)
            .map(|step| {
                let t = step as f32 / 10.0;
                let to = Vec3::new(0.0, hinge.y + 0.002 * t, hinge.z - 0.098 * t);
                let beside = met(flesh, to, to + Vec3::X * side * 0.2)
                    .map_or(0.0, |(on, _)| on.x.abs() + 0.0025);
                Ring {
                    at: to.with_x(side * beside.max(hinge.x.abs())),
                    across: Vec3::Y * RIM,
                    out: Vec3::X * RIM,
                }
            })
            .collect();
        made.sweep(&arm, 5, false, flesh);
    }
    let from = lens[0] + Vec3::X * LENS.x;
    let to = lens[1] - Vec3::X * LENS.x;
    let bridge: Vec<Ring> = (0..=8)
        .map(|step| {
            let t = step as f32 / 8.0;
            let arch = 4.0 * t * (1.0 - t);
            Ring {
                at: from.lerp(to, t) + Vec3::new(0.0, 0.004 + 0.004 * arch, 0.005 * arch),
                across: Vec3::Y * RIM,
                out: Vec3::Z * RIM,
            }
        })
        .collect();
    made.sweep(&bridge, 5, false, flesh);
    made.part()
}

#[cfg(test)]
mod tests {
    use super::*;
    use drawing::figure_look::FigureLook;
    use std::collections::HashSet;

    #[test]
    fn each_seat_has_on_its_figure_what_it_wears() {
        let figures = crate::people::readied_figures();
        let trims = [
            (figure_look::BEARD, 1.36, 1.62),
            (figure_look::FULL_BEARD, 1.36, 1.62),
            (figure_look::BELT, 0.95, 1.03),
            (figure_look::BUCKLE, 0.95, 1.03),
            (figure_look::CHAIN, 1.0, 1.2),
            (figure_look::NECKERCHIEF, 1.28, 1.52),
            (figure_look::CHEMISETTE, 1.19, 1.5),
            (figure_look::BROOCH, 1.38, 1.48),
            (figure_look::SPECTACLES, 1.54, 1.63),
        ];
        let mut worn = HashSet::new();
        for seat in 0..figure_look::ROUND {
            let look = FigureLook::new(seat);
            let figure = &figures[look.figure];
            for (trim, low, high) in trims {
                if !look.wears(trim) {
                    continue;
                }
                worn.insert(trim);
                let part = figure
                    .parts
                    .iter()
                    .find(|p| p.name == trim)
                    .unwrap_or_else(|| panic!("seat {seat}: no {trim}"));
                assert!(part.indices.len() >= 180, "seat {seat}: a scrap of {trim}");
                for v in &part.vertices {
                    let y = v.base.pos[1];
                    assert!((low..=high).contains(&y), "seat {seat}: {trim} at {y}");
                    let sum: f32 = v.weights.iter().sum();
                    assert!((sum - 1.0).abs() < 1e-2, "seat {seat}: {trim} loose");
                }
            }
        }
        assert_eq!(worn.len(), trims.len(), "a trimming no seat wears");
    }

    #[test]
    fn her_lace_lies_even_where_a_blouse_leaves_it_bare() {
        // Her collarbones and breastbone alone fold it by up to 36 degrees.
        const MOST: f32 = 40.0;
        for figure in crate::people::readied_figures().iter() {
            let Some(lace) = figure
                .parts
                .iter()
                .find(|p| p.name == figure_look::CHEMISETTE)
            else {
                continue;
            };
            let key = |i: u32| lace.vertices[i as usize].base.pos.map(f32::to_bits);
            let place = |i: u32| Vec3::from(lace.vertices[i as usize].base.pos);
            let mut sides: HashMap<_, Vec<Vec3>> = HashMap::new();
            for t in lace.indices.as_chunks::<3>().0 {
                let [a, b, c] = t.map(place);
                let middle = (a + b + c) / 3.0;
                let bare = middle.x.abs() < 0.05 && (1.32..1.43).contains(&middle.y);
                if !bare || middle.z < 0.0 {
                    continue;
                }
                let faces = (b - a).cross(c - a).normalize_or_zero();
                for (from, to) in [(0, 1), (1, 2), (2, 0)] {
                    let (from, to) = (key(t[from]), key(t[to]));
                    let side = (from.min(to), from.max(to));
                    sides.entry(side).or_default().push(faces);
                }
            }
            let folded: Vec<(f32, [f32; 3])> = sides
                .iter()
                .filter(|(_, faces)| faces.len() == 2)
                .map(|(side, faces)| (faces[0].angle_between(faces[1]), side.0.map(f32::from_bits)))
                .filter(|(turned, _)| turned.to_degrees() > MOST)
                .collect();
            assert!(sides.len() > 40, "a scrap of lace: {}", sides.len());
            assert!(folded.is_empty(), "folded at {folded:.3?}");
        }
    }

    #[test]
    fn a_beard_takes_its_faces_shapes() {
        let figures = crate::people::readied_figures();
        let beard = figures[0]
            .parts
            .iter()
            .find(|p| p.name == figure_look::FULL_BEARD)
            .expect("a beard");
        let jaw = beard
            .morphs
            .iter()
            .find(|m| m.name == "JawWide")
            .expect("a jaw");
        assert!(!jaw.vertices.is_empty() && jaw.vertices.is_sorted());
        let last = *jaw.vertices.last().expect("some") as usize;
        assert!(last < beard.vertices.len());
    }
}
