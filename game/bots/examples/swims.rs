//! Swimmers pressing one way all over her as she floods: `-- [ships] [seed] [tries]`.

use sim::body_hold::BodyHold;
use sim::currents::Currents;
use sim::falls::Falls;
use sim::input_frame::InputFrame;
use sim::match_sim::MatchSim;
use sim::player_state::PlayerBody;
use sim::shared::Shared;
use sim::sim_math::SimMath;
use sim::surfaces::Surfaces;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::BTreeMap;

const SEATS: usize = 8;
/// Metres between two tried at once.
const APART: f64 = 4.0;
const SETTLE: i32 = 15;
const PRESS: i32 = 60;
/// Ways it turns back in `PRESS` ticks, and metres back in all, that make a shake.
const TURNS: i32 = 6;
/// Metres: less than this back and forth is not seen.
const SEEN: f64 = 0.05;
const BACK: f64 = 0.12;

struct Rolls(u64);

impl Rolls {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

struct Tried {
    from: Vec3,
    way: Vec2,
    last: f64,
    went: f64,
    back: f64,
    turns: i32,
    sign: f64,
    current: Vec2,
    poured: bool,
    /// Ticks its current changed by 0.8 m/s at once, and it came under or out of a fall.
    flips: i32,
    pours: i32,
    clear: bool,
    far: f64,
}

impl Tried {
    fn cause(&self) -> &'static str {
        if self.pours >= TURNS / 2 {
            "a fall's edge"
        } else if self.flips >= TURNS / 2 {
            "a current's edge"
        } else {
            "no water"
        }
    }
}

/// A place in a cell with water to swim in, its feet where a swimmer floats or under its ceiling.
fn afloat(sim: &MatchSim, rolls: &mut Rolls) -> Option<Vec3> {
    let structure = sim.config.ship.structure.as_ref()?;
    let pose = sim.pose();
    let at = (rolls.next() * structure.cells.len() as f64) as usize;
    let cell = &structure.cells[at];
    let point = cell.low
        + Vec3::new(
            (cell.high.x - cell.low.x) * rolls.next(),
            0.1,
            (cell.high.z - cell.low.z) * rolls.next(),
        );
    if pose.cell_at(point) != at as i32 {
        return None;
    }
    let water = pose.water_height(point);
    let floats = water - sim.config.rules.swim_depth;
    let headroom = floats > cell.low.y + 0.1 && floats < cell.high.y - 2.0;
    headroom.then(|| point.with_y(floats))
}

