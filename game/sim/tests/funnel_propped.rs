//! FunnelProppedTests, whole: a funnel the sinking fells comes to rest as her layout lays out
//! what is in its way (FunnelRest) — propped on a deckhouse it holds nobody inside the house
//! under it, and lying flat it holds a body all along it (#790).

use crate::common;

use sim::surfaces::ObstacleBody;
use std::sync::Arc;

use common::deck;
use sim::sinking::ship_fitting::FittingKind;
use sim::sinking::{ShipFitting, ShipStructure};
use sim::surfaces::Contact;
use sim::{
    BrawlRules, FunnelFall, Rect2, ShipBlocker, ShipLayout, ShipPose, Surfaces, Transform3D, Vec2,
    Vec3,
};

const FOOT: Vec3 = Vec3::new(-6.0, 0.0, 0.0);
const RADIUS: f64 = 0.9;
const HEIGHT: f64 = 5.0;

/// The way it falls: toward her bow, onto the house.
const ALONG: Vec2 = Vec2::new(1.0, 0.0);

/// The house's walls' outer faces, how thick they are and how high they stand.
fn house() -> Rect2 {
    Rect2::from_xywh(-4.0, -1.5, 3.0, 3.0)
}

const WALL: f64 = 0.2;
const WALL_TOP: f64 = 2.2;

/// In the house: its middle, clear of every wall.
const MIDDLE: Vec3 = Vec3::new(-2.5, 0.0, 0.0);

/// Against its side wall, where the strip's edge left 0.4 m for a body 0.8 m wide.
fn by_the_wall() -> Vec3 {
    Vec3::new(-1.7, 0.0, 0.9).held()
}

/// Beside its foot, forward of where it stood and aft of the house.
fn at_its_foot() -> Vec3 {
    Vec3::new(-4.9, 0.0, 0.5).held()
}

/// TestData.OpenDeck: the flat deck without her railings.
fn open_deck() -> ShipLayout {
    let mut layout = deck::layout("flat_deck");
    layout.railings = Vec::new();
    layout
}

/// The flat deck with the funnel standing on it and, where housed, the house in its way.
fn layout(housed: bool) -> ShipLayout {
    let mut layout = open_deck();
    let funnel = ShipFitting {
        kind: FittingKind::Funnel,
        name: "funnel".to_string(),
        base: FOOT,
        height: HEIGHT,
        radius: RADIUS,
        ..Default::default()
    };
    let mut structure = ShipStructure::default();
    structure.fittings = vec![funnel];
    layout.structure = Some(Arc::new(structure));
    let mut blockers = Vec::new();
    if housed {
        let house = house();
        let inside = (house.size - Vec2::new(WALL, WALL)).held();
        for area in [
            Rect2::new(house.position, Vec2::new(WALL, house.size.y)),
            Rect2::new(
                (house.position + Vec2::new(inside.x, 0.0)).held(),
                Vec2::new(WALL, house.size.y),
            ),
            Rect2::new(house.position, Vec2::new(house.size.x, WALL)),
            Rect2::new(
                (house.position + Vec2::new(0.0, inside.y)).held(),
                Vec2::new(house.size.x, WALL),
            ),
        ] {
            blockers.push(ShipBlocker {
                area,
                bottom: 0.0,
                top: WALL_TOP,
                ..Default::default()
            });
        }
    }

    layout.blockers = blockers;
    layout
}

/// A layout as Surfaces has it with its funnel down, fallen toward the house.
fn felled(layout: ShipLayout) -> Surfaces {
    let layout = Arc::new(layout);
    let mut surfaces = deck::surfaces(&layout);
    let mut pose = ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY);
    let funnel = &layout.structure.as_ref().unwrap().fittings[0];
    pose.felled.push(FunnelFall::new(funnel, ALONG, 0, 1, 2));
    surfaces.honour(&Arc::new(pose), None, None, false);
    surfaces
}

/// What holds back a body of the rules with its feet at a point.
fn contacts(surfaces: &Surfaces, feet: Vec3, rules: &BrawlRules) -> Vec<Contact> {
    surfaces.obstacle_contacts(
        &ObstacleBody {
            ship_point: feet,
            radius: rules.body_radius,
            body_height: rules.body_height,
            step: rules.step_height,
            except_prop: Surfaces::NONE,
            crawl_height: f64::INFINITY,
            crawl_reach: -1.0,
            there: false,
        },
        None,
    )
}

#[test]
fn a_funnel_propped_on_a_deckhouse_holds_nobody_inside_it() {
    let rules = deck::rules();
    let surfaces = felled(layout(true));
    assert_eq!(
        contacts(&surfaces, MIDDLE, &rules).len(),
        0,
        "nothing in the room's middle"
    );
    for contact in contacts(&surfaces, by_the_wall(), &rules) {
        assert!(
            contact.depth < rules.body_give,
            "by its wall, held by the wall alone"
        );
    }

    let port = MIDDLE + Vec3::new(0.0, 0.0, -1.0);
    let starboard = MIDDLE + Vec3::new(0.0, 0.0, 1.0);
    assert!(
        !surfaces.blocked(port, starboard, rules.body_height, rules.step_height),
        "nothing across the room"
    );
}

#[test]
fn a_funnel_propped_on_a_deckhouse_still_holds_a_body_at_its_foot() {
    let rules = deck::rules();
    let surfaces = felled(layout(true));
    assert!(
        !contacts(&surfaces, at_its_foot(), &rules).is_empty(),
        "where it leans low"
    );
}

#[test]
fn a_funnel_with_nothing_in_its_way_holds_a_body_all_along_it() {
    let rules = deck::rules();
    let surfaces = felled(layout(false));
    assert!(
        !contacts(&surfaces, at_its_foot(), &rules).is_empty(),
        "at its foot"
    );
    assert!(
        !contacts(&surfaces, MIDDLE, &rules).is_empty(),
        "where the house would stand"
    );
    let tip = (FOOT + Vec3::new(HEIGHT - 0.1, 0.0, 0.0)).held();
    assert!(!contacts(&surfaces, tip, &rules).is_empty(), "at its top");
    let port = MIDDLE + Vec3::new(0.0, 0.0, -1.5);
    let starboard = MIDDLE + Vec3::new(0.0, 0.0, 1.5);
    assert!(
        surfaces.blocked(port, starboard, rules.body_height, rules.step_height),
        "it lies across the way"
    );
}
