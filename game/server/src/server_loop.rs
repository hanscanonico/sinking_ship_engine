//! The Godot game's `--server` (the Unity port's `ServerLoop`, SH12): `RoomServer`'s rooms over a
//! `WebSocketTransport`, headless. The socket is read every frame and the rooms stepped a beat
//! at a time at 30 Hz, every line of the log written with the time of day and flushed.

// A container's stdout is a pipe: a line not flushed as it is written may never be read. Room
// codes come from the system's CSPRNG (SecureDraws) whatever the switches, match seeds too
// unless --seed asks for a run that repeats; the server is served once --matches have finished.

// Parts from the C#: its log's time of day is the machine's; here it is UTC (std has no time
// zone; a container's is UTC). Not ported, as in C#: --crew, the Godot game's clock tool.

use crate::server_args::ServerArgs;
use net::shared_source::held;
use net::{
    Draws, NetRules, RoomServer, SecureDraws, SeededDraws, ServerEvent, ServerRules, WireCodec,
};
use shoal_net::{Transport, WebSocketTransport};
use sim::match_rules::MatchRules;
use sim::sim_rng::SimRng;
use sim::ticks::Ticks;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// The clock a log line is stamped by, as "HH:MM:SS".
pub type Stamp = Box<dyn Fn() -> String + Send>;

/// Where a server's match seeds come from: the system's generator, or a seed's run.
pub enum SeedDraws {
    Secure(SecureDraws),
    Seeded(SeededDraws),
}

impl Draws for SeedDraws {
    fn below(&mut self, count: i32) -> i32 {
        match self {
            SeedDraws::Secure(draws) => draws.below(count),
            SeedDraws::Seeded(draws) => draws.below(count),
        }
    }

    fn u32(&mut self) -> i64 {
        match self {
            SeedDraws::Secure(draws) => draws.u32(),
            SeedDraws::Seeded(draws) => draws.u32(),
        }
    }
}

/// What a server draws from: its match seeds, and its room codes, ever from the system's
/// generator (C#'s `Draws[]`, its types the variants here).
pub struct ServerDraws {
    pub seeds: SeedDraws,
    pub codes: SecureDraws,
}

pub struct ServerLoop {
    socket: Arc<Mutex<WebSocketTransport>>,
    rooms: RoomServer,
    log: Box<dyn Write + Send>,
    stamp: Stamp,
    matches: i32,
    accumulator: f64,
    finished: i32,
    stopped: bool,
    /// The rules served by.
    pub rules: ServerRules,
}

impl ServerLoop {
    /// A hitch is caught up this many beats at most: past it the matches run late rather than
    /// fast-forward.
    pub const MAX_BEATS_PER_FRAME: i32 = 5;

    /// The draws of a server: codes from the system's CSPRNG whatever the seed says, seeds too
    /// unless it is a seed (0 or more) asking for runs that repeat.
    pub fn draws_for(seed: i64) -> ServerDraws {
        let seeds = if seed < 0 {
            SeedDraws::Secure(SecureDraws::new())
        } else {
            SeedDraws::Seeded(SeededDraws::new(SimRng::new(seed)))
        };
        ServerDraws {
            seeds,
            codes: SecureDraws::new(),
        }
    }

    /// A server of the args' data listening as they and its rules say, its log to `log`; `None`,
    /// every problem written to `errors`, when the args, the data or the port will not serve.
    /// `adjust` changes the rules once they have passed: a test's port 0, for the system's pick.
    pub fn start(
        args: &ServerArgs,
        log: Box<dyn Write + Send>,
        errors: &mut dyn Write,
        adjust: Option<&dyn Fn(ServerRules) -> ServerRules>,
    ) -> Option<ServerLoop> {
        let mut problems = args.problems.clone();
        let mut loaded = None;
        if problems.is_empty() {
            let rules = ServerRules::load_default(&args.data);
            let net_rules = NetRules::load_default(&args.data);
            let match_rules = MatchRules::load(&args.data, MatchRules::DEFAULT_PATH);
            match (rules, net_rules, match_rules) {
                (Ok(rules), Ok(net_rules), Ok(match_rules)) => {
                    loaded = Some((rules, net_rules, Arc::new(match_rules)));
                }
                (rules, net_rules, match_rules) => {
                    let errors = [
                        rules.err().map(|error| error.to_string()),
                        net_rules.err().map(|error| error.to_string()),
                        match_rules.err().map(|error| error.to_string()),
                    ];
                    problems.extend(
                        errors
                            .into_iter()
                            .flatten()
                            .map(|why| format!("data: {why}")),
                    );
                }
            }
        }

        if let Some((rules, net_rules, match_rules)) = &loaded {
            problems.extend(RoomServer::problems(rules, net_rules, match_rules));
        }

        let Some((rules, net_rules, match_rules)) = loaded.filter(|_| problems.is_empty()) else {
            fail(errors, &problems);
            return None;
        };
        let rules = match adjust {
            Some(adjust) => adjust(rules),
            None => rules,
        };
        Self::start_with(
            rules,
            net_rules,
            match_rules,
            args,
            log,
            errors,
            Box::new(utc_time_of_day),
        )
    }

