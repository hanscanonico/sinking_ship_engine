//! How deep her water stands as drawn, for what meets it: feet, and the eye (ADR 0159).

use crate::flood_calm::{self, Calm};
use crate::flood_field::FloodField;
use crate::flood_plan::GRID;
use crate::flood_pool::SEEN;
use glam::Vec3;

/// Metres under a deck's floor a point may lie and still be on it, and in a hole of it.
const UNDER_FLOOR: f32 = 0.1;
const UNDER_HOLE: f32 = 0.4;

#[derive(Clone, Debug, Default)]
struct Sounded {
    low: [i32; 2],
    along: usize,
    wide: usize,
    top: f32,
    /// Along `up`, each column; -∞ where dry, NaN in a wall.
    faces: Vec<f32>,
    /// Ship y each column's water is told from: under it is the deck below's.
    from: Vec<f32>,
}

/// The water's face over every deck near the eye, in her ship space.
#[derive(Clone, Debug, Default)]
pub struct Soundings {
    up: Vec3,
    decks: Vec<Sounded>,
}

impl Soundings {
    /// Calmed round `eye` as the mesh is.
    pub fn read(field: &FloodField, eye: Vec3) -> Soundings {
        let up = Vec3::new(field.up.x as f32, field.up.y as f32, field.up.z as f32);
        let mut decks = Vec::new();
        for (_, deck, pool) in field.awake() {
            let (from, to) = pool.window;
            let along = to - from;
            let calm = Calm::round(deck, pool, up, eye);
            let mut faces = Vec::with_capacity(along * deck.wide);
            let mut told_from = Vec::with_capacity(along * deck.wide);
            let floor = deck.floor as f32;
            for j in 0..deck.wide {
                for i in from..to {
                    let at = deck.at(i, j);
                    let column = &deck.columns[at];
                    told_from.push(if column.hole {
                        floor - UNDER_HOLE
                    } else {
                        // A column in no room has no bed: `min` leaves out a NaN.
                        floor.min(column.bed) - UNDER_FLOOR
                    });
                    faces.push(if pool.bed[at].is_infinite() {
                        f32::NAN
                    } else if pool.h[at] >= SEEN {
                        flood_calm::face(calm.as_ref(), deck, pool, (i, j))
                    } else {
                        f32::NEG_INFINITY
                    });
                }
            }
            decks.push(Sounded {
                low: [deck.low[0] + from as i32, deck.low[1]],
                along,
                wide: deck.wide,
                top: deck.top as f32,
                faces,
                from: told_from,
            });
        }
        Soundings { up, decks }
    }

    /// Metres of water over `at`, below 0 above its face, -∞ over a dry floor; `None` off the field.
    pub fn over(&self, at: Vec3) -> Option<f32> {
        let mut best: Option<f32> = None;
        for deck in &self.decks {
            if at.y >= deck.top || !deck.tells(at) {
                continue;
            }
            if let Some(face) = deck.face(at) {
                let over = face - self.up.dot(at);
                best = Some(best.map_or(over, |b| b.max(over)));
            }
        }
        best
    }
}

impl Sounded {
    /// In columns from its first, along and across.
    fn place(&self, at: Vec3) -> (f32, f32) {
        let grid = GRID as f32;
        (
            at.x / grid - self.low[0] as f32,
            at.z / grid - self.low[1] as f32,
        )
    }

    fn column(&self, i: i32, j: i32) -> Option<usize> {
        let (i, j) = (usize::try_from(i).ok()?, usize::try_from(j).ok()?);
        (i < self.along && j < self.wide).then(|| j * self.along + i)
    }

    /// Else the point is under this deck's floor, and its water is over another's ceiling.
    fn tells(&self, at: Vec3) -> bool {
        let (x, z) = self.place(at);
        let own = self.column(x.floor() as i32, z.floor() as i32);
        own.is_some_and(|own| at.y >= self.from[own])
    }

