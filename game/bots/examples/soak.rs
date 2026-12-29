//! Bots-only matches played out, every tick checked (ADR 0020); a repro is ship, seed and seats.
//! ```sh
//! cargo run --profile play -p bots --example soak -- --quick
//! cargo run --profile play -p bots --example soak -- --ships all --seeds 1..10 --seats 8,64
//! cargo run --profile play -p bots --example soak -- --ships steamer --seeds 3 --seats 8   # one repro
//! cargo run --profile play -p bots --example soak -- --ships steamer --seeds 4 --seats 8 --trace 8600..8700 --trace-seats 6
//! ```
//! ```text
//! --ships a,b|all       the fleet's ships (all)
//! --seeds 1..10|1,4,9   a range is inclusive (1..3)
//! --tier hard           the bots' tier (the match's own, normal); its digests are held to nothing
//! --seats 8,64          (8) under 64 a ship plays at most her own; 64 up is Crowd mode (ADR 0006)
//! --max-seconds N       match time before it is called unended (her sinking's end + 300 s)
//! --threads N           matches at once (hardware threads)
//! --memory-gb N         what the matches playing at once may hold, roughly measured (8)
//! --out DIR             report.md and report.json (soak-out/)
//! --stuck-seconds S     the stuck detector's window (20)
//! --stuck-metres M      the least a seat asking to walk moves in it (0.5)
//! --quick               5 small ships, seeds 1..4, 8 seats: about 10 s
//! --trace FROM..TO      with --trace-seats a,b: each tick's body, place, intent, input to stderr
//! --no-replay           skip playing each match again from its input log
//! --cold                her shapes built by their first readers, on their ticks, not ahead
//! --accept              this run's digests become the baseline's
//! hard: non_finite left_world off_floor outside_hull knockouts unended panic leak replay
//! soft: stuck paces hung treads bobs eye_in_solid thrown lifted shaken (ADR 0054, 0278, 0375, 0409, 0598, 0601). Exits 1 on a hard finding, or CHANGED unless --accept.
//! ```

use bots::checks;
use bots::watch::{EyePlace, Severity, Watcher, What};
use sim::ai::bot_brain::Intent;
use sim::ai::bot_input_source::BotInputSource;
use sim::ai::bot_profile::BotProfile;
use sim::faces::Faces;
use sim::input_frame::InputFrame;
use sim::input_log::InputLog;
use sim::input_source::InputSource;
use sim::match_config::MatchConfig;
use sim::match_runner::MatchRunner;
use sim::match_setup::{MatchSetup, Warm};
use sim::match_sim::MatchSim;
use sim::player_state::PlayerBody;
use sim::player_state::PlayerState;
use sim::replayed::{ReplayedMatch, Verdict};
use sim::ship_pose::ShipPose;
use sim::snapshot_digest::Checkpoint;
use sim::snapshot_field::Snapshot;
use sim::spread::{SeatSlot, Spread};
use sim::surfaces::{ObstacleBody, Surfaces};
use sim::ticks::Ticks;
use sim::transform3d::Transform3D;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use sim::BodyWater;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

struct Options {
    ships: Vec<String>,
    seeds: Vec<u64>,
    seats: Vec<usize>,
    tier: Option<String>,
    /// `None` for her sinking's end and `GRACE_S` more.
    max_seconds: Option<u32>,
    threads: usize,
    /// Between the matches playing at once (`memory_mb` each).
    memory_mb: u64,
    out: PathBuf,
    stuck_seconds: f64,
    stuck_metres: f64,
    /// A line per seat of `trace_seats` (all if empty) each tick between.
    trace: Option<(i32, i32)>,
    trace_seats: Vec<i32>,
    replay: bool,
    /// Her shapes built ahead, as the game builds them (ADR 0084); `--cold` clears it.
    warm: bool,
    accept: bool,
}

/// Seconds past her sinking's end: once she is gone the cold settles the seats left.
const GRACE_S: i32 = 300;

/// Measured MB at a match's most (ADRs 0020, 0084): a liner's crowd 2 GB, most ships tens of MB.
fn memory_mb(ship: &str, seats: usize) -> u64 {
    let (ship_mb, bot_mb) = match ship {
        "titanic" => (750, 25),
        _ => (30, 5),
    };
    ship_mb + bot_mb * seats as u64
}

/// A match just started may not hold its memory yet.
const STARTING: Duration = Duration::from_secs(30);
/// How often a match waiting for the machine's memory looks again.
const AGAIN: Duration = Duration::from_secs(5);

struct Board {
    taken: Vec<bool>,
    held_mb: u64,
    /// Each match's start and `memory_mb`, under `STARTING` ago.
    starting: Vec<(Instant, u64)>,
}

impl Board {
    /// MB the machine can give a match now; the rest of what runs on it needs some too (ADR 0346).
    fn machine_mb(&mut self) -> Option<u64> {
        self.starting.retain(|(at, _)| at.elapsed() < STARTING);
        let spoken_for: u64 = self.starting.iter().map(|(_, mb)| mb).sum();
        Some((shoal_jobs::memory_left()? >> 20).saturating_sub(spoken_for))
    }

    /// Whether a match of `need` MB may start beside those playing; alone, it always may.
    fn fits(&self, need: u64, within: u64, machine: Option<u64>) -> bool {
        let kept = (10 * need).min(5 * 1024);
        self.held_mb == 0
            || (self.held_mb + need <= within && machine.is_none_or(|left| left >= need + kept))
    }
}

/// `data/ships` less its test-only ships, such as flat_deck.
fn every_ship() -> Vec<String> {
    sim::fleet::Fleet::new(&bots::data_root(), None).names()
}

fn numbers(text: &str) -> Vec<u64> {
    let mut all = Vec::new();
    for part in text.split(',').filter(|p| !p.is_empty()) {
        if let Some((a, b)) = part.split_once("..") {
            let a: u64 = a.parse().expect("--seeds a..b");
            let b: u64 = b.trim_start_matches('=').parse().expect("--seeds a..b");
            all.extend(a..=b);
        } else {
            all.push(
                part.parse()
                    .unwrap_or_else(|_| panic!("not a number: {part}")),
            );
        }
    }
    all
}

fn options() -> Options {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let hardware = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut o = Options {
        ships: every_ship(),
        seeds: (1..=3).collect(),
        seats: vec![8],
        tier: None,
        max_seconds: None,
        threads: hardware,
        memory_mb: 8 * 1024,
        out: PathBuf::from("soak-out"),
        stuck_seconds: 20.0,
        stuck_metres: 0.5,
        trace: None,
        trace_seats: Vec::new(),
        replay: true,
        warm: true,
        accept: false,
    };
    if args.iter().any(|a| a == "--quick") {
        o.ships = ["barque", "ferry", "steamer", "trawler", "tug"]
            .map(str::to_owned)
            .to_vec();
        o.seeds = (1..=4).collect();
    }
    let mut i = 0;
    while i < args.len() {
        let value = || {
            args.get(i + 1)
                .unwrap_or_else(|| panic!("{} wants a value", args[i]))
                .clone()
        };
        match args[i].as_str() {
            "--quick" => {
                i += 1;
                continue;
            }
            "--no-replay" | "--accept" | "--cold" => {
                o.replay &= args[i] != "--no-replay";
                o.warm &= args[i] != "--cold";
                o.accept |= args[i] == "--accept";
                i += 1;
                continue;
            }
            "--ships" => {
                let v = value();
                o.ships = if v == "all" {
                    every_ship()
                } else {
                    v.split(',').map(str::to_owned).collect()
                };
            }
            "--seeds" => o.seeds = numbers(&value()),
            "--tier" => o.tier = Some(value()),
            "--seats" => o.seats = numbers(&value()).into_iter().map(|n| n as usize).collect(),
            "--max-seconds" => o.max_seconds = Some(value().parse().expect("--max-seconds N")),
            "--trace" => {
                let v = numbers(&value());
                o.trace = Some((v[0] as i32, *v.last().unwrap() as i32));
            }
            "--trace-seats" => {
                o.trace_seats = numbers(&value()).into_iter().map(|n| n as i32).collect();
            }
            "--threads" => o.threads = value().parse::<usize>().expect("--threads N").max(1),
            "--memory-gb" => {
                o.memory_mb = (value().parse::<f64>().expect("--memory-gb N") * 1024.0) as u64;
            }
            "--out" => o.out = PathBuf::from(value()),
            "--stuck-seconds" => o.stuck_seconds = value().parse().expect("--stuck-seconds S"),
            "--stuck-metres" => o.stuck_metres = value().parse().expect("--stuck-metres M"),
            "-h" | "--help" => {
                println!(
                    "{}",
                    include_str!("soak.rs")
                        .lines()
                        .take_while(|l| l.starts_with("//!"))
                        .map(|l| l.trim_start_matches("//!").trim_start())
                        .collect::<Vec<_>>()
                        .join("\n")
                );
                std::process::exit(0);
            }
            other => panic!("unknown option {other} (see --help)"),
        }
        i += 2;
    }
    o
}

