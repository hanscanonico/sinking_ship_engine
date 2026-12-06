//! WatertightDoorsTests, from the Godot tests/unit/core/test_watertight_doors.gd. The watertight
//! doors (§5b.2, SH26): the ship slides them shut at the hit over their shut time — physics
//! seconds, on her paced clock (Q20) — a jammed one stays open, and a shutting door is a sliding
//! blocker that pushes anyone in its gap to the side their centre is on — then holds them there,
//! as a wall does.

mod common;

use std::sync::Arc;

use common::{deck, sims, sinking};
use indexmap::IndexMap;
use sim::match_state::MatchPhase;
use sim::ship_pose::ShipPose;
use sim::{MatchSim, Ticks, Vec2, Vec3};

/// The doorway in the engine room's after bulkhead: x of its wall.
const WALL_X: f64 = -3.0;

/// A steamer match of so many seats struck by the fast hit, with doors jammed open.
fn sim_of(seats: i32, jammed: &[&str]) -> MatchSim {
    let mut scenario = sinking::scenario("steamer_open_sea");
    let mut hit = sinking::hit("fast");
    hit.jammed = jammed.iter().map(|door| door.to_string()).collect();
    scenario.explicit_hit = Some(Arc::new(hit));
    sims::sim(seats, Some(scenario), Some(deck::layout("steamer")))
}

fn shut(doors: &IndexMap<String, f64>, door: &str) -> f64 {
    doors.get(door).copied().unwrap_or(0.0)
}

fn honour(sim: &MatchSim, pose: &Arc<ShipPose>) {
    sim.surfaces.borrow_mut().honour(pose, None, None, false);
}

fn blocked(sim: &MatchSim, from: Vec3, to: Vec3) -> bool {
    let rules = deck::rules();
    sim.surfaces
        .borrow()
        .blocked(from, to, rules.body_height, rules.step_height)
}

fn seen(sim: &MatchSim, from: Vec3, to: Vec3, pose: &ShipPose) -> bool {
    sim.surfaces.borrow().line_of_sight(from, to, pose)
}

#[test]
fn doors_shut_over_their_shut_time_and_a_jammed_one_stays_open() {
    let sim = sim_of(1, &[]);
    let hit = sim.schedule.hit_tick();

    // A tick past her 20th physics second: its tick, rounded, may stand a hair before it.
    let shut_at = sim.schedule.physics_tick(20.0) + 1;
    assert!(
        sim.schedule.pose_at(hit - 1).doors_shut.is_empty(),
        "open until the hit"
    );
    let half = sim.schedule.pose_at(sim.schedule.physics_tick(10.0));
    assert!(
        (shut(&half.doors_shut, "wtd_engine") - 0.5).abs() <= 0.01,
        "half shut halfway"
    );
    assert_eq!(
        shut(&sim.schedule.pose_at(shut_at).doors_shut, "wtd_engine"),
        1.0
    );
    let jammed = sim_of(1, &["wtd_engine"]);
    let later = jammed
        .schedule
        .pose_at(jammed.schedule.physics_tick(20.0) + 1);
    assert!(
        !later.doors_shut.contains_key("wtd_engine"),
        "jammed, it never moves"
    );
    assert_eq!(shut(&later.doors_shut, "wtd_hold"), 1.0, "the other shuts");
}

#[test]
fn a_shutting_door_pushes_a_body_to_the_side_its_centre_is_on() {
    let rules = deck::rules();
    for side in [1.0, -1.0] {
        let mut sim = sim_of(2, &[]);
        let hit = sim.schedule.hit_tick();
        sim.state.tick = hit;
        sim.state.phase = MatchPhase::Live;

        // In the doorway, a hair to one side of the wall's line, in the leaf's path.
        let at = Vec3::new(WALL_X + (side * 0.05), -2.6, -0.3);
        sims::place(&mut sim, 0, at, 0.0);
        sims::place(&mut sim, 1, Vec3::new(-17.0, 1.2, 0.0), 0.0);
        let ticks = sim.schedule.physics_tick(20.0) - hit + 1;
        sims::step_ticks(&mut sim, ticks);

        // Pushed out of the leaf's path to its own side — and, the deck trimming as she floods
        // (SH27), free to slide on along it.
        assert!(
            (sim.state.seats[0].pos.x - WALL_X) * side >= rules.body_radius - 0.02,
            "side {side}: out of its way"
        );

        // Shut, it holds: walking at it, the body stays on its side.
        let through = sims::frame(0, Vec2::new(-side, 0.0), 0, f64::NAN);
        sims::step_frame(&mut sim, through, Ticks::RATE);
        assert!(
            (sim.state.seats[0].pos.x - WALL_X) * side >= rules.body_radius - 0.02,
            "side {side}: held"
        );
    }
}

#[test]
fn a_shut_door_hides_and_stops_a_shove() {
    let sim = sim_of(2, &[]);
    let before = Vec3::new(WALL_X - 0.6, -2.6, 0.0);
    let behind = Vec3::new(WALL_X + 0.6, -2.6, 0.0);
    honour(&sim, &sim.schedule.pose_at(0));
    assert!(!blocked(&sim, before, behind));
    let eyes = Vec3::UP * 1.6;
    assert!(seen(&sim, before + eyes, behind + eyes, &sim.pose()));
    let shut_pose = sim.schedule.pose_at(sim.schedule.physics_tick(30.0));
    honour(&sim, &shut_pose);
    assert!(blocked(&sim, before, behind));
    assert!(!seen(&sim, before + eyes, behind + eyes, &shut_pose));
}

#[test]
fn a_door_given_way_neither_holds_a_body_nor_hides_a_shove() {
    let sim = sim_of(2, &[]);
    let before = Vec3::new(WALL_X - 0.6, -2.6, 0.0);
    let behind = Vec3::new(WALL_X + 0.6, -2.6, 0.0);
    let eyes = Vec3::UP * 1.6;
    let later = sim.schedule.physics_tick(30.0);
    let shut_pose = sim.schedule.pose_at(later);
    assert_eq!(shut(&shut_pose.doors_shut, "wtd_engine"), 1.0, "shut");
    honour(&sim, &shut_pose);
    assert!(blocked(&sim, before, behind));
    assert!(!seen(&sim, before + eyes, behind + eyes, &shut_pose));
    let mut burst = (*shut_pose).clone();
    burst.opened.insert("wtd_engine".into(), 2);
    let burst = Arc::new(burst);
    honour(&sim, &burst);
    assert!(!blocked(&sim, before, behind));
    assert!(seen(&sim, before + eyes, behind + eyes, &burst));
    let mut weeping = (*shut_pose).clone();
    weeping.opened.insert("wtd_engine".into(), 1);
    honour(&sim, &Arc::new(weeping));
    assert!(blocked(&sim, before, behind), "a leaking door still holds");
}
