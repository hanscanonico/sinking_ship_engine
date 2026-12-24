//! In the trawler's wheelhouse: its after wall stands at x -8 over a floor at 2.3 m.

use crate::sinking_common;

use drawing::eye_hold;
use sim::vec3::Vec3;

/// A body at the after wall, as near as its radius lets it.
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

    let moved = back(crown(0.9));
    assert!(
        moved.x > 0.4 && moved.y == 0.0 && moved.z == 0.0,
        "{moved:?}"
    );
    let held = crown(0.9) + moved;
    assert!(held.x > -8.0 + 0.1 && held.x < FEET.x, "{held:?}");
    assert_eq!(back(Vec3::new(FEET.x + 0.9, FEET.y + 1.3, 0.0)), Vec3::ZERO);
    assert_eq!(back(crown(0.0)), Vec3::ZERO);
    assert_eq!(back(crown(0.15)), Vec3::ZERO);
}

/// Beside her, in the water: her side is as solid to the eye as her walls (HerSide).
#[test]
fn a_swimmers_eye_leant_at_her_side_stays_this_side_of_it() {
    let (config, _) = sinking_common::sim("trawler", "1701");
    let sim = sinking_common::match_sim(&config);
    let (surfaces, pose) = (sim.surfaces.borrow(), sim.pose());
    let structure = config.ship.structure.as_ref().expect("the trawler's");
    let feet = Vec3::new(0.0, -2.6, 0.0);
    let side = structure.half_breadth(feet.x, feet.y + 1.6, 1);
    let feet = Vec3::new(feet.x, feet.y, side + 0.4);
    let leant = |lean: f64| Vec3::new(feet.x, feet.y + 1.6, feet.z - lean);
    for lean in [0.3, 0.5, 0.8] {
        let held = eye_hold::held(&surfaces, &pose, feet, leant(lean));
        assert!(held.z > side + 0.1, "{held:?} past {side} at {lean}");
    }
    let off = Vec3::new(feet.x, feet.y + 1.6, feet.z + 0.5);
    assert_eq!(eye_hold::held(&surfaces, &pose, feet, off), off);
}

/// At the after wall she leans it at: off it by room for its hands, in steps and never through it.
#[test]
fn an_eye_leant_at_a_wall_comes_off_it_by_room_for_its_hands() {
    let (config, _) = sinking_common::sim("trawler", "1701");
    let sim = sinking_common::match_sim(&config);
    let (surfaces, pose) = (sim.surfaces.borrow(), sim.pose());
    // The wall faces forward at x -7.9.
    let off = |lean: f64| FEET.x - lean + 7.9;
    let leans = eye_hold::leans(&surfaces, &pose, FEET, crown(0.35));
    assert!((off(leans[0]) - 0.15).abs() < 0.02, "at once: {leans:?}");
    assert!((off(leans[1]) - 0.32).abs() < 0.02, "in time: {leans:?}");
    let mut lean = 0.35;
    for tick in 0..30 {
        let next = eye_hold::leant(lean, leans);
        assert!(off(next) > 0.13, "tick {tick}: through it");
        assert!(tick == 0 || lean - next < 0.021, "tick {tick}: a jump");
        lean = next;
    }
    assert!((lean - leans[1]).abs() < 1e-9, "{lean}");
    let free = eye_hold::leans(&surfaces, &pose, FEET, Vec3::new(-7.2, 3.6, 0.0));
    assert!(
        free.iter().all(|lean| (lean - 0.3).abs() < 1e-9),
        "{free:?}"
    );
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
        assert!(moved <= lean + 1e-9, "{moved} at a lean of {lean}");
        last = moved;
        most = f64::max(most, moved);
    }
    assert!(most > 0.5, "held at all: {most}");
}
