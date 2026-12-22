//! What bursts, by ship (ADR 0311): `--ship NAME [--seeds 1..24] [--pressure off] [--cells on]`.

use std::collections::BTreeMap;

use shoal_jobs::JobPool;
use sim::match_args::{MatchArgs, RunMatch};
use sim::sink_schedule::SinkSchedule;
use sim::sinking::tilted_box::TiltedBox;
use sim::ticks::Ticks;

struct Sunk {
    bursts: Vec<Burst>,
    gone: f64,
    /// Per cell: metres of sea out of it, then into it while mostly dry.
    most: Vec<[f64; 2]>,
}

struct Burst {
    name: String,
    inward: bool,
    head: f64,
    at: f64,
    warned: f64,
    /// Seconds from then until its room is full, or she is gone.
    fills: f64,
}

fn main() {
    shoal_jobs::give_way();
    let mut ship = "freighter".to_string();
    let (mut from, mut to) = (1i64, 24i64);
    let (mut pressed, mut by_cell) = (true, false);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let value = args.next().expect("a value");
        match arg.as_str() {
            "--ship" => ship = value,
            "--pressure" => pressed = value != "off",
            "--cells" => by_cell = value == "on",
            "--seeds" => {
                let (a, b) = value.split_once("..").expect("FROM..TO");
                from = a.parse().expect("a seed");
                to = b.parse().expect("a seed");
            }
            _ => panic!("unknown switch {arg}"),
        }
    }

    let seeds: Vec<i64> = (from..=to).collect();
    let threads = std::thread::available_parallelism().map_or(4, |count| count.get() / 2);
    let sunk = JobPool::new(threads).par_map(&seeds, 1, |&seed| of(&ship, seed, pressed, by_cell));
    if by_cell {
        cells(&ship, &sunk);
        return;
    }

    let mut gone: Vec<f64> = sunk.iter().map(|one| one.gone).collect();
    gone.sort_by(f64::total_cmp);
    let count = sunk.len() as f64;
    let all: Vec<(&Sunk, &Burst)> = sunk
        .iter()
        .flat_map(|one| one.bursts.iter().map(move |burst| (one, burst)))
        .filter(|(one, burst)| burst.at < one.gone)
        .collect();
    let some = sunk
        .iter()
        .filter(|one| one.bursts.iter().any(|burst| burst.at < one.gone))
        .count();
    let inward = all.iter().filter(|(_, burst)| burst.inward).count();
    println!(
        "{ship}: gone at {:.0} s ({:.0} to {:.0}); {:.1} bursts a match, {inward} in and {} out, in {some} of {}",
        gone[gone.len() / 2],
        gone[0],
        gone[gone.len() - 1],
        all.len() as f64 / count,
        all.len() - inward,
        sunk.len()
    );
    let mut named: BTreeMap<&str, Vec<&(&Sunk, &Burst)>> = BTreeMap::new();
    for one in &all {
        named.entry(&one.1.name).or_default().push(one);
    }

    for (name, found) in &named {
        let mean = |of: &dyn Fn(&Sunk, &Burst) -> f64| {
            found.iter().map(|(a, b)| of(a, b)).sum::<f64>() / found.len() as f64
        };
        println!(
            "  {name:<34} {:>3}  at {:>4.0} s, {:>3.0}% of her sinking, warned {:>4.1} s, {:>5.2} m, full in {:>4.0} s",
            found.len(),
            mean(&|_, burst| burst.at),
            100.0 * mean(&|sunk, burst| burst.at / sunk.gone),
            mean(&|_, burst| burst.warned),
            mean(&|_, burst| burst.head),
            mean(&|_, burst| burst.fills),
        );
    }
}

