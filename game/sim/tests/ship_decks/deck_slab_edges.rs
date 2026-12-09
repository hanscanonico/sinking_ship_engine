//! C#'s DeckSlabEdgesTests, from the Godot tests/unit/core/test_deck_slab_edges.gd, test for
//! test: a deck over another is a slab that holds a body back at its edge only; one wholly in
//! under its area is under the deck, never thrown out to its nearest side through her walls.

use sim::surfaces::ObstacleBody;
use std::sync::Arc;

use crate::common::{deck, sims, sinking};
use crate::told;
use sim::input_frame::InputFrame;
use sim::player_state::PlayerBody;
use sim::prop_state::PropBody;
use sim::rect2::Rect2;
use sim::ship_platform::ShipPlatform;
use sim::ship_prop::ShipProp;
use sim::surfaces::{Contact, Surfaces};
use sim::{PropKinds, ShipLayout, Ticks, Vec2, Vec3};

/// The slab over the floor: too high to step onto, lower than a body is tall.
const HIGH: f64 = 1.0;

/// The slab's area, well inside the floor's.
fn slab() -> Rect2 {
    Rect2::from_xywh(-4.0, -4.0, 8.0, 8.0)
}

/// A floor at 0 — when floored — and the slab as a deck HIGH over it: test data.
fn layout(floored: bool) -> ShipLayout {
    let mut decks = Vec::new();
    if floored {
        decks.push(ShipPlatform {
            name: "floor".into(),
            area: Rect2::from_xywh(-10.0, -10.0, 20.0, 20.0),
            height: 0.0,
            ..ShipPlatform::default()
        });
    }

    decks.push(ShipPlatform {
        name: "slab".into(),
        area: slab(),
        height: HIGH,
        ..ShipPlatform::default()
    });
    ShipLayout {
        platforms: decks,
        ..ShipLayout::default()
    }
}

/// What holds back a body with its feet at a point on a layout's Surfaces — there already, as
/// the sim asks of one it moves, unless there is false.
fn held(layout: &ShipLayout, at: Vec3, there: bool) -> Vec<Contact> {
    let rules = deck::rules();
    let reference = deck::surfaces(&Arc::new(layout.clone()));
    reference.obstacle_contacts(
        &ObstacleBody {
            ship_point: at,
            radius: rules.body_radius,
            body_height: rules.body_height,
            step: rules.step_height,
            except_prop: Surfaces::NONE,
            crawl_height: f64::INFINITY,
            crawl_reach: -1.0,
            there,
        },
        None,
    )
}

#[track_caller]
fn near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-5,
        "{actual}, not {expected} within 1e-5"
    );
}

#[test]
fn a_body_under_a_slab_well_inside_its_area_is_held_by_none_of_its_edges() {
    // On the floor under the middle of the slab, its head through it: four metres from any edge.
    let held = held(&layout(true), Vec3::ZERO, true);
    assert_eq!(
        held.len(),
        0,
        "under the deck, at no edge of it: {}",
        told::contacts(&held)
    );
}

#[test]
fn a_place_under_a_slab_a_body_would_stand_through_it_is_still_in_it() {
    // Asked of a place, not of a body there: a bot looking ahead is told it is in the deck.
    let held = held(&layout(true), Vec3::ZERO, false);
    assert_eq!(held.len(), 1, "in the deck: {}", told::contacts(&held));
    near(held[0].depth, 4.0 + deck::rules().body_radius);
}

#[test]
fn a_slab_never_moves_a_body_under_it_farther_than_a_body_overlaps_its_edge() {
    let rules = deck::rules();
    let layout = Arc::new(layout(true));
    let reference = deck::surfaces(&layout);
    let widest = rules.body_radius * 2.0;

    // Wherever it stands under the slab or beside it, and however deep its feet are under the
    // slab's top: never out to an edge farther off than its own width.
    for feet in [0.0, 0.3, HIGH - rules.step_height - 0.01] {
        for step_x in 0..21 {
            for step_z in 0..21 {
                let at = Vec3::new(
                    -5.0 + (step_x as f64 * 0.5),
                    feet,
                    -5.0 + (step_z as f64 * 0.5),
                )
                .held();
                let contacts = reference.obstacle_contacts(
                    &ObstacleBody {
                        ship_point: at,
                        radius: rules.body_radius,
                        body_height: rules.body_height,
                        step: rules.step_height,
                        except_prop: Surfaces::NONE,
                        crawl_height: f64::INFINITY,
                        crawl_reach: -1.0,
                        there: true,
                    },
                    None,
                );
                for contact in contacts {
                    assert!(
                        contact.depth <= widest,
                        "at {}: {}",
                        told::text3(at),
                        told::text2(contact.normal)
                    );
                }
            }
        }
    }
}

#[test]
fn a_body_at_a_slab_s_edge_is_still_pushed_out_of_it() {
    let layout = layout(true);
    let radius = deck::rules().body_radius;

    // Its middle outside the edge, its circle over it.
    let outside = held(&layout, Vec3::new(4.2, 0.0, 0.0).held(), true);
    assert_eq!(outside.len(), 1, "held once: {}", told::contacts(&outside));
    assert!(outside[0].normal.is_equal_approx(Vec2::RIGHT));
    near(outside[0].depth, radius - 0.2);

    // Its middle a tick's move in over the edge: out through that edge, all of it.
    let over = held(&layout, Vec3::new(3.9, 0.0, 0.0).held(), true);
    assert_eq!(over.len(), 1, "held once: {}", told::contacts(&over));
    assert!(over[0].normal.is_equal_approx(Vec2::RIGHT));
    near(over[0].depth, radius + 0.1);

    // The last of its circle still over the edge.
    let last = held(
        &layout,
        Vec3::new(0.0, 0.0, -4.0 + radius - 0.01).held(),
        true,
    );
    assert_eq!(last.len(), 1, "held once: {}", told::contacts(&last));
    assert!(last[0].normal.is_equal_approx(Vec2::UP));
    near(last[0].depth, (radius * 2.0) - 0.01);
}

