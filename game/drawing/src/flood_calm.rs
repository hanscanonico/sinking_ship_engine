//! Her water lies calmer round an eye at its face: a hand's height of wave there fills the view.

use crate::flood_plan::Deck;
use crate::flood_pool::{Pool, SEEN};
use crate::maths::smoothstep;
use glam::Vec3;

/// Metres off the eye it lies calm, and from where it runs as it will.
const CALM: f32 = 1.2;
const WILD: f32 = 4.5;
/// The share of a wave left right at the eye.
const LEFT: f32 = 0.12;
/// Metres the eye may be off the face, whole and at most.
const NEAR_FACE: f32 = 0.3;
const OFF_FACE: f32 = 0.9;
/// Metres a wave may stand off the mean: past it, it is another room's water.
const WAVE: f32 = 0.4;
const WAVE_MOST: f32 = 0.8;

#[derive(Clone, Copy, Debug)]
pub struct Calm {
    eye: Vec3,
    /// The mean face round the eye, an elevation, and how far the rule holds.
    level: f32,
    share: f32,
}

impl Calm {
    /// None where the eye is not at this deck's water.
    pub fn round(deck: &Deck, pool: &Pool, up: Vec3, eye: Vec3) -> Option<Calm> {
        let over_floor = deck.floor as f32 - 0.4..deck.top as f32;
        if !over_floor.contains(&eye.y) {
            return None;
        }
        let height = up.dot(eye);
        let (mut sum, mut weight) = (0.0, 0.0);
        for j in 0..deck.wide {
            for i in pool.window.0..pool.window.1 {
                let at = deck.at(i, j);
                let off = off(deck, i, j, eye);
                if off >= WILD || pool.h[at] < SEEN || !pool.bed[at].is_finite() {
                    continue;
                }
                let face = pool.face(at);
                let held = (1.0 - off / WILD)
                    * (1.0 - smoothstep(WAVE, 2.0 * OFF_FACE, (face - height).abs()));
                sum += face * held;
                weight += held;
            }
        }
        let level = (weight > 1e-3).then(|| sum / weight)?;
        let share = 1.0 - smoothstep(NEAR_FACE, OFF_FACE, (level - height).abs());
        (share > 0.0).then_some(Calm { eye, level, share })
    }

    /// A wet column's face, calmed; never down to its floor.
    pub fn face(&self, deck: &Deck, pool: &Pool, (i, j): (usize, usize)) -> f32 {
        let at = deck.at(i, j);
        let face = pool.face(at);
        let near = 1.0 - smoothstep(CALM, WILD, off(deck, i, j, self.eye));
        let wave = self.level - face;
        let one = 1.0 - smoothstep(WAVE, WAVE_MOST, wave.abs());
        let least = pool.bed[at] + 0.5 * (face - pool.bed[at]);
        (face + wave * near * one * self.share * (1.0 - LEFT)).max(least)
    }
}

/// `Calm::face`, or the pool's own.
pub fn face(calm: Option<&Calm>, deck: &Deck, pool: &Pool, (i, j): (usize, usize)) -> f32 {
    calm.map_or_else(
        || pool.face(deck.at(i, j)),
        |calm| calm.face(deck, pool, (i, j)),
    )
}

fn off(deck: &Deck, i: usize, j: usize, eye: Vec3) -> f32 {
    let (x, z) = (deck.x(i) as f32 - eye.x, deck.z(j) as f32 - eye.z);
    x.hypot(z)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flood_plan::{Column, GRID};

    /// A floor 24 columns square under 1 m of water, a wave of 10 cm along it.
    fn waves() -> (Deck, Pool) {
        let side = 24;
        let column = Column {
            bed: 0.0,
            roof: 3.0,
            hole: false,
            edges: [0.0; 4],
        };
        let deck = Deck {
            cell: 0,
            low: [0, 0],
            along: side,
            wide: side,
            floor: 0.0,
            top: 3.0,
            columns: vec![column; side * side],
            under_stairs: Vec::new(),
            stairs: Vec::new(),
            strung: Vec::new(),
            east: vec![f32::NEG_INFINITY; side * side],
            south: vec![f32::NEG_INFINITY; side * side],
            ribs: Vec::new(),
        };
        let mut pool = Pool::new(side * side);
        pool.bed.fill(0.0);
        pool.window = (0, side);
        pool.uy = 1.0;
        pool.awake = true;
        for at in 0..side * side {
            pool.h[at] = 1.0 + 0.1 * ((at % side) as f32 * 1.3).sin();
        }
        (deck, pool)
    }

    #[test]
    fn the_waves_lie_down_round_an_eye_at_the_water_and_nowhere_else() {
        let (deck, pool) = waves();
        let eye = Vec3::new(12.0 * GRID as f32, 1.02, 12.0 * GRID as f32);
        let calm = Calm::round(&deck, &pool, Vec3::Y, eye).expect("at the water");
        let off = |i: usize| (calm.face(&deck, &pool, (i, 12)) - calm.level).abs();
        assert!((11..14).all(|i| off(i) < 0.02), "calm at the eye");
        assert!(
            (calm.face(&deck, &pool, (0, 0)) - pool.face(0)).abs() < 1e-3,
            "far off"
        );
        let over = Calm::round(&deck, &pool, Vec3::Y, eye.with_y(2.3));
        assert!(over.is_none(), "an eye well over it sees it as it runs");
    }

    #[test]
    fn another_rooms_level_is_left_alone() {
        let (deck, mut pool) = waves();
        let at = deck.at(13, 12);
        pool.h[at] = 0.2;
        let eye = Vec3::new(12.0 * GRID as f32, 1.02, 12.0 * GRID as f32);
        let calm = Calm::round(&deck, &pool, Vec3::Y, eye).expect("at the water");
        assert!((calm.face(&deck, &pool, (13, 12)) - pool.face(at)).abs() < 1e-3);
    }
}
