//! Where a match's load goes: her config, her sim, her bots one by one, the first look.
use sim::ai::bot_input_source::BotInputSource;
use sim::ai::bot_profile::BotProfile;
use sim::match_runner::MatchRunner;
use sim::match_sim::MatchSim;
use std::sync::Arc;
use std::time::Instant;

struct PerSeat;
impl sim::spread::Spread for PerSeat {
    fn each(
        &self,
        seats: &mut [sim::spread::SeatSlot],
        work: &(dyn Fn(&mut sim::spread::SeatSlot) + Sync),
    ) {
        let mut said = Vec::new();
        for seat in seats {
            let t = Instant::now();
            work(seat);
            said.push(format!("{:.0}", t.elapsed().as_secs_f64() * 1e3));
        }
        if said.iter().any(|s| s != "0") {
            println!("  seats ms: {}", said.join(" "));
        }
    }
}

struct PoolPerSeat(shoal_jobs::JobPool);
impl sim::spread::Spread for PoolPerSeat {
    fn each(
        &self,
        seats: &mut [sim::spread::SeatSlot],
        work: &(dyn Fn(&mut sim::spread::SeatSlot) + Sync),
    ) {
        let said = std::sync::Mutex::new(vec![0.0; seats.len()]);
        self.0.par_chunks_mut(seats, 1, |i, seat| {
            let t = Instant::now();
            work(&mut seat[0]);
            said.lock().unwrap()[i] = t.elapsed().as_secs_f64() * 1e3;
        });
        let said = said.into_inner().unwrap();
        if said.iter().any(|&s| s > 1.0) {
            println!(
                "  seats ms: {:?}",
                said.iter().map(|s| *s as i32).collect::<Vec<_>>()
            );
        }
    }
}

fn main() {
    shoal_jobs::give_way();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ship = args.first().map_or("titanic", |s| s.as_str());
    let seats: usize = args.get(1).map_or(8, |s| s.parse().unwrap());
    let t = Instant::now();
    let lap = |what: &str, t: &mut Instant| {
        println!("{what:24} {:8.1} ms", t.elapsed().as_secs_f64() * 1e3);
        *t = Instant::now();
    };
    let mut t2 = t;
    let config = bots::config(ship, 1701, seats);
    lap("config", &mut t2);
    let _ = config.schedule();
    lap("  schedule", &mut t2);
    let stock = config.shapes();
    let grid = config.grid();
    lap("  shapes+grid", &mut t2);
    let _ = sim::shape_stock::ShapeStock::deck_of(&stock, &config.ship, &grid);
    lap("  deck surfaces", &mut t2);
    let sim = MatchSim::create(&config);
    lap("sim (rest)", &mut t2);
    let rest = if std::env::var("WARM").is_ok() {
        let rest = sim::shape_warmer::ShapeWarmer::ahead(
            &sim,
            false,
            sim::shape_warmer::ShapeWarmer::AHEAD_TICKS,
        );
        lap("warm ahead", &mut t2);
        rest
    } else {
        None
    };
    let profile = Arc::new(
        BotProfile::for_tier(&config.data_root, &config.bot_tier)
            .unwrap()
            .unwrap(),
    );
    let mut sources: Vec<Box<dyn sim::input_source::InputSource>> = Vec::new();
    for seat in 0..config.seats {
        let floors = BotInputSource::floors_of(&config);
        lap(&format!("floors {seat}"), &mut t2);
        sources.push(Box::new(BotInputSource::new(
            seat,
            Arc::clone(&profile),
            Arc::clone(&config),
            Some(floors),
        )));
        lap(&format!("bot {seat}"), &mut t2);
    }
    let mut runner = MatchRunner::new(sim, sources);
    if std::env::var("POOL").is_ok() {
        let threads: usize = std::env::var("POOL").unwrap().parse().unwrap_or(20);
        runner.set_spread(Arc::new(PoolPerSeat(shoal_jobs::JobPool::new(threads))));
    } else {
        runner.set_spread(Arc::new(PerSeat));
    }
    lap("runner (first look)", &mut t2);
    if let Some(rest) = rest {
        let t = Instant::now();
        let built = rest.warm(None);
        println!(
            "rest: {built} shapes in {:.1} ms (by tick {})",
            t.elapsed().as_secs_f64() * 1e3,
            rest.by()
        );
        rest.take_in();
        t2 = Instant::now();
    }
    for _ in 0..3 {
        runner.step();
        lap(&format!("tick {}", runner.tick()), &mut t2);
    }
    println!("all {:.2} s", t.elapsed().as_secs_f64());
}