#[derive(Clone, Copy, Default)]
struct Seen {
    does: Intent,
    target: i32,
    walking: bool,
    stick: (i32, i32),
    buttons: i32,
    goal: i32,
    climbing: bool,
    wading: bool,
    leg: Option<([f64; 3], i32)>,
}

struct Probe {
    bot: BotInputSource,
    seat: usize,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl InputSource for Probe {
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        let frame = self.bot.next_frame(tick);
        let (stick, buttons) = frame
            .as_ref()
            .map_or(((0, 0), 0), |f| ((f.move_.x, f.move_.y), f.buttons));
        let (goal, climbing, wading, leg) = self.bot.brain.routed();
        self.seen.lock().unwrap()[self.seat] = Seen {
            does: self.bot.brain.does,
            target: self.bot.brain.target,
            walking: stick != (0, 0),
            stick,
            buttons,
            goal,
            climbing,
            wading,
            leg: leg.map(|(entry, zone)| ([entry.x, entry.y, entry.z], zone)),
        };
        frame
    }

    fn observe(&mut self, snapshot: &Arc<Snapshot>, pose: &Arc<ShipPose>) {
        self.bot.observe(snapshot, pose);
    }

    fn weight(&self) -> u32 {
        self.bot.weight()
    }
}

/// The seats in turn, as `InOrder`, timed: `frames` the step's first round, `shown` its second.
#[derive(Clone, Copy, Default)]
struct Spent {
    rounds: u32,
    frames: f64,
    shown: f64,
    slowest: f64,
    seat: i32,
    frames_grew: i64,
    shown_grew: i64,
}

#[derive(Default)]
struct Timed {
    spent: Mutex<Spent>,
}

impl Spread for Timed {
    fn each(&self, seats: &mut [SeatSlot], work: &(dyn Fn(&mut SeatSlot) + Sync)) {
        let mut spent = self.spent.lock().unwrap();
        let mut round = 0.0;
        let held = live_bytes();
        for (i, seat) in seats.iter_mut().enumerate() {
            let t = Ran::start();
            work(seat);
            let ms = t.ms().0;
            round += ms;
            if ms > spent.slowest {
                spent.slowest = ms;
                spent.seat = i as i32;
            }
        }
        let grown = live_bytes() - held;
        if spent.rounds == 0 {
            spent.frames += round;
            spent.frames_grew += grown;
        } else {
            spent.shown += round;
            spent.shown_grew += grown;
        }
        spent.rounds += 1;
    }
}

/// Its own time, not the wall's: beside other builds a thread loses its core 10 to 30 ms at once.
#[cfg(windows)]
fn thread_cycles() -> Option<u64> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThread() -> *mut std::ffi::c_void;
        fn QueryThreadCycleTime(thread: *mut std::ffi::c_void, cycles: *mut u64) -> i32;
    }
    let mut cycles = 0;
    // SAFETY: takes nothing; its pseudo-handle is always valid on this thread and never closed.
    let thread = unsafe { GetCurrentThread() };
    // SAFETY: `QueryThreadCycleTime` writes one `u64` through a pointer to a live one.
    let counted = unsafe { QueryThreadCycleTime(thread, &mut cycles) };
    (counted != 0).then_some(cycles)
}

/// Nanoseconds standing for cycles.
#[cfg(target_os = "linux")]
fn thread_cycles() -> Option<u64> {
    #[repr(C)]
    struct Timespec {
        seconds: i64,
        nanos: i64,
    }
    extern "C" {
        fn clock_gettime(clock: i32, time: *mut Timespec) -> i32;
    }
    /// Linux's `CLOCK_THREAD_CPUTIME_ID`.
    const THREAD_CPU: i32 = 3;
    let mut time = Timespec {
        seconds: 0,
        nanos: 0,
    };
    // SAFETY: writes one `timespec` (two 64-bit fields on 64-bit Linux) through a live pointer.
    let failed = unsafe { clock_gettime(THREAD_CPU, &mut time) };
    (failed == 0).then(|| time.seconds as u64 * 1_000_000_000 + time.nanos as u64)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn thread_cycles() -> Option<u64> {
    None
}

/// The most of a few short spins, since one the system broke into counts fewer.
fn cycles_per_ms() -> f64 {
    static RATE: OnceLock<f64> = OnceLock::new();
    *RATE.get_or_init(|| {
        if thread_cycles().is_none() {
            return 1.0;
        }
        let spin = || {
            let (from, t) = (thread_cycles().unwrap_or(0), Instant::now());
            while t.elapsed().as_micros() < 2000 {
                std::hint::spin_loop();
            }
            let ran = thread_cycles().unwrap_or(0).saturating_sub(from);
            ran as f64 / (t.elapsed().as_secs_f64() * 1e3)
        };
        (0..8).map(|_| spin()).fold(1.0, f64::max)
    })
}

struct Ran {
    cycles: Option<u64>,
    wall: Instant,
}

impl Ran {
    fn start() -> Self {
        Ran {
            cycles: thread_cycles(),
            wall: Instant::now(),
        }
    }

    /// What the thread ran (the wall's where the system does not count it), and the wall's.
    fn ms(&self) -> (f64, f64) {
        let wall = self.wall.elapsed().as_secs_f64() * 1e3;
        let ran = match (self.cycles, thread_cycles()) {
            (Some(from), Some(to)) => (to.saturating_sub(from) as f64 / cycles_per_ms()).min(wall),
            _ => wall,
        };
        (ran, wall)
    }
}

/// Bytes held per thread: a match lives and dies on one thread, so its count is the match's.
struct Counting;

thread_local! {
    static LIVE: std::cell::Cell<i64> = const { std::cell::Cell::new(0) };
}

fn count(bytes: i64) {
    let _ = LIVE.try_with(|live| live.set(live.get() + bytes));
}

fn live_bytes() -> i64 {
    LIVE.try_with(|live| live.get()).unwrap_or(0)
}

// SAFETY: every call passed on to the system allocator as it came; counting never allocates.
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        // SAFETY: the caller's layout, passed on unchanged.
        let made = unsafe { std::alloc::System.alloc(layout) };
        if !made.is_null() {
            count(layout.size() as i64);
        }
        made
    }

    unsafe fn alloc_zeroed(&self, layout: std::alloc::Layout) -> *mut u8 {
        // SAFETY: the caller's layout, passed on unchanged.
        let made = unsafe { std::alloc::System.alloc_zeroed(layout) };
        if !made.is_null() {
            count(layout.size() as i64);
        }
        made
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: std::alloc::Layout) {
        // SAFETY: the caller's pointer and layout, passed on unchanged.
        unsafe { std::alloc::System.dealloc(at, layout) };
        count(-(layout.size() as i64));
    }

    unsafe fn realloc(&self, at: *mut u8, layout: std::alloc::Layout, size: usize) -> *mut u8 {
        // SAFETY: the caller's pointer, layout and size, passed on unchanged.
        let made = unsafe { std::alloc::System.realloc(at, layout, size) };
        if !made.is_null() {
            count(size as i64 - layout.size() as i64);
        }
        made
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[derive(Clone)]
struct Finding {
    kind: &'static str,
    hard: bool,
    tick: i32,
    seat: i32,
    detail: String,
}

const KEPT_PER_KIND: usize = 12;
/// Metres a body is moved in a tick beyond its own speed, from which it is thrown (ADR 0271).
const THROWN: f64 = 0.2;

#[derive(Default)]
struct Findings {
    counts: BTreeMap<&'static str, (bool, usize)>,
    kept: Vec<Finding>,
    /// Every seat thrown by its sort, the kept and the rest: the kept are a match's first twelve.
    thrown: BTreeMap<&'static str, usize>,
    /// The same, of those moved up or down in a tick by more than a step.
    lifted: BTreeMap<String, usize>,
}

/// Metres from the nearest seat under which a seat thrown may be a crush's doing, not hers.
const CRUSH: f64 = 1.2;

fn thrown_sort(near: f64, was: PlayerBody, is: PlayerBody) -> &'static str {
    let swam = (was == PlayerBody::Swimming, is == PlayerBody::Swimming);
    let on_feet = was == PlayerBody::Grounded && is == PlayerBody::Grounded;
    match (near >= CRUSH, swam, on_feet) {
        (true, (true, true), _) => "alone swimming",
        (true, (false, false), true) => "alone on its feet",
        (true, (false, false), false) => "alone off its feet",
        (true, _, _) => "alone into or out of a swim",
        (false, (true, true), _) => "by a seat swimming",
        (false, (false, false), true) => "by a seat on its feet",
        (false, (false, false), false) => "by a seat off its feet",
        (false, _, _) => "by a seat into or out of a swim",
    }
}

impl Findings {
    fn add(&mut self, f: Finding) {
        let entry = self.counts.entry(f.kind).or_insert((f.hard, 0));
        entry.1 += 1;
        if entry.1 <= KEPT_PER_KIND {
            self.kept.push(f);
        }
    }

    fn hard(&self) -> usize {
        self.counts
            .values()
            .filter(|(hard, _)| *hard)
            .map(|(_, n)| n)
            .sum()
    }
}

