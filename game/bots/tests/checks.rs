use bots::checks::beyond_its_way;
use sim::vec2::Vec2;

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn a_move_cut_short_or_turned_along_a_wall_is_not_beyond_its_way() {
    let way = Vec2::new(-0.73, 0.05);

    assert!(near(beyond_its_way(way, way), 0.0));
    assert!(
        near(beyond_its_way(way * 0.4, way), 0.0),
        "stopped by a wall part of the way"
    );
    assert!(near(beyond_its_way(Vec2::ZERO, way), 0.0), "stopped dead");

    let along_a_wall = Vec2::new(1.0, 1.0) * (way.dot(Vec2::new(1.0, 1.0)) / 2.0);
    assert!(
        near(beyond_its_way(along_a_wall, way), 0.0),
        "slid along a wall at 45°"
    );
}

#[test]
fn a_move_no_slide_of_its_way_gives_is_beyond_it_by_what_is_over() {
    assert!(
        near(beyond_its_way(Vec2::new(0.3, 0.0), Vec2::ZERO), 0.3),
        "standing still"
    );
    assert!(
        near(
            beyond_its_way(Vec2::new(0.9, 0.0), Vec2::new(0.6, 0.0)),
            0.3
        ),
        "further than its way"
    );
    assert!(
        near(
            beyond_its_way(Vec2::new(-0.3, 0.0), Vec2::new(0.6, 0.0)),
            0.3
        ),
        "against its way"
    );
    assert!(
        near(
            beyond_its_way(Vec2::new(0.3, 0.6), Vec2::new(0.6, 0.0)),
            0.3
        ),
        "aside of its way"
    );
}
