//! The soak (ADR 0020): bots-only matches played to their end, every tick checked. A match plays
//! the same on any thread count (ADR 0005), so a finding's repro is its ship, seed and seats; each
//! match's digest is held to `soak_baseline.txt` (ADR 0059). This header is `--help`.
//! ```sh
//! cargo run --release -p bots --example soak -- --quick
//! cargo run --release -p bots --example soak -- --ships all --seeds 1..10 --seats 8,64
//! cargo run --release -p bots --example soak -- --ships steamer --seeds 3 --seats 8   # one repro
//! cargo run --release -p bots --example soak -- --ships steamer --seeds 4 --seats 8 --trace 8600..8700 --trace-seats 6
//! ```
//! ```text
//! --ships a,b|all       the fleet's ships (all)
//! --seeds 1..10|1,4,9   a range is inclusive (1..3)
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
//! soft: stuck eye_in_solid (ADR 0054). Exits 1 on a hard finding, or CHANGED unless --accept.
//! ```

use bots::checks::{self, EyeCheck, OFF_FLOOR_TICKS};
use sim::ai::bot_brain::Intent;
use sim::ai::bot_input_source::BotInputSource;
use sim::ai::bot_profile::BotProfile;
use sim::faces::Faces;
use sim::input_frame::InputFrame;
use sim::input_log::InputLog;
use sim::input_source::InputSource;
use sim::match_config::MatchConfig;
use sim::match_runner::MatchRunner;
use sim::match_sim::MatchSim;
use sim::match_state::MatchPhase;
use sim::player_state::PlayerBody;
use sim::rect2::Rect2;
use sim::shape_warmer::ShapeWarmer;
use sim::ship_pose::ShipPose;
use sim::snapshot_field::Snapshot;
use sim::spread::{SeatSlot, Spread};
use sim::ticks::Ticks;
use sim::transform3d::Transform3D;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Instant;

// ---------------------------------------------------------------------------------------------
// Options

struct Options {
    ships: Vec<String>,
    seeds: Vec<u64>,
    seats: Vec<usize>,
    /// The cap; `None` for her sinking's end and `GRACE_S` more.
    max_seconds: Option<u32>,
    threads: usize,
    /// The memory the matches playing at once may hold between them (`memory_mb` each).
    memory_mb: u64,
    out: PathBuf,
    stuck_seconds: f64,
    stuck_metres: f64,
    /// `--trace FROM..TO`: every tick between, a line per seat of `trace_seats` (all if empty).
    trace: Option<(i32, i32)>,
    trace_seats: Vec<i32>,
    /// Whether each match is played again from its log (`--no-replay` skips it).
    replay: bool,
    /// Whether her shapes are built ahead of each match, as the game builds them (`--cold`
    /// leaves them to their first readers): ADR 0084.
    warm: bool,
    /// Whether this run's digests are written into the baseline (`--accept`).
    accept: bool,
}

/// Seconds a match may run past her sinking's end before it is called unended: once she is
/// gone the sea settles the seats left by the cold.
const GRACE_S: i32 = 300;

/// What a match holds at its most, in MB, roughly (measured, ADRs 0020 and 0084): her shapes,
/// built ahead for every way she breaks and tumbles, and each bot's own walk graphs of her. A
/// liner's crowd holds 2 GB by her end; most ships' matches tens of MB.
fn memory_mb(ship: &str, seats: usize) -> u64 {
    let (ship_mb, bot_mb) = match ship {
        "titanic" => (750, 25),
        "small_titanic" => (170, 14),
        _ => (30, 5),
    };
    ship_mb + bot_mb * seats as u64
}

/// The matches taken so far, and the memory those playing are thought to hold.
struct Board {
    taken: Vec<bool>,
    held_mb: u64,
}

/// The fleet a match may name (`data/ships` less its test-only ships, such as flat_deck).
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

// ---------------------------------------------------------------------------------------------
// A bot whose choices the soak can read: what it does, and whether its last frame asked to walk.

