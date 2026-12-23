//! Seats walked from her floors into her walls, held to what a player feels (`--help`).

use sim::body_hold::BodyHold;
use sim::input_frame::InputFrame;
use sim::match_config::MatchConfig;
use sim::match_sim::MatchSim;
use sim::player_state::{PlayerBody, PlayerState};
use sim::sink_scenario::SinkScenario;
use sim::snapshot_field::Snapshot;
use sim::surfaces::{Contact, RailBody};
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::sync::Mutex;

/// At most, to a batch: a ship seats no more than her data says.
const SEATS: usize = 32;
const SETTLE_TICKS: usize = 12;
/// Metres over its floor a seat is let fall from.
const LIFT: f64 = 0.05;
/// Seconds into the match her sinking is put off to.
const FAR_OFF: f64 = 3600.0;
/// Metres off her along x the seats not walking swim at.
const AWAY: f64 = 1000.0;
/// Metres a start may drift as it settles, and its feet lie from the floor asked.
const SETTLED_WITHIN: f64 = 0.02;
const FLOOR_WITHIN: f64 = 0.3;
/// Seconds at a walk's end it is judged over.
const JUDGED: f64 = 0.5;
/// Metres wider all round a body is asked what it touches: resolved, it touches at no depth.
const AHEAD: f64 = 0.03;
/// The share of the wish along a wall from which a slide is owed.
const SLIDE_OWED: f64 = 0.3;
/// The share of the speed owed under which a walk is snagged.
const SNAGGED: f64 = 0.35;
/// Metres walked in the judged time by a body that got nowhere.
const BUZZ_PATH: f64 = 0.02;
/// Under it a round foot is over an edge it is dropping past (ADR 0271).
const SUNK_IN: f64 = 0.1;
/// Metres a body is moved in a tick beyond its own speed, from which it is thrown.
const THROWN: f64 = 0.2;
const HOPS: usize = 2;

const HELP: &str = "\
contacts [SHIP...]: every ship by default; contacts-out/report.md, exit 1 on a finding.
  --grid M       metres between the starts over her floors (1.5)
  --dirs N       ways walked from each start (16)
  --seconds S    how long each walk is held (2)
  --room TEXT    only starts in rooms or on decks named so
  --limit N      findings listed for each ship and kind (12)
  --fine         one seat falling fast, so every seat is stepped finely (ADR 0110)
  --reference    without what is ours: her own platform's railings only, no rest in a corner
  --trace X Y Z DIR   one walk told tick by tick, with what stands near where it ended
Kinds: snag (under a third of the pace a wall owes it), buzz (walking, getting nowhere),
hop (leaving a level floor), sunk_in (10 cm into her after a tick), thrown (moved 20 cm
in a tick by no speed of its own). Her rooms under the waterline are dry and walked too.";

struct Options {
    ships: Vec<String>,
    grid: f64,
    seconds: f64,
    dirs: usize,
    room: Option<String>,
    trace: Option<(Vec3, usize)>,
    limit: usize,
    fine: bool,
    reference: bool,
}

fn options() -> Options {
    let mut o = Options {
        ships: Vec::new(),
        grid: 1.5,
        seconds: 2.0,
        dirs: 16,
        room: None,
        trace: None,
        limit: 12,
        fine: false,
        reference: false,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut number = |what: &str| -> f64 {
            args.next()
                .and_then(|text| text.parse().ok())
                .unwrap_or_else(|| panic!("{what}"))
        };
        match arg.as_str() {
            "--grid" => o.grid = number("--grid M"),
            "--seconds" => o.seconds = number("--seconds S"),
            "--dirs" => o.dirs = number("--dirs N") as usize,
            "--limit" => o.limit = number("--limit N") as usize,
            "--trace" => {
                let at = Vec3::new(number("X"), number("Y"), number("Z"));
                o.trace = Some((at, number("DIR") as usize));
            }
            "--room" => o.room = args.next().map(|text| text.to_lowercase()),
            "--fine" => o.fine = true,
            "--reference" => o.reference = true,
            "--help" | "-h" => {
                println!("{HELP}");
                std::process::exit(0);
            }
            name => o.ships.push(name.to_string()),
        }
    }
    if o.ships.is_empty() {
        o.ships = sim::fleet::Fleet::new(&bots::data_root(), None).names();
    }
    o
}

