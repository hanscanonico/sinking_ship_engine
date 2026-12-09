//! C#'s ShipPartsTests: the small questions a ship's parts answer themselves. The Godot game
//! asks them only through Surfaces and the sinking (test_surfaces.gd, test_railings.gd,
//! test_flood_stepper.gd); these are the Unity port's own, worked by hand from Godot's.

use crate::common::flooding;
use sim::rect2::Rect2;
use sim::ship_platform::ShipPlatform;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::sinking::ship_opening::ShipOpening;
use sim::sinking::HullSection;
use sim::{Vec2, Vec3};

#[test]
fn a_ramp_runs_between_its_end_heights() {
    let mut ramp = ShipRamp {
        area: Rect2::from_xywh(2.0, -1.0, 4.0, 2.0),
        axis: RampAxis::X,
        start_height: -2.5,
        end_height: 0.0,
        ..ShipRamp::default()
    };
    assert!(ramp.contains(2.0, 1.0));
    assert!(!ramp.contains(6.1, 0.0));
    assert_eq!(ramp.height_at(2.0, 0.0), -2.5);
    assert_eq!(ramp.height_at(4.0, 0.0), -1.25);
    assert_eq!(ramp.height_at(9.0, 0.0), 0.0, "held past its end");
    assert_eq!(ramp.height_at(0.0, 0.0), -2.5, "held before its start");
    assert_eq!(ramp.base(), -2.5);
    assert_eq!(
        ramp.end_edge(1),
        vec![Vec2::new(6.0, -1.0), Vec2::new(6.0, 1.0)]
    );
    assert_eq!(ramp.end_point(0), Vec3::new(2.0, -2.5, 0.0));
    assert_eq!(ramp.end_point(1), Vec3::new(6.0, 0.0, 0.0));

    ramp.axis = RampAxis::Z;
    assert_eq!(ramp.height_at(0.0, 0.0), -1.25);
    assert_eq!(
        ramp.end_edge(0),
        vec![Vec2::new(2.0, -1.0), Vec2::new(6.0, -1.0)]
    );
    assert_eq!(ramp.end_point(1), Vec3::new(4.0, 0.0, 1.0));
}

#[test]
fn a_platform_holds_its_edges() {
    let platform = ShipPlatform {
        area: Rect2::from_xywh(-15.0, -4.0, 30.0, 8.0),
        ..ShipPlatform::default()
    };
    assert!(platform.contains(15.0, 4.0), "its edges are its own");
    assert!(!platform.contains(15.01, 0.0));
    assert!(platform.edge_holds(Vec2::new(-15.0, -4.0), Vec2::new(2.0, -4.0)));
    assert!(platform.edge_holds(Vec2::new(15.0, -4.0), Vec2::new(15.0, 4.0)));
    assert!(
        !platform.edge_holds(Vec2::new(-15.0, -3.0), Vec2::new(2.0, -3.0)),
        "inside it"
    );
    assert!(
        !platform.edge_holds(Vec2::new(-15.0, -4.0), Vec2::new(16.0, -4.0)),
        "past its end"
    );
}

#[test]
fn an_opening_knows_the_axis_it_is_flat_across() {
    let mut door = ShipOpening {
        name: "door".into(),
        joins: vec!["hold".into(), ShipOpening::SEA.into()],
        size: Vec3::new(0.0, 2.0, 0.8),
        ..ShipOpening::default()
    };
    assert_eq!(door.facing(), 0);
    assert_eq!(door.flow_area(), 1.6);
    assert!(door.problems().is_empty());
    assert!(!door.can_fail());
    door.area = 0.25;
    assert_eq!(door.flow_area(), 0.25);
    door.size = Vec3::new(0.0, 0.0, 0.8);
    assert_eq!(door.facing(), -1);
    door.joins[0] = ShipOpening::SKY.into();
    door.collapse_head = 3.0;
    assert!(door.can_fail());
    assert_eq!(
        door.problems(),
        vec![
            "structure: opening door joins no cell",
            "structure: opening door must be a rectangle flat across one axis",
        ]
    );
}

#[test]
fn a_sections_shell_is_its_outermost_point() {
    let mut section = HullSection {
        x: 1.5,
        length: 2.0,
        outline: vec![
            Vec2::new(-1.0, -2.0),
            Vec2::new(1.0, -2.0),
            Vec2::new(3.0, 0.0),
            Vec2::new(-3.0, 0.0),
        ],
    };
    assert_eq!(section.shell_at(-1.0, 1), 2.0);
    assert_eq!(section.shell_at(-1.0, -1), -2.0);
    assert!(section.shell_at(0.5, 1).is_nan());
    assert_eq!(section.shells_at(&[-2.0, 0.0], 1), vec![1.0, 3.0]);
    assert!(section.problems().is_empty());
    section.outline = vec![
        Vec2::new(-3.0, 0.0),
        Vec2::new(3.0, 0.0),
        Vec2::new(1.0, -2.0),
    ];
    assert_eq!(
        section.problems(),
        vec!["structure: section at x 1.5 is not counter-clockwise"]
    );
}

#[test]
fn a_climber_is_kept_off_her_shell() {
    let structure = flooding::structure("steamer");
    let shell = structure.half_breadth(0.0, -1.0, 1);
    assert!(shell > 1.0);
    let before = Vec3::new(0.0, -1.5, shell + 1.0);
    let after = Vec3::new(0.0, -1.0, shell + 0.1);
    assert_eq!(
        structure.off_hull(before, after, 0.4),
        Vec3::new(0.0, -1.0, shell + 0.4)
    );
    assert_eq!(
        structure.off_hull(before, after.with_z(shell + 0.5), 0.4),
        after.with_z(shell + 0.5)
    );
    let within = Vec3::new(0.0, -1.5, 0.5);
    assert_eq!(
        structure.off_hull(within, after, 0.4),
        after,
        "one that stood inside her"
    );
    let port = structure.off_hull(before * -1.0, Vec3::new(0.0, -1.0, -shell), 0.4);
    assert_eq!(port.z, -(shell + 0.4));
}
