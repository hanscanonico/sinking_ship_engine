//! Meshes kept by content, so a Titanic's halves don't hold her fittings on the card twice.

use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub first: u64,
    pub second: u64,
    pub corners: usize,
    pub indices: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Hasher {
    first: u64,
    second: u64,
}

impl Default for Hasher {
    fn default() -> Self {
        Self {
            first: 14695981039346656037,
            second: 0x9E3779B97F4A7C15,
        }
    }
}

impl Hasher {
    pub fn add_u32(&mut self, bits: u32) {
        self.first = (self.first ^ bits as u64).wrapping_mul(1099511628211);
        self.second = (self.second ^ bits as u64).wrapping_mul(0xBF58476D1CE4E5B9);
        self.second ^= self.second >> 31;
    }

    pub(crate) fn add_f32(&mut self, value: f32) {
        self.add_u32(value.to_bits());
    }

    pub fn add_floats(&mut self, values: &[f32]) {
        for &v in values {
            self.add_f32(v);
        }
    }

    pub fn done(&self, corners: usize, indices: usize) -> Key {
        Key {
            first: self.first,
            second: self.second,
            corners,
            indices,
        }
    }
}

/// `T` is whatever the client keeps for one mesh (its handles).
pub struct MeshShare<T: Clone> {
    made: HashMap<Key, T>,
    pub shared: usize,
    pub shared_corners: usize,
}

impl<T: Clone> Default for MeshShare<T> {
    fn default() -> Self {
        Self {
            made: HashMap::new(),
            shared: 0,
            shared_corners: 0,
        }
    }
}

impl<T: Clone> MeshShare<T> {
    pub fn get(&mut self, key: &Key) -> Option<T> {
        let made = self.made.get(key)?.clone();
        self.shared += 1;
        self.shared_corners += key.corners;
        Some(made)
    }

    pub fn add(&mut self, key: Key, made: T) {
        self.made.insert(key, made);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alike_runs_share_and_others_do_not() {
        let key = |values: &[f32]| {
            let mut h = Hasher::default();
            h.add_floats(values);
            h.done(values.len(), 0)
        };
        let mut share = MeshShare::<u32>::default();
        share.add(key(&[1.0, 2.0, 3.0]), 7);
        assert_eq!(share.get(&key(&[1.0, 2.0, 3.0])), Some(7));
        assert_eq!(share.get(&key(&[1.0, 3.0, 2.0])), None);
        assert_eq!((share.shared, share.shared_corners), (1, 3));
    }
}
