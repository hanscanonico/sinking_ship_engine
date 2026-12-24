//! Swimmers past her side, bots only: `-- [ships] [seeds as 1..32] [seats]`.

use sim::player_state::PlayerBody;
use sim::surfaces::Surfaces;
use sim::vec3::Vec3;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// Metres past her side from which a body is counted as in it.
const PAST: f64 = 0.2;
/// Metres over a swimmer's feet its body is widest at, chest high.
const CHEST: f64 = 1.2;

#[derive(Clone, Default)]
struct Tally {
    matches: u64,
    swimmers: u64,
    swam: u64,
    inside: u64,
    over_no_floor: u64,
    went_in: u64,
    went_out: u64,
    in_seats: u64,
    deepest: f64,
    first: String,
}

impl Tally {
    fn add(&mut self, other: &Tally) {
        self.matches += other.matches;
        self.swimmers += other.swimmers;
        self.swam += other.swam;
        self.inside += other.inside;
        self.over_no_floor += other.over_no_floor;
        self.went_in += other.went_in;
        self.went_out += other.went_out;
        self.in_seats += other.in_seats;
        self.deepest = self.deepest.max(other.deepest);
        if self.first.is_empty() {
            self.first.clone_from(&other.first);
        }
    }
}

fn play(ship: &str, seed: u64, seats: usize) -> Tally {
    let config = bots::config(ship, seed, seats);
    let structure = config.ship.structure.clone().expect("a ship of ours");
    let mut runner = bots::bots_only(&config, None);
    let mut tally = Tally {
        matches: 1,
        ..Tally::default()
    };
    // How far in her side each swam a tick ago; none off a swim on her first piece.
    let mut was: Vec<Option<f64>> = vec![None; seats];
    let mut swam = vec![false; seats];
    let mut caught = vec![false; seats];
    while !runner.is_over() {
        runner.step();
        let tick = runner.tick();
        let sim = &runner.sim;
        let surfaces = sim.surfaces.borrow();
        for (index, player) in sim.state.seats.iter().enumerate() {
            let up = sim.state.up.first().copied().unwrap_or(0);
            if player.body != PlayerBody::Swimming || player.piece != 0 || up != 0 {
                was[index] = None;
                continue;
            }
            let at = player.pos;
            let way = if at.z >= 0.0 { 1 } else { -1 };
            let past = structure.half_breadth(at.x, at.y + CHEST, way) - at.z.abs();
            swam[index] = true;
            tally.swam += 1;
            if past > PAST {
                tally.inside += 1;
                let feet = Vec3::new(at.x, at.y + 0.3, at.z);
                if surfaces.landing(feet, Surfaces::NONE) == Surfaces::NONE {
                    tally.over_no_floor += 1;
                    tally.deepest = tally.deepest.max(past);
                    if !caught[index] {
                        caught[index] = true;
                        tally.in_seats += 1;
                        if tally.first.is_empty() {
                            tally.first =
                                format!("seed {seed} tick {tick} seat {index} at {at:?} {past:.2}");
                        }
                    }
                }
            }
            if let Some(before) = was[index] {
                tally.went_in += u64::from(before <= PAST && past > PAST);
                tally.went_out += u64::from(before > PAST && past <= PAST);
            }
            was[index] = Some(past);
        }
    }
    tally.swimmers = swam.iter().filter(|&&swam| swam).count() as u64;
    tally
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ships = args
        .first()
        .map_or("barque,ferry,steamer,trawler,tug", String::as_str);
    let seeds = args.get(1).map_or("1..32", String::as_str);
    let (from, to) = seeds.split_once("..").expect("seeds as 1..32");
    let (from, to): (u64, u64) = (from.parse().expect("a seed"), to.parse().expect("a seed"));
    let seats: usize = args
        .get(2)
        .map_or(8, |given| given.parse().expect("a count of seats"));
    println!("| ship | matches | swimmers | went in | went out | swim ticks | in her side | of them over no floor | seats over none | deepest m | first |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|");
    for ship in ships.split(',') {
        let next = AtomicU64::new(from);
        let sum = Mutex::new(Tally::default());
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| loop {
                    let seed = next.fetch_add(1, Ordering::Relaxed);
                    if seed > to {
                        break;
                    }
                    let one = play(ship, seed, seats);
                    sum.lock().expect("a tally").add(&one);
                });
            }
        });
        let sum = sum.into_inner().expect("a tally");
        println!(
            "| {ship} | {} | {} | {} | {} | {} | {} | {} | {} | {:.2} | {} |",
            sum.matches,
            sum.swimmers,
            sum.went_in,
            sum.went_out,
            sum.swam,
            sum.inside,
            sum.over_no_floor,
            sum.in_seats,
            sum.deepest,
            sum.first
        );
    }
}