struct Outcome {
    ship: String,
    seed: u64,
    /// `seats` played can be fewer, on a ship that takes fewer.
    asked: usize,
    seats: usize,
    skipped: Option<String>,
    ticks: i32,
    over: bool,
    winner: i32,
    left: i32,
    panic: Option<String>,
    findings: Findings,
    digest: String,
    load_s: f64,
    wall_s: f64,
    tick_ms: (f64, f64, f64),
    worst: Vec<Slow>,
    /// -1 for never.
    sunk_s: i32,
    memory: Memory,
    /// By `EyeHit::place`.
    eyes: BTreeMap<String, EyePlace>,
    /// As a replay keeps the input log (ADR 0062).
    log_bytes: usize,
    replay_s: f64,
    /// How many of each kind of event the match had.
    events: BTreeMap<String, u32>,
}

/// Bytes its thread held; the bots free the step's snapshots, so their share can go below nought.
#[derive(Clone, Copy, Default)]
struct Memory {
    loaded: i64,
    peak: i64,
    end: i64,
    sim_grew: i64,
    frames_grew: i64,
    shown_grew: i64,
    kept: i64,
}

/// Held once a match is dropped, a leak: the outcome's own few strings are well under a MB.
const LEAK_BYTES: i64 = 4 << 20;

