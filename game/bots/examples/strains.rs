//! Which bots stand before a burst as it strains, and as it goes: `[--ships A,B] [--seeds 1..24]`.

use shoal_jobs::JobPool;
use sim::match_sim::MatchSim;
use sim::room_burst::RoomBurst;
use sim::sim_event::EventKind;
use sim::ticks::Ticks;

const SEATS: usize = 6;
const LONGEST: i32 = 3600 * Ticks::RATE;

#[derive(Clone, Copy, Default)]
struct Met {
    bursts: usize,
    /// Seats before one as it began to strain, and those of them still there as it burst.
    warned: usize,
    stayed: usize,
    /// Seats that came before it while it strained.
    came: usize,
    thrown: usize,
}

fn main() {
    shoal_jobs::give_way();
    let mut ships = "barque,ferry,freighter,steamer,trawler,tug".to_string();
    let (mut from, mut to) = (1u64, 24u64);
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
            _ => panic!("unknown switch {arg}"),
        }
    }

    let threads = std::thread::available_parallelism().map_or(4, |count| count.get() / 2);
    let pool = JobPool::new(threads);
    let seeds: Vec<u64> = (from..=to).collect();
    let mut all = Met::default();
    for ship in ships.split(',') {
        let met = pool.par_map(&seeds, 1, |&seed| play(ship, seed));
        let met = met.into_iter().fold(Met::default(), sum);
        print(ship, &met);
        all = sum(all, met);
    }
    print("all", &all);
}

fn sum(a: Met, b: Met) -> Met {
    Met {
        bursts: a.bursts + b.bursts,
        warned: a.warned + b.warned,
        stayed: a.stayed + b.stayed,
        came: a.came + b.came,
        thrown: a.thrown + b.thrown,
    }
}

fn print(ship: &str, met: &Met) {
    println!(
        "{ship:<10} {:>4} bursts with bots aboard; before one as it strained {:>4}, still as it went {:>4}; came since {:>4}; thrown {:>4}",
        met.bursts, met.warned, met.stayed, met.came, met.thrown
    );
}

fn play(ship: &str, seed: u64) -> Met {
    let mut runner = bots::bots_only(&bots::config(ship, seed, SEATS), None);
    let schedule = std::sync::Arc::clone(&runner.sim.schedule);
    let mut met = Met::default();
    let mut warned: Vec<Vec<i32>> = vec![Vec::new(); schedule.bursts().len()];
    while !runner.is_over() && runner.tick() < LONGEST {
        let tick = runner.tick();
        for (index, burst) in schedule.bursts().iter().enumerate() {
            if tick == burst.warned_at {
                warned[index] = before(&runner.sim, burst);
                met.warned += warned[index].len();
            }
            if tick == burst.at - 1 {
                let there = before(&runner.sim, burst);
                let stayed = there.iter().filter(|seat| warned[index].contains(seat));
                let stayed = stayed.count();
                met.bursts += 1;
                met.stayed += stayed;
                met.came += there.len() - stayed;
            }
        }
        let thrown = |event: &&sim::sim_event::SimEvent| {
            event.kind == EventKind::KnockedDown
                && schedule
                    .bursts()
                    .iter()
                    .any(|burst| burst.at == tick && event.cell == burst.cell())
        };
        met.thrown += runner.step().iter().filter(thrown).count();
    }
    met
}

fn before(sim: &MatchSim, burst: &RoomBurst) -> Vec<i32> {
    let pose = sim.pose().of_piece(burst.piece);
    let structure = sim.schedule.structure_of(burst.piece);
    let rules = &sim.config.rules;
    let seats = sim.state.seats.iter();
    let there = seats.filter(|seat| {
        let thrown = burst.throws(rules, &structure, &pose, seat.pos, rules.body_height);
        !seat.is_out() && seat.piece == burst.piece && thrown.is_some()
    });
    there.map(|seat| seat.seat).collect()
}
