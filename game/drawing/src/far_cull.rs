//! Her rooms' contents culled past METRES; walls, deckheads and plating always draw.

use glam::Vec3;

/// Longer than her longest room, so the eye's room never loses what stands in it.
pub const METRES: f32 = 60.0;

#[derive(Clone, Debug, PartialEq)]
pub struct FarCull {
    held: Vec<(Vec3, f32)>,
    off: Vec<bool>,
    culled: usize,

    pub on: bool,
}

impl Default for FarCull {
    fn default() -> Self {
        FarCull {
            held: Vec::new(),
            off: Vec::new(),
            culled: 0,
            on: true,
        }
    }
}

impl FarCull {
    pub fn new() -> FarCull {
        FarCull::default()
    }

    /// Box corners in its piece's space.
    pub fn hold(&mut self, low: Vec3, high: Vec3) -> usize {
        self.held
            .push(((low + high) * 0.5, (high - low).length() * 0.5));
        self.off.push(false);
        self.held.len() - 1
    }

    pub fn count(&self) -> usize {
        self.held.len()
    }

    pub fn culled(&self) -> usize {
        self.culled
    }

    pub fn is_off(&self, group: usize) -> bool {
        self.off[group]
    }

    /// Middle in its piece's space and radius: its world box is a cube of twice the radius.
    pub fn group(&self, group: usize) -> (Vec3, f32) {
        self.held[group]
    }

    /// Groups drawn anew go into `shown`: a lamp's shadow cast while they were culled lacks them.
    pub fn show(&mut self, here: Vec3, mut shown: Option<&mut Vec<usize>>) -> bool {
        let mut culled = 0;
        let mut changed = false;
        for (index, (middle, radius)) in self.held.iter().enumerate() {
            let off = self.on && (here - *middle).length() - radius > METRES;
            culled += usize::from(off);
            if off == self.off[index] {
                continue;
            }

            self.off[index] = off;
            changed = true;
            if !off {
                if let Some(shown) = shown.as_deref_mut() {
                    shown.push(index);
                }
            }
        }

        self.culled = culled;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_drawn_anew_is_said() {
        let mut cull = FarCull::new();
        let near = cull.hold(Vec3::splat(-1.0), Vec3::splat(1.0));
        let far = cull.hold(Vec3::new(-1.0, -1.0, 199.0), Vec3::new(1.0, 1.0, 201.0));
        assert_eq!(cull.count(), 2);
        let mut shown = Vec::new();
        assert!(
            cull.show(Vec3::ZERO, Some(&mut shown)),
            "the far group left undrawn"
        );
        assert!(cull.is_off(far));
        assert!(!cull.is_off(near));
        assert!(shown.is_empty(), "none drawn anew");
        assert_eq!(cull.culled(), 1);
        assert!(
            cull.show(Vec3::new(0.0, 0.0, 200.0), Some(&mut shown)),
            "the eye gone to the far one"
        );
        assert!(cull.is_off(near));
        assert!(!cull.is_off(far));
        assert_eq!(shown, vec![far], "the far group drawn anew, and only it");
        shown.clear();
        assert!(
            !cull.show(Vec3::new(0.0, 0.0, 200.0), Some(&mut shown)),
            "as it was"
        );
        assert!(shown.is_empty());
        cull.on = false;
        assert!(
            cull.show(Vec3::new(0.0, 0.0, 200.0), Some(&mut shown)),
            "culling off draws every group"
        );
        assert_eq!(shown, vec![near]);
        assert_eq!(cull.culled(), 0);
    }
}
