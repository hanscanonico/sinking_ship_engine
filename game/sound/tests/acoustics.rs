//! Her rooms and her doorways as the ears take them (ADR 0176).

use drawing::room_sound::{Carried, RoomShape, Round};
use glam::Vec3;
use sound::acoustics::*;
use sound::CueKind;

fn room(size: Vec3, lining: f32) -> RoomShape {
    let surface = 2.0 * (size.x * size.y + size.y * size.z + size.z * size.x);
    RoomShape {
        size,
        swallowed: surface * lining,
        lining,
    }
}

fn round(far: f32, openings: u32) -> Carried {
    Carried::Round(Round {
        toward: Vec3::new(0.0, 0.0, -4.0),
        far,
        openings,
        open: 1.0,
    })
}

#[test]
fn a_hold_rings_long_and_a_carpeted_cabin_hardly_at_all() {
    let hold = space_of(&room(Vec3::new(20.0, 8.0, 14.0), 0.05), 0.0);
    let cabin = space_of(&room(Vec3::new(3.0, 2.4, 2.5), 0.2), 0.0);
    assert!(hold.decay > 4.0 * cabin.decay, "{hold:?} {cabin:?}");
    assert!(hold.size > 0.9 && cabin.size < 0.2);
    assert!(hold.reach > cabin.reach);
    assert!(hold.damping_hz > cabin.damping_hz);
}

#[test]
fn a_room_closes_in_as_it_floods() {
    let hold = room(Vec3::new(20.0, 8.0, 14.0), 0.05);
    let (dry, deep) = (space_of(&hold, 0.0), space_of(&hold, 7.0));
    assert!(deep.size < dry.size);
    assert!(deep.decay < dry.decay);
}

#[test]
fn shelter_grows_from_the_door_inward() {
    assert_eq!(shelter(Some(0.0)), 0.0);
    let (near, deep) = (shelter(Some(1.0)), shelter(Some(10.0)));
    assert!(0.5 < near && near < deep && deep < 1.0);
    assert_eq!(shelter(None), 1.0);
}

#[test]
fn what_is_round_a_corner_comes_from_the_doorway_duller_and_from_farther() {
    let source = Vec3::new(6.0, 0.0, -4.0);
    let seen = arrive(CueKind::Grunt, Carried::Straight, Vec3::ZERO, source, |p| p);
    assert_eq!(seen, Arrival::straight(source));
    let heard = arrive(CueKind::Grunt, round(10.0, 1), Vec3::ZERO, source, |p| p);
    assert!(heard.at.distance(Vec3::new(0.0, 0.0, -10.0)) < 1e-3);
    assert!(heard.gain < 1.0);
    let farther = arrive(CueKind::Grunt, round(20.0, 3), Vec3::ZERO, source, |p| p);
    assert!(farther.gain < heard.gain && farther.hz < heard.hz);
}

#[test]
fn a_long_way_round_is_heard_through_the_bulkhead_instead() {
    let source = Vec3::new(0.0, 0.0, 2.0);
    let heard = arrive(CueKind::Grunt, round(50.0, 5), Vec3::ZERO, source, |p| p);
    let through = arrive(CueKind::Grunt, Carried::Through, Vec3::ZERO, source, |p| p);
    assert_eq!(heard, through);
    assert!(through.hz.is_some_and(|hz| hz < 500.0));
}

#[test]
fn her_frames_carry_her_groans() {
    let source = Vec3::new(0.0, 0.0, 20.0);
    let at = |kind| arrive(kind, Carried::Through, Vec3::ZERO, source, |p| p);
    assert!(at(CueKind::Groan).gain > 2.0 * at(CueKind::Grunt).gain);
}
