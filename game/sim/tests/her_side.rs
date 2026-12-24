//! Her side as drawn holds a swimmer beside her (HerSide, ADR 0461).

use crate::common;

use common::{deck, matches, sims};
use sim::player_state::PlayerBody;
use sim::ship_layout::ShipLayout;
use sim::sim_math::SimMath;
use sim::surfaces::Surfaces;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

const SHIPS: [&str; 6] = ["barque", "ferry", "freighter", "steamer", "trawler", "tug"];

/// The widest of her side by `x` over what a swimmer's body spans, its step to its head.
fn side_at(layout: &ShipLayout, x: f64, feet: f64, way: i32) -> f64 {
    let structure = layout.structure.as_ref().expect("a ship of ours");
    (0..=12)
        .map(|at| structure.half_breadth(x, feet + 0.4 + (0.1 * f64::from(at)), way))
        .fold(0.0, SimMath::max)
}

/// Places along her straight side, clear of her ends' curve.
fn places(layout: &ShipLayout) -> Vec<f64> {
    let structure = layout.structure.as_ref().expect("a ship of ours");
    let (first, last) = (&structure.sections[0], structure.sections.last().unwrap());
    (1..12)
        .map(|at| first.x + ((last.x - first.x) * f64::from(at) / 12.0))
        .collect()
}

#[test]
fn a_swimmer_pressing_at_any_ships_side_stays_out_of_it() {
    let rules = matches::rules();
    let stand_off = rules.body_radius - 0.05;
    for ship in SHIPS {
        let layout = deck::layout(ship);
        for x in places(&layout) {
            for way in [-1, 1] {
                let mut sim = sims::sim(1, Some(sims::calm()), Some(layout.clone()));
                let off = Vec3::new(x, 0.0, f64::from(way) * 14.0);
                sims::swim(&mut sim, 0, off, 0.0);
                sim.state.seats[0].cold = 100.0;
                let feet = sim.state.seats[0].pos.y;
                let side = side_at(&layout, x, feet, way);
                let from = f64::from(way) * (side + 1.0);
                sim.state.seats[0].pos.z = from;
                let press = Vec2::new(0.0, -f64::from(way));
                for tick in 0..2 * Ticks::RATE {
                    sims::step_frame(&mut sim, sims::frame(0, press, 0, f64::NAN), 1);
                    let seat = &sim.state.seats[0];
                    if seat.body != PlayerBody::Swimming || seat.is_climbing() {
                        break;
                    }
                    let past = side_at(&layout, seat.pos.x, seat.pos.y, way) - seat.pos.z.abs();
                    assert!(
                        past <= -stand_off + 0.05,
                        "{ship} at {x:.1}, side {way}, tick {tick}: {past:.2} m in her side"
                    );
                }
            }
        }
    }
}

/// A sea half a metre under each open deck's edge in turn, a swimmer as her side holds it there.
#[test]
fn who_her_side_holds_off_climbs_where_one_at_her_decks_edge_does() {
    let rules = matches::rules();
    let (mut could, mut lost) = (0, Vec::new());
    for ship in SHIPS {
        let layout = deck::layout(ship);
        for sink in [0.0, 0.3, 0.6, 0.9, 1.2, 1.8, 2.4, 3.0] {
            let sinking = sims::scenario_of(&[[0.0, sink, 0.0, 0.0], [60.0, sink, 0.0, 0.0]], 0.0);
            let sim = sims::sim(1, Some(sinking), Some(layout.clone()));
            let (pose, surfaces) = (sim.pose(), sim.surfaces.borrow());
            for x in places(&layout) {
                for way in [-1.0, 1.0] {
                    let sea = pose.water_height(Vec3::new(x, 0.0, way * 14.0));
                    let feet = sea - rules.swim_depth;
                    let inboard = Vec2::new(0.0, -way);
                    let climbs = |z: f64| {
                        let at = Vec3::new(x, feet, z * way);
                        let reach = rules.climb_reach;
                        surfaces
                            .climb_out(at, inboard, &pose, &rules, reach)
                            .is_some()
                    };
                    // As the water bears it over what lies this deep (Movement::swum_over).
                    let step = rules.swim_depth - rules.stand_depth;
                    let held = |z: f64| {
                        let at = Vec3::new(x, feet, z * way);
                        let (radius, height) = (rules.body_radius, rules.body_height);
                        surfaces.her_side(at, radius, step, height).is_some()
                    };
                    let edge = (0..140)
                        .map(|at| 14.0 - (0.1 * f64::from(at)))
                        .find(|&z| climbs(z));
                    let Some(edge) = edge else { continue };
                    let stopped = (0..1400)
                        .map(|at| 14.0 - (0.01 * f64::from(at)))
                        .find(|&z| held(z))
                        .map_or(edge, |z| z + 0.01);
                    // Farther in lie her stairs, reached from within her only.
                    if stopped - edge > 1.5 {
                        continue;
                    }
                    could += 1;
                    let wet = Vec3::new(x, sea, stopped * way);
                    let open = surfaces.landing(wet, Surfaces::NONE) == Surfaces::NONE;
                    if open && stopped > edge && !climbs(stopped) {
                        lost.push(format!(
                            "{ship} sunk {sink} at {x:.1} side {way}: held at {stopped:.2}, climbs from {edge:.2}"
                        ));
                    }
                }
            }
        }
    }
    assert!(could > 40, "{could} places to climb at");
    // The tug's forecastle, either side, just past where its floor steps 1.6 m in from her side.
    assert!(lost.len() <= 2, "{} of {could}: {lost:#?}", lost.len());
}
