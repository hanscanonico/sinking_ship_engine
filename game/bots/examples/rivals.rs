//! Two bots' profiles in one match, half her seats each, every seed played again sides swapped.
//! ```text
//! --mine TIER[@DATA] --theirs TIER[@DATA]   a tier of a data folder (this checkout's)
//! --set FIELD=VALUE                         one knob of --mine's changed, again for more
//! --lone 1                                  --mine in one seat, --theirs in the others
//! --ships a,b --seeds 1..24 --seats 8 --threads N
//! ```

use shoal_jobs::JobPool;
use sim::ai::bot_input_source::BotInputSource;
use sim::ai::bot_profile::BotProfile;
use sim::match_setup::{MatchSetup, Warm};
use sim::match_stats::MatchStats;
use sim::player_state::{PlayerAction, PlayerState};
use sim::sim_event::EventKind;
use sim::ticks::Ticks;
use sim::vec2i::Vec2i;
use std::sync::Arc;

const LONGEST: i32 = 3600 * Ticks::RATE;

#[derive(Clone, Copy, Default)]
struct Side {
    seats: f64,
    wins: f64,
    places: f64,
    dry_s: f64,
    knockouts: f64,
    thrown: f64,
    landed: f64,
    braced_s: f64,
    /// Into the sea within the credit window of a shove; `fell_in` of nobody's.
    sent_in: f64,
    fell_in: f64,
    sent_others: f64,
    bonuses: f64,
    /// Ticks its stick turned back on itself: a bot that dithers shows it here.
    turned_back: f64,
    /// Seconds braced at a seat braced too, nobody shoving.
    stood_off_s: f64,
}

impl Side {
    fn add(self, other: Side) -> Side {
        Side {
            seats: self.seats + other.seats,
            wins: self.wins + other.wins,
            places: self.places + other.places,
            dry_s: self.dry_s + other.dry_s,
            knockouts: self.knockouts + other.knockouts,
            thrown: self.thrown + other.thrown,
            landed: self.landed + other.landed,
            braced_s: self.braced_s + other.braced_s,
            sent_in: self.sent_in + other.sent_in,
            fell_in: self.fell_in + other.fell_in,
            sent_others: self.sent_others + other.sent_others,
            bonuses: self.bonuses + other.bonuses,
            turned_back: self.turned_back + other.turned_back,
            stood_off_s: self.stood_off_s + other.stood_off_s,
        }
    }

    fn print(&self, name: &str, matches: f64) {
        let of = |sum: f64| sum / self.seats.max(1.0);
        println!(
            "{name:<7} wins {:>5.1}%  place {:.2}  dry {:>4.0} s  knockouts {:.2}  thrown {:>5.1}  landed {:>5.1} ({:>2.0}%)  sent others in {:.2}  was sent in {:.2}  fell in {:.2}  braced {:>4.1} s  bonuses {:.2}  turned back {:.1}/min  stood off {:.1} s",
            100.0 * self.wins / matches,
            of(self.places),
            of(self.dry_s),
            of(self.knockouts),
            of(self.thrown),
            of(self.landed),
            100.0 * self.landed / self.thrown.max(1.0),
            of(self.sent_others),
            of(self.sent_in),
            of(self.fell_in),
            of(self.braced_s),
            of(self.bonuses),
            60.0 * self.turned_back / self.dry_s.max(1.0),
            of(self.stood_off_s),
        );
    }
}

fn profile(named: &str) -> BotProfile {
    let own = bots::data_root();
    let (tier, root) = named.split_once('@').unwrap_or((named, &own));
    BotProfile::for_tier(root, tier)
        .unwrap_or_else(|why| panic!("{named}: {why:?}"))
        .unwrap_or_else(|| panic!("no tier {named}"))
}

