//! Her rigging, drawn piece by piece while what holds it stands (ADR 0385).

use drawing::fittings::MadeFast;
use drawing::spars::Stack;
use glam::Mat4;
use shoal_render::DrawItem;

/// In her own space.
pub struct Rigging {
    pieces: Vec<(MadeFast, DrawItem)>,
    stacks: Vec<Stack>,
}

impl Rigging {
    /// `stacks` as `MadeFast::funnel` counts them.
    pub fn new(pieces: Vec<(MadeFast, DrawItem)>, stacks: Vec<Stack>) -> Rigging {
        Rigging { pieces, stacks }
    }

    pub fn count(&self) -> usize {
        self.pieces.len()
    }

    /// Each under the piece of her its line's ends both stand on; `felled` by a fitting's name.
    pub fn drawn(
        &self,
        piece: impl Fn(f32) -> Mat4,
        felled: impl Fn(&str) -> bool,
        out: &mut Vec<DrawItem>,
    ) {
        let down: Vec<bool> = self.stacks.iter().map(|s| felled(&s.name)).collect();
        for (to, item) in &self.pieces {
            if to.funnel.is_some_and(|funnel| down[funnel as usize]) {
                continue;
            }
            let at = piece(to.ends[0]);
            if at == piece(to.ends[1]) {
                out.push(DrawItem {
                    transform: at * item.transform,
                    ..*item
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use shoal_render::{MaterialHandle, MeshHandle};

    fn line(from: f32, to: f32, funnel: Option<u8>) -> (MadeFast, DrawItem) {
        let item = DrawItem::new(
            MeshHandle::placeholder(0),
            MaterialHandle::placeholder(0),
            Mat4::from_translation(Vec3::new(from, 0.0, 0.0)),
        );
        let ends = [from, to];
        (MadeFast { ends, funnel }, item)
    }

    /// How high each line drawn stands, her fore part 5 m up past `cut`.
    fn drawn(rigging: &Rigging, cut: f32, felled: &str) -> Vec<f32> {
        let piece = |x: f32| Mat4::from_translation(Vec3::Y * if x > cut { 5.0 } else { 0.0 });
        let mut out = Vec::new();
        rigging.drawn(piece, |name| name == felled, &mut out);
        out.iter().map(|i| i.transform.w_axis.y).collect()
    }

    #[test]
    fn a_line_goes_with_its_piece_and_one_parted_with_her_is_gone() {
        let lines = vec![line(0.0, 40.0, None), line(60.0, 90.0, None)];
        let rigging = Rigging::new(lines, Vec::new());
        assert_eq!(drawn(&rigging, 1000.0, ""), [0.0, 0.0], "whole, both drawn");
        assert_eq!(drawn(&rigging, 50.0, ""), [0.0, 5.0]);
        assert_eq!(drawn(&rigging, 30.0, ""), [5.0], "cut through the first");
    }

    #[test]
    fn her_stays_go_with_the_funnel_they_hold() {
        let layout = std::sync::Arc::clone(&bots::config("titanic", 1, 4).ship);
        let stacks = drawing::spars::stacks(&layout);
        assert_eq!(stacks.len(), 4);
        let (first, second) = (stacks[0].name.clone(), stacks[1].name.clone());
        let lines = vec![
            line(0.0, 1.0, Some(0)),
            line(2.0, 3.0, Some(1)),
            line(4.0, 5.0, None),
        ];
        let rigging = Rigging::new(lines, stacks);
        assert_eq!(drawn(&rigging, 3.5, &first), [0.0, 5.0]);
        assert_eq!(drawn(&rigging, 3.5, &second), [0.0, 5.0]);
        assert_eq!(drawn(&rigging, 3.5, "no such").len(), 3);
    }
}
