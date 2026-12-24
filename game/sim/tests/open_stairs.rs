//! A stair open beneath (ADR 0485): x 0 to 6, z 0 to 1, up from a floor at 0 to 3 m.

use crate::common::deck;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::ship_pose::ShipPose;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::surfaces::{Contact, ObstacleBody, Surfaces};
use sim::transform3d::Transform3D;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

const RADIUS: f64 = 0.4;
const HEIGHT: f64 = 1.7;
/// Where its underside, 0.25 m under its treads, is 1.7 m over the floor.
const HEADROOM_FROM: f64 = 3.9;

fn stair(open: bool, climbs: bool) -> Surfaces {
    let floor = ShipPlatform {
        area: Rect2::from_xywh(-6.0, -6.0, 18.0, 13.0),
        ..ShipPlatform::default()
    };
    let (start_height, end_height) = if climbs { (0.0, 3.0) } else { (3.0, 0.0) };
    let layout = ShipLayout {
        platforms: vec![floor],
        ramps: vec![ShipRamp {
            area: Rect2::from_xywh(0.0, 0.0, 6.0, 1.0),
            axis: RampAxis::X,
            start_height,
            end_height,
            open,
            ..ShipRamp::default()
        }],
        ..ShipLayout::default()
    };
    Surfaces::new(Arc::new(layout), Some(deck::grid()), None)
}

fn met(surfaces: &Surfaces, x: f64, z: f64) -> Vec<Contact> {
    let body = ObstacleBody {
        ship_point: Vec3::new(x, 0.0, z),
        radius: RADIUS,
        body_height: HEIGHT,
        step: 0.35,
        except_prop: Surfaces::NONE,
        crawl_height: 0.9,
        crawl_reach: -1.0,
        there: true,
    };
    surfaces.obstacle_contacts(&body, None)
}

#[test]
fn a_body_walks_in_under_its_head_to_where_its_own_head_meets_it() {
    let open = stair(true, true);
    for x in [5.9, 5.0, 4.4] {
        let held = met(&open, x, 0.5);
        assert!(held.is_empty(), "room at {x}: {held:?}");
        assert!(met(&open, x, -0.3).is_empty(), "room beside {x}");
    }
    for x in [4.1, 3.7] {
        let held = met(&open, x, 0.5);
        assert_eq!(held.len(), 1, "at {x}: {held:?}");
        assert_eq!(held[0].normal, Vec2::RIGHT, "out as it came in, from {x}");
        let deep = HEADROOM_FROM + RADIUS - x;
        assert!((held[0].depth - deep).abs() < 1e-5, "at {x}: {held:?}");
    }
    assert!(!met(&open, 2.0, -0.3).is_empty(), "its low side holds");
    assert!(!met(&stair(false, true), 5.0, 0.5).is_empty(), "a wedge");
}

#[test]
fn one_that_comes_down_the_other_way_is_open_at_its_other_end() {
    let open = stair(true, false);
    assert!(met(&open, 1.0, 0.5).is_empty());
    let held = met(&open, 6.0 - 3.7, 0.5);
    assert_eq!(held[0].normal, Vec2::LEFT);
}

#[test]
fn its_treads_are_a_ceiling_and_hide_what_is_over_them_from_what_is_under() {
    let (open, wedge) = (stair(true, true), stair(false, true));
    let under = Vec3::new(5.0, 0.0, 0.5);
    assert!((open.ceiling(under, 0.35) - 2.25).abs() < 1e-9);
    assert!((open.ceiling_by(under, 0.35, RADIUS) - 2.05).abs() < 1e-9);
    assert_eq!(open.ceiling(Vec3::new(5.0, 2.5, 0.5), 0.35), f64::INFINITY);

    let pose = ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY);
    let sees = |s: &Surfaces, from: Vec3, to: Vec3| s.line_of_sight(from, to, &pose);
    let (here, beside) = (Vec3::new(5.0, 1.5, 0.5), Vec3::new(5.0, 1.5, -3.0));
    assert!(sees(&open, here, beside) && sees(&open, beside, here));
    assert!(!sees(&wedge, here, beside));
    assert!(
        sees(&open, beside, Vec3::new(5.0, 1.5, 4.0)),
        "across beneath it"
    );
    let over = Vec3::new(5.0, 4.0, 0.5);
    assert!(!sees(&open, here, over) && !sees(&open, over, here));
    assert!(sees(&open, over, Vec3::new(3.0, 3.0, 0.5)), "along over it");
}