fn mb(bytes: i64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

impl Memory {
    fn text(&self) -> String {
        format!(
            "memory {:.0} MB loaded, {:.0} at most, {:.2} kept after",
            mb(self.loaded),
            mb(self.peak),
            mb(self.kept)
        )
    }

    fn json(&self) -> String {
        format!(
            "{{\"loaded_mb\": {:.2}, \"peak_mb\": {:.2}, \"end_mb\": {:.2}, \"sim_grew_mb\": {:.2}, \"frames_grew_mb\": {:.2}, \"shown_grew_mb\": {:.2}, \"kept_mb\": {:.3}}}",
            mb(self.loaded),
            mb(self.peak),
            mb(self.end),
            mb(self.sim_grew),
            mb(self.frames_grew),
            mb(self.shown_grew),
            mb(self.kept)
        )
    }
}

const WORST_KEPT: usize = 3;

/// `ms` what its thread ran (`Ran`), `wall_ms` the wall's.
#[derive(Clone)]
struct Slow {
    tick: i32,
    ms: f64,
    wall_ms: f64,
    frames_ms: f64,
    shown_ms: f64,
    seat: i32,
    seat_ms: f64,
    events: String,
}

impl Slow {
    fn text(&self) -> String {
        format!(
            "{:.1} ms ({:.1} by the wall; sim {:.1}, bots' frames {:.1}, bots shown the snapshot {:.1}; slowest seat {} {:.1} ms; events [{}])",
            self.ms,
            self.wall_ms,
            self.ms - self.frames_ms - self.shown_ms,
            self.frames_ms,
            self.shown_ms,
            self.seat,
            self.seat_ms,
            self.events
        )
    }
}

fn cap_text(o: &Options) -> String {
    match o.max_seconds {
        Some(s) => format!("{s} s"),
        None => format!("her sinking's end + {GRACE_S} s"),
    }
}

impl Outcome {
    fn repro(&self) -> String {
        format!("ship={} seed={} seats={}", self.ship, self.seed, self.seats)
    }
}

const SHAKEN_TICKS: i32 = 60;
/// Ways a seat turns back in `SHAKEN_TICKS`, each by `SHAKEN_BY` metres or more, that shake it.
const SHAKEN_TURNS: i32 = 6;
const SHAKEN_BY: f64 = 0.05;

/// How a seat pressing one way goes back and forth along it.
#[derive(Clone, Default)]
struct Shake {
    way: Vec2,
    ticks: i32,
    along: f64,
    far: f64,
    back: bool,
    turns: i32,
}

impl Shake {
    /// `moved` across its floor in a tick, pressing `wish`. True once in each window it shakes.
    fn took(&mut self, moved: Vec2, wish: Vec2) -> bool {
        let wish = wish.normalized();
        if self.ticks == SHAKEN_TICKS || wish.dot(self.way) < 0.9 {
            *self = Shake {
                way: wish,
                ..Shake::default()
            };
        }
        if wish == Vec2::ZERO {
            return false;
        }

        self.ticks += 1;
        self.along += moved.dot(self.way);
        let sign = if self.back { -1.0 } else { 1.0 };
        self.far = sign * (self.far * sign).max(self.along * sign);
        if (self.far - self.along).abs() < SHAKEN_BY {
            return false;
        }

        self.back = !self.back;
        self.far = self.along;
        self.turns += 1;
        self.turns == SHAKEN_TURNS
    }
}

/// Back into the water: the ticks it stood, how deep, and how far from where it came out.
#[derive(Clone)]
struct Dip {
    tick: i32,
    stood: i32,
    depth: f64,
    walked: f64,
}

impl Dip {
    fn told(&self) -> String {
        format!("{}t {:.1}m {:.2}", self.stood, self.walked, self.depth)
    }
}

/// While a seat keeps within so many metres of where it opened: what it asked for meanwhile.
#[derive(Clone)]
struct Window {
    anchor: Vec2,
    anchor_piece: i32,
    since: i32,
    asked: i32,
    grounded: i32,
    /// Ticks steeper than a body grips (SeatRules): it slides, then walks only along its corner.
    steep: i32,
    intents: [i32; Intent::COUNT as usize],
}

/// A seat's tick, as its windows are told it.
struct Stand {
    at: Vec2,
    piece: i32,
    tick: i32,
    asks: bool,
    grounded: bool,
    steep: bool,
    does: Intent,
    /// It took a bonus at its feet: what it walked for, though it went nowhere (ADR 0601).
    took: bool,
}

impl Window {
    fn new() -> Self {
        Window {
            anchor: Vec2::new(f64::NAN, f64::NAN),
            anchor_piece: -1,
            since: 0,
            asked: 0,
            grounded: 0,
            steep: 0,
            intents: [0; Intent::COUNT as usize],
        }
    }

    fn reopen(&mut self, stand: &Stand) {
        *self = Window {
            anchor: stand.at,
            anchor_piece: stand.piece,
            since: stand.tick,
            ..Window::new()
        };
    }

    /// Asked to walk most of `ticks` on its feet and never `metres` off: what is told of it.
    fn holds(&mut self, stand: &Stand, metres: f64, ticks: i32) -> Option<String> {
        let moved = (stand.at - self.anchor).length();
        // A window not yet opened has a NaN anchor: NaN is never under the metres.
        let within = moved.partial_cmp(&metres) == Some(std::cmp::Ordering::Less);
        if stand.piece != self.anchor_piece || !within || stand.took {
            self.reopen(stand);
            return None;
        }

        self.asked += i32::from(stand.asks);
        self.grounded += i32::from(stand.grounded);
        self.steep += i32::from(stand.steep);
        self.intents[stand.does as usize] += 1;
        let span = stand.tick - self.since;
        if span < ticks {
            return None;
        }

        // Most of the window asking, on its feet, on a floor it grips: steeper may pin it.
        let held = self.asked * 2 > span && self.grounded * 2 > span && self.steep * 2 <= span;
        let told = held.then(|| {
            let mut intents: Vec<(usize, i32)> = self.intents.into_iter().enumerate().collect();
            intents.retain(|(_, n)| *n > 0);
            intents.sort_by_key(|(i, n)| (std::cmp::Reverse(*n), *i));
            let intents: Vec<String> = intents
                .iter()
                .map(|(i, n)| format!("{}:{}", intent_name(*i), n))
                .collect();
            format!(
                "moved {moved:.2} m in {:.0} s, asked to walk {}% of it; does={:?} intents=[{}]",
                Ticks::to_seconds(span),
                self.asked * 100 / span.max(1),
                stand.does,
                intents.join(",")
            )
        });
        self.reopen(stand);
        told
    }
}

/// Per seat, its windows carried from tick to tick.
#[derive(Clone)]
struct Watch {
    shake: Shake,
    stuck: Window,
    paces: Window,
    carried: usize,
    /// Ticks on end hung by its hands with a dry floor under its feet.
    hung: i32,
    /// Where its strokes last got it anywhere, the ticks since, and those it swam on in.
    swam_to: Vec2,
    swims: i32,
    strokes: i32,
    /// The times nobody shoved it into the water, the last BOBS of them.
    dips: Vec<Dip>,
    /// When and where it last swam.
    wet_at: i32,
    out_at: Vec2,
    /// Where it stood a tick ago: its place, speed, piece, frame, body and whether it climbed.
    last: Option<(Vec3, Vec3, i32, i32, PlayerBody, bool)>,
}

impl Watch {
    fn new() -> Self {
        Watch {
            shake: Shake::default(),
            stuck: Window::new(),
            paces: Window::new(),
            carried: 0,
            hung: 0,
            swam_to: Vec2::new(f64::NAN, f64::NAN),
            swims: 0,
            strokes: 0,
            dips: Vec::new(),
            wet_at: 0,
            out_at: Vec2::ZERO,
            last: None,
        }
    }
}

const HUNG_SECONDS: i32 = 6;

/// To and fro round one place this long, never as many metres off it (ADR 0601).
const PACES_SECONDS: i32 = 40;
const PACES_METRES: f64 = 1.5;

/// Seconds a swimmer presses on and gets under the stuck metres; a whole cold meter is 8.
const TREADS_SECONDS: i32 = 4;

/// Into the water of itself this often within so many seconds.
const BOBS: usize = 4;
const BOBS_SECONDS: i32 = 20;

fn hangs_over_a_dry_floor(sim: &MatchSim, pose: &Arc<ShipPose>, p: &PlayerState) -> bool {
    if !p.is_hanging() || p.is_climbing() || p.body != PlayerBody::Airborne {
        return false;
    }

    // As it falls: on her side, the floor under it is a wall of hers.
    let up = sim.state.up.get(p.piece as usize).copied().unwrap_or(0);
    let feet = Faces::to_frame(up) * p.pos;
    let mut faces = sim.faces.borrow_mut();
    let surfaces = faces.surfaces(up, None);
    let framed = faces.framed(&pose.of_piece(p.piece), up);
    let surfaces = surfaces.borrow();
    let under = surfaces.landing(feet, Surfaces::NONE);
    under != Surfaces::NONE && framed.water_height(feet) < surfaces.height_at(under, feet)
}

/// Degrees, of the floors a seat stands on in its frame, as Faces.Framed reads the pose.
fn slope_of(pose: &Arc<ShipPose>, piece: i32, up: i32) -> f64 {
    let pose = pose.of_piece(piece);
    let framed = pose.transform * Transform3D::new(Faces::to_ship(up), Vec3::ZERO);
    Vec3::UP.angle_to(framed.basis * Vec3::UP).to_degrees()
}

struct Checker {
    watcher: Watcher,
    stuck_ticks: i32,
    stuck_metres: f64,
    max_ticks: i32,
    watch: Vec<Watch>,
}

fn intent_name(i: usize) -> String {
    format!("{:?}", Intent::from_i32(i as i32).unwrap_or_default())
}

impl Checker {
    fn new(config: &MatchConfig, stuck_seconds: f64, stuck_metres: f64, max_ticks: i32) -> Self {
        Checker {
            watcher: Watcher::new(config),
            stuck_ticks: (stuck_seconds * Ticks::RATE as f64).round() as i32,
            stuck_metres,
            max_ticks,
            watch: vec![Watch::new(); config.seats as usize],
        }
    }

    fn check(&mut self, runner: &MatchRunner, seen: &[Seen], out: &mut Findings) {
        let sim = &runner.sim;
        let state = &sim.state;
        let tick = state.tick - 1; // the tick just stepped
        for f in self.watcher.watch(sim) {
            // The eye in her solids: once a match a place, every tick counted by place.
            if let What::EyeInSolid {
                first_here: false, ..
            } = f.what
            {
                continue;
            }
            out.add(Finding {
                kind: f.kind().name(),
                hard: f.severity() == Severity::Hard,
                tick: f.tick,
                seat: f.seat,
                detail: f.detail(),
            });
        }

        let pose = sim.pose();
        let rules = &sim.config.rules;
        let nearest = |p: &PlayerState| {
            let others = state.seats.iter();
            others
                .filter(|o| o.seat != p.seat && o.piece == p.piece)
                .map(|o| o.pos.distance_to(p.pos))
                .fold(f64::INFINITY, f64::min)
        };
        for (i, p) in state.seats.iter().enumerate() {
            if !self.watcher.in_play(sim, p) {
                self.watch[i].last = None;
                continue;
            }
            let w = &mut self.watch[i];
            let seat = p.seat;
            let grounded = p.body == PlayerBody::Grounded;
            let frame = state.up.get(p.piece as usize).copied().unwrap_or(0);
            let climbs = p.climb_left > 0;
            let before = w
                .last
                .replace((p.pos, p.vel, p.piece, frame, p.body, climbs));
            if let Some((was, speed, piece, up, body, climbed)) = before {
                // Across the floor it stands by: on her side, her decks' across is its up and down.
                let turn = Faces::to_frame(frame);
                let across = |by: Vec3| {
                    let by = turn * by;
                    Vec2::new(by.x, by.z)
                };
                // Beyond the speed it had or the speed it has: a shove gives its own after the move.
                let beyond = |speed: Vec3| {
                    let way = speed * Ticks::SECONDS_PER_TICK;
                    checks::beyond_its_way(across(p.pos - was), across(way))
                };
                // A climb strides at a walk, its last tick too, with no speed said.
                let stride = match climbs || climbed {
                    true => rules.walk_speed * Ticks::SECONDS_PER_TICK,
                    false => 0.0,
                };
                let thrown = beyond(speed).min(beyond(p.vel)) - stride;
                // A hit-stop holds it with its speed kept.
                let moved = !p.is_frozen();
                let rise = (turn * (p.pos - was)).y;
                let beyond_up = |speed: Vec3| {
                    let way = (turn * speed).y * Ticks::SECONDS_PER_TICK;
                    (rise - rise.clamp(way.min(0.0), way.max(0.0))).abs()
                };
                // Shoved up or down a stair, its feet rise as far as they go across, with no rise said.
                let stair = match grounded && body == PlayerBody::Grounded {
                    true => across(p.pos - was).length(),
                    false => 0.0,
                };
                let lifted = beyond_up(speed).min(beyond_up(p.vel)) - stair;
                let stands = piece == p.piece && up == frame && moved && !climbs && !climbed;
                let wish = match stands && !p.is_staggered() && !p.is_hanging() {
                    true => p.last_move.to_vec2(),
                    false => Vec2::ZERO,
                };
                if w.shake.took(across(p.pos - was), wish) {
                    let near = nearest(p);
                    let way = w.shake.way;
                    out.add(Finding {
                        kind: "shaken",
                        hard: false,
                        tick,
                        seat,
                        detail: format!(
                            "back and forth {SHAKEN_TURNS} times in {} ticks pressing ({:.2}, {:.2}); {body:?}, \
                             nearest seat {near:.2} m, frame {frame}; {}",
                            w.shake.ticks,
                            way.x,
                            way.y,
                            checks::place(&sim.config, p)
                        ),
                    });
                }
                if stands && lifted > rules.step_height + 0.01 {
                    let near = nearest(p);
                    let way = if rise > 0.0 { "up" } else { "down" };
                    *out.lifted
                        .entry(format!("{way}, {}", thrown_sort(near, body, p.body)))
                        .or_default() += 1;
                    out.add(Finding {
                        kind: "lifted",
                        hard: false,
                        tick,
                        seat,
                        detail: format!(
                            "{lifted:.2} m {way} beyond its speed; {body:?} to {:?}, nearest seat {near:.2} m; \
                             rising {:.1} m/s, {:.1} m/s before; from ({:.2},{:.2},{:.2}); {}",
                            p.body,
                            (turn * p.vel).y,
                            (turn * speed).y,
                            was.x,
                            was.y,
                            was.z,
                            checks::place(&sim.config, p)
                        ),
                    });
                }
                if piece == p.piece && up == frame && moved && thrown > THROWN {
                    let near = nearest(p);
                    *out.thrown
                        .entry(thrown_sort(near, body, p.body))
                        .or_default() += 1;
                    let water = |at: Vec3| {
                        let surfaces = sim.surfaces.borrow();
                        let over = BodyWater::height(&surfaces, rules, &pose, at) - at.y;
                        match BodyWater::wet(&surfaces, rules, &pose, at) {
                            true => format!("{over:.2} m"),
                            false => format!("{over:.2} m but out of it"),
                        }
                    };
                    out.add(Finding {
                        kind: "thrown",
                        hard: false,
                        tick,
                        seat,
                        detail: format!(
                            "{thrown:.2} m beyond its speed; {body:?} to {:?}, nearest seat {near:.2} m; \
                             going {:.1} m/s, {:.1} m/s before; \
                             water {} over its feet, {} before at ({:.2},{:.2},{:.2}); \
                             swims over {:.2} m, {:.2} m before, {:.2} m where it was going; {}",
                            p.body,
                            Vec2::new(p.vel.x, p.vel.z).length(),
                            Vec2::new(speed.x, speed.z).length(),
                            water(p.pos),
                            water(was),
                            was.x,
                            was.y,
                            was.z,
                            sim.swum_over(p.pos),
                            sim.swum_over(was),
                            sim.swum_over(was + speed * Ticks::SECONDS_PER_TICK),
                            checks::place(&sim.config, p)
                        ),
                    });
                }
            }

            w.hung = if hangs_over_a_dry_floor(sim, &pose, p) {
                w.hung + 1
            } else {
                0
            };
            if w.hung == HUNG_SECONDS * Ticks::RATE {
                out.add(Finding {
                    kind: "hung",
                    hard: false,
                    tick,
                    seat,
                    detail: format!(
                        "by its hands {HUNG_SECONDS} s over a dry floor; does={:?} {}",
                        seen[i].does,
                        checks::place(&sim.config, p)
                    ),
                });
            }

            let at = Vec2::new(p.pos.x, p.pos.z);
            let swims = p.body == PlayerBody::Swimming && !climbs;
            let gets_on = (at - w.swam_to).length() >= self.stuck_metres;
            if !swims || gets_on || w.swims == 0 {
                w.swam_to = at;
                w.swims = i32::from(swims);
                w.strokes = 0;
            } else {
                w.swims += 1;
                w.strokes += i32::from(seen[i].walking);
                if w.swims == TREADS_SECONDS * Ticks::RATE && w.strokes * 2 > w.swims {
                    out.add(Finding {
                        kind: "treads",
                        hard: false,
                        tick,
                        seat,
                        detail: format!(
                            "swims on {TREADS_SECONDS} s and gets nowhere; {}",
                            checks::place(&sim.config, p)
                        ),
                    });
                }
            }

            let shoved = p.last_hit_by >= 0
                && tick - p.last_hit_at < Ticks::from_seconds(rules.credit_window);
            let dips = before.is_some_and(|(_, _, _, _, was, _)| was != PlayerBody::Swimming);
            // Too steep to stand on, a deck slides back in whoever climbs onto it.
            let up = state.up.get(p.piece as usize).copied().unwrap_or(0);
            let steep = slope_of(&pose, p.piece, up);
            let wet = p.body == PlayerBody::Swimming;
            if wet && dips && !shoved && steep < rules.stand_limit_deg {
                let dip = Dip {
                    tick,
                    stood: tick - w.wet_at,
                    depth: pose.of_piece(p.piece).water_height(p.pos) - p.pos.y,
                    walked: (at - w.out_at).length(),
                };
                w.dips.push(dip);
                w.dips
                    .retain(|dip| tick - dip.tick < BOBS_SECONDS * Ticks::RATE);
                if w.dips.len() == BOBS {
                    let told: Vec<String> = w.dips.drain(..).map(|dip| dip.told()).collect();
                    out.add(Finding {
                        kind: "bobs",
                        hard: false,
                        tick,
                        seat,
                        detail: format!(
                            "into the water {BOBS} times in {BOBS_SECONDS} s, nobody shoving; does={:?} [{}] on {:.0} deg; {}",
                            seen[i].does,
                            told.join(", "),
                            steep,
                            checks::place(&sim.config, p)
                        ),
                    });
                }
            }

            if wet {
                w.wet_at = tick;
                w.out_at = at;
            }

            let up = state.up.get(p.piece as usize).copied().unwrap_or(0);
            let depth = pose.of_piece(p.piece).water_height(p.pos) - p.pos.y;
            let grip = rules.wet_angle(rules.grip_angle_deg, depth.max(0.0));
            let stand = Stand {
                at,
                piece: p.piece,
                tick,
                asks: seen[i].walking,
                grounded,
                steep: slope_of(&pose, p.piece, up) > grip,
                does: seen[i].does,
                took: p.bonuses.len() > w.carried,
            };
            w.carried = p.bonuses.len();
            let stuck = w.stuck.holds(&stand, self.stuck_metres, self.stuck_ticks);
            let paces = w
                .paces
                .holds(&stand, PACES_METRES, PACES_SECONDS * Ticks::RATE);
            for (kind, told) in [("stuck", stuck), ("paces", paces)] {
                let Some(told) = told else {
                    continue;
                };
                out.add(Finding {
                    kind,
                    hard: false,
                    tick,
                    seat,
                    detail: format!(
                        "{told} target={}; {:?} {}",
                        seen[i].target,
                        p.body,
                        checks::place(&sim.config, p)
                    ),
                });
            }
        }
    }

    fn finish(&self, runner: &MatchRunner, out: &mut Findings) {
        if !runner.is_over() {
            out.add(Finding {
                kind: "unended",
                hard: true,
                tick: runner.tick(),
                seat: -1,
                detail: format!(
                    "not over after {} s ({} seats left)",
                    self.max_ticks / Ticks::RATE,
                    runner.sim.state.remaining()
                ),
            });
        }
    }
}

thread_local! {
    /// The last panic's message and place on this thread, as the hook saw it.
    static PANIC: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn quantiles(times: &[f64]) -> (f64, f64, f64) {
    if times.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    let mut sorted = times.to_vec();
    sorted.sort_by(f64::total_cmp);
    let at = |q: f64| sorted[((sorted.len() - 1) as f64 * q).round() as usize];
    (at(0.5), at(0.99), sorted[sorted.len() - 1])
}

fn trace(runner: &MatchRunner, seen: &[Seen], from: i32, to: i32, seats: &[i32]) {
    let state = &runner.sim.state;
    let tick = state.tick - 1;
    if tick < from || tick > to {
        return;
    }
    let pose = runner.sim.pose();
    eprintln!(
        "tick={tick} her sink={:.2} trim={:.2} heel={:.2} standing={:?} left={}",
        pose.sink,
        pose.trim_deg,
        pose.heel_deg,
        pose.standing,
        state.remaining()
    );
    let cargo: Vec<String> = state
        .props
        .iter()
        .map(|prop| {
            format!(
                "{}:{:?}({:.2},{:.2},{:.2})",
                prop.prop, prop.body, prop.pos.x, prop.pos.y, prop.pos.z
            )
        })
        .collect();
    eprintln!("tick={tick} props {}", cargo.join(" "));
    let bonuses: Vec<String> = state
        .bonuses
        .iter()
        .map(|b| format!("{}:({:.2},{:.2},{:.2})", b.id, b.pos.x, b.pos.y, b.pos.z))
        .collect();
    eprintln!("tick={tick} bonuses {}", bonuses.join(" "));
    for p in &state.seats {
        if !seats.is_empty() && !seats.contains(&p.seat) {
            continue;
        }
        if p.is_out() {
            continue;
        }
        let s = seen[p.seat as usize];
        let water = pose.of_piece(p.piece).water_height(p.pos) - p.pos.y;
        eprintln!(
            "tick={tick} seat={} {:?} pos=({:.3},{:.3},{:.3}) water={water:.2} vel=({:.2},{:.2},{:.2}) piece={} surface={} up={} action={:?} stagger={} stamina={:.2} does={:?} target={} stick=({},{}) buttons={} goal={}{}{} leg={}",
            p.seat,
            p.body,
            p.pos.x,
            p.pos.y,
            p.pos.z,
            p.vel.x,
            p.vel.y,
            p.vel.z,
            p.piece,
            p.surface,
            state.up.get(p.piece as usize).copied().unwrap_or(-1),
            p.action,
            p.stagger_ticks,
            p.stamina,
            s.does,
            s.target,
            s.stick.0,
            s.stick.1,
            s.buttons,
            s.goal,
            if s.climbing { " climbing" } else { "" },
            if s.wading { " wading" } else { "" },
            s.leg.map_or("-".to_string(), |([x, y, z], zone)| format!(
                "({x:.2},{y:.2},{z:.2})->{zone}"
            )),
        );
        if tick == to {
            eprint!("{}", room_about(runner, p));
        }
    }
}

/// Her bow right, 0.1 m a square: `.` a body stands, `:` only a leaner one, `r` a railing holds it.
fn room_about(runner: &MatchRunner, p: &PlayerState) -> String {
    const SIDE: f64 = 0.1;
    const REACH: i32 = 18;
    let rules = &runner.sim.config.rules;
    let surfaces = runner.sim.surfaces.borrow();
    let mut map = String::new();
    for down in -REACH..=REACH {
        for across in -REACH..=REACH {
            let mut at = p.pos + Vec3::new(across as f64 * SIDE, 0.0, down as f64 * SIDE);
            let on = surfaces.under(at, rules.step_height, Surfaces::NONE);
            let stands = |radius: f64, at: Vec3| {
                !surfaces.any_obstacle(&ObstacleBody::on_foot(at, radius, rules))
            };
            map.push(if on == Surfaces::NONE {
                '#'
            } else {
                at.y = surfaces.height_at(on, at);
                if down == 0 && across == 0 {
                    '@'
                } else if surfaces.any_rail(
                    at,
                    rules.body_radius - 0.02,
                    on,
                    rules.step_height,
                    rules.railing_height,
                ) {
                    'r'
                } else if stands(rules.body_radius - 0.02, at) {
                    '.'
                } else if stands(rules.body_radius * 0.7, at) {
                    ':'
                } else {
                    '#'
                }
            });
        }

        map.push('\n');
    }

    map
}

/// Under Crowd mode's fewest, a ship that takes fewer plays her most (a tug's 6 for 8).
fn takes(ship: &str, seats: usize) -> Result<usize, String> {
    let own = bots::config(ship, 1, 0);
    let (least, most) = (own.ship.min_seats as usize, own.ship.max_seats as usize);
    if seats >= sim::crowd::FEWEST as usize {
        if seats > sim::crowd::MOST as usize {
            return Err(format!("crowds go up to {}", sim::crowd::MOST));
        }
        let her = bots::config(ship, 1, most);
        if sim::crowd::crowded(&her.ship, seats as i32, &her.rules).is_none() {
            return Err(format!("her decks have no room for a crowd of {seats}"));
        }
        return Ok(seats);
    }
    if seats < least {
        return Err(format!("she takes {least}..{most} seats"));
    }
    Ok(seats.min(most))
}

fn play(ship: &str, seed: u64, seats: usize, o: &Options) -> Outcome {
    let mut outcome = Outcome {
        ship: ship.to_owned(),
        seed,
        asked: seats,
        seats,
        skipped: None,
        ticks: 0,
        over: false,
        winner: -1,
        left: seats as i32,
        panic: None,
        findings: Findings::default(),
        digest: String::new(),
        load_s: 0.0,
        wall_s: 0.0,
        tick_ms: (0.0, 0.0, 0.0),
        worst: Vec::new(),
        sunk_s: -1,
        memory: Memory::default(),
        eyes: BTreeMap::new(),
        events: BTreeMap::new(),
        log_bytes: 0,
        replay_s: 0.0,
    };
    let seats = match panic::catch_unwind(|| takes(ship, seats)) {
        Ok(Ok(played)) => played,
        Ok(Err(why)) => {
            outcome.skipped = Some(why);
            return outcome;
        }
        Err(_) => {
            outcome.panic = Some(format!(
                "making her config: {}",
                PANIC.with(|p| p.borrow_mut().take()).unwrap_or_default()
            ));
            return outcome;
        }
    };
    outcome.seats = seats;
    outcome.left = seats as i32;

    let stepping = AtomicI32::new(-1);
    let mut times: Vec<f64> = Vec::new();
    let started = Instant::now();
    let before = live_bytes();
    let mut memory = Memory::default();
    // Out here, so a panicking match still tells where its eyes went.
    let mut checking: Option<Checker> = None;
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        let config = bots::config(ship, seed, seats);
        let seen = Arc::new(Mutex::new(vec![Seen::default(); seats]));
        let probed = Arc::clone(&seen);
        let timed = Arc::new(Timed::default());
        let mut setup = MatchSetup::bots();
        if let Some(tier) = &o.tier {
            let profile = BotProfile::for_tier(&config.data_root, tier).expect("the bot profiles");
            setup = setup.profile(Arc::new(profile.expect("a tier there is")));
        }
        let mut runner = setup
            .wrap(|seat, bot| {
                Box::new(Probe {
                    bot,
                    seat: seat as usize,
                    seen: Arc::clone(&probed),
                })
            })
            // Built on this thread, which counts a match's memory.
            .warm(if o.warm { Warm::Whole } else { Warm::Cold })
            .spread(timed.clone())
            .make(&config)
            .runner;
        outcome.load_s = started.elapsed().as_secs_f64();
        memory.loaded = live_bytes() - before;
        let end = runner.sim.schedule.end_tick();
        outcome.sunk_s = end / Ticks::RATE;
        let max_ticks = match o.max_seconds {
            Some(s) => s as i32 * Ticks::RATE,
            None if end > 0 => end + GRACE_S * Ticks::RATE,
            None => 1800 * Ticks::RATE,
        };
        let checker = checking.insert(Checker::new(
            &config,
            o.stuck_seconds,
            o.stuck_metres,
            max_ticks,
        ));
        while !runner.is_over() && runner.tick() < max_ticks {
            let tick = runner.tick();
            stepping.store(tick, Ordering::Relaxed);
            *timed.spent.lock().unwrap() = Spent {
                seat: -1,
                ..Spent::default()
            };
            let t = Ran::start();
            let held = live_bytes();
            let events = runner.step();
            let (ms, wall_ms) = t.ms();
            for event in events.iter() {
                *outcome
                    .events
                    .entry(format!("{:?}", event.kind))
                    .or_default() += 1;
            }
            {
                let now = live_bytes();
                let spent = *timed.spent.lock().unwrap();
                memory.frames_grew += spent.frames_grew;
                memory.shown_grew += spent.shown_grew;
                memory.sim_grew += now - held - spent.frames_grew - spent.shown_grew;
                memory.peak = memory.peak.max(now - before);
            }
            // The first tick is the load's tail (every bot's first look), not a tick's cost.
            if tick > 0 {
                times.push(ms);
                let least = outcome.worst.last().map_or(0.0, |w| w.ms);
                if outcome.worst.len() < WORST_KEPT || ms > least {
                    let spent = *timed.spent.lock().unwrap();
                    let mut kinds: Vec<String> =
                        events.iter().map(|e| format!("{:?}", e.kind)).collect();
                    kinds.dedup();
                    outcome.worst.push(Slow {
                        tick,
                        ms,
                        wall_ms,
                        frames_ms: spent.frames,
                        shown_ms: spent.shown,
                        seat: spent.seat,
                        seat_ms: spent.slowest,
                        events: kinds.join(","),
                    });
                    outcome.worst.sort_by(|a, b| b.ms.total_cmp(&a.ms));
                    outcome.worst.truncate(WORST_KEPT);
                }
            }
            let seen = seen.lock().unwrap().clone();
            if let Some((from, to)) = o.trace {
                trace(&runner, &seen, from, to, &o.trace_seats);
            }
            checker.check(&runner, &seen, &mut outcome.findings);
        }
        checker.finish(&runner, &mut outcome.findings);
        outcome.ticks = runner.tick();
        outcome.over = runner.is_over();
        outcome.winner = runner.sim.state.winner();
        outcome.left = runner.sim.state.remaining();
        outcome.digest = runner.digest.hex().to_owned();
        memory.end = live_bytes() - before;
        let log = Arc::new(runner.input_log.clone());
        outcome.log_bytes = log.to_bytes().len();
        drop(runner);
        if o.replay {
            let replayed = Instant::now();
            if let Some(why) = replays(&config, &log, outcome.ticks, &outcome.digest) {
                outcome.findings.add(Finding {
                    kind: "replay",
                    hard: true,
                    tick: outcome.ticks,
                    seat: -1,
                    detail: why,
                });
            }
            outcome.replay_s = replayed.elapsed().as_secs_f64();
        }
    }));
    if let Some(checker) = checking.take() {
        outcome.eyes = checker.watcher.eye_places().clone();
    }
    outcome.wall_s = started.elapsed().as_secs_f64();
    // Everything the match made is dropped by now but the outcome's own few strings.
    memory.kept = live_bytes() - before;
    outcome.memory = memory;
    if result.is_ok() && memory.kept > LEAK_BYTES {
        outcome.findings.add(Finding {
            kind: "leak",
            hard: true,
            tick: outcome.ticks,
            seat: -1,
            detail: format!(
                "{:.1} MB still held once the match was dropped",
                mb(memory.kept)
            ),
        });
    }
    if result.is_err() {
        let tick = stepping.load(Ordering::Relaxed);
        let message = PANIC.with(|p| p.borrow_mut().take()).unwrap_or_default();
        outcome.ticks = tick.max(0);
        outcome.panic = Some(if tick < 0 {
            format!("while loading: {message}")
        } else {
            format!("at tick {tick}: {message}")
        });
    }
    outcome.tick_ms = quantiles(&times);
    outcome
}

