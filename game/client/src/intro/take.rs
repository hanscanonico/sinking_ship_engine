//! A shot's match: her sinking's clock put at its moment, its cast on their marks, no bot thinking.

use super::reel::{Act, Part, Shot};
use sim::input_frame::InputFrame;
use sim::input_source::{IdleSource, InputSource};
use sim::match_config::MatchConfig;
use sim::match_runner::MatchRunner;
use sim::match_setup::{MatchSetup, Warm};
use sim::match_sim::MatchSim;
use sim::match_state::{MatchPhase, MatchState};
use sim::player_state::{PlayerBody, PlayerState};
use sim::ship_pose::ShipPose;
use sim::sim_event::{EventKind, SimEvent};
use sim::snapshot_field::{field, Snapshot};
use sim::ticks::Ticks;
use sim::{Vec2, Vec3};
use std::sync::Arc;

/// Metres from where it is going at which a walker has come.
const THERE: f64 = 0.3;

/// Seconds a cast can neither freeze nor drown in.
const TIRELESS: f64 = 1e6;

/// What a shot's match is made of.
#[derive(Clone, Debug)]
pub struct Staged {
    pub opens: i32,
    pub settles: i32,
    pub cast: Vec<Part>,
}

impl Staged {
    pub fn of(shot: &Shot) -> Staged {
        Staged {
            opens: Ticks::from_seconds(shot.at.unwrap_or(0.0)),
            settles: Ticks::from_seconds(shot.settle),
            cast: shot.cast.clone(),
        }
    }

    /// Stepped through its settling: the next tick is the shot's first.
    pub fn runner(&self, config: &Arc<MatchConfig>) -> MatchRunner {
        let mut sim = MatchSim::create(config);
        let from = (self.opens - self.settles).max(0);
        sim.state.tick = from;
        go_on(&mut sim.state, config);
        let mut sources: Vec<Box<dyn InputSource>> = Vec::new();
        for (index, seat) in sim.state.seats.iter_mut().enumerate() {
            let part = self.cast.iter().find(|part| part.seat == index);
            sources.push(match part {
                Some(part) => {
                    stand(seat, part);
                    Box::new(Actor::new(part, self.opens))
                }
                None => {
                    seat.body = PlayerBody::Out;
                    seat.out_tick = from;
                    Box::new(IdleSource)
                }
            });
        }
        let setup = MatchSetup::given(sources).warm(Warm::Cold);
        let mut runner = setup.make_on(sim).runner;
        while runner.tick() < self.opens {
            step(&mut runner);
        }
        runner
    }
}

/// On its mark, let down onto the deck under it.
fn stand(seat: &mut PlayerState, part: &Part) {
    let [x, y, z] = part.at;
    seat.pos = Vec3::new(x, y, z);
    seat.vel = Vec3::ZERO;
    seat.body = PlayerBody::Airborne;
    seat.surface = -1;
    seat.fall_from = y;
    seat.last_look = InputFrame::quantize_yaw(part.faces.to_radians());
    seat.facing = InputFrame::yaw_angle(seat.last_look);
    (seat.cold, seat.breath) = (TIRELESS, TIRELESS);
}

/// One tick, and the match on whoever is left: a shot has no winner.
pub fn step(runner: &mut MatchRunner) -> Vec<SimEvent> {
    let mut events = runner.step();
    if runner.sim.state.decided() {
        let config = Arc::clone(&runner.sim.config);
        go_on(&mut runner.sim.state, &config);
        runner.snapshot = runner.sim.snapshot();
        events.retain(|event| event.kind != EventKind::MatchEnded);
    }
    events
}

fn go_on(state: &mut MatchState, config: &MatchConfig) {
    state.phase = if state.tick >= config.countdown_ticks {
        MatchPhase::Live
    } else {
        MatchPhase::Countdown
    };
    for seat in &mut state.seats {
        seat.place = 0;
    }
}

/// A seat doing what its part says, by where it has got to.
struct Actor {
    seat: i32,
    opens: i32,
    acts: Vec<Act>,
    at: Vec3,
    looks: f64,
}

