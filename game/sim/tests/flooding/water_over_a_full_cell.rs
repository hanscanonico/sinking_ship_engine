//! WaterOverAFullCellTests (Godot test_water_over_a_full_cell.gd): ShipPose.WaterHeight.

use std::sync::Arc;

use crate::common::{deck, sims};
use sim::hazards::Hazards;
use sim::prop_state::PropBody;
use sim::ship_platform::ShipPlatform;
use sim::sinking::{CellMap, FloodCell, ShipStructure};
use sim::{Basis, Rect2, ShipPose, SimMath, Ticks, Transform3D, Vec3};

/// Down by the stern (-x); SUNK in metres.
const TRIM_DEG: f64 = 9.0;
const SUNK: f64 = 6.0;

/// The flat deck's.
const HALF_LONG: f64 = 15.0;
const HALF_WIDE: f64 = 4.0;
const TALL: f64 = 2.5;

/// World height: over the room's ceiling aft of x = 9.79, a free surface forward of there.
const ROOM_LEVEL: f64 = -2.0;

const FULL_X: f64 = 5.0;
const FREE_X: f64 = 12.0;

/// The roof over the room's ceiling, clear of a chair riding water that tops at the ceiling.
const CLEAR: f64 = 0.7;

fn within(actual: f64, expected: f64, by: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= by,
        "{what}: {actual:?}, not {expected:?} within {by:?}"
    );
}

fn cell(cell_name: &str, floor_y: f64) -> FloodCell {
    FloodCell {
        name: cell_name.to_string(),
        low: Vec3::new(-HALF_LONG, floor_y, -HALF_WIDE),
        high: Vec3::new(HALF_LONG, floor_y + TALL, HALF_WIDE),
        ..FloodCell::default()
    }
}

fn turned(sunk: f64) -> Transform3D {
    let turned = Basis::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), SimMath::deg_to_rad(TRIM_DEG));
    Transform3D::new(turned, Vec3::new(0.0, -sunk, 0.0))
}

/// Cells stacked from the flat deck up, `levels` at world heights.
fn pose(count: i32, levels: &[f64], sunk: f64) -> ShipPose {
    let mut structure = ShipStructure::default();
    structure.cells = (0..count)
        .map(|index| cell(&format!("cell_{index}"), index as f64 * TALL))
        .collect();
    let mut made = ShipPose::new(sunk, TRIM_DEG, 0.0, turned(sunk));
    made.cells = Some(Arc::new(CellMap::new(Arc::new(structure))));
    made.levels = levels.to_vec();
    made.pockets = vec![0.0; count as usize];
    made
}

/// Its floor's lowest corner in the world, as the physics leaves a cell holding nothing.
fn dry(floor_y: f64) -> f64 {
    (turned(SUNK) * Vec3::new(-HALF_LONG, floor_y, 0.0)).y
}

#[test]
fn the_water_over_a_full_cell_under_a_dry_one_tops_at_its_ceiling() {
    let pose = pose(2, &[ROOM_LEVEL, dry(TALL)], SUNK);
    let at = Vec3::new(FULL_X, 0.5, 0.0);
    let ceiling = pose.world_height(Vec3::new(FULL_X, TALL, 0.0));
    assert!(ROOM_LEVEL > ceiling, "the room is full there");
    assert!(dry(TALL) < ceiling, "the deck over it dry");
    within(pose.water_height(at), TALL, 1e-9, "the room's ceiling");
}

#[test]
fn the_water_is_never_under_the_floor_asked_about_and_runs_on_across_the_line() {
    let pose = pose(2, &[ROOM_LEVEL, dry(TALL)], SUNK);
    let mut before = pose.water_height(Vec3::new(-14.9, 0.5, 0.0).held());
    let mut x = -14.8;
    while x < 14.95 {
        let water = pose.water_height(Vec3::new(x, 0.5, 0.0).held());
        assert!(water > 0.0, "over the room's floor at x {x:.1}");
        within(
            water,
            before,
            0.05,
            &format!("no step in the water at x {x:.1}"),
        );
        before = water;
        x += 0.1;
    }

    let free = Vec3::new(FREE_X, 0.5, 0.0);
    within(
        pose.water_height(free),
        pose.height_of(ROOM_LEVEL, free),
        1e-9,
        "its own",
    );
    assert!(
        pose.water_height(free) < TALL,
        "a free surface under the ceiling, forward"
    );
}

#[test]
fn a_partly_filled_cell_over_a_full_one_gives_its_own_surface_where_it_is_wet() {
    // The deck over the room holds water aft of x = 3.39, its floor bare forward of there.
    let pose = pose(2, &[ROOM_LEVEL, -3.0], SUNK);
    let wet = Vec3::new(0.0, 0.5, 0.0);
    within(
        pose.water_height(wet),
        pose.height_of(-3.0, wet),
        1e-9,
        "the deck's water",
    );
    assert!(pose.water_height(wet) > TALL, "over the room's ceiling");
    within(
        pose.water_height(Vec3::new(FULL_X, 0.5, 0.0)),
        TALL,
        1e-9,
        "bare: the ceiling",
    );
}