/// Every seat fed what it sent; `None` when it ends on the same tick and digest.
fn replays(
    config: &Arc<MatchConfig>,
    log: &Arc<InputLog>,
    ticks: i32,
    digest: &str,
) -> Option<String> {
    let stood = Checkpoint {
        tick: ticks,
        digest: digest.to_owned(),
    };
    let mut replay = ReplayedMatch::of_log(log, config, stood);
    (replay.play_out() != Verdict::Verified).then(|| {
        format!(
            "replayed from its log to tick {} digest {}, played to tick {ticks} digest {digest}",
            replay.tick(),
            replay.digest()
        )
    })
}

/// Beside the crate, whatever folder the soak is run from.
fn baseline_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("soak_baseline.txt")
}

/// A line each: `ship seed seats ticks digest`.
fn read_baseline() -> BTreeMap<(String, u64, usize), String> {
    let text = std::fs::read_to_string(baseline_path()).unwrap_or_default();
    text.lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .filter_map(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            let [ship, seed, seats, ticks, digest] = words[..] else {
                return None;
            };
            let key = (ship.to_owned(), seed.parse().ok()?, seats.parse().ok()?);
            Some((key, format!("{ticks} {digest}")))
        })
        .collect()
}

fn played_as(m: &Outcome) -> String {
    format!("{} {}", m.ticks, m.digest)
}

