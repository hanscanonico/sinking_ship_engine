//! xorshift64* for the sounds' variations (presentation only: never the sim's).

use drawing::maths::Draws;

#[derive(Clone, Debug)]
pub struct Rng(Draws);

impl Rng {
    /// 0 is moved off the fixed point.
    pub fn new(seed: u64) -> Rng {
        Rng(Draws::from_state((seed ^ 0x9E37_79B9_7F4A_7C15) | 1))
    }

    pub fn unit(&mut self) -> f32 {
        self.0.share()
    }

    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    /// 0 for n = 0.
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.0.next_u64() % n as u64) as usize
        }
    }
}