#[test]
fn a_full_stack_tops_at_the_highest_full_cells_ceiling_under_a_dry_one() {
    let pose_dry = pose(3, &[ROOM_LEVEL, ROOM_LEVEL, dry(2.0 * TALL)], SUNK);

    // Both are full aft of x = -6.0.
    let at = Vec3::new(-10.0, 0.5, 0.0);
    within(
        pose_dry.water_height(at),
        2.0 * TALL,
        1e-9,
        "the second cell's ceiling",
    );
    let wet = pose(3, &[ROOM_LEVEL, ROOM_LEVEL, -1.0], SUNK);
    within(
        wet.water_height(at),
        wet.height_of(-1.0, at),
        1e-9,
        "the third's own water",
    );
}

#[test]
fn a_full_topmost_cell_tops_at_its_ceiling_over_the_sea_and_at_the_sea_under_it() {
    // Water held 1.5 m over the sea, as a stern lifting out carries it.
    let held = pose(1, &[1.5], SUNK);
    let under = Vec3::new(0.0, 0.5, 0.0);
    assert!(
        held.world_height(Vec3::new(0.0, TALL, 0.0)) < 0.0,
        "its ceiling under the sea there"
    );
    within(
        held.water_height(under),
        held.height_of(0.0, under),
        1e-9,
        "the sea's",
    );
    let lifted = pose(1, &[5.0], 0.0);
    let over = Vec3::new(10.0, 0.5, 0.0);
    assert!(
        lifted.world_height(Vec3::new(10.0, TALL, 0.0)) > 0.0,
        "its ceiling over the sea"
    );
    within(lifted.water_height(over), TALL, 1e-9, "full to its ceiling");
}

/// Rolled past a right angle, water 4 m under a point was told as metres over it (ADR 0612).
#[test]
fn the_water_over_a_point_is_told_straight_up_however_she_lies() {
    let at = Vec3::new(1.0, 1.0, 0.5);
    for heel in [0.0, 40.0, 88.0, 92.0, 140.0, 180.0] {
        let rolled = Basis::from_axis_angle(Vec3::new(1.0, 0.0, 0.0), SimMath::deg_to_rad(heel));
        let mut pose = pose(1, &[0.0], 0.0);
        pose.transform = Transform3D::new(rolled, Vec3::new(0.0, 6.0, 0.0));
        let height = pose.world_height(at);
        for over in [-4.0, 0.2] {
            pose.levels = vec![height + over];
            let told = pose.water_over(at).expect("in the room");
            within(told, over, 1e-9, &format!("at {heel}°"));
        }
    }
    let dry = pose(1, &[ROOM_LEVEL], 0.0);
    assert_eq!(dry.water_over(at.with_y(9.0)), None, "in no room of hers");
}

#[test]
fn a_chair_afloat_in_a_full_room_under_a_dry_deck_is_not_set_down() {
    let chairs = vec![sims::chair(Vec3::new(FULL_X, 0.0, 0.0), 0.0)];
    let mut layout = deck::crated(chairs, None);
    layout.platforms.push(ShipPlatform {
        name: "roof".to_string(),
        area: Rect2::from_xywh(-HALF_LONG, -HALF_WIDE, 2.0 * HALF_LONG, 2.0 * HALF_WIDE),
        height: TALL + CLEAR,
        ..ShipPlatform::default()
    });
    let mut sim = sims::sim(1, None, Some(layout));
    sims::place(&mut sim, 0, Vec3::new(-12.0, 0.0, -2.0), 0.0);
    let mut hazards = Hazards::new(Arc::clone(&sim.config), sim.surfaces.clone(), 0, None, None);
    let pose = Arc::new(pose(2, &[ROOM_LEVEL, dry(TALL)], SUNK));
    let draft = sim.config.ship.props[0]
        .prop_kind()
        .expect("its kind")
        .draft;
    {
        let chair = &mut sim.state.props[0];
        chair.body = PropBody::Floating;
        chair.pos = chair.pos.with_y(TALL - draft).held();
    }

    let mut events = Vec::new();
    for tick in 0..Ticks::RATE {
        hazards.step(&mut sim.state, &pose, tick, &mut events);
        if sim.state.props[0].body != PropBody::Floating {
            break;
        }
    }

    let chair = &sim.state.props[0];
    assert_eq!(chair.body, PropBody::Floating, "afloat still");
    within(chair.pos.y, TALL - draft, 1e-5, "riding its water");
    assert!(chair.pos.x < 9.0, "in the room's full end");
    assert_eq!(events.len(), 0, "nothing lifts it again");
}
