//! The bonuses that lie below from the start (ADR 0610): who fetches them, and where they lie.
//! ```text
//! --ships a,b --seeds 1..40 --seats N   her most seats, of 8 at most, unless given
//! --tier normal --set FIELD=VALUE       one knob of the tier's changed, again for more
//! --bare 1                              the same matches with none below, to compare
//! --rooms 1                             and how many were fetched from each spot
//! --spots 1                             no match: each marked spot's walk and dry seconds
//! ```

use std::collections::BTreeMap;
use std::sync::Arc;

use shoal_jobs::JobPool;
use sim::ai::bot_input_source::BotInputSource;
use sim::ai::bot_profile::BotProfile;
use sim::ai::walk_graph::WalkGraph;
use sim::ai::walk_search::WalkSearch;
use sim::ai::BotTemper;
use sim::match_config::MatchConfig;
use sim::match_setup::{MatchSetup, Warm};
use sim::shared::Shared;
use sim::ship_bonus_spot::FromStart;
use sim::sim_event::EventKind;
use sim::surfaces::Surfaces;
use sim::ticks::Ticks;

/// Seconds of play watched, or looked ahead for a floor's water.
const WATCHED_S: i32 = 120;

/// A seat whose feet are this far under her main deck has gone below, metres.
const BELOW_M: f64 = -1.5;

/// Metres walked to each of her bonus spots from each spawn, sorted; infinity for no way.
fn walks(config: &MatchConfig) -> Vec<Vec<f64>> {
    let layout = &config.ship;
    let surfaces = Shared::new(Surfaces::new(Arc::clone(layout), Some(config.grid()), None));
    let rules = Arc::clone(&config.rules);
    let step = rules.step_height;
    let mut graph = WalkGraph::new(Arc::clone(layout), surfaces.clone(), rules);
    let pose = config.schedule().pose_at(0);
    let under = |at| surfaces.borrow().under(at, step, Surfaces::NONE);
    let mut found = vec![Vec::new(); layout.bonus_spots.len()];
    for &spawn in &layout.spawns {
        let mut search = graph.search(spawn, under(spawn), &pose, false, false, None);
        for (walked, spot) in found.iter_mut().zip(&layout.bonus_spots) {
            let zone = graph.zone_at(spot.point, under(spot.point));
            let way = if zone == WalkGraph::NONE || search.is_empty() {
                f64::INFINITY
            } else {
                search.cost_to(zone, f64::INFINITY)
            };
            let last = graph
                .route_in(&mut search, zone)
                .last()
                .map_or(spawn, |leg| leg.exit);
            walked.push(way + WalkSearch::apart(last, spot.point));
        }
    }
    for walked in &mut found {
        walked.sort_by(f64::total_cmp);
    }
    found
}

/// Whole seconds from the end of the countdown each spot's floor stays dry.
fn dry_seconds(config: &MatchConfig) -> Vec<i32> {
    let layout = &config.ship;
    let surfaces = Surfaces::new(Arc::clone(layout), Some(config.grid()), None);
    let schedule = config.schedule();
    let mut found = vec![WATCHED_S; layout.bonus_spots.len()];
    for second in 0..WATCHED_S {
        let tick = config.countdown_ticks + Ticks::from_seconds(f64::from(second));
        let pose = schedule.posed(tick);
        for (dry, spot) in found.iter_mut().zip(&layout.bonus_spots) {
            let room = &layout.rooms[spot.room as usize];
            if *dry == WATCHED_S && surfaces.floor_wet(room.area, room.floor_height, &pose) {
                *dry = second;
            }
        }
    }
    found
}

fn print_spots(ship: &str, seeds: &[u64], seats: usize, pool: &JobPool) {
    let config = bots::config(ship, 1, seats);
    let walked = walks(&config);
    let dry = pool.par_map(seeds, 1, |&seed| {
        dry_seconds(&bots::config(ship, seed, seats))
    });
    println!("== {ship}: walk from the nearest and the median spawn, dry least, tenth and median");
    for (index, spot) in config.ship.bonus_spots.iter().enumerate() {
        if spot.from_start == FromStart::No {
            continue;
        }
        let walk = &walked[index];
        let mut dries: Vec<i32> = dry.iter().map(|seed| seed[index]).collect();
        dries.sort_unstable();
        println!(
            "{index:>5} at {:>6.1} {:>5.1} {:>5.1}  {:>5.1}/{:>5.1} m  {:>3}/{:>3}/{:>3} s  {}",
            spot.point.x,
            spot.point.y,
            spot.point.z,
            walk[0],
            walk[walk.len() / 2],
            dries[0],
            dries[dries.len() / 10],
            dries[dries.len() / 2],
            config.ship.rooms[spot.room as usize].name
        );
    }
}