/// Level and dry for an hour: what holds a body is her alone.
fn calm(ship: &str, reference: bool) -> Arc<MatchConfig> {
    let base = bots::config(ship, 1, 0);
    let mut rules = (*base.rules).clone();
    if reference {
        rules.rail_near = false;
        rules.corner_rest = 0.0;
        rules.foot_round = 0.0;
        rules.end_bevel = 0.0;
    }

    let seats = (SEATS as i32).min(base.ship.max_seats);
    // Her own hit keeps her cells, so her rooms under the waterline are dry; it begins past any walk.
    let scenario = SinkScenario {
        starts_at: FAR_OFF,
        ..(*base.scenario).clone()
    };
    Arc::new(MatchConfig::new(
        &bots::data_root(),
        1,
        seats,
        Arc::new(rules),
        base.ship.clone(),
        Arc::new(scenario),
        0,
    ))
}

#[derive(Clone)]
struct Start {
    at: Vec3,
    place: String,
}

fn starts(config: &MatchConfig, o: &Options) -> Vec<Start> {
    let layout = &config.ship;
    let inset = config.rules.body_radius + 0.05;
    let mut found = Vec::new();
    let mut grid =
        |place: &str, corner: Vec2, size: Vec2, height: f64, keep: &dyn Fn(Vec2) -> bool| {
            let count =
                |length: f64| ((length - 2.0 * inset) / o.grid).floor().max(0.0) as usize + 1;
            if size.x < 2.0 * inset || size.y < 2.0 * inset {
                return;
            }
            let (across, along) = (count(size.x), count(size.y));
            let spare = |length: f64, n: usize| (length - (n - 1) as f64 * o.grid) * 0.5;
            for i in 0..across {
                for j in 0..along {
                    let point = corner
                        + Vec2::new(
                            spare(size.x, across) + i as f64 * o.grid,
                            spare(size.y, along) + j as f64 * o.grid,
                        );
                    if keep(point) {
                        found.push(Start {
                            at: Vec3::new(point.x, height, point.y),
                            place: place.to_string(),
                        });
                    }
                }
            }
        };
    let named = |name: &str| {
        o.room
            .as_ref()
            .is_none_or(|text| name.to_lowercase().contains(text))
    };
    for room in layout.rooms.iter().filter(|room| named(&room.name)) {
        grid(
            &room.name,
            room.area.position,
            room.area.size,
            room.floor_height,
            &|_| true,
        );
    }
    let roomed = |point: Vec2, height: f64| {
        layout
            .rooms
            .iter()
            .any(|room| (room.floor_height - height).abs() < 0.5 && room.area.has_point(point))
    };
    for deck in layout.platforms.iter().filter(|deck| named(&deck.name)) {
        let name = if deck.name.is_empty() {
            format!("deck at {:.2}", deck.height)
        } else {
            deck.name.clone()
        };
        grid(
            &name,
            deck.area.position,
            deck.area.size,
            deck.height,
            &|point| !roomed(point, deck.height),
        );
    }
    found
}

/// Batches of starts no two of which can meet in `reach` metres: one to a column of her.
fn batches(starts: &[Vec3], reach: f64, seats: usize) -> Vec<Vec<usize>> {
    let cell = reach + 1.0;
    let mut cells: BTreeMap<(i64, i64), Vec<usize>> = BTreeMap::new();
    for (index, at) in starts.iter().enumerate() {
        let key = ((at.x / cell).floor() as i64, (at.z / cell).floor() as i64);
        cells.entry(key).or_default().push(index);
    }
    let mut made = Vec::new();
    for colour in 0..9 {
        let own: Vec<&Vec<usize>> = cells
            .iter()
            .filter(|((x, z), _)| x.rem_euclid(3) + 3 * z.rem_euclid(3) == colour)
            .map(|(_, list)| list)
            .collect();
        let rounds = own.iter().map(|list| list.len()).max().unwrap_or(0);
        for round in 0..rounds {
            let picked: Vec<usize> = own
                .iter()
                .filter_map(|list| list.get(round).copied())
                .collect();
            made.extend(picked.chunks(seats).map(<[usize]>::to_vec));
        }
    }
    made
}

fn wish_of(dir: usize, dirs: usize) -> Vec2 {
    let angle = std::f64::consts::TAU * dir as f64 / dirs as f64;
    Vec2::new(angle.cos(), angle.sin())
}

fn put(seat: &mut PlayerState, at: Vec3) {
    seat.pos = at;
    seat.vel = Vec3::new(0.0, 0.0, 0.0);
    seat.body = PlayerBody::Airborne;
    seat.surface = -1;
    seat.fall_from = at.y;
    seat.hang = 0;
    seat.climb_left = 0;
}

