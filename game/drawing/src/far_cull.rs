//! What stands in her rooms in front of their walls — her rooms' gathered fittings, their copies
//! in the sea's excluder, her lamps' fittings but what glows of them — left undrawn while it
//! lies further than METRES from the eye (Unity's `FarCull`). Her walls, deckheads and plating
//! are always drawn, so nothing opens up behind what goes: from off her side or along her deck
//! every room of hers is behind her plating, and inside her a room further off than this is
//! behind the walls of the rooms between.
//!
//! Engine-free: the client hands it each group's box in the space of the piece of hers it stands
//! on (`hold`: each stretch of her rooms' fittings with its copy indoors, each lamp but what
//! glows of it), and each frame the eye in that piece's space (`show`); it says which groups
//! are drawn and which were drawn anew — a lamp whose light reaches into one kept its shadow
//! while it was undrawn, and lacks it there.

use glam::Vec3;

/// How far from the eye, in metres, to the nearest of a thing's bounds, it is still drawn:
/// further than her longest room is long, so no room loses what stands in it while the eye is in
/// it.
pub const METRES: f32 = 60.0;

#[derive(Clone, Debug, PartialEq)]
pub struct FarCull {
    held: Vec<(Vec3, f32)>,
    off: Vec<bool>,
    culled: usize,

    /// Whether it culls at all: off puts every group back.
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

    /// Holds a group drawn within a box (its corners, in its piece's space): its index.
    pub fn hold(&mut self, low: Vec3, high: Vec3) -> usize {
        self.held
            .push(((low + high) * 0.5, (high - low).length() * 0.5));
        self.off.push(false);
        self.held.len() - 1
    }

    /// How many groups it holds.
    pub fn count(&self) -> usize {
        self.held.len()
    }

    /// How many groups are left undrawn now.
    pub fn culled(&self) -> usize {
        self.culled
    }

    /// Whether a group is left undrawn now.
    pub fn is_off(&self, group: usize) -> bool {
        self.off[group]
    }

    /// A group's middle in its piece's space and its radius: the box round it, in the world,
    /// is a cube of twice its radius about that middle placed by the piece.
    pub fn group(&self, group: usize) -> (Vec3, f32) {
        self.held[group]
    }

    /// Each group drawn or not by how far the eye (in the piece's space) is from it. Given, the
    /// groups drawn anew are added to `shown`; one left undrawn anew is not: it is further than
    /// METRES from the eye, out of reach of every lamp casting its shadow. Whether any group was
    /// drawn or left undrawn anew.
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