#[derive(Clone, Copy, Default)]
struct Seen {
    does: Intent,
    target: i32,
    walking: bool,
    /// Its last frame's move and buttons, for `--trace`.
    stick: (i32, i32),
    buttons: i32,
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
        self.seen.lock().unwrap()[self.seat] = Seen {
            does: self.bot.brain.does,
            target: self.bot.brain.target,
            walking: stick != (0, 0),
            stick,
            buttons,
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

/// The seats in turn, as `InOrder`, timed: the bots' share of a tick — their frames (the
/// runner's first round of a step) and what they make of the snapshot (its second) — and the
/// slowest seat of it.
#[derive(Clone, Copy, Default)]
struct Spent {
    rounds: u32,
    frames: f64,
    shown: f64,
    slowest: f64,
    seat: i32,
    /// The bytes the bots came to hold more of, asked for their frames and shown the snapshot.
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

// ---------------------------------------------------------------------------------------------
// A thread's own time: what it ran, not what it waited. Beside other matches and other builds a
// thread loses its core 10 to 30 ms at a time, which by the wall is a slow tick of no one's.

/// The cycles the calling thread has run, where the system counts them (Windows).
#[cfg(windows)]
fn thread_cycles() -> Option<u64> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThread() -> *mut std::ffi::c_void;
        fn QueryThreadCycleTime(thread: *mut std::ffi::c_void, cycles: *mut u64) -> i32;
    }
    let mut cycles = 0;
    // SAFETY: `GetCurrentThread` takes nothing and returns the calling thread's
    // pseudo-handle, always valid on that thread and never closed.
    let thread = unsafe { GetCurrentThread() };
    // SAFETY: `QueryThreadCycleTime` writes one `u64` through a pointer to a live one.
    let counted = unsafe { QueryThreadCycleTime(thread, &mut cycles) };
    (counted != 0).then_some(cycles)
}

/// The nanoseconds the calling thread has run, standing for its cycles (Linux).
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
    // SAFETY: `clock_gettime` writes one `timespec` (two 64-bit fields on the 64-bit Linux
    // this is built for) through a pointer to a live one.
    let failed = unsafe { clock_gettime(THREAD_CPU, &mut time) };
    (failed == 0).then(|| time.seconds as u64 * 1_000_000_000 + time.nanos as u64)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn thread_cycles() -> Option<u64> {
    None
}

/// How many cycles a thread runs in a millisecond: the most of a few short spins, since one
/// the system broke into counts fewer. Found once, before the matches start.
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

/// A stopwatch on the calling thread.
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

    /// The milliseconds since `start`: what the thread ran of them (all, where the system
    /// does not count it), and the wall's.
    fn ms(&self) -> (f64, f64) {
        let wall = self.wall.elapsed().as_secs_f64() * 1e3;
        let ran = match (self.cycles, thread_cycles()) {
            (Some(from), Some(to)) => (to.saturating_sub(from) as f64 / cycles_per_ms()).min(wall),
            _ => wall,
        };
        (ran, wall)
    }
}

// ---------------------------------------------------------------------------------------------
// Memory: the bytes each thread holds, as the allocator counts them. A match lives and dies on
// the thread that plays it (its seats asked in turn), so its thread's count is the match's.

struct Counting;

thread_local! {
    static LIVE: std::cell::Cell<i64> = const { std::cell::Cell::new(0) };
}

fn count(bytes: i64) {
    let _ = LIVE.try_with(|live| live.set(live.get() + bytes));
}

/// The bytes this thread has allocated and not freed.
fn live_bytes() -> i64 {
    LIVE.try_with(|live| live.get()).unwrap_or(0)
}

// SAFETY: every call is passed on to the system allocator as it came; the count is a side
// note that never allocates.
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