    /// A server of the rules given, listening as the args and the rules say; `None`, the reason
    /// written to `errors`, when the port will not serve or the data does not read.
    pub fn start_with(
        rules: ServerRules,
        net_rules: NetRules,
        match_rules: Arc<MatchRules>,
        args: &ServerArgs,
        log: Box<dyn Write + Send>,
        errors: &mut dyn Write,
        stamp: Stamp,
    ) -> Option<ServerLoop> {
        let port = if args.port > 0 { args.port } else { rules.port };
        let address = if args.bind_address.is_empty() {
            rules.bind_address.clone()
        } else {
            args.bind_address.clone()
        };
        let data_hash = match RoomServer::data_hash(&match_rules, &net_rules) {
            Ok(data_hash) => data_hash,
            Err(why) => {
                fail(errors, &[why]);
                return None;
            }
        };

        let mut socket = WebSocketTransport::new();
        let listened = u16::try_from(port)
            .map_err(|_| format!("no port {port}"))
            .and_then(|port| {
                socket
                    .listen(port, &address, rules.limits())
                    .map_err(|error| error.to_string())
            });
        if let Err(why) = listened {
            fail(
                errors,
                &[format!("server: cannot listen on {address}:{port} — {why}")],
            );
            return None;
        }

        let seed = args.choices.seed_number();
        let draws = Self::draws_for(seed);
        let socket = Arc::new(Mutex::new(socket));
        let wire: Arc<Mutex<dyn Transport + Send>> = socket.clone();
        let clock = Instant::now();
        let microseconds = Arc::new(move || clock.elapsed().as_micros() as i64);
        let served = RoomServer::new(
            wire,
            rules.clone(),
            net_rules,
            match_rules,
            Box::new(draws.seeds),
            Box::new(draws.codes),
            Some(microseconds),
        );
        let rooms = match served {
            Ok(rooms) => rooms,
            Err(why) => {
                fail(errors, &[why]);
                return None;
            }
        };
        let mut served = ServerLoop {
            socket,
            rooms,
            log,
            stamp,
            matches: args.matches,
            accumulator: 0.0,
            finished: 0,
            stopped: false,
            rules,
        };
        if seed >= 0 {
            served.say(
                "warning: --seed makes every match's seed predictable: never on a public server",
            );
        }

        let listening = format!(
            "listening on ws://{address}:{} · protocol {} · data {}",
            served.port(),
            WireCodec::PROTOCOL_VERSION,
            &data_hash[..WireCodec::HASH_BYTES * 2]
        );
        served.say(&listening);
        Some(served)
    }

    /// The port listened on: the system's choice when the rules or --port asked for 0.
    pub fn port(&self) -> u16 {
        held(&self.socket).port()
    }

    /// The rooms served.
    pub fn rooms(&self) -> &RoomServer {
        &self.rooms
    }

    /// Whether the matches asked for have all finished, or `stop` was called.
    pub fn served(&self) -> bool {
        self.stopped || (self.matches > 0 && self.finished >= self.matches)
    }

    /// One frame of so many seconds: what has come is taken in, and the rooms stepped a beat
    /// for every thirtieth of a second the frames have run, `MAX_BEATS_PER_FRAME` at most.
    pub fn frame(&mut self, seconds: f64) {
        if self.served() {
            return;
        }

        held(&self.socket).poll();
        self.rooms.take_in();
        self.tell();
        self.accumulator += seconds;
        let mut beats = 0;
        while self.accumulator >= Ticks::SECONDS_PER_TICK && beats < Self::MAX_BEATS_PER_FRAME {
            self.accumulator -= Ticks::SECONDS_PER_TICK;
            beats += 1;
            self.rooms.step();
            self.tell();
            held(&self.socket).poll();
        }

        if beats == Self::MAX_BEATS_PER_FRAME {
            self.accumulator = self.accumulator.min(Ticks::SECONDS_PER_TICK);
        }

        if self.matches > 0 && self.finished >= self.matches {
            let line = format!("served {} match(es): quitting", self.finished);
            self.say(&line);
            self.stop();
        }
    }

    /// Stops listening and lets every connection go.
    pub fn stop(&mut self) {
        if self.stopped {
            return;
        }

        self.stopped = true;
        let mut socket = held(&self.socket);
        socket.shut();
        socket.poll();
    }

    /// What the rooms said since: each line logged, each finished match counted.
    fn tell(&mut self) {
        for event in self.rooms.take_events() {
            match event {
                ServerEvent::Logged(line) => self.say(&line),
                ServerEvent::MatchFinished(_) => self.finished += 1,
            }
        }
    }

    /// A line of the log, behind the time of day, flushed at once. A log that cannot be written
    /// to loses the line: the server serves on.
    fn say(&mut self, line: &str) {
        let _ = writeln!(self.log, "{} {line}", (self.stamp)());
        let _ = self.log.flush();
    }
}

/// The time of day now, UTC, as "HH:MM:SS".
pub fn utc_time_of_day() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let today = seconds % 86_400;
    format!(
        "{:02}:{:02}:{:02}",
        today / 3600,
        today % 3600 / 60,
        today % 60
    )
}

/// Every problem, a line each, to the errors.
fn fail(errors: &mut dyn Write, problems: &[String]) {
    let _ = writeln!(errors, "{}", problems.join("\n"));
    let _ = errors.flush();
}