/// The changed matches' lines, and how many were held.
fn compare_baseline(outcomes: &[Outcome]) -> (Vec<String>, usize) {
    let baseline = read_baseline();
    let mut changed = Vec::new();
    let mut held = 0;
    for m in outcomes.iter().filter(|m| m.skipped.is_none()) {
        let Some(was) = baseline.get(&(m.ship.clone(), m.seed, m.asked)) else {
            continue;
        };
        held += 1;
        if *was != played_as(m) {
            changed.push(format!("{}: was {was}, now {}", m.repro(), played_as(m)));
        }
    }
    (changed, held)
}

/// Keeps the lines of matches this run did not play.
fn accept_baseline(outcomes: &[Outcome]) {
    let mut baseline = read_baseline();
    for m in outcomes
        .iter()
        .filter(|m| m.skipped.is_none() && m.panic.is_none())
    {
        baseline.insert((m.ship.clone(), m.seed, m.asked), played_as(m));
    }
    let mut text = String::from(
        "# The soak's digests (ADR 0059): ship seed seats ticks digest. Written by --accept.\n",
    );
    for ((ship, seed, seats), played) in &baseline {
        let _ = writeln!(text, "{ship} {seed} {seats} {played}");
    }
    std::fs::write(baseline_path(), text).expect("the soak's baseline");
}