/// `RunMatch::bots_only`, each bot behind a probe: the same bots, made the same way (her decks'
/// walk graph built once and copied, ADR 0010), so the match is the one `bots::bots_only` plays.
fn probed_runner(
    config: &Arc<MatchConfig>,
    seen: &Arc<Mutex<Vec<Seen>>>,
    warm: bool,
) -> MatchRunner {
    let sim = MatchSim::create(config);
    if warm {
        // As the game does off its ticks (ShapeWarmer, ADR 0060): a match plays the same without.
        ShapeWarmer::warm(&sim, None);
    }

    let profile = Arc::new(
        BotProfile::for_tier(&config.data_root, &config.bot_tier)
            .expect("the bot profiles")
            .expect("the match's bot tier"),
    );
    BotInputSource::decks_like(config);
    let sources = (0..config.seats)
        .map(|seat| {
            let bot = BotInputSource::new(
                seat,
                Arc::clone(&profile),
                Arc::clone(config),
                Some(BotInputSource::floors_of(config)),
            );
            Box::new(Probe {
                bot,
                seat: seat as usize,
                seen: Arc::clone(seen),
            }) as Box<dyn InputSource>
        })
        .collect();
    MatchRunner::new(sim, sources)
}

// ---------------------------------------------------------------------------------------------
// Findings

#[derive(Clone)]
struct Finding {
    kind: &'static str,
    hard: bool,
    tick: i32,
    seat: i32,
    detail: String,
}

const KEPT_PER_KIND: usize = 12;

#[derive(Default)]
struct Findings {
    counts: BTreeMap<&'static str, (bool, usize)>,
    kept: Vec<Finding>,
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
    /// The seats asked for, and those played (fewer on a ship that takes fewer).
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
    /// When her sinking is over, in seconds of match (-1 for never).
    sunk_s: i32,
    memory: Memory,
    /// The eye in her solids, by place (`EyeHit::place`).
    eyes: BTreeMap<String, EyePlace>,
    /// The input log's bytes as a replay keeps them (ADR 0062), and the seconds its replay took.
    log_bytes: usize,
    replay_s: f64,
}

/// A place where a seat's eye was in her solids during a match: seat-ticks there, the first
/// time and seat, and the deepest the eye went through an underside.
#[derive(Clone)]
struct EyePlace {
    ticks: u64,
    first_tick: i32,
    first_seat: i32,
    deepest: f64,
    detail: String,
}

/// A match's memory, in bytes its thread held: loaded, at most, at its end; what its ticks added
/// by part (the bots free the step's snapshots, so their share goes below nought); and what was
/// still held once it was dropped (a leak, but for the outcome's own strings).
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

/// More than this still held on a match's thread once it is dropped is a leak: what the
/// outcome keeps (its findings' and slow ticks' few strings) is well under a megabyte.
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

/// The slowest ticks a match keeps.
const WORST_KEPT: usize = 3;

/// A slow tick: what its thread ran (`Ran`) and the wall's time, the bots' share of it (their
/// frames, and what they made of the snapshot), its slowest seat, and the events it made.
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

/// The cap as the options give it.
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

// ---------------------------------------------------------------------------------------------
// The checks

/// Per seat, what the checks carry from tick to tick.
#[derive(Clone)]
struct Watch {
    was_out: bool,
    out_tick: i32,
    /// Off-floor ticks on end, and the reason the first of them gave.
    off_floor: i32,
    off_why: String,
    /// The stuck detector: where the seat stood when the window opened, and on what piece.
    anchor: Vec2,
    anchor_piece: i32,
    since: i32,
    asked: i32,
    grounded: i32,
    /// Ticks on a floor steeper than a body grips (SeatRules' grip angle, less in water): it
    /// slides, and past its stand limit walks only along the corner it slid into (Movement).
    steep: i32,
    intents: [i32; Intent::COUNT as usize],
}

impl Watch {
    fn new() -> Self {
        Watch {
            was_out: false,
            out_tick: -1,
            off_floor: 0,
            off_why: String::new(),
            anchor: Vec2::new(f64::NAN, f64::NAN),
            anchor_piece: -1,
            since: 0,
            asked: 0,
            grounded: 0,
            steep: 0,
            intents: [0; Intent::COUNT as usize],
        }
    }

