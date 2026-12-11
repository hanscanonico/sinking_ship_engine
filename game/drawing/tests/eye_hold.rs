//! A figure's crown held this side of her walls (`eye_hold::crown_held`), in the trawler's
//! wheelhouse: its after wall stands at x -8 over a floor at 2.3 m.

use crate::sinking_common;

use drawing::eye_hold;
use sim::vec3::Vec3;

/// A body at the after wall, as near as its radius lets it, and its crown leaning so far aft.
const FEET: Vec3 = Vec3::new(-7.5, 2.3, 0.0);

fn crown(lean: f64) -> Vec3 {
    Vec3::new(FEET.x - lean, FEET.y + 1.3, 0.0)
}

#[test]
fn a_crown_through_a_wall_is_brought_back_this_side_of_it() {
    let (config, _) = sinking_common::sim("trawler", "1701");
    let sim = sinking_common::match_sim(&config);
    let (surfaces, pose) = (sim.surfaces.borrow(), sim.pose());
    let back = |crown: Vec3| eye_hold::crown_held(&surfaces, &pose, FEET, crown);

    // A lunge at the wall: the crown 0.9 m off over its feet, through the wall.
    let moved = back(crown(0.9));
    assert!(
        moved.x > 0.4 && moved.y == 0.0 && moved.z == 0.0,
        "{moved:?}"
    );
    let held = crown(0.9) + moved;
    assert!(held.x > -8.0 + 0.1 && held.x < FEET.x, "{held:?}");
    // The same lean into the room, or a head held over its feet: left where it is.
    assert_eq!(back(Vec3::new(FEET.x + 0.9, FEET.y + 1.3, 0.0)), Vec3::ZERO);
    assert_eq!(back(crown(0.0)), Vec3::ZERO);
    assert_eq!(back(crown(0.15)), Vec3::ZERO);
}

#[test]
fn the_move_back_comes_on_from_nothing_as_the_lean_grows() {
    let (config, _) = sinking_common::sim("trawler", "1701");
    let sim = sinking_common::match_sim(&config);
    let (surfaces, pose) = (sim.surfaces.borrow(), sim.pose());
    let mut last = 0.0;
    let mut most = 0.0;
    for step in 0..=100 {
        let lean = step as f64 * 0.01;
        let moved = eye_hold::crown_held(&surfaces, &pose, FEET, crown(lean)).length();
        assert!(
            (moved - last).abs() < 0.03,
            "a jump at a lean of {lean}: {last} to {moved}"
        );
        // Never further than the lean itself: at most back over its feet.
        assert!(moved <= lean + 1e-9, "{moved} at a lean of {lean}");
        last = moved;
        most = f64::max(most, moved);
    }
    assert!(most > 0.5, "held at all: {most}");
}