fn json_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn report_json(o: &Options, outcomes: &[Outcome]) -> String {
    let mut j = String::new();
    let _ = writeln!(
        j,
        "{{\n  \"cap\": {},\n  \"stuck_seconds\": {},\n  \"stuck_metres\": {},\n  \"matches\": [",
        json_text(&cap_text(o)),
        o.stuck_seconds,
        o.stuck_metres
    );
    for (n, m) in outcomes.iter().enumerate() {
        let _ = write!(
            j,
            "    {{\"ship\": {}, \"seed\": {}, \"seats\": {}, ",
            json_text(&m.ship),
            m.seed,
            m.seats
        );
        if let Some(why) = &m.skipped {
            let _ = write!(j, "\"skipped\": {}}}", json_text(why));
        } else {
            let _ = write!(
                j,
                "\"ticks\": {}, \"seconds\": {:.1}, \"sunk_s\": {}, \"over\": {}, \"winner\": {}, \"left\": {}, \"events\": {{{}}}, \"digest\": {}, \"load_s\": {:.2}, \"wall_s\": {:.2}, \"replay_s\": {:.2}, \"log_bytes\": {}, \"memory\": {}, \"tick_ms\": {{\"p50\": {:.3}, \"p99\": {:.3}, \"max\": {:.3}}}, \"worst_ticks\": [{}], \"panic\": {}, \"counts\": {{{}}}, \"thrown\": {{{}}}, \"findings\": [",
                m.ticks,
                m.ticks as f64 / Ticks::RATE as f64,
                m.sunk_s,
                m.over,
                m.winner,
                m.left,
                m.events
                    .iter()
                    .map(|(kind, count)| format!("\"{kind}\": {count}"))
                    .collect::<Vec<_>>()
                    .join(", "),
                json_text(&m.digest),
                m.load_s,
                m.wall_s,
                m.replay_s,
                m.log_bytes,
                m.memory.json(),
                m.tick_ms.0,
                m.tick_ms.1,
                m.tick_ms.2,
                m.worst
                    .iter()
                    .map(|w| {
                        format!(
                            "{{\"tick\": {}, \"ms\": {:.3}, \"wall_ms\": {:.3}, \"frames_ms\": {:.3}, \"shown_ms\": {:.3}, \"slowest_seat\": {}, \"slowest_seat_ms\": {:.3}, \"events\": {}}}",
                            w.tick,
                            w.ms,
                            w.wall_ms,
                            w.frames_ms,
                            w.shown_ms,
                            w.seat,
                            w.seat_ms,
                            json_text(&w.events)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", "),
                m.panic.as_deref().map_or("null".to_owned(), json_text),
                m.findings
                    .counts
                    .iter()
                    .map(|(k, (hard, n))| format!("{}: {{\"hard\": {hard}, \"count\": {n}}}", json_text(k)))
                    .collect::<Vec<_>>()
                    .join(", "),
                m.findings
                    .thrown
                    .iter()
                    .map(|(sort, n)| format!("{}: {n}", json_text(sort)))
                    .collect::<Vec<_>>()
                    .join(", "),
            );
            let findings = m
                .findings
                .kept
                .iter()
                .map(|f| {
                    format!(
                        "\n      {{\"kind\": {}, \"hard\": {}, \"tick\": {}, \"seat\": {}, \"detail\": {}}}",
                        json_text(f.kind),
                        f.hard,
                        f.tick,
                        f.seat,
                        json_text(&f.detail)
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            let _ = write!(j, "{findings}]}}");
        }
        let _ = writeln!(j, "{}", if n + 1 < outcomes.len() { "," } else { "" });
    }
    j.push_str("  ]\n}\n");
    j
}

fn report_md(o: &Options, outcomes: &[Outcome], wall: f64) -> String {
    let mut r = String::new();
    let played: Vec<&Outcome> = outcomes.iter().filter(|m| m.skipped.is_none()).collect();
    let panics = played.iter().filter(|m| m.panic.is_some()).count();
    let hard: usize = played.iter().map(|m| m.findings.hard()).sum();
    let _ = writeln!(r, "# Soak report\n");
    let _ = writeln!(
        r,
        "{} matches played ({} skipped), {:.0} s of wall time on {} threads; ships {}, seeds {}, seats {:?}, cap {} of match.\n",
        played.len(),
        outcomes.len() - played.len(),
        wall,
        o.threads,
        o.ships.join(","),
        o.seeds.iter().map(|s| s.to_string()).collect::<Vec<_>>().join(","),
        o.seats,
        cap_text(o)
    );
    let _ = writeln!(
        r,
        "**{}**: {panics} panics, {hard} hard violations.\n",
        if panics + hard == 0 { "PASS" } else { "FAIL" }
    );

    let mut groups: BTreeMap<(String, usize), Vec<&Outcome>> = BTreeMap::new();
    for m in outcomes {
        groups.entry((m.ship.clone(), m.asked)).or_default().push(m);
    }
    let _ = writeln!(r, "## By ship and seats\n");
    let _ = writeln!(
        r,
        "| Ship | Seats | Matches | Ended | Length (s) min / median / max | Sunk at (s) | Winners | Panics | Violations | Tick p50 / p99 / max (ms) | Load (s) | Memory peak (MB) | Replay log (KB) |"
    );
    let _ = writeln!(
        r,
        "|---|---:|---:|---:|---|---:|---|---:|---|---|---:|---:|---:|"
    );
    for ((ship, seats), ms) in &groups {
        if let Some(why) = ms.iter().find_map(|m| m.skipped.as_ref()) {
            let _ = writeln!(
                r,
                "| {ship} | {seats} | skipped: {why} | | | | | | | | | | |"
            );
            continue;
        }
        let mut lengths: Vec<f64> = ms
            .iter()
            .map(|m| m.ticks as f64 / Ticks::RATE as f64)
            .collect();
        lengths.sort_by(f64::total_cmp);
        let winners = ms
            .iter()
            .map(|m| {
                if m.panic.is_some() {
                    "!".to_owned()
                } else if m.winner >= 0 {
                    m.winner.to_string()
                } else {
                    "-".to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for m in ms {
            for (k, (_, n)) in &m.findings.counts {
                *counts.entry(k).or_default() += n;
            }
        }
        let counts = if counts.is_empty() {
            "none".to_owned()
        } else {
            counts
                .iter()
                .map(|(k, n)| format!("{k} {n}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let p50 = quantiles(&ms.iter().map(|m| m.tick_ms.0).collect::<Vec<_>>()).0;
        let sunk = ms.iter().map(|m| m.sunk_s).max().unwrap_or(-1);
        let p99 = ms.iter().map(|m| m.tick_ms.1).fold(0.0, f64::max);
        let max = ms.iter().map(|m| m.tick_ms.2).fold(0.0, f64::max);
        let load = ms.iter().map(|m| m.load_s).sum::<f64>() / ms.len() as f64;
        let peak = ms.iter().map(|m| mb(m.memory.peak)).fold(0.0, f64::max);
        let log_kb = ms.iter().map(|m| m.log_bytes).max().unwrap_or(0) as f64 / 1024.0;
        let played = ms[0].seats;
        let seats = if played == *seats {
            seats.to_string()
        } else {
            format!("{played} (of {seats})")
        };
        let _ = writeln!(
            r,
            "| {ship} | {seats} | {} | {} | {:.0} / {:.0} / {:.0} | {sunk} | {winners} | {} | {counts} | {p50:.2} / {p99:.2} / {max:.1} | {load:.2} | {peak:.0} | {log_kb:.0} |",
            ms.len(),
            ms.iter().filter(|m| m.over).count(),
            lengths[0],
            lengths[lengths.len() / 2],
            lengths[lengths.len() - 1],
            ms.iter().filter(|m| m.panic.is_some()).count(),
        );
    }
    let clock = if thread_cycles().is_some() {
        "what its thread ran, by the cycles the system counts for it: a tick it lost its core in counts what it ran, not what it waited"
    } else {
        "by the wall, the system counting no thread's own time here: a tick its thread lost its core in counts the wait too"
    };
    let shapes = if o.warm {
        "built ahead of each match, as the game builds them off its ticks (`--cold` leaves them to their first readers, on their ticks)"
    } else {
        "built by their first readers, on their ticks (`--cold`: the game builds them ahead, off its ticks)"
    };
    let _ = writeln!(
        r,
        "\nTick times are one match's step, its seats asked in turn, {clock}. Her shapes are {shapes}. Other matches run on the other cores: for spikes, not for benchmarks (`examples/benchmarks.rs`).\n"
    );

    if panics > 0 {
        let _ = writeln!(r, "## Panics\n");
        for m in played.iter().filter(|m| m.panic.is_some()) {
            let _ = writeln!(r, "- `{}` {}", m.repro(), m.panic.as_deref().unwrap_or(""));
        }
        r.push('\n');
    }

    let mut kinds: BTreeMap<&str, (bool, usize, Vec<String>)> = BTreeMap::new();
    for m in &played {
        for (k, (hard, n)) in &m.findings.counts {
            let e = kinds.entry(k).or_insert((*hard, 0, Vec::new()));
            e.1 += n;
        }
        for f in &m.findings.kept {
            let e = kinds.get_mut(f.kind).expect("counted");
            if e.2.len() < 8 {
                e.2.push(format!(
                    "`{} tick={} seat={}` {}",
                    m.repro(),
                    f.tick,
                    f.seat,
                    f.detail
                ));
            }
        }
    }
    if !kinds.is_empty() {
        let _ = writeln!(r, "## Violations by kind\n");
        for (k, (hard, n, lines)) in &kinds {
            let _ = writeln!(
                r,
                "### {k} ({}, {n})\n",
                if *hard { "hard" } else { "soft" }
            );
            for l in lines {
                let _ = writeln!(r, "- {l}");
            }
            r.push('\n');
        }
    }

    let mut thrown: BTreeMap<&str, usize> = BTreeMap::new();
    for m in &played {
        for (sort, n) in &m.findings.thrown {
            *thrown.entry(sort).or_default() += n;
        }
    }
    if !thrown.is_empty() {
        let _ = writeln!(r, "## Seats thrown, every one by its sort\n");
        for (sort, n) in &thrown {
            let _ = writeln!(r, "- {sort}: {n}");
        }
        r.push('\n');
    }

    let mut lifted: BTreeMap<&str, usize> = BTreeMap::new();
    for m in &played {
        for (sort, n) in &m.findings.lifted {
            *lifted.entry(sort).or_default() += n;
        }
    }
    if !lifted.is_empty() {
        let _ = writeln!(r, "## Seats lifted, every one by its sort\n");
        for (sort, n) in &lifted {
            let _ = writeln!(r, "- {sort}: {n}");
        }
        r.push('\n');
    }

    // The eye in her solids, by ship and place across the matches: a line a place.
    let mut eyes: BTreeMap<(&str, &str), (u64, usize, f64, String)> = BTreeMap::new();
    for m in &played {
        for (place, e) in &m.eyes {
            let line = eyes
                .entry((m.ship.as_str(), place.as_str()))
                .or_insert_with(|| {
                    (
                        0,
                        0,
                        f64::NEG_INFINITY,
                        format!(
                            "`{} tick={} seat={}` {}",
                            m.repro(),
                            e.first_tick,
                            e.first_seat,
                            e.detail
                        ),
                    )
                });
            line.0 += e.ticks;
            line.1 += 1;
            line.2 = line.2.max(e.deepest);
        }
    }
    if !eyes.is_empty() {
        let _ = writeln!(
            r,
            "## The eye in her solids (soft), by place\n\nWhat a seat stands on -> what its eye is in: seat-ticks, matches, how far at most the eye went through the solid's underside (below nought: under it, within the near plane), and the first time (ADR 0054). The eye is as high as the view may put it, ducked under what is low over it (ADR 0079).\n"
        );
        for ((ship, place), (ticks, matches, deepest, first)) in &eyes {
            let _ = writeln!(
                r,
                "- {ship}: {place}: {ticks} seat-ticks in {matches} matches, at most {deepest:.2} m through; first {first}"
            );
        }
        r.push('\n');
    }

    let mut worst: Vec<(&Outcome, &Slow)> = played
        .iter()
        .flat_map(|m| m.worst.iter().map(move |w| (*m, w)))
        .collect();
    worst.sort_by(|a, b| b.1.ms.total_cmp(&a.1.ms));
    if !worst.is_empty() {
        let _ = writeln!(r, "## Slowest ticks\n");
        for (m, w) in worst.iter().take(10) {
            let _ = writeln!(r, "- `{} tick={}` {}", m.repro(), w.tick, w.text());
        }
        r.push('\n');
    }
    r
}

fn main() {
    shoal_jobs::give_way();
    let o = options();
    // A panic is recorded for its match's outcome, not printed over the progress.
    panic::set_hook(Box::new(|info| {
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "a panic".to_owned());
        let at = info
            .location()
            .map(|l| format!(" ({}:{})", l.file(), l.line()))
            .unwrap_or_default();
        if std::env::var_os("RUST_BACKTRACE").is_some() {
            eprintln!(
                "panic: {message}{at}\n{}",
                std::backtrace::Backtrace::force_capture()
            );
        }
        PANIC.with(|p| *p.borrow_mut() = Some(format!("{message}{at}")));
    }));

    let mut jobs: Vec<(String, u64, usize)> = Vec::new();
    for ship in &o.ships {
        for &seats in &o.seats {
            for &seed in &o.seeds {
                jobs.push((ship.clone(), seed, seats));
            }
        }
    }
    // The heaviest first, so the last to finish is not a liner's crowd started late.
    let weight = |(ship, _, seats): &(String, u64, usize)| {
        let big = if ship.contains("titanic") { 8 } else { 1 };
        std::cmp::Reverse(big * seats)
    };
    let mut order: Vec<usize> = (0..jobs.len()).collect();
    order.sort_by_key(|&i| weight(&jobs[i]));
    // Found here, with the cores still free of matches.
    cycles_per_ms();

    eprintln!(
        "soak: {} matches on {} threads within {} MB, cap {} of match",
        jobs.len(),
        o.threads,
        o.memory_mb,
        cap_text(&o)
    );
    let started = Instant::now();
    let board = Mutex::new(Board {
        taken: vec![false; jobs.len()],
        held_mb: 0,
        starting: Vec::new(),
    });
    let freed = Condvar::new();
    let done = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<Outcome>>> = Mutex::new((0..jobs.len()).map(|_| None).collect());
    std::thread::scope(|scope| {
        for _ in 0..o.threads.min(jobs.len()) {
            scope.spawn(|| loop {
                // The heaviest that fits the memory beside those playing (any, when none is).
                let (job, need) = {
                    let mut board = board.lock().unwrap();
                    loop {
                        let mut waiting = false;
                        let machine = board.machine_mb();
                        let fits = order.iter().copied().find(|&i| {
                            if board.taken[i] {
                                return false;
                            }
                            waiting = true;
                            let (ship, _, seats) = &jobs[i];
                            board.fits(memory_mb(ship, *seats), o.memory_mb, machine)
                        });
                        if let Some(i) = fits {
                            let need = memory_mb(&jobs[i].0, jobs[i].2);
                            board.taken[i] = true;
                            board.held_mb += need;
                            board.starting.push((Instant::now(), need));
                            break (Some(i), need);
                        }
                        if !waiting {
                            break (None, 0);
                        }
                        // Woken by a match's end, or to see what the rest of the machine gave back.
                        board = freed.wait_timeout(board, AGAIN).unwrap().0;
                    }
                };
                let Some(job) = job else { break };
                let (ship, seed, seats) = &jobs[job];
                let m = play(ship, *seed, *seats, &o);
                board.lock().unwrap().held_mb -= need;
                freed.notify_all();
                let finished = done.fetch_add(1, Ordering::Relaxed) + 1;
                let status = if let Some(why) = &m.skipped {
                    format!("skipped ({why})")
                } else if let Some(p) = &m.panic {
                    format!("PANIC {p}")
                } else {
                    let counts = m
                        .findings
                        .counts
                        .iter()
                        .map(|(k, (_, n))| format!("{k}:{n}"))
                        .collect::<Vec<_>>()
                        .join(" ");
                    format!(
                        "{} at {:.0} s, winner {}, {:.0} s wall, {} {}",
                        if m.over { "over" } else { "UNENDED" },
                        m.ticks as f64 / Ticks::RATE as f64,
                        m.winner,
                        m.wall_s,
                        m.memory.text(),
                        counts
                    )
                };
                eprintln!("[{finished}/{}] {} {status}", jobs.len(), m.repro());
                results.lock().unwrap()[job] = Some(m);
            });
        }
    });
    let outcomes: Vec<Outcome> = results
        .into_inner()
        .unwrap()
        .into_iter()
        .map(|m| m.expect("every job played"))
        .collect();
    let wall = started.elapsed().as_secs_f64();

    std::fs::create_dir_all(&o.out).expect("the out folder");
    let md = report_md(&o, &outcomes, wall);
    std::fs::write(o.out.join("report.md"), &md).expect("report.md");
    std::fs::write(o.out.join("report.json"), report_json(&o, &outcomes)).expect("report.json");
    let failed = outcomes
        .iter()
        .filter(|m| m.panic.is_some() || m.findings.hard() > 0)
        .count();
    eprintln!(
        "soak: {} matches in {wall:.0} s, {failed} failing; {}",
        outcomes.len(),
        o.out.join("report.md").display()
    );
    if let Some(tier) = &o.tier {
        eprintln!("soak digests: not held, played by {tier} bots");
        std::process::exit(i32::from(failed > 0));
    }
    let (changed, held) = compare_baseline(&outcomes);
    for line in &changed {
        eprintln!("  changed {line}");
    }
    let accepted = if o.accept {
        accept_baseline(&outcomes);
        format!(", accepted into {}", baseline_path().display())
    } else {
        String::new()
    };
    if changed.is_empty() {
        eprintln!("soak digests: SAME ({held} held to the baseline){accepted}");
    } else {
        eprintln!(
            "soak digests: CHANGED {} of {held}{accepted}",
            changed.len()
        );
    }
    if failed > 0 || (!changed.is_empty() && !o.accept) {
        std::process::exit(1);
    }
}
