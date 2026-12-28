//! A replay checked tick by tick on the CPU, as the soak checks a match (ADR 0054, 0057, 0140).
//! ```sh
//! cargo run --profile play -p bots --example replay_check -- FILE.replay [--seat 0] [--every 1]
//! # WHEN as the game's --at (MM:SS[.s] or seconds) or tick:N; repeatable, or A..B every --every
//! cargo run --profile play -p bots --example replay_check -- FILE.replay --dump-at 01:01.5 [--seat 0]
//! # each seat dumped (all, or --seat) has a shadow bot fed its snapshots, for its intent
//! cargo run --profile play -p bots --example replay_check -- FILE.replay --dump-at 1:00..1:10 --every 0.5 [--no-bots]
//! ```

use bots::checks::{self, clock};
use bots::dump;
use bots::watch::{Watcher, What};
use shoal_jobs::JobPool;
use sim::match_rules::MatchRules;
use sim::match_setup::{MatchSetup, Warm};
use sim::replay_file::ReplayFile;
use sim::replayed::{Replay, ReplayedMatch, Verdict};
use sim::ticks::Ticks;
use std::sync::Arc;

/// The version alone: the game adds its commit.
const BUILD: &str = env!("CARGO_PKG_VERSION");

const MOST_LINES: i32 = 200;

