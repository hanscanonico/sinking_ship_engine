//! What must hold of a match tick after tick, for the soak and the replay checker (ADR 0140).

use crate::checks::{self, EyeCheck, EyeHit, OFF_FLOOR_TICKS};
use sim::match_config::MatchConfig;
use sim::match_sim::MatchSim;
use sim::match_state::MatchPhase;
use sim::player_state::{PlayerBody, PlayerState};
use sim::rect2::Rect2;
use sim::vec3::Vec3;
use std::collections::BTreeMap;

/// A hard finding fails the soak; a soft one is reported and counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Hard,
    Soft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    NonFinite,
    LeftWorld,
    OutsideHull,
    OffFloor,
    EyeInSolid,
    Knockouts,
    Epilogue,
}

impl Kind {
    /// As the soak's report and its JSON name it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::NonFinite => "non_finite",
            Kind::LeftWorld => "left_world",
            Kind::OutsideHull => "outside_hull",
            Kind::OffFloor => "off_floor",
            Kind::EyeInSolid => "eye_in_solid",
            Kind::Knockouts => "knockouts",
            Kind::Epilogue => "epilogue",
        }
    }

    pub fn severity(self) -> Severity {
        match self {
            Kind::EyeInSolid => Severity::Soft,
            _ => Severity::Hard,
        }
    }
}

#[derive(Clone, Debug)]
pub enum What {
    NonFinite {
        pos: Vec3,
        vel: Vec3,
        body: PlayerBody,
    },
    LeftWorld {
        body: PlayerBody,
        place: String,
    },
    /// Every tick it holds; `run` counts them, 1 the first.
    OutsideHull {
        metres: f64,
        run: i32,
        place: String,
    },
    /// Once a run, on its `OFF_FLOOR_TICKS`th tick; `why` its first tick's.
    OffFloor {
        why: String,
        place: String,
    },
    /// When its place is new to the match, or new to the seat since the tick before.
    EyeInSolid {
        hit: EyeHit,
        place: String,
        first_here: bool,
        entered: bool,
    },
    Knockouts(String),
    Epilogue(String),
}

/// `seat` -1 for the match as a whole.
#[derive(Clone, Debug)]
pub struct Finding {
    pub tick: i32,
    pub seat: i32,
    pub what: What,
}

impl Finding {
    pub fn kind(&self) -> Kind {
        match self.what {
            What::NonFinite { .. } => Kind::NonFinite,
            What::LeftWorld { .. } => Kind::LeftWorld,
            What::OutsideHull { .. } => Kind::OutsideHull,
            What::OffFloor { .. } => Kind::OffFloor,
            What::EyeInSolid { .. } => Kind::EyeInSolid,
            What::Knockouts(_) => Kind::Knockouts,
            What::Epilogue(_) => Kind::Epilogue,
        }
    }

    pub fn severity(&self) -> Severity {
        self.kind().severity()
    }

    /// In the soak report's words.
    pub fn detail(&self) -> String {
        match &self.what {
            What::NonFinite { pos, vel, body } => format!("pos={pos:?} vel={vel:?} body={body:?}"),
            What::LeftWorld { body, place } => format!("{body:?} {place}"),
            What::OutsideHull { metres, place, .. } => {
                format!("{metres:.2} m outside her hull, {place}")
            }
            What::OffFloor { why, place } => {
                format!("{why}, for {OFF_FLOOR_TICKS} ticks; {place}")
            }
            What::EyeInSolid { hit, place, .. } => eye_words(hit, place),
            What::Knockouts(words) | What::Epilogue(words) => words.clone(),
        }
    }
}

fn eye_words(hit: &EyeHit, place: &str) -> String {
    format!(
        "{}, {}; eye=({:.2},{:.2},{:.2}) {place}",
        hit.place,
        hit.depth(),
        hit.eye.x,
        hit.eye.y,
        hit.eye.z
    )
}

/// One `EyeHit::place` over a match; `deepest` through an underside, `detail` its first.
#[derive(Clone, Debug)]
pub struct EyePlace {
    pub ticks: u64,
    pub first_tick: i32,
    pub first_seat: i32,
    pub deepest: f64,
    pub detail: String,
}

#[derive(Clone, Default)]
struct SeatWatch {
    was_out: bool,
    out_tick: i32,
    outside: i32,
    off_floor: i32,
    off_why: String,
    eye_in: Option<String>,
}

