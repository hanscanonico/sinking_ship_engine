//! A film's person as they are drawn from farther off (ADR 0550): fewer faces and ribbons of hair.

use drawing::figure_look::{is_built, BROW_LOCKS, LOCKS, MOUSTACHE_LOCKS};
use glam::Vec3;
use shoal_asset::figure::{FigurePart, MorphTarget};
use shoal_render::{simplified, SkinnedVertex};
use std::collections::BTreeMap;

/// How much less of them is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Farther {
    /// Metres of half the picture's height, where they stand, past which it is so.
    pub from: f32,
    /// Whether their face still moves.
    pub speaks: bool,
    /// Metres their faces may stray.
    strays: f32,
    /// One ribbon of hair is left of so many, and on a head is so many times as wide: they overlie.
    one_of: u32,
    wide: f32,
    /// One is left of so many of a ribbon's rings.
    rings: usize,
}

/// Across a room, and across the water: each strays by less than a pixel from where it is worn.
pub const FARTHER: [Farther; 2] = [
    Farther {
        from: 0.95,
        speaks: true,
        strays: 0.001,
        one_of: 3,
        wide: 1.7,
        rings: 2,
    },
    Farther {
        from: 5.0,
        speaks: false,
        strays: 0.007,
        one_of: 10,
        wide: 3.4,
        rings: 3,
    },
];

/// Of the width of those gone, how much each hair that is left of a brow or a moustache makes up.
const SPARSE: f32 = 0.9;
/// Metres a corner goes with a face before it counts as its.
const MOVED: f32 = 0.0004;
/// How far apart across its picture a ribbon's two edges are, and are not along it.
const EDGES: f32 = 0.02;

/// A stretch of a part's corners that hang together, and how many faces they make.
#[derive(Clone, Copy, Default)]
struct Piece {
    last: usize,
    corners: usize,
    faces: usize,
}

fn root(of: &mut [u32], mut at: u32) -> u32 {
    while of[at as usize] != at {
        of[at as usize] = of[of[at as usize] as usize];
        at = of[at as usize];
    }
    at
}

/// Of each corner, the first one it hangs together with.
fn pieces(part: &FigurePart) -> Vec<u32> {
    let mut of: Vec<u32> = (0..part.vertices.len() as u32).collect();
    for &[a, b, c] in part.indices.as_chunks::<3>().0 {
        for (a, b) in [(a, b), (b, c)] {
            let (a, b) = (root(&mut of, a), root(&mut of, b));
            of[a.max(b) as usize] = a.min(b);
        }
    }
    (0..of.len() as u32).map(|at| root(&mut of, at)).collect()
}

/// Whether these are two edges, corner by corner, of a strip as film_hair.py lays one.
fn is_ribbon(corners: &[SkinnedVertex], faces: usize) -> bool {
    corners.len() >= 4
        && faces + 2 == corners.len()
        && corners.as_chunks::<2>().1.is_empty()
        && (corners.as_chunks::<2>().0.iter()).all(|[left, right]| {
            let apart = |way: usize| (left.base.uv[way] - right.base.uv[way]).abs();
            apart(0) > EDGES && apart(1) < EDGES
        })
}

impl Farther {
    fn keeps(&self, ribbon: usize) -> bool {
        (ribbon % 4096) as f64 * 0.618_034 % 1.0 * f64::from(self.one_of) < 1.0
    }

