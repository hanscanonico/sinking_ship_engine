//! What the bots of each temper do in a match, and how close together all of them stand.
//! ```text
//! --tier TIER[@DATA]  normal, of this checkout's data
//! --plain 1           every temper left out (temper_spread 0)
//! --set FIELD=VALUE   one knob of the tier's changed, again for more
//! --ships a,b --seeds 1..12 --seats 8 --threads N
//! ```

use shoal_jobs::JobPool;
use sim::ai::bot_brain::Intent;
use sim::ai::bot_input_source::BotInputSource;
use sim::ai::bot_profile::BotProfile;
use sim::ai::BotTemper;
use sim::input_frame::InputFrame;
use sim::input_source::InputSource;
use sim::match_setup::{MatchSetup, Warm};
use sim::match_state::MatchPhase;
use sim::match_stats::MatchStats;
use sim::player_state::{Cause, PlayerAction, PlayerBody, PlayerState};
use sim::ship_pose::ShipPose;
use sim::sim_event::EventKind;
use sim::sinking::CellMap;
use sim::snapshot_field::Snapshot;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use sim::BodyWater;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Arc;

const LONGEST: i32 = 3600 * Ticks::RATE;

/// Metres between two seats in one place, and past which a seat is alone.
const BY_M: f64 = 4.0;
const ALONE_M: f64 = 8.0;

/// Seconds on the match's clock the crowding is told apart by.
const SPANS: [(i32, &str); 4] = [
    (60, "first minute"),
    (180, "to 3 min"),
    (300, "to 5 min"),
    (i32::MAX, "after"),
];

const INTENTS: usize = Intent::COUNT as usize;

struct Told {
    bot: BotInputSource,
    does: Arc<AtomicI32>,
}

impl InputSource for Told {
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        let frame = self.bot.next_frame(tick);
        self.does
            .store(self.bot.brain.does as i32, Ordering::Relaxed);
        frame
    }

    fn observe(&mut self, snapshot: &Arc<Snapshot>, pose: &Arc<ShipPose>) {
        self.bot.observe(snapshot, pose);
    }

    fn weight(&self) -> u32 {
        self.bot.brain.weight()
    }
}

/// Sums over the seats of one temper.
#[derive(Clone, Copy, Default)]
struct Deeds {
    seats: f64,
    wins: f64,
    places: f64,
    dry_s: f64,
    knockouts: f64,
    thrown: f64,
    charged: f64,
    landed: f64,
    braced_s: f64,
    sent_others: f64,
    was_sent: f64,
    fell_in: f64,
    bonuses: f64,
    knocked_loose: f64,
    held: f64,
    walked_m: f64,
    places_seen: f64,
    samples: f64,
    beside: f64,
    alone: f64,
    does: [f64; INTENTS],
}

impl Deeds {
    fn add(&mut self, other: &Deeds) {
        self.seats += other.seats;
        self.wins += other.wins;
        self.places += other.places;
        self.dry_s += other.dry_s;
        self.knockouts += other.knockouts;
        self.thrown += other.thrown;
        self.charged += other.charged;
        self.landed += other.landed;
        self.braced_s += other.braced_s;
        self.sent_others += other.sent_others;
        self.was_sent += other.was_sent;
        self.fell_in += other.fell_in;
        self.bonuses += other.bonuses;
        self.knocked_loose += other.knocked_loose;
        self.held += other.held;
        self.walked_m += other.walked_m;
        self.places_seen += other.places_seen;
        self.samples += other.samples;
        self.beside += other.beside;
        self.alone += other.alone;
        for (mine, theirs) in self.does.iter_mut().zip(&other.does) {
            *mine += theirs;
        }
    }