    fn reopen(&mut self, at: Vec2, piece: i32, tick: i32) {
        self.anchor = at;
        self.anchor_piece = piece;
        self.since = tick;
        self.asked = 0;
        self.grounded = 0;
        self.steep = 0;
        self.intents = [0; Intent::COUNT as usize];
    }
}

/// The slope, in degrees, of the floors a seat on a piece stands on in its frame (Faces): the
/// pose's, as the frame reads it (Faces.Framed).
fn slope_of(pose: &Arc<ShipPose>, piece: i32, up: i32) -> f64 {
    let pose = pose.of_piece(piece);
    let framed = pose.transform * Transform3D::new(Faces::to_ship(up), Vec3::ZERO);
    Vec3::UP.angle_to(framed.basis * Vec3::UP).to_degrees()
}

struct Checker {
    hull: Rect2,
    stuck_ticks: i32,
    stuck_metres: f64,
    max_ticks: i32,
    watch: Vec<Watch>,
    left: i32,
    eye: EyeCheck,
    /// The win as it was told (ADR 0107): its tick, its winner and every seat's place then, held
    /// through the epilogue.
    won: Option<(i32, i32, Vec<i32>)>,
}

fn intent_name(i: usize) -> String {
    format!("{:?}", Intent::from_i32(i as i32).unwrap_or_default())
}

impl Checker {
    fn new(config: &MatchConfig, stuck_seconds: f64, stuck_metres: f64, max_ticks: i32) -> Self {
        Checker {
            hull: checks::hull_of(&config.ship),
            stuck_ticks: (stuck_seconds * Ticks::RATE as f64).round() as i32,
            stuck_metres,
            max_ticks,
            watch: vec![Watch::new(); config.seats as usize],
            left: config.seats,
            eye: EyeCheck::new(),
            won: None,
        }
    }

