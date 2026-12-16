//! Unity's LitPanesTests, WindowDaylightTests and EyeReflectionTests.

use drawing::lit_panes;
use drawing::window_daylight::{self};
use glam::Vec3 as GVec3;
use sim::ship_pose::ShipPose;
use sim::sinking::ship_power::Power;
use sim::transform3d::Transform3D;
use sim::vec3::Vec3;

/// A filament's colour, as Shoal's `kelvin(2900)` gives it near enough: warm.
const FILAMENT: GVec3 = GVec3::new(1.0, 0.42, 0.13);

#[test]
fn a_lit_rooms_pane_glows_only_as_the_day_goes() {
    let afternoon = window_daylight::nits(window_daylight::HIGH_SUN);
    assert_eq!(
        lit_panes::glow(afternoon),
        0.0,
        "in the afternoon's full day, dark glass"
    );
    assert_eq!(
        lit_panes::glow(0.0),
        lit_panes::NITS,
        "once the sun is down, the room's own light"
    );
    assert!(
        lit_panes::glow(window_daylight::nits(4.0)) > lit_panes::glow(window_daylight::nits(20.0))
    );
    const { assert!(lit_panes::LINING.z < lit_panes::LINING.x, "warm") };
    const { assert!(lit_panes::LINING.z > 0.5, "but not the filament's orange") };
}

#[test]
fn a_room_shows_through_its_pane_by_day_and_by_its_lamps() {
    let afternoon = window_daylight::nits(window_daylight::HIGH_SUN);
    let day = lit_panes::day_glow(afternoon);
    assert!(
        day > lit_panes::NITS * 0.25,
        "a room lit by the afternoon shows"
    );
    assert!(
        day < afternoon * 0.05,
        "but dim against the day through its glass"
    );
    let by_day = lit_panes::light(
        Power::Dark,
        false,
        lit_panes::glow(afternoon),
        day,
        FILAMENT,
    );
    assert!(
        by_day.max_element() > 0.0,
        "an unlit room still shows by day"
    );
    let dusk = lit_panes::light(
        Power::Main,
        false,
        lit_panes::glow(0.0),
        lit_panes::day_glow(0.0),
        FILAMENT,
    );
    assert!(dusk.z < dusk.x * 0.8, "lamplit: warm");
    assert!(
        lit_panes::light(Power::Emergency, false, lit_panes::NITS, 0.0, FILAMENT).max_element()
            < dusk.max_element(),
        "dim on her emergency power"
    );
    assert_eq!(
        lit_panes::light(Power::Main, true, lit_panes::NITS, day, FILAMENT),
        GVec3::ZERO
    );
}

#[test]
fn a_pane_under_the_sea_goes_out() {
    let mut pose = ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY);
    pose.levels = vec![-100.0];
    pose.lit = vec![Power::Main as u8];
    assert_eq!(
        lit_panes::power_of(&pose, 0, Vec3::new(0.0, 3.0, 0.0)),
        Power::Main
    );
    assert_eq!(
        lit_panes::power_of(&pose, 0, Vec3::new(0.0, -0.5, 0.0)),
        Power::Dark
    );
    pose.levels[0] = 4.0;
    assert_eq!(
        lit_panes::power_of(&pose, 0, Vec3::new(0.0, 3.0, 0.0)),
        Power::Dark
    );
}
