//! What to film: matches of hard bots kept as replays, with every hit, throw and break beside them.
//! ```sh
//! cargo run --profile play -p bots --example film_scout -- OUT steamer,8,3 freighter,12,1..8
//! ```

use shoal_jobs::JobPool;
use sim::match_choices::MatchChoices;
use sim::match_rules::MatchRules;
use sim::match_setup::MatchSetup;
use sim::player_state::PlayerState;
use sim::replay_file::ReplayFile;
use sim::sim_event::{EventKind, SimEvent};
use sim::ticks::Ticks;
use std::fmt::Write;
use std::path::Path;
use std::sync::Arc;

const LONGEST: i32 = 1500 * Ticks::RATE;

fn main() {
    shoal_jobs::give_way();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (out, asked) = args.split_first().expect("OUT SHIP,SEATS,SEED[..SEED]...");
    let out = Path::new(out);
    std::fs::create_dir_all(out).expect("a folder to write in");
    let rules = Arc::new(MatchRules::load(&bots::data_root(), MatchRules::DEFAULT_PATH).unwrap());
    let (large, small): (Vec<Game>, Vec<Game>) = asked
        .iter()
        .flat_map(|one| Game::read(one))
        .partition(|game| game.ship == "titanic");
    let pool = Arc::new(JobPool::new(14));
    pool.par_map(&small, 1, |game| game.play(&rules, None, out));
    for game in &large {
        game.play(&rules, Some(&pool), out);
    }
    println!("{} matches in {}", small.len() + large.len(), out.display());
}

struct Game {
    ship: String,
    seats: i32,
    seed: u64,
}

impl Game {
    fn read(text: &str) -> Vec<Game> {
        let parts: Vec<&str> = text.split(',').collect();
        let [ship, seats, seeds] = parts[..] else {
            panic!("SHIP,SEATS,SEED[..SEED], not {text}");
        };
        let (from, to) = seeds.split_once("..").unwrap_or((seeds, seeds));
        let number = |digits: &str| digits.parse::<u64>().expect("a seed");
        (number(from)..=number(to))
            .map(|seed| Game {
                ship: ship.to_string(),
                seats: seats.parse().expect("a number of seats"),
                seed,
            })
            .collect()
    }

    fn play(&self, rules: &Arc<MatchRules>, pool: Option<&Arc<JobPool>>, out: &Path) {
        let mut choices = MatchChoices::new().with_seed(&self.seed.to_string());
        choices.ship.clone_from(&self.ship);
        choices.seats = self.seats;
        choices.bot_tier = "hard".into();
        let choices = MatchSetup::chosen(&choices);
        let config = MatchSetup::config(rules, &choices).expect("a match");
        let mut runner = bots::bots_only(&config, pool);
        let mut told = String::new();
        let mut ended = false;
        while !ended && !runner.is_over() && runner.tick() < LONGEST {
            for event in runner.step() {
                ended |= event.kind == EventKind::MatchEnded;
                if let Some(line) = line_of(&event, &runner.sim.state.seats) {
                    writeln!(told, "{:.2} {line}", seconds(event.tick)).expect("written");
                }
            }
        }
        let mut file = ReplayFile::record(&choices, &runner.input_log, 0, rules)
            .with_checkpoints(&runner, env!("CARGO_PKG_VERSION"));
        file.winner = runner.sim.state.winner();
        file.ended = ended;
        let name = format!("{}_{}_{}", self.ship, self.seats, self.seed);
        std::fs::write(out.join(format!("{name}.replay")), file.to_bytes()).expect("a replay");
        std::fs::write(out.join(format!("{name}.txt")), told).expect("what happened");
    }
}

fn seconds(tick: i32) -> f64 {
    f64::from(tick) * Ticks::SECONDS_PER_TICK
}

fn line_of(event: &SimEvent, seats: &[PlayerState]) -> Option<String> {
    let of = |seat: i32| usize::try_from(seat).ok().and_then(|seat| seats.get(seat));
    let kind = event.kind;
    match kind {
        EventKind::EnteredWater => {
            let seat = of(event.seat)?;
            let (by, hit) = (seat.last_hit_by, seconds(seat.last_hit_at));
            let speed = seat.vel.length();
            Some(format!(
                "sea seat {} at {speed:.1} m/s, last hit by {by} at {hit:.2}",
                event.seat
            ))
        }
        EventKind::ShoveLanded | EventKind::Tackled | EventKind::Kicked | EventKind::Bowled => {
            let at = of(event.seat)?.pos;
            Some(format!(
                "hit {kind:?} seat {} with {} at {:.1},{:.1},{:.1}",
                event.seat, event.target, at.x, at.y, at.z
            ))
        }
        EventKind::PlungeBegan
        | EventKind::ShipGone
        | EventKind::LightsOut
        | EventKind::FunnelFalling
        | EventKind::HullHinging
        | EventKind::HullParted => Some(format!("her {kind:?} {}", event.cell)),
        EventKind::SeatOut | EventKind::MatchEnded => {
            Some(format!("end {kind:?} seat {}", event.seat))
        }
        _ => None,
    }
}