#[derive(Default)]
struct Played {
    seats: usize,
    /// The spots.
    laid: Vec<i32>,
    /// Ticks into play, the spot, the temper and the kind.
    fetched: Vec<(i32, i32, BotTemper, String)>,
    /// The water's.
    lost: usize,
    went_below: usize,
    /// Of those, who were out by the end of what is watched.
    out_of_below: usize,
    out: usize,
}

fn play(ship: &str, seed: u64, seats: usize, bare: bool, profile: &Arc<BotProfile>) -> Played {
    let mut config = bots::config(ship, seed, seats);
    if bare {
        let mut made = MatchConfig::new(
            &config.data_root,
            config.match_seed,
            config.seats,
            Arc::clone(&config.rules),
            Arc::clone(&config.ship),
            Arc::clone(&config.scenario),
            config.countdown_ticks,
        );
        let mut rules = config.bonus_rules.as_ref().expect("bonuses").copy();
        Arc::make_mut(&mut rules).below_per_seat = 0.0;
        made.bonus_rules = Some(rules);
        config = Arc::new(made);
    }
    let mut setup = MatchSetup::bots().warm(Warm::Cold);
    for seat in 0..config.seats {
        let bot = BotInputSource::new(seat, Arc::clone(profile), Arc::clone(&config), None);
        setup = setup.seat(seat, Box::new(bot));
    }
    let mut runner = setup.make(&config).runner;
    let start = config.countdown_ticks;
    let lying = |runner: &sim::match_runner::MatchRunner| -> Vec<i32> {
        let aboard = runner.sim.state.bonuses.iter();
        let aboard = aboard.filter(|bonus| bonus.from_the_start(&config.ship));
        aboard.map(|bonus| bonus.spot).collect()
    };
    let kinds = &config.bonus_rules.as_ref().expect("bonuses").kinds;
    let above: Vec<bool> = (runner.sim.state.seats.iter())
        .map(|seat| seat.pos.y > BELOW_M)
        .collect();
    let mut below = vec![false; above.len()];
    let mut left = lying(&runner);
    let mut played = Played {
        seats: above.len(),
        laid: left.clone(),
        ..Played::default()
    };
    while !runner.is_over() && runner.tick() < start + Ticks::from_seconds(f64::from(WATCHED_S)) {
        let tick = runner.tick();
        for event in runner.step() {
            if !left.contains(&event.spot) {
                continue;
            }
            match event.kind {
                EventKind::BonusTaken => {
                    let temper = BotTemper::of(config.match_seed, event.seat);
                    let kind = kinds[event.bonus as usize].title.clone();
                    played
                        .fetched
                        .push((tick - start, event.spot, temper, kind));
                }
                EventKind::BonusLost => played.lost += 1,
                _ => {}
            }
        }
        left = lying(&runner);
        for (gone, seat) in below.iter_mut().zip(&runner.sim.state.seats) {
            *gone |= !seat.is_out() && seat.pos.y < BELOW_M;
        }
    }
    for (index, seat) in runner.sim.state.seats.iter().enumerate() {
        let went = above[index] && below[index];
        played.went_below += usize::from(went);
        played.out_of_below += usize::from(went && seat.is_out());
        played.out += usize::from(seat.is_out());
    }
    played
}