    /// `part` with less of it, each corner's own ways to move still its own.
    pub fn worn(&self, part: &FigurePart) -> FigurePart {
        let of = pieces(part);
        let mut each: BTreeMap<u32, Piece> = BTreeMap::new();
        if part.name.ends_with(LOCKS) {
            for (corner, &first) in of.iter().enumerate() {
                let piece = each.entry(first).or_default();
                (piece.last, piece.corners) = (corner, piece.corners + 1);
            }
            for face in part.indices.as_chunks::<3>().0 {
                each.entry(of[face[0] as usize]).or_default().faces += 1;
            }
        }
        let wide = match part.name.as_str() {
            BROW_LOCKS | MOUSTACHE_LOCKS => self.one_of as f32 * SPARSE,
            _ => self.wide,
        };
        let mut hair = vec![false; part.vertices.len()];
        // Of each corner that is left, which one of the part's it is, and where it now lies.
        let mut left: Vec<(u32, Vec3)> = Vec::new();
        let mut indices = Vec::new();
        let mut ribbons = 0;
        for (&first, piece) in &each {
            let span = first as usize..piece.last + 1;
            let corners = &part.vertices[span.clone()];
            if piece.corners != span.len() || !is_ribbon(corners, piece.faces) {
                continue;
            }
            hair[span].fill(true);
            ribbons += 1;
            if !self.keeps(ribbons) {
                continue;
            }
            let rings = piece.corners / 2;
            let kept = (0..rings - 1)
                .step_by(self.rings)
                .chain(std::iter::once(rings - 1));
            let begins = left.len() as u32;
            for ring in kept {
                let [a, b] = [2 * ring, 2 * ring + 1];
                let [at, to] = [a, b].map(|edge| Vec3::from(corners[edge].base.pos));
                let half = (to - at) * (0.5 * wide);
                let middle = (at + to) * 0.5;
                left.push((first + a as u32, middle - half));
                left.push((first + b as u32, middle + half));
            }
            for a in (begins..left.len() as u32 - 2).step_by(2) {
                indices.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
            }
        }
        let faces = part.indices.as_chunks::<3>().0.iter();
        let cloth: Vec<u32> = faces
            .filter(|face| !hair[face[0] as usize])
            .flatten()
            .copied()
            .collect();
        let mut held = vec![0; part.vertices.len()];
        if self.speaks {
            for way in part.morphs.iter().filter(|way| !is_built(&way.name)) {
                for (&corner, moves) in way.vertices.iter().zip(&way.positions) {
                    let moves = Vec3::from(*moves).length() > MOVED;
                    held[corner as usize] |= u8::from(moves);
                }
            }
        }
        let mut now = vec![u32::MAX; part.vertices.len()];
        for corner in simplified(&part.vertices, &cloth, &held, self.strays) {
            let place = &mut now[corner as usize];
            if *place == u32::MAX {
                *place = left.len() as u32;
                left.push((corner, part.vertices[corner as usize].base.pos.into()));
            }
            indices.push(*place);
        }
        for (place, &(corner, _)) in (0..).zip(&left) {
            now[corner as usize] = place;
        }
        let vertices = left.iter().map(|&(corner, at)| {
            let mut vertex = part.vertices[corner as usize];
            vertex.base.pos = at.into();
            vertex
        });
        FigurePart {
            name: part.name.clone(),
            vertices: vertices.collect(),
            indices,
            material: part.material,
            morphs: (part.morphs.iter()).map(|way| moved(way, &now)).collect(),
        }
    }
}

/// `way` of those corners that are left, by where each `now` stands in the list.
fn moved(way: &MorphTarget, now: &[u32]) -> MorphTarget {
    let mut kept: Vec<(u32, usize)> = (way.vertices.iter().enumerate())
        .map(|(at, &corner)| (now[corner as usize], at))
        .filter(|&(place, _)| place != u32::MAX)
        .collect();
    kept.sort_unstable();
    let of = |list: &[[f32; 3]]| match list.is_empty() {
        true => Vec::new(),
        false => kept.iter().map(|&(_, at)| list[at]).collect(),
    };
    MorphTarget {
        name: way.name.clone(),
        default_weight: way.default_weight,
        positions: of(&way.positions),
        normals: of(&way.normals),
        vertices: kept.iter().map(|&(place, _)| place).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far it reaches, low and high.
    fn reach(part: &FigurePart) -> (Vec3, Vec3) {
        let places = part.vertices.iter().map(|v| Vec3::from(v.base.pos));
        places.fold((Vec3::MAX, Vec3::MIN), |(low, high), at| {
            (low.min(at), high.max(at))
        })
    }

    /// The square metres its faces cover.
    fn covers(part: &FigurePart) -> f32 {
        let at = |corner: u32| Vec3::from(part.vertices[corner as usize].base.pos);
        let faces = part.indices.as_chunks::<3>().0.iter();
        let each = faces.map(|&[a, b, c]| (at(b) - at(a)).cross(at(c) - at(a)).length() * 0.5);
        each.sum()
    }

    #[test]
    fn from_farther_off_a_person_is_the_same_of_far_fewer_faces() {
        let figures = crate::people::readied_figures();
        let figure = figures.iter().find(|figure| {
            let mut parts = figure.parts.iter();
            parts.any(|part| part.name == "PompadourSoakedLocks")
        });
        let (mut whole, mut worn) = (0, [0; 2]);
        for part in &figure.expect("one let into the sea").parts {
            if part.name.ends_with(drawing::figure_look::FAR) {
                continue;
            }
            whole += part.indices.len();
            for (less, worn) in FARTHER.iter().zip(&mut worn) {
                let left = less.worn(part);
                *worn += left.indices.len();
                let corners = left.vertices.len();
                assert!(left.indices.iter().all(|&at| (at as usize) < corners));
                if corners == 0 {
                    assert!(!less.speaks, "{} is gone", part.name);
                    continue;
                }
                let (low, high) = reach(part);
                let (lower, higher) = reach(&left);
                let strays = (lower - low).abs().max((higher - high).abs()).max_element();
                assert!(strays < 0.05, "{} by {strays} m", part.name);
                for (way, was) in left.morphs.iter().zip(&part.morphs) {
                    assert!(way.vertices.is_sorted() && way.name == was.name);
                    assert_eq!(way.vertices.len(), way.positions.len());
                }
                if part.name.ends_with(LOCKS) {
                    let share = covers(&left) / covers(part);
                    assert!((0.25..1.2).contains(&share), "{} {share}", part.name);
                }
            }
        }
        println!("faces {}, {:?}", whole / 3, worn.map(|worn| worn / 3));
        assert!(worn[0] < whole / 3 && worn[1] < whole / 12, "{worn:?}");
    }
}
