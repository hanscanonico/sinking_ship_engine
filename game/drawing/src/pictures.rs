//! Which of the kit's framed seascapes hangs where a family hangs a `picture` (ADR 0173).

use crate::cabin_fittings::PICTURE;
use crate::fittings::Kit;
use glam::Vec3;
use std::borrow::Cow;

/// `saloon.glb`'s, each `picture`'s box (tools/models/saloon.py).
pub const SEASCAPES: [&str; 8] = [
    "picture_0",
    "picture_1",
    "picture_2",
    "picture_3",
    "picture_4",
    "picture_5",
    "picture_6",
    "picture_7",
];

/// By its place alone, so each match hangs the same one there and neighbours differ.
pub(crate) fn hung(kit: &dyn Kit, part: Cow<'static, str>, at: Vec3) -> Cow<'static, str> {
    if part != PICTURE {
        return part;
    }
    let steps = [at.x, at.y, at.z].map(|metres| (metres * 2.0).round() as i32);
    let which = steps[0] * 3 + steps[1] * 5 + steps[2] * 7;
    let seascape = SEASCAPES[which.rem_euclid(SEASCAPES.len() as i32) as usize];
    if kit.has(seascape) {
        Cow::Borrowed(seascape)
    } else {
        part
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Has(bool);

    impl Kit for Has {
        fn has(&self, part: &str) -> bool {
            self.0 || part == PICTURE
        }
    }

    #[test]
    fn pictures_along_a_wall_differ_and_hang_the_same_each_time() {
        let at = |bay: i32| Vec3::new(bay as f32 * 2.5, 1.45, 3.0);
        let hung = |kit: bool, bay: i32| super::hung(&Has(kit), PICTURE.into(), at(bay));
        for bay in 0..6 {
            assert_ne!(hung(true, bay), hung(true, bay + 1));
            assert_eq!(hung(true, bay), hung(true, bay));
            assert_eq!(hung(false, bay), PICTURE, "no seascapes in the kit");
        }
        assert_eq!(super::hung(&Has(true), "coat".into(), at(0)), "coat");
    }
}
