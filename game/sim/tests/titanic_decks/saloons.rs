//! TitanicSaloonsTests, from the Godot tests/unit/core/test_titanic_saloons.gd.

use sim::surfaces::ObstacleBody;
use sim::surfaces::RailBody;
use std::sync::{Arc, OnceLock};

use indexmap::IndexSet;

use crate::common::deck;
use crate::titanic_decks::text;
use sim::sim_math::SimMath;
use sim::transform3d::Transform3D;
use sim::{PropKinds, PropState, ShipLayout, ShipPose, Surfaces, Vec2};

fn layout() -> &'static Arc<ShipLayout> {
    static LAYOUT: OnceLock<Arc<ShipLayout>> = OnceLock::new();
    LAYOUT.get_or_init(|| Arc::new(deck::layout("titanic")))
}

fn of(kind: &str) -> Vec<usize> {
    (0..layout().props.len())
        .filter(|&index| layout().props[index].kind == kind)
        .collect()
}

#[test]
fn every_laid_table_has_a_chair_at_each_quarter_or_two_across_it() {
    let tables = of("dining_table");
    let chairs = of("dining_chair");
    assert!(
        tables.len() > 90,
        "her dining saloons and restaurant are laid"
    );
    let kinds = PropKinds::new(&deck::root());
    let reach =
        kinds.named("dining_table").unwrap().radius + kinds.named("dining_chair").unwrap().radius;
    let mut seated = IndexSet::new();
    let mut for_two = 0;
    for &table in &tables {
        let at = layout().props[table].pos;
        let mut around = Vec::new();
        for &chair in &chairs {
            let pos = layout().props[chair].pos;
            let off = Vec2::new(at.x - pos.x, at.z - pos.z).held();
            if SimMath::abs(pos.y - at.y) > 0.001
                || SimMath::round_to_single(off.length()) > reach + 0.1
            {
                continue;
            }

            around.push(off);
            seated.insert(chair);
            let facing = SimMath::deg_to_rad(layout().props[chair].facing_deg);
            assert!(
                Vec2::from_angle(facing).held().dot(off.normalized().held()) > 0.999,
                "it faces its table"
            );
        }

        if let [one, other] = around[..] {
            assert!((one + other).length() < 0.01, "table {table}: face to face");
            for_two += 1;
        } else {
            assert_eq!(around.len(), 4, "four chairs at table {table}");
        }
    }

    assert_eq!(for_two, 4, "her restaurant's by its walls");
    assert_eq!(seated.len(), chairs.len(), "every chair is at a table");
}

#[test]
fn no_piece_of_furniture_stands_in_anything_or_on_a_start() {
    let rules = deck::rules();
    let layout = layout();
    let mut surfaces = deck::surfaces(layout);
    let calm = Arc::new(ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY));
    surfaces.honour(
        &calm,
        Some(&[]),
        Some(&PropState::from_layout(layout)),
        false,
    );
    for (index, prop) in layout.props.iter().enumerate() {
        if prop.railing != -1 {
            continue;
        }

        let index = index as i32;
        let floor = surfaces.under(prop.pos, rules.step_height, index);
        assert_ne!(floor, Surfaces::NONE, "prop {index} stands on her deck");
        let held = surfaces.obstacle_contacts(
            &ObstacleBody {
                ship_point: prop.pos,
                radius: prop.radius,
                body_height: prop.height,
                step: rules.step_height,
                except_prop: index,
                crawl_height: f64::INFINITY,
                crawl_reach: -1.0,
                there: false,
            },
            None,
        );
        assert_eq!(
            held.len(),
            0,
            "prop {index} at {} stands in nothing",
            text::vec3(prop.pos)
        );
        assert_eq!(
            surfaces
                .rail_contacts(
                    &RailBody {
                        ship_point: prop.pos,
                        radius: prop.radius,
                        surface: floor,
                        step: rules.step_height,
                        railing_height: rules.railing_height,
                        near: false,
                        bevel: 0.0,
                    },
                    None,
                    None
                )
                .len(),
            0
        );
        for spawn in &layout.spawns {
            let apart = SimMath::round_to_single(
                Vec2::new(spawn.x - prop.pos.x, spawn.z - prop.pos.z)
                    .held()
                    .length(),
            );
            if SimMath::abs(spawn.y - prop.pos.y) < rules.step_height {
                assert!(
                    apart > prop.radius + rules.body_radius,
                    "prop {index} clear of a start"
                );
            }
        }
    }
}