fn main() {
    shoal_jobs::give_way();
    let mut ships = "barque,ferry,steamer,trawler,tug".to_string();
    let (mut from, mut to) = (1u64, 24u64);
    let mut seats = 8usize;
    let mut lone = false;
    let mut threads = std::thread::available_parallelism().map_or(4, |count| count.get() - 2);
    let (mut mine, mut theirs) = ("hard".to_string(), "hard".to_string());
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
            "--lone" => lone = value == "1",
            "--mine" => mine = value,
            "--theirs" => theirs = value,
            "--set" => changes.push(value),
            _ => panic!("unknown switch {arg}"),
        }
    }

    let mut ours = profile(&mine);
    for change in &changes {
        let (field, to) = change.split_once('=').expect("FIELD=VALUE");
        ours.set(field, to.parse().expect("a number"));
    }
    assert_eq!(ours.problems(), Vec::<String>::new());
    let sides = [Arc::new(ours), Arc::new(profile(&theirs))];

    let mut games: Vec<(String, u64, usize)> = Vec::new();
    for ship in ships.split(',') {
        for seed in from..=to {
            games.push((ship.to_string(), seed, 0));
            games.push((ship.to_string(), seed, 1));
        }
    }
    let pool = JobPool::new(threads);
    let played = pool.par_map(&games, 1, |(ship, seed, swap)| {
        play(ship, *seed, seats, &sides, *swap, lone)
    });
    let mut all = [Side::default(); 2];
    for ship in ships.split(',') {
        let mut hers = [Side::default(); 2];
        let mut count = 0.0;
        for (game, result) in games.iter().zip(&played) {
            if game.0 == ship {
                hers = [hers[0].add(result[0]), hers[1].add(result[1])];
                count += 1.0;
            }
        }
        println!("{ship}, {count} matches");
        hers[0].print("mine", count);
        hers[1].print("theirs", count);
        all = [all[0].add(hers[0]), all[1].add(hers[1])];
    }

    let count = games.len() as f64;
    // A seed's two swapped matches are one draw: the error is over seeds.
    let over_seeds = |of: fn(&[Side; 2]) -> f64| {
        let draws: Vec<f64> = played
            .chunks(2)
            .map(|pair| (of(&pair[0]) + of(&pair[1])) / 2.0)
            .collect();
        let mean = draws.iter().sum::<f64>() / draws.len() as f64;
        let spread = draws.iter().map(|one| (one - mean).powi(2)).sum::<f64>();
        let count = draws.len() as f64;
        (mean, (spread / (count - 1.0).max(1.0) / count).sqrt())
    };
    let (_, wins) = over_seeds(|sides| sides[0].wins);
    // Every seat's place tells, not the winner's alone: the steadier of the two.
    let (ahead, places) = over_seeds(|[mine, theirs]| {
        (theirs.places / theirs.seats.max(1.0)) - (mine.places / mine.seats.max(1.0))
    });
    println!(
        "all, {count} matches, wins ±{:.1}%, {ahead:+.2} ±{places:.2} places ahead",
        100.0 * wins
    );
    all[0].print("mine", count);
    all[1].print("theirs", count);
}

fn play(
    ship: &str,
    seed: u64,
    seats: usize,
    sides: &[Arc<BotProfile>; 2],
    swap: usize,
    lone: bool,
) -> [Side; 2] {
    let most = bots::config(ship, 1, 0).ship.max_seats as usize;
    let config = bots::config(ship, seed, seats.min(most));
    let side_of = |seat: i32| {
        if lone {
            usize::from(seat as usize != swap)
        } else {
            (seat as usize + swap) % 2
        }
    };
    let mut setup = MatchSetup::bots().warm(Warm::Cold);
    for seat in 0..config.seats {
        let profile = Arc::clone(&sides[side_of(seat)]);
        let bot = BotInputSource::new(seat, profile, Arc::clone(&config), None);
        setup = setup.seat(seat, Box::new(bot));
    }
    let mut runner = setup.make(&config).runner;
    let mut stats = MatchStats::new(config.seats, 0);
    let mut made = [Side::default(); 2];
    let mut before = vec![PlayerAction::Idle; config.seats as usize];
    let mut stick = vec![Vec2i::ZERO; config.seats as usize];
    let window = Ticks::from_seconds(config.rules.credit_window);
    while !runner.is_over() && !stats.ended && runner.tick() < LONGEST {
        let tick = runner.tick();
        let events = runner.step();
        for event in events.iter() {
            match event.kind {
                EventKind::EnteredWater => {
                    let seat = &runner.sim.state.seats[event.seat as usize];
                    if seat.last_hit_by >= 0 && tick - seat.last_hit_at < window {
                        made[side_of(event.seat)].sent_in += 1.0;
                        made[side_of(seat.last_hit_by)].sent_others += 1.0;
                    } else {
                        made[side_of(event.seat)].fell_in += 1.0;
                    }
                }
                EventKind::BonusTaken => made[side_of(event.seat)].bonuses += 1.0,
                _ => {}
            }
        }
        stats.add(&events);
        for (seat, was) in runner.sim.state.seats.iter().zip(&mut before) {
            let side = &mut made[side_of(seat.seat)];
            if seat.action == PlayerAction::Windup && *was != PlayerAction::Windup {
                side.thrown += 1.0;
            }
            if seat.bracing && !seat.is_out() {
                side.braced_s += Ticks::SECONDS_PER_TICK;
            }
            *was = seat.action;
        }
        let seats = &runner.sim.state.seats;
        for seat in seats.iter().filter(|seat| seat.bracing && !seat.is_out()) {
            let at = |other: &PlayerState| {
                other.seat != seat.seat && other.bracing && other.pos.distance_to(seat.pos) < 2.0
            };
            if seats.iter().any(at) {
                made[side_of(seat.seat)].stood_off_s += Ticks::SECONDS_PER_TICK;
            }
        }
        for (seat, was) in seats.iter().zip(&mut stick) {
            let now = seat.last_move;
            if !seat.is_out() && now.x * was.x + now.y * was.y < 0 {
                made[side_of(seat.seat)].turned_back += 1.0;
            }
            *was = now;
        }
    }

    for line in &stats.seats {
        let side = &mut made[side_of(line.seat)];
        side.seats += 1.0;
        side.places += f64::from(line.place);
        side.dry_s += f64::from(line.dry_ticks) * Ticks::SECONDS_PER_TICK;
        side.knockouts += f64::from(line.knockouts);
        side.landed += f64::from(line.shoves_landed);
        side.wins += f64::from(u8::from(line.seat == stats.winner));
    }
    made
}