    fn print(&self, name: &str) {
        let of = |sum: f64| sum / self.seats.max(1.0);
        let minute = |sum: f64| 60.0 * sum / self.dry_s.max(1.0);
        let sampled = |sum: f64| sum / self.samples.max(1.0);
        println!(
            "{name:<11}{:>5.1}% {:>5.2} {:>5.0} {:>5.2} | {:>6.1} {:>5.1} {:>5.1} {:>5.1} {:>5.2} {:>5.2} {:>5.2} | {:>5.2} {:>5.2} {:>5.2} | {:>5.0} {:>5.1} {:>6.2} {:>5.0}%",
            100.0 * of(self.wins),
            of(self.places),
            of(self.dry_s),
            of(self.knockouts),
            minute(self.thrown),
            minute(self.landed),
            minute(self.charged),
            minute(self.braced_s),
            of(self.sent_others),
            of(self.was_sent),
            of(self.fell_in),
            of(self.bonuses),
            of(self.knocked_loose),
            sampled(self.held),
            minute(self.walked_m),
            of(self.places_seen),
            sampled(self.beside),
            100.0 * sampled(self.alone),
        );
    }

    fn print_does(&self, name: &str) {
        print!("{name:<11}");
        for sum in self.does {
            print!(" {:>8.1}%", 100.0 * sum / self.samples.max(1.0));
        }
        println!();
    }
}

/// How close together all her dry seats stand, summed over the seconds of one span.
#[derive(Clone, Copy, Default)]
struct Closeness {
    samples: f64,
    /// The share of the seats in the fullest place, and how many places there are to a seat.
    fullest: f64,
    apart: f64,
}

struct Played {
    deeds: [Deeds; BotTemper::ALL.len()],
    close: [Closeness; SPANS.len()],
    /// Ticks to the win.
    lasted: f64,
    falls: Vec<Fall>,
    outs: Vec<Out>,
    hits: Vec<Hit>,
    swims: Vec<Swim>,
}

/// A seat into the sea with nobody's shove behind it.
#[derive(Clone, Copy)]
struct Fall {
    seat: usize,
    tick: i32,
    does: i32,
    at: Vec3,
}

/// A shove that landed on a seat, and whether it sent it into the water.
#[derive(Clone, Copy)]
struct Hit {
    seat: usize,
    does: i32,
    from_behind: bool,
    braced: bool,
    sent_in: bool,
}

/// By what the one hit was doing: how often it is hit then, how often sent in, and from behind.
fn print_hits(played: &[Played], all: &Deeds) {
    let hits: Vec<&Hit> = played.iter().flat_map(|one| &one.hits).collect();
    let share = |some: usize, of: usize| 100.0 * some as f64 / of.max(1) as f64;
    println!("\nhit while      time  hits/min  sent in  behind  braced  of all sent in");
    let sent = hits.iter().filter(|hit| hit.sent_in).count();
    for intent in 0..Intent::COUNT {
        let such: Vec<&&Hit> = hits.iter().filter(|hit| hit.does == intent).collect();
        let into: Vec<&&&Hit> = such.iter().filter(|hit| hit.sent_in).collect();
        let time = all.does[intent as usize];
        println!(
            "{:<11} {:>6.1}% {:>8.1} {:>7.1}% {:>6.0}% {:>6.0}% {:>9.1}%",
            format!("{:?}", Intent::from_i32(intent).expect("an intent")),
            100.0 * time / all.samples.max(1.0),
            60.0 * such.len() as f64 / time.max(1.0),
            share(into.len(), such.len()),
            share(
                into.iter().filter(|hit| hit.from_behind).count(),
                into.len()
            ),
            share(into.iter().filter(|hit| hit.braced).count(), into.len()),
            share(into.len(), sent),
        );
    }
}

/// How a seat went out: by what, and how it had last got into that water.
#[derive(Clone, Copy)]
struct Out {
    cause: Cause,
    by_a_shove: bool,
    in_the_sea: bool,
    wet_s: f64,
    at_s: f64,
}

fn print_outs(played: &[Played]) {
    let outs: Vec<&Out> = played.iter().flat_map(|one| &one.outs).collect();
    println!("\nout by      into it by      where     share  s wet  s in");
    for cause in [Cause::Cold, Cause::Drowned, Cause::WithHer] {
        for (by_a_shove, by) in [(true, "a shove"), (false, "itself")] {
            for (in_the_sea, place) in [(true, "the sea"), (false, "her rooms")] {
                let such: Vec<&&Out> = outs
                    .iter()
                    .filter(|out| {
                        out.cause == cause
                            && out.by_a_shove == by_a_shove
                            && out.in_the_sea == in_the_sea
                    })
                    .collect();
                let mean = |of: fn(&Out) -> f64| {
                    such.iter().map(|out| of(out)).sum::<f64>() / such.len().max(1) as f64
                };
                println!(
                    "{:<11} {by:<15} {place:<9} {:>4.1}% {:>6.0} {:>5.0}",
                    format!("{cause:?}"),
                    100.0 * such.len() as f64 / outs.len().max(1) as f64,
                    mean(|out| out.wet_s),
                    mean(|out| out.at_s)
                );
            }
        }
    }
}