#[test]
fn a_deck_over_none_still_puts_out_a_body_inside_her_solid_hull() {
    // No floor under it: the top of a hull solid all the way down, and a body is in it.
    let held = held(&layout(false), Vec3::new(3.0, 0.0, 0.0), true);
    assert_eq!(held.len(), 1, "held once: {}", told::contacts(&held));
    assert!(held[0].normal.is_equal_approx(Vec2::RIGHT));
    near(held[0].depth, 1.0 + deck::rules().body_radius);
}

/// The flat deck's roof (roofed): from x -2 to 2 across her beam.
fn roof_area() -> Rect2 {
    Rect2::from_xywh(-2.0, -4.0, 4.0, 8.0)
}

/// The flat deck carrying some props, with a roof so many metres over the deck: test data.
fn roofed(roof: f64, props: Vec<ShipProp>) -> ShipLayout {
    let mut layout = deck::crated(props, None);
    layout.platforms.push(ShipPlatform {
        name: "roof".into(),
        area: roof_area(),
        height: roof,
        ..ShipPlatform::default()
    });
    layout
}

#[test]
fn a_body_sunk_through_a_deck_comes_down_under_it_where_it_was() {
    let roof = 2.0;
    let mut sim = sims::sim(1, None, Some(roofed(roof, Vec::new())));

    // Its feet half a metre under the roof's top, its head over it, two metres from the roof's
    // nearest side: a state a swimmer reading no water over a deck sinks into.
    let start = Vec3::new(0.0, roof - 0.5, 0.0);
    sims::fly(&mut sim, 0, start, Vec3::ZERO);
    for _ in 0..Ticks::from_seconds(1.5) {
        sims::step_ticks(&mut sim, 1);
        let pos = sim.state.seats[0].pos;
        let off = Vec2::new(pos.x - start.x, pos.z - start.z);
        assert!(
            off.length() < 0.001,
            "never thrown sideways: at {}",
            told::text3(pos)
        );
    }

    let player = &sim.state.seats[0];
    assert_eq!(
        player.body,
        PlayerBody::Grounded,
        "down on the deck under the roof"
    );
    sims::within(player.pos.y, 0.0, 0.0001, "on the deck");
}

#[test]
fn a_body_jumping_up_under_a_deck_comes_down_where_it_jumped() {
    // A roof a jump reaches: its head stops against it (Movement.Ceilings), its feet then the
    // nearest float32 to roof less its height — with its height back on, maybe a hair over.
    for roof in [2.0, 2.1, 2.2, 2.3, 2.4, 2.5] {
        let mut sim = sims::sim(1, None, Some(roofed(roof, Vec::new())));
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        let jump = sims::frame(0, Vec2::ZERO, InputFrame::JUMP, f64::NAN);
        sims::step_frame(&mut sim, jump, 1);
        for _ in 0..Ticks::from_seconds(1.5) {
            sims::step_frame(&mut sim, sims::frame(0, Vec2::ZERO, 0, f64::NAN), 1);
            let pos = sim.state.seats[0].pos;
            let off = Vec2::new(pos.x, pos.z);
            assert!(
                off.length() < 0.001,
                "under a roof at {}: thrown sideways to {}",
                told::text(roof),
                told::text3(pos)
            );
        }

        assert_eq!(
            sim.state.seats[0].body,
            PlayerBody::Grounded,
            "down again under a roof at {}",
            told::text(roof)
        );
    }
}

#[test]
fn a_chair_afloat_pressed_under_a_deck_stays_under_it() {
    // The water over the deck rises past the roof: a chair afloat under it is pressed under it
    // (Hazards.Float), its top at the roof's underside — to the nearest float32, a hair through.
    for roof in [1.2, 1.3, 1.4, 1.5, 1.6] {
        let props = vec![sims::chair(Vec3::new(0.0, 0.0, 0.5), 0.0)];
        let edge = deck::layout("flat_deck").freeboard;
        let sinking = sinking::scenario_of(
            &[[0.0, edge, 0.0, 0.0], [3.0, edge + roof - 0.1, 0.0, 0.0]],
            0.0,
        );
        let mut sim = sims::sim(1, Some(sinking), Some(roofed(roof, props)));
        sims::place(&mut sim, 0, Vec3::new(1.5, roof, 3.5), 0.0);
        for _ in 0..Ticks::from_seconds(5.0) {
            sims::step_ticks(&mut sim, 1);
            let pos = sim.state.props[0].pos;
            let off = Vec2::new(pos.x, pos.z - 0.5);
            assert!(
                off.length() < 0.01,
                "under a roof at {}: thrown sideways to {}",
                told::text(roof),
                told::text3(pos)
            );
        }

        let chair = &sim.state.props[0];
        assert_eq!(
            chair.body,
            PropBody::Floating,
            "afloat under a roof at {}",
            told::text(roof)
        );
        let height = PropKinds::new(&deck::root())
            .named("dining_chair")
            .expect("the chair's kind")
            .height;
        sims::within(chair.pos.y, roof - height, 0.0001, "pressed under it");
    }
}