/// What a body `wider` all round touches, stood `ahead` of the seat.
fn pressed(sim: &MatchSim, seat: &PlayerState, wider: f64, ahead: Vec2) -> Vec<Contact> {
    let surfaces = sim.surfaces.borrow();
    let mut rules = (*sim.config.rules).clone();
    rules.body_radius += wider;
    let rules = Arc::new(rules);
    let mut there = seat.clone();
    there.pos = seat.pos + Vec3::new(ahead.x, 0.0, ahead.y);
    let mut found = BodyHold::contacts(&surfaces, &rules, &there, there.pos, 0.0);
    if seat.body == PlayerBody::Grounded {
        found.extend(surfaces.rail_contacts(
            &RailBody {
                ship_point: there.pos,
                radius: rules.body_radius,
                surface: seat.surface,
                step: rules.step_height,
                railing_height: rules.railing_height,
                near: rules.rail_near,
                bevel: rules.end_bevel,
            },
            Some(planar(seat.pos)),
            None,
        ));
    }
    found
}

/// What holds a seat walking along `wish`: what it touches, and what a tick's walk on would meet.
fn holding(sim: &MatchSim, seat: &PlayerState, wish: Vec2) -> Vec<Contact> {
    let stride = wish * (sim.config.rules.walk_speed * Ticks::SECONDS_PER_TICK);
    let mut walls = pressed(sim, seat, AHEAD, Vec2::ZERO);
    let ahead = pressed(sim, seat, 0.0, stride);
    for wall in &ahead {
        // Pushed out of what it would meet, what it meets behind it makes a slot of the two.
        let out = stride + (wall.normal * wall.depth);
        let behind = pressed(sim, seat, 0.0, out).into_iter();
        walls.extend(
            behind
                .filter(|other| other.normal.dot(wall.normal) < 0.0)
                .map(|other| Contact {
                    depth: other.depth + wall.depth,
                    ..other
                }),
        );
    }
    walls.extend(ahead);
    walls
}

#[derive(Clone, Default)]
struct Walk {
    track: Vec<Vec3>,
    grounded: Vec<bool>,
    /// The deepest it lay in her solids after a tick.
    deepest: f64,
    /// Ticks in a row it lies over `SUNK_IN` deep, now and at the most.
    sunk: usize,
    sunk_most: usize,
    /// The furthest a tick moved it beyond its own speed, in her plane.
    thrown: f64,
    hops: usize,
    swam: bool,
    /// Each tick, the speed the body is allowed there: a crawl under a low deck.
    cap: Vec<f64>,
    /// Each tick, the share of the wish owed along what it pressed on; 1 in the open.
    owed: Vec<f64>,
    walls: Vec<Contact>,
}

/// The match as it began with these seats let fall where they are asked, the rest in the sea.
fn stage(sim: &mut MatchSim, fresh: &Snapshot, from: &[Vec3], fine: bool) {
    sim.restore(fresh);
    let last = sim.state.seats.len() - 1;
    for (seat, state) in sim.state.seats.iter_mut().enumerate() {
        match from.get(seat) {
            Some(at) => put(state, *at),
            // One body falling fast has the sim step every seat finely (ADR 0110).
            None if fine && seat == last => put(state, Vec3::new(AWAY, 4000.0, 0.0)),
            None => put(state, Vec3::new(AWAY + 6.0 * seat as f64, 0.0, 0.0)),
        }
    }
}

