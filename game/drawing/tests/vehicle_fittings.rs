//! A ferry's vehicle deck (VehicleFittings), held to her data (Unity's HoldsTests'
//! TheFerrysCarDeckIsLanedAndPostedClearOfItsStairs).

use crate::common;

use drawing::axes;
use drawing::ship_drawing;
use drawing::survey::Survey;
use drawing::vehicle_fittings as vehicle;
use sim::vec2::Vec2;

#[test]
fn the_ferrys_car_deck_is_laned_and_posted_clear_of_its_stairs() {
    let layout = common::ship("ferry");
    let deck = layout
        .rooms
        .iter()
        .find(|room| room.name == "car deck")
        .expect("the ferry's car deck");
    let stairs = vehicle::stairs_of(&layout, deck);
    let indoors = ship_drawing::indoors(&layout);
    let sorting = indoors
        .as_ref()
        .map(|i| i.as_ref() as &dyn Fn(glam::Vec3) -> bool);
    let mut lines = 0;
    let mut notices = 0;
    for placed in vehicle::placements(&layout, Survey::new(&layout).kinds(), sorting) {
        if placed.part == vehicle::LINE {
            lines += 1;
            let at = placed.place.w_axis.truncate();
            assert!((at.y - deck.floor_height as f32).abs() < 0.001);
            let sim = axes::to_sim(at);
            for stair in &stairs {
                assert!(
                    !stair.has_point(Vec2::new(sim.x, sim.z)),
                    "a lane's paint runs over a stair"
                );
            }
        }
        if placed.part == vehicle::NO_SMOKING || placed.part == vehicle::AT_SEA {
            notices += 1;
        }
    }
    assert!(lines > 5, "{lines} lines");
    assert!(notices >= 3, "{notices} notices");
}
