//! A recorded replay played back on the CPU, every tick checked as the soak checks a match
//! (`bots::checks`: outside her decks, off its floor, the eye in her solids), and one seat
//! followed: a line each second, and each time its body, piece, surface or room changes.
//! The eye in her solids (ADR 0054) is a line each time a seat's eye goes into one, with what
//! it stands on, what its eye is in and how deep, and a summary by place at the end. Each of
//! the file's digest checkpoints is held to the match played again (ADR 0057): the first that
//! differs is told as "diverged at", and the verdict closes the run.
//!
//! ```sh
//! cargo run --release -p bots --example replay_check -- FILE.replay [--seat 0] [--every 1]
//! ```

use bots::checks::{self, clock, EyeCheck, OFF_FLOOR_TICKS};
use sim::match_rules::MatchRules;
use sim::match_runner::MatchRunner;
use sim::match_sim::MatchSim;
use sim::match_state::MatchPhase;
use sim::player_state::PlayerBody;
use sim::replay_file::{ReplayCheck, ReplayFile, Verdict};
use sim::ticks::Ticks;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The build playing the replay again: the version alone (the game adds its commit).
const BUILD: &str = env!("CARGO_PKG_VERSION");

/// Lines of findings at the most.
const MOST_LINES: i32 = 200;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = args.first().expect("a replay file");
    let flag = |name: &str, default: i32| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .map_or(default, |v| v.parse().expect("a number"))
    };
    let watched = flag("--seat", 0);
    let every = flag("--every", 1);

    let bytes = std::fs::read(path).expect("the replay read");
    let mut replay = ReplayFile::from_bytes(&bytes, "").expect("a replay");
    let rules = Arc::new(MatchRules::load(&bots::data_root(), MatchRules::DEFAULT_PATH).unwrap());
    let playable = replay.playable(&rules);
    println!(
        "{}: ship={} seed={} seats={} ticks={} ({}) winner={} ended={} playable={}",
        path,
        replay.ship,
        replay.match_seed,
        replay.seats,
        replay.ticks,
        clock(replay.ticks),
        replay.winner,
        replay.ended,
        playable
    );
    println!(
        "format {}: recorded by {}, played by {}; {} checkpoints",
        replay.format,
        if replay.build.is_empty() {
            "an unknown build"
        } else {
            &replay.build
        },
        BUILD,
        replay.checkpoints.len()
    );
    let mut verify = ReplayCheck::of(&replay, BUILD);
    let config = replay.config(&rules).expect("its config");
    let mut runner = MatchRunner::new(MatchSim::create(&config), replay.replay_sources());

    let hull = checks::hull_of(&config.ship);
    println!("decks' outline: {:?} .. {:?}", hull.position, hull.end());

    let seats = config.seats as usize;
    let mut off_run = vec![0i32; seats];
    let mut outside_run = vec![0i32; seats];
    let mut last_key = String::new();
    let mut findings = 0;
    let mut eye = EyeCheck::new();
    // Per seat, the place its eye is in now; by place, seat-ticks, the first time and seat.
    let mut eye_in: Vec<Option<String>> = vec![None; seats];
    let mut eye_places: BTreeMap<String, (u64, i32, i32)> = BTreeMap::new();
    while !runner.is_over() && runner.tick() < replay.ticks {
        runner.step();
        if let Some(tick) = verify.check_runner(&runner) {
            println!(
                "!! {} diverged: the digest is not the one recorded (it went wrong within the 10 s before)",
                clock(tick)
            );
        }
        let sim = &runner.sim;
        let tick = sim.state.tick - 1;
        let live = sim.state.phase != MatchPhase::Countdown;
        let pose = sim.pose();
        for p in &sim.state.seats {
            let i = p.seat as usize;
            if p.is_out() || !live {
                continue;
            }
            let o = checks::outside(hull, p.pos);
            let grounded = p.body == PlayerBody::Grounded;
            if grounded && o > 1.0 {
                outside_run[i] += 1;
                if outside_run[i] == 1 && findings < MOST_LINES {
                    findings += 1;
                    println!(
                        "!! {} seat {} grounded {o:.2} m outside her decks pos=({:.2},{:.2},{:.2}) piece={} surface={} room={}",
                        clock(tick), p.seat, p.pos.x, p.pos.y, p.pos.z, p.piece, p.surface, checks::room(&sim.config, p)
                    );
                }
            } else {
                outside_run[i] = 0;
            }
            let off = if grounded && !p.is_climbing() {
                checks::off_floor(sim, p)
            } else {
                None
            };
            match off {
                Some(why) => {
                    off_run[i] += 1;
                    if off_run[i] == OFF_FLOOR_TICKS && findings < MOST_LINES {
                        findings += 1;
                        println!(
                            "!! {} seat {} off its floor: {why}; pos=({:.2},{:.2},{:.2}) piece={} room={}",
                            clock(tick), p.seat, p.pos.x, p.pos.y, p.pos.z, p.piece, checks::room(&sim.config, p)
                        );
                    }
                }
                None => off_run[i] = 0,
            }
            match eye.check(sim, p) {
                Some(hit) => {
                    let entry = eye_places
                        .entry(hit.place.clone())
                        .or_insert((0, tick, p.seat));
                    entry.0 += 1;
                    if eye_in[i].as_ref() != Some(&hit.place) && findings < MOST_LINES {
                        findings += 1;
                        println!(
                            "!! {} seat {} eye in her solids: {}, {}; eye=({:.2},{:.2},{:.2}) {}",
                            clock(tick),
                            p.seat,
                            hit.place,
                            hit.depth(),
                            hit.eye.x,
                            hit.eye.y,
                            hit.eye.z,
                            checks::place(&sim.config, p)
                        );
                    }
                    eye_in[i] = Some(hit.place);
                }
                None => eye_in[i] = None,
            }
        }
        let Some(p) = sim.state.seats.get(watched as usize) else {
            continue;
        };
        let key = format!(
            "{:?} piece={} surface={} room={} out={}",
            p.body,
            p.piece,
            p.surface,
            checks::room(&sim.config, p),
            p.is_out()
        );
        if key != last_key || tick % (Ticks::RATE * every) == 0 {
            let water = pose.of_piece(p.piece).water_height(p.pos) - p.pos.y;
            println!(
                "   {} seat {} {key} pos=({:.2},{:.2},{:.2}) vel=({:.2},{:.2},{:.2}) water={water:.2} outside={:.2} action={:?} climbing={} | sink={:.2} trim={:.1} heel={:.1}",
                clock(tick),
                p.seat,
                p.pos.x,
                p.pos.y,
                p.pos.z,
                p.vel.x,
                p.vel.y,
                p.vel.z,
                checks::outside(hull, p.pos),
                p.action,
                p.is_climbing(),
                pose.sink,
                pose.trim_deg,
                pose.heel_deg
            );
            last_key = key;
        }
    }
    if !eye_places.is_empty() {
        println!("the eye in her solids, by place (what it stands on -> what its eye is in):");
        for (place, (ticks, first, seat)) in &eye_places {
            println!(
                "   {place}: {ticks} seat-ticks ({:.1} s), first {} seat {seat}",
                *ticks as f64 / Ticks::RATE as f64,
                clock(*first)
            );
        }
    }
    println!(
        "ended at {} over={} winner={}",
        clock(runner.tick()),
        runner.is_over(),
        runner.sim.state.winner()
    );
    match verify.verdict() {
        Verdict::Verified => println!("verified: every checkpoint's digest as recorded"),
        Verdict::Diverged(tick) => println!("diverged at {}{}", clock(tick), verify.builds()),
        Verdict::Unverified => println!("unverified: a file with no checkpoints (format 1)"),
        Verdict::Holding => println!("unfinished: checkpoints past where the replay stopped"),
    }
}