/// One batch: each seat let fall and stand, then walked with the stick held along `wish`.
fn walk(
    sim: &mut MatchSim,
    fresh: &Snapshot,
    from: &[Vec3],
    wish: Option<Vec2>,
    ticks: usize,
    fine: bool,
) -> Vec<Walk> {
    stage(sim, fresh, from, fine);
    let mut walks = vec![Walk::default(); from.len()];
    let still = sim::vec2i::Vec2i::new(0, 0);
    let axes = wish.map_or(still, InputFrame::quantize);
    let yaw = wish.map_or(0, |wish| InputFrame::quantize_yaw(wish.y.atan2(wish.x)));
    for step in 0..SETTLE_TICKS + ticks {
        let tick = sim.state.tick;
        let walking = step >= SETTLE_TICKS;
        let frames: Vec<Option<InputFrame>> = (0..sim.state.seats.len())
            .map(|seat| {
                let axes = if walking && seat < from.len() {
                    axes
                } else {
                    still
                };
                Some(InputFrame::new(seat as i32, tick, axes, 0, yaw))
            })
            .collect();
        sim.step(&frames);
        if step + 1 < SETTLE_TICKS {
            continue;
        }
        for (seat, walk) in walks.iter_mut().enumerate() {
            let state = &sim.state.seats[seat];
            let grounded = state.body == PlayerBody::Grounded;
            walk.swam |= state.body == PlayerBody::Swimming;
            if walk.grounded.last() == Some(&true) && !grounded && !walk.swam {
                walk.hops += 1;
            }
            if let Some(&before) = walk.track.last().filter(|_| !walk.swam) {
                let own = planar(state.vel) * Ticks::SECONDS_PER_TICK;
                let moved = planar(state.pos) - planar(before);
                walk.thrown = walk.thrown.max((moved - own).length());
            }
            walk.track.push(state.pos);
            walk.grounded.push(grounded);
            let mut deep: f64 = 0.0;
            for contact in pressed(sim, state, 0.0, Vec2::ZERO) {
                if !walk.swam {
                    deep = deep.max(contact.depth);
                }
            }
            walk.deepest = walk.deepest.max(deep);
            walk.sunk = if deep > SUNK_IN { walk.sunk + 1 } else { 0 };
            walk.sunk_most = walk.sunk_most.max(walk.sunk);
            let rules = &sim.config.rules;
            let low = rules.height_at(&sim.surfaces.borrow(), state.pos) < rules.body_height;
            walk.cap.push(if low {
                rules.crawl_speed
            } else {
                rules.walk_speed
            });
            if let Some(wish) = wish {
                let walls = holding(sim, state, wish);
                walk.owed.push(if walls.is_empty() {
                    1.0
                } else {
                    owed(wish, &walls, sim.config.rules.body_give)
                });
                walk.walls = walls;
            }
        }
    }
    walks
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Kind {
    Snag,
    Buzz,
    Hop,
    SunkIn,
    Thrown,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Snag => "snag",
            Kind::Buzz => "buzz",
            Kind::Hop => "hop",
            Kind::SunkIn => "sunk_in",
            Kind::Thrown => "thrown",
        }
    }
}

struct Finding {
    kind: Kind,
    start: usize,
    dir: usize,
    /// The worse the higher.
    worth: f64,
    said: String,
}

#[derive(Default)]
struct Tally {
    walks: usize,
    free: usize,
    left: usize,
    cornered: usize,
    pushing: usize,
    slid: usize,
    /// Of each slide, its speed over what was owed.
    kept: Vec<f64>,
}

