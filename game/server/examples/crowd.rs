//! Players played by a program, a thread a room, until the server's ticks fall under 30 Hz.
//! ```text
//! cargo run --release -p server --example crowd -- --players 64 [--per-room 8] [--ship titanic]
//!     [--seats N] [--quick] [--bots] [--seconds 120] [--every 5] [--stagger S] [--server URL]
//! ```

use net::shared_source::held;
use net::{ClientEvent, ClientState, NetRules, PlayedMatch, RemoteMatch, RoomClient, Transport};
use shoal_net::{Limits, WebSocketTransport};
use sim::ai::bot_input_source::BotInputSource;
use sim::ai::bot_profile::BotProfile;
use sim::input_frame::InputFrame;
use sim::input_source::InputSource;
use sim::match_choices::MatchChoices;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Socket = Arc<Mutex<WebSocketTransport>>;

struct Args {
    server: String,
    players: usize,
    per_room: usize,
    ship: String,
    seats: i32,
    quick: bool,
    bots: bool,
    seconds: f64,
    every: f64,
    stagger: f64,
}

fn args() -> Args {
    let mut parsed = Args {
        server: "ws://127.0.0.1:47923/ws".into(),
        players: 8,
        per_room: 8,
        ship: String::new(),
        seats: 0,
        quick: false,
        bots: false,
        seconds: 60.0,
        every: 5.0,
        stagger: 0.0,
    };
    let given: Vec<String> = std::env::args().skip(1).collect();
    let mut at = 0;
    while at < given.len() {
        let key = given[at].as_str();
        match key {
            "--quick" => parsed.quick = true,
            "--bots" => parsed.bots = true,
            _ => {
                at += 1;
                let value = given.get(at).cloned().unwrap_or_default();
                let number = || {
                    value
                        .parse::<f64>()
                        .unwrap_or_else(|_| panic!("{key} {value}"))
                };
                match key {
                    "--server" => parsed.server.clone_from(&value),
                    "--players" => parsed.players = number() as usize,
                    "--per-room" => parsed.per_room = number() as usize,
                    "--ship" => parsed.ship.clone_from(&value),
                    "--seats" => parsed.seats = number() as i32,
                    "--seconds" => parsed.seconds = number(),
                    "--every" => parsed.every = number(),
                    "--stagger" => parsed.stagger = number(),
                    _ => panic!("no switch {key}"),
                }
            }
        }
        at += 1;
    }
    parsed
}

/// A room's last window, as its thread saw it.
#[derive(Default, Clone)]
struct RoomSeen {
    connected: usize,
    playing: usize,
    /// Host ticks a second over the window, per playing player.
    rates: Vec<f64>,
    /// Longest wall time between two newer snapshots, ms.
    stall_ms: f64,
    resim_mean: f64,
    step_ms: f64,
    ended: usize,
    refused: BTreeMap<i32, usize>,
    closed: BTreeMap<i32, usize>,
}

/// Walks in circles and shoves now and then: a seat's input that costs its client nothing.
struct Wanderer {
    seat: i32,
}

impl InputSource for Wanderer {
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        let turn = f64::from(tick) * 0.02 + f64::from(self.seat);
        let stick = InputFrame::quantize(Vec2::from_angle(turn) * 0.8);
        let look = InputFrame::quantize_yaw(f64::from(tick) * 0.026);
        let shove = (tick + self.seat * 7) % 45 < 3;
        let buttons = if shove { InputFrame::SHOVE } else { 0 };
        Some(InputFrame::new(self.seat, tick, stick, buttons, look))
    }
}

struct Player {
    end: Socket,
    room: RoomClient,
    game: Option<RemoteMatch>,
    last_tick: i32,
    last_new: Instant,
    window_ticks: i32,
    stall_ms: f64,
    resim: (i64, i64),
}

fn dial(url: &str, rules: &Arc<MatchRules>, net: &NetRules, name: &str) -> Player {
    let mut socket = WebSocketTransport::new();
    socket.dial(url, Limits::default()).expect("a dial");
    let end = Arc::new(Mutex::new(socket));
    let wire: Arc<Mutex<dyn Transport + Send>> = end.clone();
    let mut room =
        RoomClient::new(wire, Arc::clone(rules), net.clone(), name).expect("readable data");
    room.bake_on_thread(true);
    Player {
        end,
        room,
        game: None,
        last_tick: -1,
        last_new: Instant::now(),
        window_ticks: 0,
        stall_ms: 0.0,
        resim: (0, 0),
    }
}

