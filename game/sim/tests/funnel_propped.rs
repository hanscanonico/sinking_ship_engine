//! FunnelProppedTests: a felled funnel rests on what is in its way (FunnelRest, #790).

use crate::common;

use sim::surfaces::ObstacleBody;
use std::sync::Arc;

use common::deck;
use sim::body_headroom::BodyHeadroom;
use sim::sinking::ship_fitting::FittingKind;
use sim::sinking::{ShipFitting, ShipStructure};
use sim::surfaces::Contact;
use sim::{
    BrawlRules, FunnelFall, FunnelRest, Rect2, ShipBlocker, ShipLayout, ShipPose, Surfaces,
    Transform3D, Vec2, Vec3,
};

const FOOT: Vec3 = Vec3::new(-6.0, 0.0, 0.0);
const RADIUS: f64 = 0.9;
const HEIGHT: f64 = 5.0;

/// Toward her bow, onto the house.
const ALONG: Vec2 = Vec2::new(1.0, 0.0);

/// The walls' outer faces.
fn house() -> Rect2 {
    Rect2::from_xywh(-4.0, -1.5, 3.0, 3.0)
}

const WALL: f64 = 0.2;
const WALL_TOP: f64 = 2.2;

const MIDDLE: Vec3 = Vec3::new(-2.5, 0.0, 0.0);

/// Where the strip's edge left 0.4 m for a body 0.8 m wide.
fn by_the_wall() -> Vec3 {
    Vec3::new(-1.7, 0.0, 0.9).held()
}

/// Forward of where it stood, aft of the house.
fn at_its_foot() -> Vec3 {
    Vec3::new(-4.9, 0.0, 0.5).held()
}

fn open_deck() -> ShipLayout {
    let mut layout = deck::layout("flat_deck");
    layout.railings = Vec::new();
    layout
}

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

fn felled(layout: ShipLayout) -> Surfaces {
    let layout = Arc::new(layout);
    let mut surfaces = deck::surfaces(&layout);
    let mut pose = ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY);
    let funnel = &layout.structure.as_ref().unwrap().fittings[0];
    pose.felled.push(FunnelFall::new(funnel, ALONG, 0, 1, 2));
    surfaces.honour(&Arc::new(pose), None, None, false);
    surfaces
}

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
fn a_funnel_crushes_a_hood_and_lies_flat_over_it() {
    let rests = |layout: ShipLayout| {
        let funnel = layout.structure.as_ref().unwrap().fittings[0].clone();
        let fall = FunnelFall::new(&funnel, ALONG, 0, 1, 2);
        FunnelRest::resting(&Arc::new(layout), &fall, 0.0)
    };
    let mut hooded = layout(false);
    hooded.blockers.push(ShipBlocker {
        area: Rect2::from_xywh(-4.8, -0.4, 0.8, 0.8),
        bottom: 0.0,
        top: 1.2,
        ..Default::default()
    });
    assert_eq!(rests(hooded.clone()), FunnelRest::DOWN_DEG);
    hooded.blockers[0].area.size.y = 1.0;
    assert!(rests(hooded) < 50.0, "propped on what is wider");
}

/// Broken off the steamer's boat deck, it lies out over the water beside her house.
const LIES: f64 = 2.5;

fn felled_high() -> Surfaces {
    let mut layout = layout(false);
    let mut structure = (**layout.structure.as_ref().unwrap()).clone();
    structure.fittings[0].base.y = LIES;
    layout.structure = Some(Arc::new(structure));
    felled(layout)
}

#[test]
fn a_swimmer_ducks_or_not_by_the_sea_over_what_it_comes_to() {
    // She heels: the sea is 3 cm lower for each 10 cm the swimmer is put back from it.
    let rules = Arc::new(deck::rules());
    let surfaces = felled_high();
    let ducks = |deep: f64, back: f64| {
        let feet = MIDDLE + Vec3::new(0.0, 0.7, RADIUS + back);
        let sea = (
            LIES + rules.stand_depth + deep - (0.3 * back),
            Vec2::new(0.0, -0.3),
        );
        let heading = Vec2::new(0.0, -1.0);
        let tall = rules.body_height;
        BodyHeadroom::swimming(&surfaces, &rules, feet, heading, sea, -9.0, tall) < 9.0
    };
    for back in [0.1, 0.2, 0.3, 0.4] {
        assert!(!ducks(0.03, back), "too deep to duck, {back} m back");
        assert!(ducks(-0.06, back), "near the surface, {back} m back");
    }
}

#[test]
fn a_swimmers_head_stops_under_a_fallen_funnel() {
    let rules = Arc::new(deck::rules());
    let surfaces = felled_high();
    let room = |feet: Vec3, heading: Vec2| {
        let sea = (feet.y + 1.4, Vec2::ZERO);
        let tall = rules.body_height;
        BodyHeadroom::swimming(&surfaces, &rules, feet, heading, sea, -9.0, tall)
    };
    let under = MIDDLE + Vec3::new(0.0, 0.7, 0.0);
    let off = (room(under, Vec2::ZERO) + rules.body_height - LIES).abs();
    assert!(off < 0.001, "{off} m off its underside");

    let beside = under + Vec3::new(0.0, 0.0, RADIUS + rules.body_radius);
    assert!(room(beside, Vec2::ZERO) > 9.0, "nothing over it beside");
    let off = (room(beside, Vec2::new(0.0, -1.0)) + rules.body_height - LIES).abs();
    assert!(off < 0.001, "it ducks as it comes to it: {off}");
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