    /// Checks the match as a tick has left it.
    fn check(
        &mut self,
        runner: &MatchRunner,
        seen: &[Seen],
        out: &mut Findings,
        eyes: &mut BTreeMap<String, EyePlace>,
    ) {
        let sim = &runner.sim;
        let state = &sim.state;
        let tick = state.tick - 1; // the tick just stepped
        let live = state.phase != MatchPhase::Countdown;
        let pose = sim.pose();
        let rules = &sim.config.rules;
        let mut add = |kind, hard, seat: i32, detail: String| {
            out.add(Finding {
                kind,
                hard,
                tick,
                seat,
                detail,
            });
        };

        // Knockouts.
        let left = state.remaining();
        if left > self.left {
            add(
                "knockouts",
                true,
                -1,
                format!("seats left went up, {} to {left}", self.left),
            );
        }
        self.left = left;
        if live && !sim.is_over() {
            // A lone seat of two or more has won and plays on; nobody left ends it (ADR 0107).
            if left == 0 {
                add(
                    "knockouts",
                    true,
                    -1,
                    format!("match goes on with {left} seats left"),
                );
            }
            if left == 1 && state.seats.len() > 1 && state.winner() < 0 {
                add(
                    "knockouts",
                    true,
                    -1,
                    "one seat left in and the match not won".to_owned(),
                );
            }
        }
        self.epilogue(sim, &mut add);
        if sim.is_over() {
            let winner = state.winner();
            if winner >= 0 {
                let w = &state.seats[winner as usize];
                if w.is_out() && left > 0 {
                    add(
                        "knockouts",
                        true,
                        winner,
                        "the winner is out while another is in".to_owned(),
                    );
                }
            }
            if left == 1 && (winner < 0 || state.seats[winner as usize].is_out()) {
                add(
                    "knockouts",
                    true,
                    winner,
                    format!("one seat left but the winner is {winner}"),
                );
            }
        }

        for (i, p) in state.seats.iter().enumerate() {
            let w = &mut self.watch[i];
            let seat = p.seat;
            let finite = [p.pos.x, p.pos.y, p.pos.z, p.vel.x, p.vel.y, p.vel.z]
                .iter()
                .all(|v| v.is_finite());
            if !finite {
                add(
                    "non_finite",
                    true,
                    seat,
                    format!("pos={:?} vel={:?} body={:?}", p.pos, p.vel, p.body),
                );
            }

            // An out seat stays out, its tick and place as they were.
            if p.is_out() {
                if !w.was_out {
                    w.was_out = true;
                    w.out_tick = p.out_tick;
                    if p.out_tick < 0
                        || p.out_tick > tick
                        || p.place < 1
                        || p.place > state.seats.len() as i32
                    {
                        add(
                            "knockouts",
                            true,
                            seat,
                            format!("out with out_tick={} place={}", p.out_tick, p.place),
                        );
                    }
                } else if p.out_tick != w.out_tick {
                    add(
                        "knockouts",
                        true,
                        seat,
                        format!("out_tick moved from {} to {}", w.out_tick, p.out_tick),
                    );
                    w.out_tick = p.out_tick;
                }
                continue;
            }
            if w.was_out {
                add("knockouts", true, seat, "came back from out".to_owned());
                w.was_out = false;
            }
            if !finite || !live {
                continue;
            }

            let outside = checks::outside(self.hull, p.pos);
            if outside > 1000.0 || p.pos.y.abs() > 500.0 {
                add(
                    "left_world",
                    true,
                    seat,
                    format!("{:?} {}", p.body, checks::place(&sim.config, p)),
                );
                continue;
            }

            let grounded = p.body == PlayerBody::Grounded;
            if grounded && outside > 1.0 {
                add(
                    "outside_hull",
                    true,
                    seat,
                    format!(
                        "{outside:.2} m outside her decks, {}",
                        checks::place(&sim.config, p)
                    ),
                );
            }

            // Off its floor, for OFF_FLOOR_TICKS on end.
            let off = if grounded && !p.is_climbing() {
                checks::off_floor(sim, p)
            } else {
                None
            };
            match off {
                Some(why) => {
                    if w.off_floor == 0 {
                        w.off_why = why;
                    }
                    w.off_floor += 1;
                    if w.off_floor == OFF_FLOOR_TICKS {
                        let why = std::mem::take(&mut w.off_why);
                        add(
                            "off_floor",
                            true,
                            seat,
                            format!(
                                "{why}, for {OFF_FLOOR_TICKS} ticks; {}",
                                checks::place(&sim.config, p)
                            ),
                        );
                    }
                }
                None => w.off_floor = 0,
            }

            // The eye in her solids: once a match a place, and every tick counted by place.
            if let Some(hit) = self.eye.check(sim, p) {
                let detail = format!(
                    "{}, {}; eye=({:.2},{:.2},{:.2}) {}",
                    hit.place,
                    hit.depth(),
                    hit.eye.x,
                    hit.eye.y,
                    hit.eye.z,
                    checks::place(&sim.config, p)
                );
                let deep = hit.clip.over_underside;
                match eyes.get_mut(&hit.place) {
                    Some(e) => {
                        e.ticks += 1;
                        e.deepest = e.deepest.max(deep);
                    }
                    None => {
                        add("eye_in_solid", false, seat, detail.clone());
                        eyes.insert(
                            hit.place.clone(),
                            EyePlace {
                                ticks: 1,
                                first_tick: tick,
                                first_seat: seat,
                                deepest: deep,
                                detail,
                            },
                        );
                    }
                }
            }

            // Stuck: grounded, asking to walk, going nowhere.
            let at = Vec2::new(p.pos.x, p.pos.z);
            let moved = (at - w.anchor).length();
            // A window not yet opened has a NaN anchor: NaN is never under the metres.
            let within = moved.partial_cmp(&self.stuck_metres) == Some(std::cmp::Ordering::Less);
            if p.piece != w.anchor_piece || !within {
                w.reopen(at, p.piece, tick);
                continue;
            }
            let s = seen[i];
            w.asked += i32::from(s.walking);
            w.grounded += i32::from(grounded);
            let up = state.up.get(p.piece as usize).copied().unwrap_or(0);
            let depth = pose.of_piece(p.piece).water_height(p.pos) - p.pos.y;
            let grip = rules.wet_angle(rules.grip_angle_deg, depth.max(0.0));
            w.steep += i32::from(slope_of(&pose, p.piece, up) > grip);
            w.intents[s.does as usize] += 1;
            let span = tick - w.since;
            if span >= self.stuck_ticks {
                // Stuck is asking to walk most of the window, on its feet most of it, on a
                // floor it grips most of it: on one steeper the slope may pin it, as it should.
                if w.asked * 2 > span && w.grounded * 2 > span && w.steep * 2 <= span {
                    let mut intents: Vec<(usize, i32)> = w
                        .intents
                        .iter()
                        .copied()
                        .enumerate()
                        .filter(|(_, n)| *n > 0)
                        .collect();
                    intents.sort_by_key(|(i, n)| (std::cmp::Reverse(*n), *i));
                    let intents = intents
                        .iter()
                        .map(|(i, n)| format!("{}:{}", intent_name(*i), n))
                        .collect::<Vec<_>>()
                        .join(",");
                    add(
                        "stuck",
                        false,
                        seat,
                        format!(
                            "moved {moved:.2} m in {:.0} s, asked to walk {}% of it; does={:?} target={} intents=[{intents}]; {:?} {}",
                            span as f64 / Ticks::RATE as f64,
                            w.asked * 100 / span.max(1),
                            s.does,
                            s.target,
                            p.body,
                            checks::place(&sim.config, p)
                        ),
                    );
                }
                w.reopen(at, p.piece, tick);
            }
        }
    }

