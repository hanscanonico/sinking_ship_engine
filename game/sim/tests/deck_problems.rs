//! The deck's data checks (P3): the C# `PropKindsTests`, and what the data's brawl rules and
//! the ships' props say of themselves. ShipLayout.Problems() on a ship with a structure asks
//! ShipStructure.Problems(), P2's: those cases wait for it.

use crate::common;

use std::sync::Arc;

use common::deck;
use sim::{PropKind, PropKinds, ShipProp, Vec3};

fn kinds() -> Arc<PropKinds> {
    Arc::new(PropKinds::load(&deck::root()).expect("the kinds"))
}

/// The lifebuoy's kind, loaded anew for a test to change.
fn lifebuoy_kind() -> PropKind {
    kinds()
        .named("lifebuoy")
        .expect("the lifebuoy")
        .as_ref()
        .clone()
}

/// TestData.Crate: a crate as the steamer carries them, its underside at a point.
fn crate_at(at: Vec3) -> ShipProp {
    let mut made = deck::layout("steamer").props[0].clone();
    made.pos = at;
    made
}

/// TestData.Lifebuoy: a lifebuoy at a point, or hung on a railing span, of its kind's size.
fn lifebuoy(at: Vec3, railing: i32) -> ShipProp {
    let kinds = kinds();
    let kind = kinds.named("lifebuoy").expect("the lifebuoy");
    ShipProp {
        kinds: Some(Arc::clone(&kinds)),
        kind: "lifebuoy".to_string(),
        railing,
        pos: at,
        radius: kind.radius,
        height: kind.height,
        mass: 2.5,
        grip_angle_deg: 20.0,
        friction: 3.0,
        ..ShipProp::default()
    }
}

#[test]
fn every_kind_of_hers_plays() {
    let kinds = kinds();
    let names = kinds.names();
    assert!(
        names.contains(&"cargo".to_string()) && names.contains(&"lifebuoy".to_string()),
        "cargo and the lifebuoy at least"
    );
    for kind_name in &names {
        let kind = kinds.named(kind_name).expect(kind_name);
        assert!(
            kind.problems().is_empty(),
            "{kind_name}: {:?}",
            kind.problems()
        );
    }
}

/// A ring that kept its holder afloat with no cold at all would let a match never end.
#[test]
fn a_kind_that_keeps_its_holder_afloat_must_still_let_the_cold_in() {
    let mut ring = lifebuoy_kind();
    for rate in [0.0, -0.1, 1.5] {
        ring.sea_cold_rate = rate;
        assert!(!ring.problems().is_empty(), "sea_cold_rate {rate}");
    }

    ring.sea_cold_rate = 1.0;
    assert!(
        ring.problems().is_empty(),
        "the open water's own rate is allowed"
    );
}

#[test]
fn a_kind_is_checked_for_its_size_and_walk() {
    let mut ring = lifebuoy_kind();
    ring.height = 0.0;
    assert!(!ring.problems().is_empty(), "a radius with no height");
    let mut ring = lifebuoy_kind();
    ring.carry_walk = 0.0;
    assert!(!ring.problems().is_empty(), "held, it must still walk");
}

/// A layout's prop of a kind with a size must be that size, and only a prop that can be held hangs on a railing (ShipProp.Problems).
#[test]
fn a_prop_must_be_its_kinds_size_and_only_a_held_kind_hangs() {
    let mut ring = lifebuoy(Vec3::ZERO, 0);
    assert!(ring.problems().is_empty(), "{:?}", ring.problems());
    ring.radius = 0.5;
    assert!(!ring.problems().is_empty(), "not its kind's size");
    let mut crate_ = crate_at(Vec3::ZERO);
    crate_.railing = 0;
    assert!(!crate_.problems().is_empty(), "cargo never hangs");
    let mut unknown = crate_at(Vec3::ZERO);
    unknown.kind = "anchor".to_string();
    assert!(!unknown.problems().is_empty(), "no such kind");
}

#[test]
fn the_datas_brawl_rules_play() {
    let rules = deck::rules();
    assert!(rules.problems().is_empty(), "{:?}", rules.problems());
    let mut broken = rules.copy().as_ref().clone();
    broken.crawl_height = broken.body_height;
    assert_eq!(
        broken.problems(),
        vec!["brawl rules: crawl_height must be below body_height".to_string()]
    );
}

#[test]
fn every_prop_of_every_ship_loads() {
    for ship in ["steamer", "ferry", "titanic", "flat_deck"] {
        let layout = deck::layout(ship);
        for prop in &layout.props {
            assert!(prop.problems().is_empty(), "{ship}: {:?}", prop.problems());
        }
    }
}