fn planar(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// The share of the wish a body is owed along what it presses on; nought in a corner or a slot.
fn owed(wish: Vec2, walls: &[Contact], give: f64) -> f64 {
    let slot = walls.iter().enumerate().any(|(at, wall)| {
        let squeezes = |other: &Contact| {
            other.normal.dot(wall.normal) < 0.0 && wall.depth + other.depth > give + 2.0 * AHEAD
        };
        walls[at + 1..].iter().any(squeezes)
    });
    if slot {
        return 0.0;
    }
    let mut most: f64 = 0.0;
    for wall in walls {
        let into = -wish.dot(wall.normal);
        if into <= 0.0 {
            continue;
        }
        let along = wish + wall.normal * into;
        let free = walls.iter().all(|other| along.dot(other.normal) > -1e-3);
        if free {
            most = most.max(along.length());
        }
    }
    most
}

fn judge(
    walk: &Walk,
    speed: f64,
    start: usize,
    dir: usize,
    tally: &mut Tally,
    findings: &mut Vec<Finding>,
) {
    tally.walks += 1;
    let window = Ticks::from_seconds(JUDGED) as usize;
    let last = walk.track.len() - 1;
    let from = last - window;
    if walk.deepest > SUNK_IN {
        findings.push(Finding {
            kind: Kind::SunkIn,
            start,
            dir,
            worth: walk.deepest,
            said: format!(
                "{:.3} m into her after a tick, over 10 cm {} in a row",
                walk.deepest, walk.sunk_most
            ),
        });
    }
    if walk.thrown > THROWN {
        findings.push(Finding {
            kind: Kind::Thrown,
            start,
            dir,
            worth: walk.thrown,
            said: format!(
                "moved {:.3} m in a tick by no speed of its own",
                walk.thrown
            ),
        });
    }
    let level = (walk.track[last].y - walk.track[0].y).abs() < 0.05;
    if walk.hops >= HOPS && level {
        findings.push(Finding {
            kind: Kind::Hop,
            start,
            dir,
            worth: walk.hops as f64,
            said: format!("left the floor {} times on the level", walk.hops),
        });
    }
    let steady = walk.grounded[from..].iter().all(|grounded| *grounded)
        && (walk.track[last].y - walk.track[from].y).abs() < 0.05;
    if !steady {
        tally.left += 1;
        return;
    }
    let net = (planar(walk.track[last]) - planar(walk.track[from])).length();
    let path: f64 = (from..last)
        .map(|at| (planar(walk.track[at + 1]) - planar(walk.track[at])).length())
        .sum();
    let pace = net / JUDGED;
    if path > BUZZ_PATH && net < path * 0.5 {
        findings.push(Finding {
            kind: Kind::Buzz,
            start,
            dir,
            worth: path - net,
            said: format!("walked {path:.3} m to get {net:.3} m in the last {JUDGED} s"),
        });
    }
    if walk.walls.is_empty() {
        tally.free += 1;
        return;
    }
    if walk.walls.iter().any(|wall| wall.prop != -1) {
        tally.pushing += 1;
        return;
    }
    // The least owed over the time judged: a body rounding a corner is owed little while it turns.
    let turning = walk.owed.len() - window;
    let share = walk.owed[turning..].iter().copied().fold(1.0, f64::min);
    if share < SLIDE_OWED {
        tally.cornered += 1;
        return;
    }
    let speed = walk.cap[turning..].iter().copied().fold(speed, f64::min);
    let kept = pace / (speed * share);
    tally.slid += 1;
    tally.kept.push(kept);
    if kept < SNAGGED {
        let normals: Vec<String> = walk
            .walls
            .iter()
            .map(|wall| {
                let what = match (wall.railing, wall.prop) {
                    (-1, -1) => "wall",
                    (-1, _) => "prop",
                    _ => "railing",
                };
                format!("{what} ({:.2}, {:.2})", wall.normal.x, wall.normal.y)
            })
            .collect();
        findings.push(Finding {
            kind: Kind::Snag,
            start,
            dir,
            worth: share * (1.0 - kept),
            said: format!(
                "{pace:.2} m/s where {:.2} is owed along a {}",
                speed * share,
                normals.join(" ")
            ),
        });
    }
}

struct Shipped {
    name: String,
    starts: Vec<Start>,
    stood: usize,
    tally: Tally,
    findings: Vec<Finding>,
    seconds: f64,
}

fn probe(ship: &str, o: &Options) -> Shipped {
    let began = std::time::Instant::now();
    let config = calm(ship, o.reference);
    let asked = starts(&config, o);
    let ticks = Ticks::from_seconds(o.seconds) as usize;
    let speed = config.rules.walk_speed;
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().div_ceil(2));

    // Each start let fall and stand: kept where it stands still, on its floor, clear of her.
    let lifted: Vec<Vec3> = asked
        .iter()
        .map(|start| start.at + Vec3::new(0.0, LIFT, 0.0))
        .collect();
    let seats = config.seats as usize - usize::from(o.fine);
    let settling = batches(&lifted, 1.0, seats);
    let stood: Mutex<Vec<bool>> = Mutex::new(vec![false; asked.len()]);
    spread(&config, threads, &settling, |sim, fresh, batch| {
        let from: Vec<Vec3> = batch.iter().map(|&start| lifted[start]).collect();
        let walks = walk(sim, fresh, &from, None, 0, o.fine);
        let mut stood = stood.lock().expect("stood");
        for (walk, &start) in walks.iter().zip(batch) {
            let end = *walk.track.last().expect("a tick");
            let still = (planar(end) - planar(asked[start].at)).length() < SETTLED_WITHIN
                && (end.y - asked[start].at.y).abs() < FLOOR_WITHIN
                && walk.grounded.last() == Some(&true)
                && walk.deepest <= 0.0;
            stood[start] = still;
        }
    });
    let stood = stood.into_inner().expect("stood");
    let kept: Vec<usize> = (0..asked.len()).filter(|&start| stood[start]).collect();
    let places: Vec<Vec3> = kept.iter().map(|&start| lifted[start]).collect();

    let walking = batches(&places, speed * o.seconds, seats);
    let jobs: Vec<(usize, &Vec<usize>)> = (0..o.dirs)
        .flat_map(|dir| walking.iter().map(move |batch| (dir, batch)))
        .collect();
    let found: Mutex<(Tally, Vec<Finding>)> = Mutex::new((Tally::default(), Vec::new()));
    spread(&config, threads, &jobs, |sim, fresh, &(dir, batch)| {
        let wish = wish_of(dir, o.dirs);
        let from: Vec<Vec3> = batch.iter().map(|&place| places[place]).collect();
        let walks = walk(sim, fresh, &from, Some(wish), ticks, o.fine);
        let mut tally = Tally::default();
        let mut findings = Vec::new();
        for (walk, &place) in walks.iter().zip(batch.iter()) {
            judge(walk, speed, kept[place], dir, &mut tally, &mut findings);
        }
        let mut found = found.lock().expect("found");
        found.0.walks += tally.walks;
        found.0.free += tally.free;
        found.0.left += tally.left;
        found.0.cornered += tally.cornered;
        found.0.pushing += tally.pushing;
        found.0.slid += tally.slid;
        found.0.kept.extend(tally.kept);
        found.1.extend(findings);
    });
    let (tally, mut findings) = found.into_inner().expect("found");
    findings.sort_by_key(|a| (a.kind, a.start, a.dir));
    Shipped {
        name: ship.to_string(),
        starts: asked,
        stood: kept.len(),
        tally,
        findings,
        seconds: began.elapsed().as_secs_f64(),
    }
}

