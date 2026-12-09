//! TitanicFlightsTests (from the Godot tests/unit/core/test_titanic_flights.gd): her flights
//! narrower than a body (#566). A body pressing along every one, down or up, from off its end,
//! square or to one side, comes off the far end; by ramp 52's seam it goes on down.

use sim::surfaces::ObstacleBody;
use std::sync::OnceLock;

use crate::common::{sims, sinking};
use crate::text;
use sim::ship_ramp::RampAxis;
use sim::sim_math::SimMath;
use sim::{MatchSim, ShipLayout, Surfaces, Ticks, Vec2, Vec3};

/// How far off a flight's end a body sets out, how far to one side of its middle line, and how
/// far across its stick presses for each metre along.
const SET_OUT: f64 = 0.6;
const ASIDE: [f64; 3] = [-0.2, 0.0, 0.2];
const PRESSED_ACROSS: [f64; 3] = [-0.05, 0.0, 0.05];

/// Off the far end: its middle this far past the end, its feet at that end's height, within
/// this many seconds of setting out.
const PAST: f64 = 0.45;
const SECONDS: f64 = 3.0;

/// Ramp 52's side where the bot stood (#566): pressed south of its middle by the squeeze, just
/// down from the seam, pressing down the flight.
fn by_the_seam() -> Vec2 {
    Vec2::new(-46.87, -10.01).held()
}

fn down_ramp_52() -> Vec2 {
    Vec2::new(0.99, 0.01).held()
}

fn seam_probe() -> Vec3 {
    Vec3::new(-46.9, -6.45, -9.95).held()
}

fn layout() -> &'static ShipLayout {
    static LAYOUT: OnceLock<ShipLayout> = OnceLock::new();
    LAYOUT.get_or_init(|| crate::common::deck::layout("titanic"))
}

/// A match of one on her as she floats before any hit, with no countdown (C#'s OneTimeSetUp
/// makes one for the class; each test makes its own here).
fn sim() -> MatchSim {
    let mut sinking = sinking::scenario("titanic_open_sea");
    sinking.hit = None;
    sinking.explicit_hit = None;
    // Unstruck she has no keyframes and a lone seat outlasts her at tick 1 (ADR 0056), where
    // C#'s battle royale played on: held level, as the calm fixture is.
    sinking.keyframes = sims::calm().keyframes;
    let mut config = sims::config(1, Some(sinking), 1, Some(layout().clone()));
    config.countdown_ticks = 0;
    MatchSim::create(&std::sync::Arc::new(config))
}

/// Seconds a body set at a point, pressing a stick, takes to stand PAST beyond finish along a
/// way, its feet at that end's height; infinity if not within SECONDS.
fn through(sim: &mut MatchSim, at: Vec3, stick: Vec2, finish: Vec3, along: Vec2) -> f64 {
    sims::place(sim, 0, at, 0.0);
    let frame = sims::frame(0, stick, 0, SimMath::rad_to_deg(stick.angle()));
    let ticks = Ticks::from_seconds(SECONDS);
    for tick in 0..ticks {
        sims::step_frame(sim, frame, 1);
        let body = &sim.state.seats[0];
        let beyond = (Vec2::new(body.pos.x, body.pos.z).held()
            - Vec2::new(finish.x, finish.z).held())
        .held()
        .dot(along);
        if beyond > PAST && SimMath::abs(body.pos.y - finish.y) < 0.05 {
            return (tick + 1) as f64 * Ticks::SECONDS_PER_TICK;
        }
    }

    f64::INFINITY
}

#[test]
fn a_body_presses_along_every_flight_narrower_than_itself_both_ways() {
    let rules = sinking::rules();
    let mut sim = sim();
    let mut narrow = 0;
    let mut stuck = Vec::new();
    for (index, ramp) in layout().ramps.iter().enumerate() {
        let x_axis = ramp.axis == RampAxis::X;
        let width = if x_axis {
            ramp.area.size.y
        } else {
            ramp.area.size.x
        };
        if width >= rules.body_radius * 2.0 {
            continue;
        }

        narrow += 1;
        let across = if x_axis { Vec2::DOWN } else { Vec2::RIGHT };
        let high = if ramp.start_height > ramp.end_height {
            0
        } else {
            1
        };
        for from in [high, 1 - high] {
            let start = ramp.end_point(from);
            let finish = ramp.end_point(1 - from);
            let along = Vec2::new(finish.x - start.x, finish.z - start.z)
                .held()
                .normalized()
                .held();
            for aside in ASIDE {
                for pressed in PRESSED_ACROSS {
                    let off = ((Vec2::new(start.x, start.z).held() - (along * SET_OUT).held())
                        .held()
                        + (across * aside).held())
                    .held();
                    let stick = (along + (across * pressed).held())
                        .held()
                        .normalized()
                        .held();
                    let took = through(
                        &mut sim,
                        Vec3::new(off.x, start.y, off.y).held(),
                        stick,
                        finish,
                        along,
                    );
                    if took == f64::INFINITY {
                        stuck.push(format!(
                            "ramp {index} {} from {}, pressing {}: held at {}",
                            if from == high { "down" } else { "up" },
                            text::vec2(off),
                            text::vec2(stick),
                            text::vec3(sim.state.seats[0].pos)
                        ));
                    }
                }
            }
        }
    }

    assert_eq!(narrow, 4, "her flights narrower than a body");
    assert!(stuck.is_empty(), "every one passed both ways: {stuck:#?}");
}

#[test]
fn a_body_pressed_against_ramp_52_s_side_by_its_seam_goes_on_down() {
    // (Ramp 52 on #566's layout: found where it stands, as her flights' indices move.)
    let ramp = layout()
        .ramps
        .iter()
        .find(|each| each.area.has_point(by_the_seam()));
    assert!(ramp.is_some(), "the engineers' ladder stands by the seam");
    let ramp = ramp.unwrap();
    let seam = by_the_seam();
    let at = Vec3::new(seam.x, ramp.height_at(seam.x, seam.y), seam.y).held();
    let finish = ramp.end_point(1);
    let mut sim = sim();
    let took = through(
        &mut sim,
        at,
        down_ramp_52().normalized().held(),
        finish,
        Vec2::RIGHT,
    );
    assert!(took < 1.5, "down onto F deck: {took} s");

    // E deck's two pieces beside the flight hold it square off their one edge.
    let rules = sinking::rules();
    let held = sim.surfaces.borrow().obstacle_contacts(
        &ObstacleBody {
            ship_point: seam_probe(),
            radius: rules.body_radius,
            body_height: rules.body_height,
            step: rules.step_height,
            except_prop: Surfaces::NONE,
            crawl_height: f64::INFINITY,
            crawl_reach: -1.0,
            there: false,
        },
        None,
    );
    assert_eq!(held.len(), 1, "held once");
    assert!(
        held[0].normal.is_equal_approx(Vec2::new(0.0, 1.0)),
        "square off the side"
    );
}