fn source(config: &Arc<MatchConfig>, seat: i32, bots: bool) -> Box<dyn InputSource> {
    if !bots {
        return Box::new(Wanderer { seat });
    }
    let profile = BotProfile::for_tier(&config.data_root, &config.bot_tier)
        .expect("the bot profiles")
        .expect("the match's tier");
    Box::new(BotInputSource::new(
        seat,
        Arc::new(profile),
        Arc::clone(config),
        None,
    ))
}

struct Room {
    args: Arc<Args>,
    players: Vec<Player>,
    code: String,
    chosen: bool,
    asked: Vec<bool>,
    started_at: Option<Instant>,
    seen: RoomSeen,
}

impl Room {
    fn read(&mut self) {
        for player in &mut self.players {
            held(&player.end).poll();
            player.room.poll();
            for event in player.room.take_events() {
                match event {
                    ClientEvent::Began { config, seat } => {
                        let given = (seat >= 0).then(|| source(&config, seat, self.args.bots));
                        player.game = Some(player.room.play(given));
                        player.last_tick = -1;
                        player.last_new = Instant::now();
                    }
                    ClientEvent::Refused(why) => *self.seen.refused.entry(why).or_default() += 1,
                    ClientEvent::Closed(why) => *self.seen.closed.entry(why).or_default() += 1,
                    _ => {}
                }
            }
        }
    }

    /// Quick, or made, chosen, joined and started by its first player.
    fn script(&mut self) {
        if let Some(roster) = self.players[0].room.roster.as_ref() {
            self.code.clone_from(&roster.code);
        }
        for (at, player) in self.players.iter_mut().enumerate() {
            if player.room.state != ClientState::Lobby || self.asked[at] {
                continue;
            }
            if self.args.quick {
                player.room.quick_game();
            } else if at == 0 {
                player.room.create_room();
            } else if !self.code.is_empty() {
                player.room.join_room(&self.code);
            } else {
                continue;
            }
            self.asked[at] = true;
        }
        if self.args.quick || self.code.is_empty() {
            return;
        }
        let count = self.players.len();
        let host = &mut self.players[0];
        if !self.chosen && host.room.state == ClientState::Room {
            let mut choices = MatchChoices::new();
            choices.ship.clone_from(&self.args.ship);
            choices.seats = self.args.seats;
            host.room.choose(&choices, "afternoon");
            self.chosen = true;
        }
        let waiting = host
            .room
            .roster
            .as_ref()
            .is_some_and(|roster| roster.players.len() == count && !roster.playing);
        let again = self
            .started_at
            .is_none_or(|at| at.elapsed() > Duration::from_secs(3));
        if self.chosen && waiting && host.game.is_none() && again {
            host.room.start_match();
            self.started_at = Some(Instant::now());
        }
    }

    fn beat(&mut self) {
        let timed = Instant::now();
        for player in &mut self.players {
            let Some(game) = player.game.as_mut() else {
                continue;
            };
            game.step();
            let client = game.client();
            player.resim.0 += i64::from(client.resim_ticks);
            player.resim.1 += 1;
            let tick = client.host_tick();
            if tick > player.last_tick {
                if player.last_tick >= 0 {
                    player.window_ticks += tick - player.last_tick;
                    let gap = player.last_new.elapsed().as_secs_f64() * 1e3;
                    player.stall_ms = player.stall_ms.max(gap);
                }
                player.last_tick = tick;
                player.last_new = Instant::now();
            }
            if client.is_over() {
                self.seen.ended += 1;
                player.game = None;
            }
        }
        self.seen.step_ms = self.seen.step_ms.max(timed.elapsed().as_secs_f64() * 1e3);
    }

    fn window(&mut self, span: f64) -> RoomSeen {
        let mut seen = RoomSeen {
            refused: self.seen.refused.clone(),
            closed: self.seen.closed.clone(),
            ended: self.seen.ended,
            step_ms: self.seen.step_ms,
            ..RoomSeen::default()
        };
        self.seen.step_ms = 0.0;
        for player in &mut self.players {
            if player.room.state != ClientState::Closed {
                seen.connected += 1;
            }
            if player.game.is_some() && player.window_ticks > 0 {
                seen.playing += 1;
                seen.rates.push(f64::from(player.window_ticks) / span);
                seen.stall_ms = seen.stall_ms.max(player.stall_ms);
                let mean = player.resim.0 as f64 / player.resim.1.max(1) as f64;
                seen.resim_mean = seen.resim_mean.max(mean);
            }
            player.window_ticks = 0;
            player.stall_ms = 0.0;
            player.resim = (0, 0);
        }
        seen
    }
}