/// Every job done once, each thread on a sim of its own.
fn spread<J: Sync>(
    config: &Arc<MatchConfig>,
    threads: usize,
    jobs: &[J],
    work: impl Fn(&mut MatchSim, &Snapshot, &J) + Sync,
) {
    let next = AtomicUsize::new(0);
    // The first match made bakes her sinking into the config the threads share.
    drop(MatchSim::create(config));
    std::thread::scope(|scope| {
        for _ in 0..threads.min(jobs.len()).max(1) {
            scope.spawn(|| {
                let mut sim = MatchSim::create(config);
                let fresh = sim.snapshot();
                loop {
                    let job = next.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = jobs.get(job) else {
                        break;
                    };
                    work(&mut sim, &fresh, job);
                }
            });
        }
    });
}

fn trace(ship: &str, at: Vec3, dir: usize, o: &Options) {
    let config = calm(ship, o.reference);
    let mut sim = MatchSim::create(&config);
    let fresh = sim.snapshot();
    let wish = wish_of(dir, o.dirs);
    let ticks = Ticks::from_seconds(o.seconds) as usize;
    stage(&mut sim, &fresh, &[at + Vec3::new(0.0, LIFT, 0.0)], o.fine);
    println!(
        "{ship}: from ({:.3}, {:.3}, {:.3}) along ({:.2}, {:.2})",
        at.x, at.y, at.z, wish.x, wish.y
    );
    for step in 0..SETTLE_TICKS + ticks {
        let tick = sim.state.tick;
        let frames: Vec<Option<InputFrame>> = (0..sim.state.seats.len())
            .map(|seat| {
                let axes = if seat == 0 && step >= SETTLE_TICKS {
                    InputFrame::quantize(wish)
                } else {
                    sim::vec2i::Vec2i::new(0, 0)
                };
                Some(InputFrame::new(
                    seat as i32,
                    tick,
                    axes,
                    0,
                    InputFrame::quantize_yaw(wish.y.atan2(wish.x)),
                ))
            })
            .collect();
        sim.step(&frames);
        if step + 1 < SETTLE_TICKS {
            continue;
        }
        let step = step + 1 - SETTLE_TICKS;
        let state = &sim.state.seats[0];
        let walls: Vec<String> = holding(&sim, state, wish)
            .iter()
            .map(|wall| {
                format!(
                    "n({:.2}, {:.2}) d{:.3} p{}",
                    wall.normal.x, wall.normal.y, wall.depth, wall.prop
                )
            })
            .collect();
        for prop in sim.state.props.iter().filter(|prop| {
            (planar(prop.pos) - planar(state.pos)).length() < 2.0
                && (prop.pos.y - state.pos.y).abs() < 2.0
                && prop.vel.length() > 0.01
        }) {
            println!(
                "    prop {} at ({:.3}, {:.3}, {:.3}) vel ({:.2}, {:.2}, {:.2}) {:?}",
                prop.prop,
                prop.pos.x,
                prop.pos.y,
                prop.pos.z,
                prop.vel.x,
                prop.vel.y,
                prop.vel.z,
                prop.body
            );
        }
        println!(
            "{step:3} pos ({:.4}, {:.4}, {:.4}) vel ({:.2}, {:.2}, {:.2}) {:?} surface {} | {}",
            state.pos.x,
            state.pos.y,
            state.pos.z,
            state.vel.x,
            state.vel.y,
            state.vel.z,
            state.body,
            state.surface,
            walls.join("; ")
        );
    }
    println!("near where it ended:");
    near(&config, sim.state.seats[0].pos, 1.2);
}