impl Actor {
    fn new(part: &Part, opens: i32) -> Actor {
        let [x, y, z] = part.at;
        Actor {
            seat: i32::try_from(part.seat).unwrap_or(i32::MAX),
            opens,
            acts: part.acts.clone(),
            at: Vec3::new(x, y, z),
            looks: part.faces.to_radians(),
        }
    }
}

impl InputSource for Actor {
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        let seconds = Ticks::to_seconds(tick - self.opens);
        let act = self.acts.iter().rev().find(|act| seconds >= act.from);
        let mut stick = Vec2::new(0.0, 0.0);
        let mut buttons = 0;
        if let Some(act) = act {
            if let Some([x, z]) = act.to {
                let way = Vec2::new(x - self.at.x, z - self.at.z);
                if way.length() > THERE {
                    stick = way.normalized() * act.pace.clamp(0.0, 1.0);
                    self.looks = way.angle();
                }
            }
            if let Some(faces) = act.faces {
                self.looks = faces.to_radians();
            }
            if act.braced {
                buttons = InputFrame::BRACE;
            }
        }
        let yaw = InputFrame::quantize_yaw(self.looks);
        Some(InputFrame::new(
            self.seat,
            tick,
            InputFrame::quantize(stick),
            buttons,
            yaw,
        ))
    }

    fn observe(&mut self, snapshot: &Arc<Snapshot>, _pose: &Arc<ShipPose>) {
        let seats = field(snapshot, "seats").as_records();
        if let Some(entry) = MatchState::entry_of(seats, self.seat) {
            self.at = field(&entry, "pos").as_vec3();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::match_choices::MatchChoices;
    use sim::match_rules::MatchRules;

    fn tug() -> Arc<MatchConfig> {
        let rules = Arc::new(
            MatchRules::load(&bots::data_root(), MatchRules::DEFAULT_PATH).expect("the rules"),
        );
        let mut choices = MatchChoices::new().with_seed("1701");
        choices.ship = "tug".into();
        choices.watch = true;
        crate::flow::config_of(&rules, &choices).expect("the tug's match")
    }

    fn walker(config: &MatchConfig, to: [f64; 2]) -> Part {
        let spawn = config.ship.spawns[0];
        Part {
            seat: 0,
            at: [spawn.x, spawn.y, spawn.z],
            faces: 90.0,
            acts: vec![Act {
                from: 0.0,
                to: Some(to),
                pace: 0.5,
                faces: None,
                braced: false,
            }],
        }
    }

    #[test]
    fn a_shot_opens_at_its_moment_and_only_its_cast_is_aboard() {
        let config = tug();
        let spawn = config.ship.spawns[0];
        let staged = Staged {
            opens: 1200,
            settles: 30,
            cast: vec![walker(&config, [spawn.x + 1.0, spawn.z])],
        };
        let mut runner = staged.runner(&config);
        assert_eq!(
            runner.tick(),
            1200,
            "no tick stepped from the match's start"
        );
        let feet = |runner: &MatchRunner| runner.sim.state.seats[0].pos;
        assert!(feet(&runner).distance_to(spawn) < 0.5, "on its mark");
        assert!((runner.sim.state.seats[0].facing.to_degrees() - 90.0).abs() < 0.1);
        for seat in &runner.sim.state.seats[1..] {
            assert!(seat.is_out(), "seat {} is in no part", seat.seat);
        }
        for _ in 0..45 {
            step(&mut runner);
        }
        assert_eq!(runner.tick(), 1245, "one seat left ends no shot");
        assert!(
            feet(&runner).x > spawn.x + 0.5,
            "it walked: {:?}",
            feet(&runner)
        );
    }

    #[test]
    fn a_shot_goes_on_with_nobody_aboard_till_she_is_gone() {
        let config = tug();
        let schedule = config.schedule();
        let staged = Staged {
            opens: schedule.end_tick() - 30,
            settles: 0,
            cast: Vec::new(),
        };
        let mut runner = staged.runner(&config);
        for _ in 0..90 {
            step(&mut runner);
        }
        assert_eq!(runner.tick(), schedule.end_tick() + 60);
    }
}