    /// The win and its epilogue (ADR 0107): once won, the winner and every place stay as they
    /// were told, and play goes on until the winner is out or her sinking is over.
    fn epilogue(&mut self, sim: &MatchSim, add: &mut impl FnMut(&'static str, bool, i32, String)) {
        let state = &sim.state;
        let tick = state.tick - 1;
        let places: Vec<i32> = state.seats.iter().map(|p| p.place).collect();
        let winner = state.winner();
        let Some((won_at, won_by, placed)) = &self.won else {
            if winner >= 0 {
                self.won = Some((tick, winner, places));
            }
            return;
        };
        if winner != *won_by
            || places.iter().zip(placed).any(|(now, then)| {
                // A seat out in the epilogue is placed only as the win placed it.
                now != then && *then != 0
            })
        {
            add(
                "epilogue",
                true,
                *won_by,
                format!(
                    "the result won at tick {won_at} changed: winner {winner}, places {places:?}"
                ),
            );
        }
        if sim.is_over() && !state.seats[*won_by as usize].is_out() {
            let end = sim.schedule.end_tick();
            if tick < end {
                add(
                    "epilogue",
                    true,
                    *won_by,
                    format!("over at tick {tick} with the winner in, before her end at {end}"),
                );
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

// ---------------------------------------------------------------------------------------------
// One match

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

/// `--trace`: a line per seat traced of the tick just stepped, when it is in the span.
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
            "tick={tick} seat={} {:?} pos=({:.3},{:.3},{:.3}) water={water:.2} vel=({:.2},{:.2},{:.2}) piece={} surface={} up={} action={:?} stagger={} stamina={:.2} does={:?} target={} stick=({},{}) buttons={}",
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
            s.buttons
        );
    }
}

/// The seats a ship's match of so many is played with, or why she takes none: under Crowd
/// mode's fewest, a ship that takes fewer plays her most (a tug's 6 for 8).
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
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        let config = bots::config(ship, seed, seats);
        let seen = Arc::new(Mutex::new(vec![Seen::default(); seats]));
        let mut runner = probed_runner(&config, &seen, o.warm);
        let timed = Arc::new(Timed::default());
        runner.set_spread(timed.clone());
        outcome.load_s = started.elapsed().as_secs_f64();
        memory.loaded = live_bytes() - before;
        let end = runner.sim.schedule.end_tick();
        outcome.sunk_s = end / Ticks::RATE;
        let max_ticks = match o.max_seconds {
            Some(s) => s as i32 * Ticks::RATE,
            None if end > 0 => end + GRACE_S * Ticks::RATE,
            None => 1800 * Ticks::RATE,
        };
        let mut checker = Checker::new(&config, o.stuck_seconds, o.stuck_metres, max_ticks);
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
            checker.check(&runner, &seen, &mut outcome.findings, &mut outcome.eyes);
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

/// Plays a match again from its log, every seat fed what it sent: why it is not the match
/// played, to the tick and digest it ended on, or `None` when it is.
fn replays(
    config: &Arc<MatchConfig>,
    log: &Arc<InputLog>,
    ticks: i32,
    digest: &str,
) -> Option<String> {
    let mut replay = MatchRunner::new(MatchSim::create(config), log.replay_sources());
    while !replay.is_over() && replay.tick() < ticks {
        replay.step();
    }
    (replay.tick() != ticks || replay.digest.hex() != digest).then(|| {
        format!(
            "replayed from its log to tick {} digest {}, played to tick {ticks} digest {digest}",
            replay.tick(),
            replay.digest.hex()
        )
    })
}

// ---------------------------------------------------------------------------------------------
// The digest baseline

/// The baseline's file: committed beside the crate, whatever folder the soak is run from.
fn baseline_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("soak_baseline.txt")
}

/// The baseline's digests by ship, seed and seats: a line each, `ship seed seats ticks digest`.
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

/// What a played match is held to in the baseline: its ticks and digest.
fn played_as(m: &Outcome) -> String {
    format!("{} {}", m.ticks, m.digest)
}

/// Each played match against the baseline: the changed ones' lines, and how many were held.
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

/// Writes this run's digests into the baseline, keeping the lines of matches it did not play.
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

// ---------------------------------------------------------------------------------------------
// The report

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
                "\"ticks\": {}, \"seconds\": {:.1}, \"sunk_s\": {}, \"over\": {}, \"winner\": {}, \"left\": {}, \"digest\": {}, \"load_s\": {:.2}, \"wall_s\": {:.2}, \"replay_s\": {:.2}, \"log_bytes\": {}, \"memory\": {}, \"tick_ms\": {{\"p50\": {:.3}, \"p99\": {:.3}, \"max\": {:.3}}}, \"worst_ticks\": [{}], \"panic\": {}, \"counts\": {{{}}}, \"findings\": [",
                m.ticks,
                m.ticks as f64 / Ticks::RATE as f64,
                m.sunk_s,
                m.over,
                m.winner,
                m.left,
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