fn room_thread(mut room: Room, stop: &AtomicBool, slot: &Mutex<RoomSeen>, until: Instant) {
    let mut clock = Instant::now();
    let mut window = Instant::now();
    let mut accumulator = 0.0;
    while !stop.load(Ordering::Acquire) && Instant::now() < until {
        let now = Instant::now();
        accumulator += (now - clock).as_secs_f64();
        clock = now;
        room.read();
        room.script();
        let mut beats = 0;
        while accumulator >= Ticks::SECONDS_PER_TICK && beats < 5 {
            accumulator -= Ticks::SECONDS_PER_TICK;
            beats += 1;
            room.beat();
        }
        accumulator = accumulator.min(5.0 * Ticks::SECONDS_PER_TICK);
        let span = window.elapsed().as_secs_f64();
        if span >= 1.0 {
            *held(slot) = room.window(span);
            window = Instant::now();
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    for player in &mut room.players {
        player.room.hang_up();
        held(&player.end).shut();
        held(&player.end).poll();
    }
}

fn spread(values: &mut [f64]) -> (f64, f64) {
    values.sort_by(f64::total_cmp);
    let low = values.first().copied().unwrap_or(0.0);
    let middle = values.get(values.len() / 2).copied().unwrap_or(0.0);
    (low, middle)
}

fn report(started: Instant, slots: &[Arc<Mutex<RoomSeen>>]) -> String {
    let mut all = RoomSeen::default();
    for slot in slots {
        let seen = held(slot).clone();
        all.connected += seen.connected;
        all.playing += seen.playing;
        all.rates.extend(seen.rates);
        all.stall_ms = all.stall_ms.max(seen.stall_ms);
        all.resim_mean = all.resim_mean.max(seen.resim_mean);
        all.step_ms = all.step_ms.max(seen.step_ms);
        all.ended += seen.ended;
        for (why, count) in seen.refused {
            *all.refused.entry(why).or_default() += count;
        }
        for (why, count) in seen.closed {
            *all.closed.entry(why).or_default() += count;
        }
    }
    let (low, middle) = spread(&mut all.rates);
    format!(
        "t {:>4.0} s · connected {:>3} · playing {:>3} · host Hz min {low:.1} p50 {middle:.1} · stall max {:.0} ms · resim max {:.1} · client beat max {:.1} ms · matches ended {} · refused {:?} · closed {:?}",
        started.elapsed().as_secs_f64(),
        all.connected,
        all.playing,
        all.stall_ms,
        all.resim_mean,
        all.step_ms,
        all.ended,
        all.refused,
        all.closed,
    )
}

fn main() {
    let args = Arc::new(args());
    let data = server::server_args::default_data();
    let rules = Arc::new(MatchRules::load(&data, MatchRules::DEFAULT_PATH).expect("match rules"));
    let net = NetRules::load_default(&data).expect("net rules");
    let stop = Arc::new(AtomicBool::new(false));
    let started = Instant::now();
    let until = started + Duration::from_secs_f64(args.seconds);
    let rooms = args.players.div_ceil(args.per_room);
    println!(
        "crowd: {} players in {rooms} room(s) of up to {} on {} · ship {} · {} · {} s",
        args.players,
        args.per_room,
        args.server,
        if args.quick { "quick" } else { &args.ship },
        if args.bots { "bots" } else { "wanderers" },
        args.seconds
    );
    let slots: Vec<_> = (0..rooms)
        .map(|_| Arc::new(Mutex::new(RoomSeen::default())))
        .collect();
    let threads: Vec<_> = (0..rooms)
        .map(|index| {
            let count = args.per_room.min(args.players - index * args.per_room);
            let (args, rules, net) = (Arc::clone(&args), Arc::clone(&rules), net.clone());
            let (stop, slot) = (Arc::clone(&stop), Arc::clone(&slots[index]));
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs_f64(args.stagger * index as f64));
                let players = (0..count)
                    .map(|at| dial(&args.server, &rules, &net, &format!("R{index}P{at}")))
                    .collect();
                let room = Room {
                    args,
                    players,
                    code: String::new(),
                    chosen: false,
                    asked: vec![false; count],
                    started_at: None,
                    seen: RoomSeen::default(),
                };
                room_thread(room, &stop, &slot, until);
            })
        })
        .collect();

    let mut next = args.every;
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(100));
        if started.elapsed().as_secs_f64() >= next {
            next += args.every;
            println!("{}", report(started, &slots));
        }
    }
    stop.store(true, Ordering::Release);
    for thread in threads {
        let _ = thread.join();
    }
}