    /// Between its column's corners, each the mean of the wet columns round it, as it is drawn.
    fn face(&self, at: Vec3) -> Option<f32> {
        let (x, z) = self.place(at);
        let read = |i: i32, j: i32| Some(self.faces[self.column(i, j)?]);
        let (i, j) = (x.floor() as i32, z.floor() as i32);
        let own = read(i, j)?;
        if own == f32::NEG_INFINITY {
            return Some(own);
        }
        let (fx, fz) = (x - x.floor(), z - z.floor());
        let (mut sum, mut weight) = (0.0, 0.0);
        for (di, dj) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let round = [(-1, -1), (0, -1), (-1, 0), (0, 0)];
            let faces = round.map(|(a, b)| read(i + di + a, j + dj + b));
            let wet = faces.into_iter().flatten().filter(|face| face.is_finite());
            let (total, count) = wet.fold((0.0, 0.0), |(sum, n), face| (sum + face, n + 1.0));
            if count > 0.0 {
                let share =
                    (if di == 1 { fx } else { 1.0 - fx }) * (if dj == 1 { fz } else { 1.0 - fz });
                sum += total / count * share;
                weight += share;
            }
        }
        // In a wall, the water of the room it is nearer to.
        (weight > if own.is_nan() { 0.5 } else { 1e-3 }).then(|| sum / weight)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sounded(faces: Vec<f32>) -> Soundings {
        Soundings {
            up: Vec3::Y,
            decks: vec![Sounded {
                low: [4, 8],
                along: 3,
                wide: faces.len() / 3,
                top: 5.0,
                from: vec![2.0 - UNDER_FLOOR; faces.len()],
                faces,
            }],
        }
    }

    #[test]
    fn under_a_flooded_deck_the_room_below_tells_the_depth_but_not_in_its_hatch() {
        let mut water = sounded(vec![3.0, 3.0, 3.0]);
        water.decks[0].from[2] = 2.0 - UNDER_HOLE;
        let at = |column: f32, y: f32| Vec3::new((4.0 + column) * 0.25, y, 8.5 * 0.25);
        assert_eq!(water.over(at(0.5, 1.7)), None, "0.3 under its floor");
        assert!(water.over(at(0.5, 1.95)).is_some(), "its floor underfoot");
        assert!((water.over(at(2.5, 1.7)).unwrap() - 1.3).abs() < 1e-4);

        let mut below = water.decks[0].clone();
        (below.top, below.faces) = (2.0, vec![0.4; 3]);
        below.from = vec![0.0; 3];
        water.decks.push(below);
        assert!((water.over(at(0.5, 1.7)).unwrap() + 1.3).abs() < 1e-4);
        let deep = water.over(at(2.5, 1.7)).unwrap();
        assert!(
            (deep - 1.3).abs() < 1e-4,
            "in the hatch the deepest: {deep}"
        );
    }

    #[test]
    fn the_depth_is_read_between_the_columns_and_dry_floor_is_dry() {
        let dry = f32::NEG_INFINITY;
        let water = sounded(vec![2.5, 2.7, dry]);
        let at = |column: f32| Vec3::new((4.0 + column) * 0.25, 2.1, 8.5 * 0.25);
        let near = |got: Option<f32>, want: f32| (got.unwrap() - want).abs() < 1e-4;
        assert!(
            near(water.over(at(0.5)), 0.45),
            "its corners are 2.5 and 2.6"
        );
        assert!(near(water.over(at(1.0)), 0.5));
        assert!(near(water.over(at(1.9)), 0.59), "its own side of the edge");
        assert_eq!(water.over(at(2.5)), Some(dry));
        assert_eq!(water.over(at(3.5)), None, "off the field");
        assert_eq!(water.over(at(0.5).with_y(9.0)), None, "on another deck");
    }

    #[test]
    fn a_wall_holds_no_water_but_the_room_beside_it_does() {
        let water = sounded(vec![f32::NAN, 2.5, 2.5]);
        let at = |column: f32| Vec3::new((4.0 + column) * 0.25, 2.0, 8.5 * 0.25);
        assert_eq!(water.over(at(0.1)), None);
        assert!((water.over(at(0.9)).unwrap() - 0.5).abs() < 1e-4);
    }
}