fn main() {
    let mut args = std::env::args().skip(1);
    let ships = args.next().unwrap_or("steamer,ferry,titanic".to_string());
    let seed: u64 = args.next().map_or(1, |s| s.parse().expect("a seed"));
    let tries: usize = args.next().map_or(6000, |s| s.parse().expect("a count"));
    for ship in ships.split(',') {
        let config = bots::config(ship, seed, SEATS);
        let mut sim = MatchSim::create(&config);
        let start = sim.snapshot();
        let currents = Currents::of_piece(&config, &sim.schedule, 0).map(Shared::new);
        let falls = Falls::of_piece(&config, &sim.schedule, 0, currents.as_ref()).map(Shared::new);
        let mut causes: BTreeMap<&str, usize> = BTreeMap::new();
        let mut rolls = Rolls(0x9E37_79B9_7F4A_7C15 ^ seed);
        let mut found: BTreeMap<String, (usize, String)> = BTreeMap::new();
        let (mut done, mut shook, mut rounds) = (0, 0, 0);
        while done < tries && rounds < tries {
            rounds += 1;
            sim.restore(&start);
            let second = 100 + (rounds * 37 % 600) as i32;
            sim.state.tick = second * Ticks::RATE;
            let mut places: Vec<Vec3> = Vec::new();
            for _ in 0..4000 {
                if places.len() == SEATS {
                    break;
                }
                if let Some(at) = afloat(&sim, &mut rolls) {
                    if places.iter().all(|p| p.distance_to(at) > APART) {
                        places.push(at);
                    }
                }
            }
            let mut tried = Vec::new();
            for (seat, &at) in places.iter().enumerate() {
                let turn = rolls.next() * SimMath::TAU;
                let player = &mut sim.state.seats[seat];
                player.pos = at.held();
                player.vel = Vec3::ZERO;
                player.body = PlayerBody::Swimming;
                player.surface = Surfaces::NONE;
                // Put between two walls no body gets between, it is no swimmer of a match.
                let step = sim.swum_over(at);
                let clear = BodyHold::contacts(
                    &sim.surfaces.borrow(),
                    &sim.config.rules,
                    &sim.state.seats[seat],
                    at,
                    step,
                )
                .is_empty();
                tried.push(Tried {
                    from: at,
                    way: Vec2::new(turn.cos(), turn.sin()),
                    last: 0.0,
                    went: 0.0,
                    back: 0.0,
                    turns: 0,
                    sign: 1.0,
                    current: Vec2::ZERO,
                    poured: false,
                    flips: 0,
                    pours: 0,
                    clear,
                    far: 0.0,
                });
            }
            for tick in 0..SETTLE + PRESS {
                let frames: Vec<Option<InputFrame>> = (0..SEATS)
                    .map(|seat| {
                        let way = match tried.get(seat) {
                            Some(t) if tick >= SETTLE => t.way,
                            _ => Vec2::ZERO,
                        };
                        Some(InputFrame::new(
                            seat as i32,
                            sim.state.tick,
                            InputFrame::quantize(way),
                            0,
                            0,
                        ))
                    })
                    .collect();
                sim.step(&frames);
                for (seat, t) in tried.iter_mut().enumerate() {
                    let pos = sim.state.seats[seat].pos;
                    let along = Vec2::new(pos.x, pos.z).dot(t.way);
                    if tick == SETTLE - 1 {
                        t.far = along;
                        t.from = pos;
                    } else if tick >= SETTLE {
                        let step = along - t.last;
                        t.went += step;
                        t.back += SimMath::max(-step, 0.0);
                        t.far = if t.sign > 0.0 {
                            SimMath::max(t.far, along)
                        } else {
                            SimMath::min(t.far, along)
                        };
                        if (t.far - along).abs() > SEEN {
                            t.sign = -t.sign;
                            t.far = along;
                            t.turns += 1;
                        }
                    }
                    t.last = along;
                    let pose = sim.pose();
                    let current = currents
                        .as_ref()
                        .map_or(Vec2::ZERO, |c| c.borrow_mut().at(&pose, pos));
                    let poured = falls
                        .as_ref()
                        .is_some_and(|f| f.borrow_mut().pour_on(&pose, pos).is_some());
                    if tick >= SETTLE {
                        t.flips += i32::from((current - t.current).length() > 0.8);
                        t.pours += i32::from(poured != t.poured);
                    }
                    (t.current, t.poured) = (current, poured);
                }
            }
            for (seat, t) in tried.iter().enumerate() {
                let player = &sim.state.seats[seat];
                if player.body != PlayerBody::Swimming || !t.clear {
                    continue;
                }
                done += 1;
                if t.turns < TURNS || t.back < BACK {
                    continue;
                }
                shook += 1;
                let pose = sim.pose();
                let cell = pose.cell_at(player.pos + Vec3::UP * 0.05);
                let name = match (cell, sim.config.ship.structure.as_ref()) {
                    (0.., Some(s)) => s.cells[cell as usize].name.clone(),
                    _ => "the sea".to_string(),
                };
                let line = format!(
                    "at {second} s from ({:.2}, {:.2}, {:.2}) to ({:.2}, {:.2}, {:.2}) pressing ({:.2}, {:.2}): went {:.2}, back {:.2}, turned {}",
                    t.from.x, t.from.y, t.from.z, player.pos.x, player.pos.y, player.pos.z,
                    t.way.x, t.way.y, t.went, t.back, t.turns
                );
                let line = format!("{line}, current ({:.1}, {:.1})", t.current.x, t.current.y);
                let kept = found
                    .entry(format!("{} in {name}", t.cause()))
                    .or_insert((0, line));
                *causes.entry(t.cause()).or_insert(0) += 1;
                kept.0 += 1;
            }
        }
        println!("{ship} seed {seed}: {shook} of {done} swimmers shook: {causes:?}");
        let mut worst: Vec<_> = found.into_iter().collect();
        worst.sort_by_key(|(_, (count, _))| std::cmp::Reverse(*count));
        for (name, (count, line)) in worst.iter().take(12) {
            println!("  {count} in {name}: {line}");
        }
    }
}