fn main() {
    shoal_jobs::give_way();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = args.first().expect("a replay file");
    let flag = |name: &str, default: i32| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .map_or(default, |v| v.parse().expect("a number"))
    };
    let watched = flag("--seat", 0);
    let given = |name: &str| -> Vec<&String> {
        let at = args.iter().enumerate().filter(|(_, a)| *a == name);
        at.filter_map(|(i, _)| args.get(i + 1)).collect()
    };
    let every = given("--every").last().map_or(Ticks::RATE, |v| {
        dump::moment(v).unwrap_or_else(|why| panic!("--every: {why}"))
    });
    let mut targets: Vec<i32> = given("--dump-at")
        .into_iter()
        .flat_map(|v| dump::moments(v, every).unwrap_or_else(|why| panic!("--dump-at: {why}")))
        .collect();
    targets.sort_unstable();
    targets.dedup();
    let dumping = !targets.is_empty();
    // While dumping, stdout holds the JSON alone.
    macro_rules! say {
        ($($words:tt)*) => {
            if dumping { eprintln!($($words)*) } else { println!($($words)*) }
        };
    }
    let dumped: Vec<i32> = if !given("--seat").is_empty() {
        vec![watched]
    } else {
        Vec::new()
    };

    let bytes = std::fs::read(path).expect("the replay read");
    let file = ReplayFile::from_bytes(&bytes, "").expect("a replay");
    let rules = Arc::new(MatchRules::load(&bots::data_root(), MatchRules::DEFAULT_PATH).unwrap());
    let opened = Replay::open(file.clone(), &rules, BUILD);
    say!(
        "{}: ship={} seed={} seats={} ticks={} ({}) winner={} ended={} playable={}",
        path,
        file.ship,
        file.match_seed,
        file.seats,
        file.ticks,
        clock(file.ticks),
        file.winner,
        file.ended,
        opened.is_ok()
    );
    say!(
        "format {}: recorded by {}, played by {}; {} checkpoints",
        file.format,
        if file.build.is_empty() {
            "an unknown build"
        } else {
            &file.build
        },
        BUILD,
        file.checkpoints.len()
    );
    let replay = opened.unwrap_or_else(|why| {
        say!("not played: {}", why.reason());
        std::process::exit(1)
    });
    let config = Arc::clone(replay.config());
    let shadows = dumping && !args.iter().any(|a| a == "--no-bots");
    let (setup, thoughts) = if shadows {
        #[expect(clippy::redundant_clone, reason = "`dumped` is read again below")]
        let seats: Vec<i32> = if dumped.is_empty() {
            (0..config.seats).collect()
        } else {
            dumped.clone()
        };
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let (setup, thoughts) = dump::shadowed(replay.sources(), &seats);
        let pool = Arc::new(JobPool::new(threads));
        (setup.spread(bots::spread(Some(&pool))), thoughts)
    } else {
        (MatchSetup::given(replay.sources()), Vec::new())
    };
    let (mut replayed, _) = replay.play_on(setup.warm(Warm::Cold));
    // Dumping, played on to the first checkpoint at or past the last moment: it vouches for it.
    let end = match targets.last() {
        Some(&last) => file
            .checkpoints
            .iter()
            .map(|c| c.tick)
            .find(|&t| t >= last)
            .unwrap_or(last)
            .min(replayed.end()),
        None => replayed.end(),
    };
    let mut moments = Vec::new();
    let mut take_moment = |replayed: &ReplayedMatch| {
        if targets.binary_search(&replayed.tick()).is_ok() {
            moments.push(dump::moment_json(replayed.sim(), &dumped, &thoughts));
        }
    };
    take_moment(&replayed);

    let mut watcher = Watcher::new(&config);
    let hull = watcher.hull();
    say!("decks' outline: {:?} .. {:?}", hull.position, hull.end());

    let mut last_key = String::new();
    let mut findings = 0;
    while !replayed.done() && replayed.tick() < end {
        let diverged = replayed.step().diverged;
        take_moment(&replayed);
        if let Some(tick) = diverged {
            say!(
                "!! {} diverged: the digest is not the one recorded (it went wrong within the 10 s before)",
                clock(tick)
            );
        }
        let sim = replayed.sim();
        let tick = sim.state.tick - 1;
        let pose = sim.pose();
        for f in watcher.watch(sim) {
            let line = match &f.what {
                What::OutsideHull { metres, run, place } => {
                    (*run == 1).then(|| format!("grounded {metres:.2} m outside her hull {place}"))
                }
                What::OffFloor { why, place } => Some(format!("off its floor: {why}; {place}")),
                What::EyeInSolid { entered, .. } => {
                    entered.then(|| format!("eye in her solids: {}", f.detail()))
                }
                _ => Some(format!("{}: {}", f.kind().name(), f.detail())),
            };
            if let Some(line) = line.filter(|_| findings < MOST_LINES) {
                findings += 1;
                say!("!! {} seat {} {line}", clock(f.tick), f.seat);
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
        if key != last_key || tick % every == 0 {
            let water = pose.of_piece(p.piece).water_height(p.pos) - p.pos.y;
            say!(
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
    if !watcher.eye_places().is_empty() {
        say!("the eye in her solids, by place (what it stands on -> what its eye is in):");
        for (place, e) in watcher.eye_places() {
            say!(
                "   {place}: {} seat-ticks ({:.1} s), first {} seat {}",
                e.ticks,
                e.ticks as f64 / Ticks::RATE as f64,
                clock(e.first_tick),
                e.first_seat
            );
        }
    }
    say!(
        "ended at {} over={} winner={}",
        clock(replayed.tick()),
        replayed.runner().is_over(),
        replayed.sim().state.winner()
    );
    match replayed.verdict() {
        Verdict::Verified => say!("verified: every checkpoint's digest as recorded"),
        Verdict::Diverged(tick) => say!("diverged at {}{}", clock(tick), replayed.builds()),
        Verdict::Unverified => say!("unverified: a file with no checkpoints (format 1)"),
        Verdict::Holding => say!("unfinished: checkpoints past where the replay stopped"),
    }
    if dumping {
        let digests = match replayed.verdict() {
            Verdict::Verified | Verdict::Holding => {
                format!("as recorded to {}", clock(replayed.tick()))
            }
            Verdict::Diverged(tick) => {
                format!("diverged at {}{}", clock(tick), replayed.builds())
            }
            Verdict::Unverified => "unverified (format 1)".to_owned(),
        };
        let missed: Vec<String> = targets
            .iter()
            .filter(|&&t| t > replayed.tick())
            .map(|t| t.to_string())
            .collect();
        println!(
            "{{\"replay\": {}, \"ship\": {}, \"seed\": {}, \"seats\": {}, \"ticks\": {}, \
             \"length\": {}, \"rate\": {}, \"recorded_by\": {}, \"digests\": {}, \"bots\": {}, \
             \"not_reached\": [{}],\n\"moments\": [\n{}\n]}}",
            dump::text(path),
            dump::text(&file.ship),
            file.match_seed,
            file.seats,
            file.ticks,
            dump::text(&clock(file.ticks)),
            Ticks::RATE,
            dump::text(&file.build),
            dump::text(&digests),
            dump::text(if shadows { "shadowed" } else { "off" }),
            missed.join(", "),
            moments.join(",\n")
        );
    }
}