/// A swim in the sea: straight metres to the nearest way out as it began, and how it ended.
#[derive(Clone, Copy)]
struct Swim {
    seat: usize,
    by_a_shove: bool,
    way_out_m: Option<f64>,
    went_out: bool,
}

/// How far off a way out lay as each swim began, and how many of them it took: near ones are waste.
fn print_swims(played: &[Played]) {
    let swims: Vec<&Swim> = played.iter().flat_map(|one| &one.swims).collect();
    let bands = [0.0, 2.0, 4.0, 7.0, 11.0, 18.0, f64::INFINITY];
    println!("\nway out as a swim began   swims  went out  by a shove");
    for band in bands.windows(2).chain([[f64::INFINITY; 2].as_slice()]) {
        let none = band[0] == f64::INFINITY;
        let such: Vec<&&Swim> = swims
            .iter()
            .filter(|swim| match swim.way_out_m {
                Some(far) => !none && far >= band[0] && far < band[1],
                None => none,
            })
            .collect();
        let count = such.len().max(1) as f64;
        let went = such.iter().filter(|swim| swim.went_out).count() as f64;
        let shoved = such.iter().filter(|swim| swim.by_a_shove).count() as f64;
        let told = if none {
            "none in reach".to_string()
        } else {
            format!("{:>4} to {:>4} m", band[0], band[1])
        };
        println!(
            "{told:<24} {:>5.1}% {:>8.1}% {:>10.1}%",
            100.0 * such.len() as f64 / swims.len().max(1) as f64,
            100.0 * went / count,
            100.0 * shoved / count,
        );
    }
}

/// What the seats that fell were doing, and the seats that fell most, to trace with the soak.
fn print_falls(games: &[(String, u64)], played: &[Played]) {
    let mut by_intent = [0; INTENTS];
    let mut worst: Vec<(usize, String)> = Vec::new();
    for ((ship, seed), one) in games.iter().zip(played) {
        let mut hers: BTreeMap<usize, Vec<Fall>> = BTreeMap::new();
        for fall in &one.falls {
            by_intent[fall.does as usize] += 1;
            hers.entry(fall.seat).or_default().push(*fall);
        }
        for (seat, falls) in hers {
            let last = falls.last().expect("one at least");
            let temper = BotTemper::of(*seed as i64, seat as i32);
            let told = format!(
                "{} times: {ship} seed {seed} seat {seat} ({temper:?}), last at tick {} doing {:?} at {:.1?}",
                falls.len(),
                last.tick,
                Intent::from_i32(last.does).expect("an intent"),
                last.at
            );
            worst.push((falls.len(), told));
        }
    }
    let told: Vec<String> = (0..Intent::COUNT)
        .filter(|&intent| by_intent[intent as usize] > 0)
        .map(|intent| {
            let named = Intent::from_i32(intent).expect("an intent");
            format!("{named:?} {}", by_intent[intent as usize])
        })
        .collect();
    println!("\nfell in while: {}", told.join(", "));
    worst.sort_by_key(|(count, _)| std::cmp::Reverse(*count));
    for (_, told) in worst.iter().take(5) {
        println!("  {told}");
    }
}