impl SeatWatch {
    /// An out seat stays out, its tick and place as they were.
    fn knocked_out(&mut self, p: &PlayerState, tick: i32, seats: usize) -> Option<What> {
        let was_out = std::mem::replace(&mut self.was_out, p.is_out());
        if !p.is_out() {
            return was_out.then(|| What::Knockouts("came back from out".to_owned()));
        }
        let then = std::mem::replace(&mut self.out_tick, p.out_tick);
        let (now, place) = (p.out_tick, p.place);
        let sound = (0..=tick).contains(&now) && (1..=seats as i32).contains(&place);
        let words = if !was_out && !sound {
            format!("out with out_tick={now} place={place}")
        } else if was_out && now != then {
            format!("out_tick moved from {then} to {now}")
        } else {
            return None;
        };
        Some(What::Knockouts(words))
    }

    fn outside(&mut self, sim: &MatchSim, hull: Rect2, p: &PlayerState) -> Option<What> {
        let metres = checks::outside(hull, p.pos);
        if p.body != PlayerBody::Grounded || metres <= 1.0 {
            self.outside = 0;
            return None;
        }
        self.outside += 1;
        Some(What::OutsideHull {
            metres,
            run: self.outside,
            place: checks::place(&sim.config, p),
        })
    }

    fn off_floor(&mut self, sim: &MatchSim, p: &PlayerState) -> Option<What> {
        let stands = p.body == PlayerBody::Grounded && !p.is_climbing();
        let Some(why) = stands.then(|| checks::off_floor(sim, p)).flatten() else {
            self.off_floor = 0;
            return None;
        };
        if self.off_floor == 0 {
            self.off_why = why;
        }
        self.off_floor += 1;
        (self.off_floor == OFF_FLOOR_TICKS).then(|| What::OffFloor {
            why: std::mem::take(&mut self.off_why),
            place: checks::place(&sim.config, p),
        })
    }
}

/// Fed the match after each step, it keeps what runs across ticks and tells what went wrong.
pub struct Watcher {
    hull: Rect2,
    left: i32,
    /// Tick, winner and every seat's place as the win was told, held through the epilogue (0107).
    won: Option<(i32, i32, Vec<i32>)>,
    seats: Vec<SeatWatch>,
    eye: EyeCheck,
    eye_places: BTreeMap<String, EyePlace>,
}

impl Watcher {
    pub fn new(config: &MatchConfig) -> Self {
        Watcher {
            hull: checks::hull_of(&config.ship),
            left: config.seats,
            won: None,
            seats: vec![SeatWatch::default(); config.seats as usize],
            eye: EyeCheck::new(),
            eye_places: BTreeMap::new(),
        }
    }

    pub fn hull(&self) -> Rect2 {
        self.hull
    }

    /// Every place an eye was in her solids so far.
    pub fn eye_places(&self) -> &BTreeMap<String, EyePlace> {
        &self.eye_places
    }

    /// The seat's own checks ran this tick: in, finite, past the countdown, in the world.
    pub fn in_play(&self, sim: &MatchSim, p: &PlayerState) -> bool {
        !p.is_out()
            && finite(p)
            && sim.state.phase != MatchPhase::Countdown
            && !left_world(self.hull, p)
    }

    /// Ask it after every step, of the tick just stepped.
    pub fn watch(&mut self, sim: &MatchSim) -> Vec<Finding> {
        let state = &sim.state;
        let tick = state.tick - 1;
        let live = state.phase != MatchPhase::Countdown;
        let mut found = Vec::new();
        let mut add = |seat: i32, what: What| found.push(Finding { tick, seat, what });
        self.count(sim, &mut add);

        for (i, p) in state.seats.iter().enumerate() {
            let w = &mut self.seats[i];
            let mut add = |what: Option<What>| what.into_iter().for_each(|what| add(p.seat, what));
            let finite = finite(p);
            add((!finite).then_some(What::NonFinite {
                pos: p.pos,
                vel: p.vel,
                body: p.body,
            }));
            add(w.knocked_out(p, tick, state.seats.len()));
            if p.is_out() || !finite || !live {
                continue;
            }
            if left_world(self.hull, p) {
                add(Some(What::LeftWorld {
                    body: p.body,
                    place: checks::place(&sim.config, p),
                }));
                continue;
            }
            add(w.outside(sim, self.hull, p));
            add(w.off_floor(sim, p));
            add(self.eye_in_solid(sim, i, p));
        }
        found
    }