fn cells(ship: &str, sunk: &[Sunk]) {
    let fleet = sim::Fleet::new(&bots::data_root(), None);
    let layout = fleet.layout(ship).expect("her data").expect("her layout");
    let structure = layout.structure.as_ref().expect("her structure");
    for (cell, flood) in structure.cells.iter().enumerate() {
        let most = |way: usize| {
            let mut found: Vec<f64> = sunk.iter().map(|one| one.most[cell][way]).collect();
            found.sort_by(f64::total_cmp);
            (found[found.len() / 2], found[found.len() - 1])
        };
        let (out, inward) = (most(0), most(1));
        println!(
            "{:<28} out {:>5.2} m, {:>5.2} at most; in {:>5.2} m, {:>5.2} at most",
            flood.name, out.0, out.1, inward.0, inward.1
        );
    }
}

fn of(ship: &str, seed: i64, pressed: bool, by_cell: bool) -> Sunk {
    let given = [
        format!("--ship={ship}"),
        format!("--seed={seed}"),
        "--seats=6".into(),
        format!("--data={}", bots::data_root()),
    ];
    let mut problems = Vec::new();
    let config = RunMatch::chosen_config(&MatchArgs::parse(&given), &mut problems)
        .unwrap_or_else(|| panic!("no match: {}", problems.join("; ")));
    if !pressed {
        let mut calm = sim::sinking::SeaPhysics::load_default(&bots::data_root()).expect("a sea");
        calm.pressure = false;
        config.give_sea(calm);
    }

    let schedule = config.schedule();
    let seconds = |tick: i32| f64::from(tick) * Ticks::SECONDS_PER_TICK;
    let gone_tick = if schedule.gone_tick() >= 0 {
        schedule.gone_tick()
    } else {
        schedule.end_tick()
    };
    let bursts = schedule
        .bursts()
        .iter()
        .map(|burst| {
            let structure = schedule.structure_of(burst.piece);
            let cell = structure.cell_named(burst.cell()) as usize;
            let full = (burst.at..gone_tick)
                .step_by(15)
                .find(|&tick| {
                    let pose = schedule.pose_at(tick).of_piece(burst.piece);
                    let top = structure.cells[cell].high.y;
                    pose.levels[cell] >= pose.world_height(burst.opening.centre.with_y(top))
                })
                .unwrap_or(gone_tick);
            Burst {
                name: burst.opening.name.clone(),
                inward: burst.opening.bursts_in(),
                head: burst.head,
                at: seconds(burst.at),
                warned: seconds(burst.at - burst.warned_at),
                fills: seconds(full - burst.at),
            }
        })
        .collect();
    Sunk {
        bursts,
        gone: seconds(gone_tick),
        most: if by_cell {
            most_on(&schedule, &config.sea(), gone_tick)
        } else {
            Vec::new()
        },
    }
}

/// While she is whole.
fn most_on(schedule: &SinkSchedule, sea: &sim::sinking::SeaPhysics, until: i32) -> Vec<[f64; 2]> {
    let structure = schedule.structure_of(0);
    let atmosphere = sea.air_pressure / (sea.sea_density * sea.gravity);
    let mut boxes: Vec<TiltedBox> = structure
        .cells
        .iter()
        .map(|cell| TiltedBox::of(cell, sea))
        .collect();
    let mut most = vec![[0.0f64; 2]; boxes.len()];
    for tick in (0..until).step_by(15) {
        let pose = schedule.pose_at(tick);
        if pose.standing != [0] {
            break;
        }

        let basis = pose.transform.basis;
        let rise = pose.transform.origin.y;
        for (cell, held) in boxes.iter_mut().enumerate() {
            held.turn(basis.x().y, basis.y().y, basis.z().y);
            let water = held.volume(pose.levels[cell] - rise) / held.capacity();
            let over = (-(held.top() + rise)).max(0.0);
            let air = if pose.pockets[cell] > 0.0 {
                pose.pockets[cell] - atmosphere
            } else {
                0.0
            };
            most[cell][0] = most[cell][0].max(air - over);
            if water < 0.6 {
                most[cell][1] = most[cell][1].max(over - air);
            }
        }
    }

    most
}