fn main() {
    shoal_jobs::give_way();
    let mut ships = "barque,ferry,steamer,trawler".to_string();
    let (mut from, mut to) = (1u64, 12u64);
    let mut seats = 8usize;
    let mut threads = std::thread::available_parallelism().map_or(4, |count| count.get() - 2);
    let mut tier = "normal".to_string();
    let mut changes: Vec<String> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let value = args.next().expect("a value");
        match arg.as_str() {
            "--ships" => ships = value,
            "--seeds" => {
                let (a, b) = value.split_once("..").expect("FROM..TO");
                from = a.parse().expect("a seed");
                to = b.parse().expect("a seed");
            }
            "--seats" => seats = value.parse().expect("a count"),
            "--threads" => threads = value.parse().expect("a count"),
            "--tier" => tier = value,
            "--plain" if value == "1" => changes.push("temper_spread=0".to_string()),
            "--set" => changes.push(value),
            _ => panic!("unknown switch {arg}"),
        }
    }

    let own = bots::data_root();
    let (name, root) = tier.split_once('@').unwrap_or((&tier, &own));
    let mut profile = BotProfile::for_tier(root, name)
        .unwrap_or_else(|why| panic!("{tier}: {why:?}"))
        .unwrap_or_else(|| panic!("no tier {tier}"));
    for change in &changes {
        let (field, to) = change.split_once('=').expect("FIELD=VALUE");
        profile.set(field, to.parse().expect("a number"));
    }
    assert_eq!(profile.problems(), Vec::<String>::new());
    let profile = Arc::new(profile);

    let games: Vec<(String, u64)> = ships
        .split(',')
        .flat_map(|ship| (from..=to).map(move |seed| (ship.to_string(), seed)))
        .collect();
    let pool = JobPool::new(threads);
    let played = pool.par_map(&games, 1, |(ship, seed)| play(ship, *seed, seats, &profile));

    let mut deeds = [Deeds::default(); BotTemper::ALL.len()];
    let mut all = Deeds::default();
    let mut close = [Closeness::default(); SPANS.len()];
    let mut lasted = 0.0;
    for one in &played {
        lasted += one.lasted;
        for (sum, made) in deeds.iter_mut().zip(&one.deeds) {
            sum.add(made);
            all.add(made);
        }
        for (sum, made) in close.iter_mut().zip(&one.close) {
            sum.samples += made.samples;
            sum.fullest += made.fullest;
            sum.apart += made.apart;
        }
    }

    println!(
        "{} matches of {name}, {:.0} s to the win",
        games.len(),
        lasted / games.len() as f64 * Ticks::SECONDS_PER_TICK
    );
    println!(
        "           wins  place   dry s  kos | throw/m  land charge brace  sent  was   fell | bonus knock  held |  m/min cells beside alone"
    );
    for (temper, sum) in BotTemper::ALL.iter().zip(&deeds) {
        sum.print(&format!("{temper:?}"));
    }
    all.print("all");
    print!("\n{:<11}", "does");
    for intent in 0..Intent::COUNT {
        let named = format!("{:?}", Intent::from_i32(intent).expect("an intent"));
        print!(" {named:>9}");
    }
    println!();
    for (temper, sum) in BotTemper::ALL.iter().zip(&deeds) {
        sum.print_does(&format!("{temper:?}"));
    }
    println!();
    for ((_, span), sum) in SPANS.iter().zip(&close) {
        println!(
            "{span:<13} fullest place {:>4.1}% of the seats, {:.2} places to a seat",
            100.0 * sum.fullest / sum.samples.max(1.0),
            sum.apart / sum.samples.max(1.0)
        );
    }
    print_hits(&played, &all);
    print_swims(&played);
    print_outs(&played);
    print_falls(&games, &played);
}

/// Places: seats joined by steps of BY_M; the fullest's seats, and how many places.
fn places(dry: &[&PlayerState]) -> (usize, usize) {
    let mut left: Vec<Vec3> = dry.iter().map(|seat| seat.pos).collect();
    let (mut fullest, mut count) = (0, 0);
    while let Some(first) = left.pop() {
        let mut here = vec![first];
        let mut next = 0;
        while next < here.len() {
            let at = here[next];
            next += 1;
            let (by, rest): (Vec<Vec3>, Vec<Vec3>) =
                left.into_iter().partition(|pos| pos.distance_to(at) < BY_M);
            here.extend(by);
            left = rest;
        }
        fullest = fullest.max(here.len());
        count += 1;
    }

    (fullest, count)
}