    // Per ship and seats.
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

// ---------------------------------------------------------------------------------------------

fn main() {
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
        // RUST_BACKTRACE set: the panic's stack too, to follow a finding.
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
    // The heaviest first, so the last to finish is not a liner's crowd started late; the
    // report is in the jobs' own order.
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
    });
    let freed = Condvar::new();
    let done = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<Outcome>>> = Mutex::new((0..jobs.len()).map(|_| None).collect());
    std::thread::scope(|scope| {
        for _ in 0..o.threads.min(jobs.len()) {
            scope.spawn(|| loop {
                // The heaviest match not yet taken whose memory fits the budget beside those
                // playing (or any, when none is): crowds on a liner hold gigabytes each.
                let (job, need) = {
                    let mut board = board.lock().unwrap();
                    loop {
                        let mut waiting = false;
                        let fits = order.iter().copied().find(|&i| {
                            if board.taken[i] {
                                return false;
                            }
                            waiting = true;
                            let (ship, _, seats) = &jobs[i];
                            board.held_mb == 0
                                || board.held_mb + memory_mb(ship, *seats) <= o.memory_mb
                        });
                        if let Some(i) = fits {
                            let need = memory_mb(&jobs[i].0, jobs[i].2);
                            board.taken[i] = true;
                            board.held_mb += need;
                            break (Some(i), need);
                        }
                        if !waiting {
                            break (None, 0);
                        }
                        board = freed.wait(board).unwrap();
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