/// Her data within `reach` of a point, at a body's height: what a trace's walls are.
fn near(config: &MatchConfig, at: Vec3, reach: f64) {
    let layout = &config.ship;
    let point = planar(at);
    let by = |area: sim::rect2::Rect2| {
        let nearest = point.clamp(area.position, area.end());
        (nearest - point).length()
    };
    let (low, high) = (at.y - 1.0, at.y + config.rules.body_height);
    let rect = |area: sim::rect2::Rect2| {
        let end = area.end();
        format!(
            "x {:.3}..{:.3} z {:.3}..{:.3}",
            area.position.x, end.x, area.position.y, end.y
        )
    };
    for (index, blocker) in layout.blockers.iter().enumerate() {
        if blocker.top < low || blocker.bottom > high {
            continue;
        }
        let round = blocker.shape != sim::ship_blocker::BlockerShape::Box;
        let far = if round {
            (blocker.centre - point).length() - blocker.radius
        } else {
            by(blocker.area)
        };
        if far < reach {
            let shape = if round {
                format!(
                    "round at ({:.3}, {:.3}) r {:.3}",
                    blocker.centre.x, blocker.centre.y, blocker.radius
                )
            } else {
                rect(blocker.area)
            };
            println!(
                "  blocker {index} {:?} {shape} y {:.3}..{:.3} prop {} {:.2} m off",
                blocker.name,
                blocker.bottom,
                blocker.top,
                blocker.prop,
                far.max(0.0)
            );
        }
    }
    for (index, prop) in layout.props.iter().enumerate() {
        let far = (planar(prop.pos) - point).length() - prop.radius - prop.half.length();
        if far < reach && prop.pos.y < high && prop.pos.y + prop.height > low {
            println!(
                "  prop {index} {} from ({:.3}, {:.3}, {:.3}) half ({:.2}, {:.2}) r {:.2} high {:.2} mass {:.0}",
                prop.kind, prop.pos.x, prop.pos.y, prop.pos.z, prop.half.x, prop.half.y, prop.radius, prop.height, prop.mass
            );
        }
    }
    for (index, deck) in layout.platforms.iter().enumerate() {
        if deck.height > low && deck.height < high && by(deck.area) < reach {
            println!(
                "  deck {index} {:?} {} at {:.3} slab {}",
                deck.name,
                rect(deck.area),
                deck.height,
                deck.slab
            );
        }
    }
    for (index, ramp) in layout.ramps.iter().enumerate() {
        let (bottom, top) = (
            ramp.start_height.min(ramp.end_height),
            ramp.start_height.max(ramp.end_height),
        );
        if top > low && bottom < high && by(ramp.area) < reach {
            println!(
                "  ramp {index} {} {:?} {:.3} to {:.3}",
                rect(ramp.area),
                ramp.axis,
                ramp.start_height,
                ramp.end_height
            );
        }
    }
    for (index, rail) in layout.railings.iter().enumerate() {
        let height = layout.platforms[rail.platform as usize].height;
        let (along, to) = (rail.to - rail.from, point - rail.from);
        let share = (to.dot(along) / along.dot(along)).clamp(0.0, 1.0);
        let far = (rail.from + along * share - point).length();
        if (height - at.y).abs() < 1.0 && far < reach {
            println!(
                "  railing {index} ({:.3}, {:.3}) to ({:.3}, {:.3}) on the deck at {height:.3}",
                rail.from.x, rail.from.y, rail.to.x, rail.to.y
            );
        }
    }
}

fn share(part: usize, whole: usize) -> f64 {
    100.0 * part as f64 / whole.max(1) as f64
}