fn play(ship: &str, seed: u64, seats: usize, profile: &Arc<BotProfile>) -> Played {
    let most = bots::config(ship, 1, 0).ship.max_seats as usize;
    let config = bots::config(ship, seed, seats.min(most));
    let count = config.seats as usize;
    let temper_of: Vec<usize> = (0..config.seats)
        .map(|seat| {
            let mine = BotTemper::of(config.match_seed, seat);
            BotTemper::ALL
                .iter()
                .position(|temper| *temper == mine)
                .expect("one of them all")
        })
        .collect();
    let does: Vec<Arc<AtomicI32>> = (0..count).map(|_| Arc::new(AtomicI32::new(0))).collect();
    let mut setup = MatchSetup::bots().warm(Warm::Cold);
    for seat in 0..config.seats {
        let bot = BotInputSource::new(seat, Arc::clone(profile), Arc::clone(&config), None);
        let does = Arc::clone(&does[seat as usize]);
        setup = setup.seat(seat, Box::new(Told { bot, does }));
    }

    let mut runner = setup.make(&config).runner;
    let mut stats = MatchStats::new(config.seats, 0);
    let mut deeds = [Deeds::default(); BotTemper::ALL.len()];
    let mut close = [Closeness::default(); SPANS.len()];
    let mut did = vec![PlayerAction::Idle; count];
    let mut stood: Vec<Vec3> = runner.sim.state.seats.iter().map(|s| s.pos).collect();
    let mut falls: Vec<Fall> = Vec::new();
    let mut outs: Vec<Out> = Vec::new();
    let mut entered = vec![(0, false, false); count];
    let mut hits: Vec<Hit> = Vec::new();
    let mut swims: Vec<Swim> = Vec::new();
    let mut seen: Vec<BTreeSet<(i32, i32, i32)>> = vec![BTreeSet::new(); count];
    let window = Ticks::from_seconds(config.rules.credit_window);
    while !runner.is_over() && !stats.ended && runner.tick() < LONGEST {
        let tick = runner.tick();
        let events = runner.step();
        for event in events.iter() {
            match event.kind {
                EventKind::EnteredWater => {
                    let seat = &runner.sim.state.seats[event.seat as usize];
                    let mine = temper_of[event.seat as usize];
                    let shoved = seat.last_hit_by >= 0 && tick - seat.last_hit_at < window;
                    let surfaces = runner.sim.surfaces.borrow();
                    let pose = runner.sim.pose();
                    let sea = pose.cell_at(seat.pos) == CellMap::NONE
                        || BodyWater::outside(&surfaces, &pose, seat.pos);
                    entered[event.seat as usize] = (tick, shoved, sea);
                    if sea {
                        let rules = &config.rules;
                        let reach = seat.cold * rules.swim_speed;
                        let out = surfaces.nearest_climb(
                            seat.pos,
                            &pose,
                            rules,
                            reach,
                            rules.climb_reach,
                            0.0,
                        );
                        swims.push(Swim {
                            seat: event.seat as usize,
                            by_a_shove: shoved,
                            way_out_m: out.map(|climb| {
                                Vec2::new(climb.aim.x - seat.pos.x, climb.aim.z - seat.pos.z)
                                    .length()
                            }),
                            went_out: false,
                        });
                    }

                    if shoved {
                        let last = hits
                            .iter_mut()
                            .rev()
                            .find(|hit| hit.seat == event.seat as usize);
                        if let Some(hit) = last {
                            hit.sent_in = true;
                        }

                        deeds[mine].was_sent += 1.0;
                        deeds[temper_of[seat.last_hit_by as usize]].sent_others += 1.0;
                    } else {
                        deeds[mine].fell_in += 1.0;
                        falls.push(Fall {
                            seat: event.seat as usize,
                            tick,
                            does: does[event.seat as usize].load(Ordering::Relaxed),
                            at: seat.pos,
                        });
                    }
                }
                EventKind::ShoveLanded => {
                    let seats = &runner.sim.state.seats;
                    let (by, hit) = (&seats[event.seat as usize], &seats[event.target as usize]);
                    let off = Vec2::new(by.pos.x - hit.pos.x, by.pos.z - hit.pos.z);
                    hits.push(Hit {
                        seat: event.target as usize,
                        does: does[event.target as usize].load(Ordering::Relaxed),
                        from_behind: Vec2::from_angle(hit.facing).dot(off) < 0.0,
                        braced: hit.bracing,
                        sent_in: false,
                    });
                }
                EventKind::SeatOut => {
                    let (since, by_a_shove, in_the_sea) = entered[event.seat as usize];
                    let seat = event.seat as usize;
                    let last = swims.iter_mut().rev().find(|swim| swim.seat == seat);
                    if let Some(swim) = last.filter(|_| in_the_sea) {
                        swim.went_out = true;
                    }

                    outs.push(Out {
                        cause: event.cause,
                        by_a_shove,
                        in_the_sea,
                        wet_s: f64::from(tick - since) * Ticks::SECONDS_PER_TICK,
                        at_s: f64::from(tick) * Ticks::SECONDS_PER_TICK,
                    });
                }
                EventKind::BonusTaken => deeds[temper_of[event.seat as usize]].bonuses += 1.0,
                EventKind::BonusKnockedLoose if event.credit >= 0 => {
                    deeds[temper_of[event.credit as usize]].knocked_loose += 1.0;
                }
                _ => {}
            }
        }
        stats.add(&events);

        let state = &runner.sim.state;
        for seat in state.seats.iter().filter(|seat| !seat.is_out()) {
            let at = seat.seat as usize;
            let sum = &mut deeds[temper_of[at]];
            if seat.action == PlayerAction::Windup && did[at] != PlayerAction::Windup {
                sum.thrown += 1.0;
            }
            if seat.action == PlayerAction::Charge && did[at] != PlayerAction::Charge {
                sum.charged += 1.0;
            }
            if seat.bracing {
                sum.braced_s += Ticks::SECONDS_PER_TICK;
            }
            did[at] = seat.action;
        }

        if tick % Ticks::RATE != 0 || state.phase != MatchPhase::Live {
            continue;
        }

        let dry: Vec<&PlayerState> = state.seats.iter().filter(|seat| !seat.is_out()).collect();
        for seat in &dry {
            let at = seat.seat as usize;
            let sum = &mut deeds[temper_of[at]];
            let others = || dry.iter().filter(|other| other.seat != seat.seat);
            let off = |other: &&&PlayerState| other.pos.distance_to(seat.pos);
            sum.samples += 1.0;
            sum.beside += others().filter(|other| off(other) < BY_M).count() as f64;
            sum.alone += f64::from(u8::from(!others().any(|other| off(&other) < ALONE_M)));
            sum.held += seat.bonuses.len() as f64;
            sum.does[does[at].load(Ordering::Relaxed) as usize] += 1.0;
            if seat.body != PlayerBody::Swimming {
                sum.walked_m += seat.pos.distance_to(stood[at]).min(8.0);
            }
            stood[at] = seat.pos;
            seen[at].insert((
                (seat.pos.x / 4.0).floor() as i32,
                (seat.pos.y / 2.5).floor() as i32,
                (seat.pos.z / 4.0).floor() as i32,
            ));
        }

        if dry.len() > 1 {
            let span = SPANS
                .iter()
                .position(|(until, _)| tick / Ticks::RATE < *until)
                .expect("the last has no end");
            let (fullest, apart) = places(&dry);
            close[span].samples += 1.0;
            close[span].fullest += fullest as f64 / dry.len() as f64;
            close[span].apart += apart as f64 / dry.len() as f64;
        }
    }

    for line in &stats.seats {
        let sum = &mut deeds[temper_of[line.seat as usize]];
        sum.seats += 1.0;
        sum.places += f64::from(line.place);
        sum.dry_s += f64::from(line.dry_ticks) * Ticks::SECONDS_PER_TICK;
        sum.knockouts += f64::from(line.knockouts);
        sum.landed += f64::from(line.shoves_landed);
        sum.wins += f64::from(u8::from(line.seat == stats.winner));
        sum.places_seen += seen[line.seat as usize].len() as f64;
    }

    Played {
        deeds,
        close,
        lasted: f64::from(runner.tick()),
        falls,
        outs,
        hits,
        swims,
    }
}