    /// Who is left, against the tick before and whether the match is won.
    fn count(&mut self, sim: &MatchSim, add: &mut impl FnMut(i32, What)) {
        let state = &sim.state;
        let live = state.phase != MatchPhase::Countdown;
        let left = state.remaining();
        if left > self.left {
            add(
                -1,
                What::Knockouts(format!("seats left went up, {} to {left}", self.left)),
            );
        }
        self.left = left;
        if live && !sim.is_over() {
            // A lone seat of two or more has won and plays on; nobody left ends it (ADR 0107).
            if left == 0 {
                add(
                    -1,
                    What::Knockouts(format!("match goes on with {left} seats left")),
                );
            }
            if left == 1 && state.seats.len() > 1 && state.winner() < 0 {
                add(
                    -1,
                    What::Knockouts("one seat left in and the match not won".to_owned()),
                );
            }
        }
        self.epilogue(sim, add);
        if sim.is_over() {
            let winner = state.winner();
            if winner >= 0 && state.seats[winner as usize].is_out() && left > 0 {
                add(
                    winner,
                    What::Knockouts("the winner is out while another is in".to_owned()),
                );
            }
            if left == 1 && (winner < 0 || state.seats[winner as usize].is_out()) {
                add(
                    winner,
                    What::Knockouts(format!("one seat left but the winner is {winner}")),
                );
            }
        }
    }

    fn eye_in_solid(&mut self, sim: &MatchSim, index: usize, p: &PlayerState) -> Option<What> {
        let w = &mut self.seats[index];
        let Some(hit) = self.eye.check(sim, p) else {
            w.eye_in = None;
            return None;
        };
        let entered = w.eye_in.as_ref() != Some(&hit.place);
        w.eye_in = Some(hit.place.clone());
        let place = checks::place(&sim.config, p);
        let deep = hit.clip.over_underside;
        let first_here = match self.eye_places.get_mut(&hit.place) {
            Some(e) => {
                e.ticks += 1;
                e.deepest = e.deepest.max(deep);
                false
            }
            None => {
                self.eye_places.insert(
                    hit.place.clone(),
                    EyePlace {
                        ticks: 1,
                        first_tick: sim.state.tick - 1,
                        first_seat: p.seat,
                        deepest: deep,
                        detail: eye_words(&hit, &place),
                    },
                );
                true
            }
        };
        (first_here || entered).then_some(What::EyeInSolid {
            hit,
            place,
            first_here,
            entered,
        })
    }

    /// Once won, the result stays as told while play goes on to the winner out or her end (0107).
    fn epilogue(&mut self, sim: &MatchSim, add: &mut impl FnMut(i32, What)) {
        let state = &sim.state;
        let tick = state.tick - 1;
        let places: Vec<i32> = state.seats.iter().map(|p| p.place).collect();
        let winner = state.winner();
        let Some((won_at, won_by, placed)) = &self.won else {
            if winner >= 0 {
                self.won = Some((tick, winner, places));
            }
            return;
        };
        if winner != *won_by
            || places.iter().zip(placed).any(|(now, then)| {
                // A seat out in the epilogue is placed only as the win placed it.
                now != then && *then != 0
            })
        {
            add(
                *won_by,
                What::Epilogue(format!(
                    "the result won at tick {won_at} changed: winner {winner}, places {places:?}"
                )),
            );
        }
        if sim.is_over() && !state.seats[*won_by as usize].is_out() {
            let end = sim.schedule.end_tick();
            if tick < end {
                add(
                    *won_by,
                    What::Epilogue(format!(
                        "over at tick {tick} with the winner in, before her end at {end}"
                    )),
                );
            }
        }
    }
}

fn finite(p: &PlayerState) -> bool {
    [p.pos.x, p.pos.y, p.pos.z, p.vel.x, p.vel.y, p.vel.z]
        .iter()
        .all(|v| v.is_finite())
}

fn left_world(hull: Rect2, p: &PlayerState) -> bool {
    checks::outside(hull, p.pos) > 1000.0 || p.pos.y.abs() > 500.0
}