fn main() {
    shoal_jobs::give_way();
    let o = options();
    if let Some((at, dir)) = o.trace {
        trace(&o.ships[0], at, dir, &o);
        return;
    }
    let mut report = String::from("# How a body meets her\n\n");
    let _ = writeln!(
        report,
        "Seats stood every {} m on her floors, level and dry, and walked {} s in {} directions. Her sinking is put off, her cells kept: her rooms under the waterline are dry and walked too. A slide is held to the crawl's speed under a low deck.",
        o.grid, o.seconds, o.dirs
    );
    report.push_str("| ship | starts | stood | walks | free | left the floor | cornered | pushing | slid | slide kept p5 | p50 | snag | buzz | hop | sunk_in | thrown |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n");
    let mut listed = String::new();
    let mut total = 0;
    for ship in &o.ships {
        let mut shipped = probe(ship, &o);
        let count = |kind: Kind| shipped.findings.iter().filter(|f| f.kind == kind).count();
        shipped.tally.kept.sort_by(f64::total_cmp);
        let at = |share: f64| {
            let kept = &shipped.tally.kept;
            kept.get(((kept.len() as f64 * share) as usize).min(kept.len().saturating_sub(1)))
                .copied()
                .unwrap_or(f64::NAN)
        };
        let t = &shipped.tally;
        let _ = writeln!(
            report,
            "| {} | {} | {} | {} | {:.0}% | {:.0}% | {:.0}% | {:.0}% | {:.0}% | {:.2} | {:.2} | {} | {} | {} | {} | {} |",
            shipped.name,
            shipped.starts.len(),
            shipped.stood,
            t.walks,
            share(t.free, t.walks),
            share(t.left, t.walks),
            share(t.cornered, t.walks),
            share(t.pushing, t.walks),
            share(t.slid, t.walks),
            at(0.05),
            at(0.5),
            count(Kind::Snag),
            count(Kind::Buzz),
            count(Kind::Hop),
            count(Kind::SunkIn),
            count(Kind::Thrown),
        );
        total += shipped.findings.len();
        println!(
            "{}: {} walks from {} starts in {:.0} s: {} snag, {} buzz, {} hop, {} sunk_in, {} thrown",
            shipped.name,
            t.walks,
            shipped.stood,
            shipped.seconds,
            count(Kind::Snag),
            count(Kind::Buzz),
            count(Kind::Hop),
            count(Kind::SunkIn),
            count(Kind::Thrown)
        );
        for kind in [
            Kind::Snag,
            Kind::Buzz,
            Kind::Hop,
            Kind::SunkIn,
            Kind::Thrown,
        ] {
            let mut of_kind: Vec<&Finding> =
                shipped.findings.iter().filter(|f| f.kind == kind).collect();
            if of_kind.is_empty() {
                continue;
            }
            let mut by_place: BTreeMap<&str, usize> = BTreeMap::new();
            for finding in &of_kind {
                *by_place
                    .entry(shipped.starts[finding.start].place.as_str())
                    .or_default() += 1;
            }
            let mut places: Vec<(&str, usize)> = by_place.into_iter().collect();
            places.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
            let _ = writeln!(
                listed,
                "\n## {}: {} ({})\n",
                shipped.name,
                kind.name(),
                of_kind.len()
            );
            let most: Vec<String> = places
                .iter()
                .take(o.limit)
                .map(|(place, n)| format!("{place} {n}"))
                .collect();
            let _ = writeln!(listed, "By place: {}.\n", most.join(", "));
            if matches!(kind, Kind::SunkIn | Kind::Thrown) {
                let within = |from: f64, to: f64| {
                    let deep = |f: &&&Finding| f.worth >= from && f.worth < to;
                    of_kind.iter().filter(deep).count()
                };
                let _ = writeln!(
                    listed,
                    "By metres: under 0.2 {}, to 0.3 {}, to 0.4 {}, over {}.\n",
                    within(0.0, 0.2),
                    within(0.2, 0.3),
                    within(0.3, 0.4),
                    within(0.4, f64::INFINITY)
                );
            }
            of_kind.sort_by(|a, b| {
                b.worth
                    .total_cmp(&a.worth)
                    .then(a.start.cmp(&b.start))
                    .then(a.dir.cmp(&b.dir))
            });
            for finding in of_kind.iter().take(o.limit) {
                let start = &shipped.starts[finding.start];
                let _ = writeln!(
                    listed,
                    "- {}: {}. `-- {} --trace {:.4} {:.4} {:.4} {} --dirs {} --seconds {}`",
                    start.place,
                    finding.said,
                    shipped.name,
                    start.at.x,
                    start.at.y,
                    start.at.z,
                    finding.dir,
                    o.dirs,
                    o.seconds
                );
            }
        }
    }
    report.push_str(&listed);
    std::fs::create_dir_all("contacts-out").expect("contacts-out");
    std::fs::write("contacts-out/report.md", &report).expect("contacts-out/report.md");
    if total == 0 {
        println!("contacts: CLEAN");
    } else {
        println!("contacts: {total} findings");
        std::process::exit(1);
    }
}