fn print_played(ship: &str, played: &[Played], rooms: bool) {
    let sum = |of: fn(&Played) -> usize| played.iter().map(of).sum::<usize>();
    let laid = sum(|one| one.laid.len());
    let share = |part: usize, whole: usize| 100.0 * part as f64 / whole.max(1) as f64;
    let mut at: Vec<i32> = (played.iter())
        .flat_map(|one| one.fetched.iter().map(|&(tick, ..)| tick))
        .collect();
    at.sort_unstable();
    let when = |tenths: usize| match at.len() {
        0 => f64::NAN,
        count => Ticks::to_seconds(at[(count - 1) * tenths / 10]),
    };
    println!(
        "{ship:<10} laid {:>4.1}  fetched {:>3.0}% at {:>4.1}/{:>4.1}/{:>5.1} s  water {:>3.0}%  went below {:>3.0}%, {:>3.0}% of them out  all out {:>3.0}%",
        laid as f64 / played.len() as f64,
        share(at.len(), laid),
        when(1),
        when(5),
        when(9),
        share(sum(|one| one.lost), laid),
        share(sum(|one| one.went_below), sum(|one| one.seats)),
        share(sum(|one| one.out_of_below), sum(|one| one.went_below)),
        share(sum(|one| one.out), sum(|one| one.seats)),
    );
    if !rooms {
        return;
    }
    let mut by_spot: BTreeMap<i32, (usize, usize)> = BTreeMap::new();
    for one in played {
        for &spot in &one.laid {
            by_spot.entry(spot).or_default().1 += 1;
        }
        for &(_, spot, ..) in &one.fetched {
            by_spot.entry(spot).or_default().0 += 1;
        }
    }
    let layout = &bots::config(ship, 1, 0).ship;
    for (spot, (fetched, laid)) in by_spot {
        let room = &layout.rooms[layout.bonus_spots[spot as usize].room as usize];
        println!("    {fetched:>3} of {laid:>3} from {spot}, {}", room.name);
    }
}

fn main() {
    shoal_jobs::give_way();
    let mut ships = "barque,ferry,freighter,steamer,trawler,tug".to_string();
    let mut seeds = 1..=40u64;
    let mut seats = None;
    let (mut spots, mut bare, mut rooms) = (false, false, false);
    let mut tier = "normal".to_string();
    let mut changes: Vec<String> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let value = args.next().unwrap_or_else(|| panic!("{arg} wants a value"));
        match arg.as_str() {
            "--ships" => ships = value,
            "--seeds" => {
                let (from, to) = value.split_once("..").expect("seeds as FROM..TO");
                seeds = from.parse().expect("a seed")..=to.parse().expect("a seed");
            }
            "--seats" => seats = Some(value.parse::<usize>().expect("a count")),
            "--spots" => spots = value == "1",
            "--bare" => bare = value == "1",
            "--rooms" => rooms = value == "1",
            "--tier" => tier = value,
            "--set" => changes.push(value),
            _ => panic!("unknown switch {arg}"),
        }
    }

    let mut profile = BotProfile::for_tier(&bots::data_root(), &tier)
        .unwrap_or_else(|why| panic!("{tier}: {why:?}"))
        .unwrap_or_else(|| panic!("no tier {tier}"));
    for change in &changes {
        let (field, to) = change.split_once('=').expect("FIELD=VALUE");
        profile.set(field, to.parse().expect("a number"));
    }
    let profile = Arc::new(profile);
    let threads = std::thread::available_parallelism().map_or(4, |count| count.get());
    let pool = JobPool::new(threads.saturating_sub(2).max(1));
    let seeds: Vec<u64> = seeds.collect();
    let mut by_temper: BTreeMap<String, usize> = BTreeMap::new();
    let mut by_kind: BTreeMap<String, usize> = BTreeMap::new();
    for ship in ships.split(',') {
        let most = bots::config(ship, 1, 0).ship.max_seats as usize;
        let seats = seats.unwrap_or(8).min(most);
        if spots {
            print_spots(ship, &seeds, seats, &pool);
            continue;
        }
        let played = pool.par_map(&seeds, 1, |&seed| play(ship, seed, seats, bare, &profile));
        print_played(ship, &played, rooms);
        for (_, _, temper, kind) in played.iter().flat_map(|one| &one.fetched) {
            *by_temper.entry(format!("{temper:?}")).or_default() += 1;
            *by_kind.entry(kind.clone()).or_default() += 1;
        }
    }
    println!("fetched by {by_temper:?}\nof {by_kind:?}");
}
