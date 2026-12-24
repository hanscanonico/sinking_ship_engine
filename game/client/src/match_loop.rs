//! The one thing that steps the match at 30 Hz: here, recorded (ADR 0019), or a server's (0120).

use crate::clock::Clock;
use crate::crash::Caught;
use crate::match_start::Kind;
use drawing::correction_smoother::CorrectionSmoother;
use drawing::seat_marks::{self, Prompt};
use net::{PlayedMatch, RemoteMatch};
use shell::knockout_feed::{FeedLine, KnockoutFeed};
use shell::logbook::Entry;
use shell::match_hud::{HudModel, HudView, MatchHud};
use shell::match_results::{self, OutModel, ResultsModel, WinModel};
use shell::replays::{ReplayStore, Stamp};
use shell::session::SessionTally;
use shell::{KeyWords, Language, Seats, Words};
use sim::eye_clearance::{self, EyeRooms};
use sim::faces::Faces;
use sim::grab_reach::GrabReach;
use sim::input_frame::InputFrame;
use sim::input_source::InputSource;
use sim::match_choices::MatchChoices;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;
use sim::match_runner::MatchRunner;
use sim::match_setup::MatchSetup;
use sim::match_sim::MatchSim;
use sim::match_state::{MatchPhase, MatchState};
use sim::match_stats::MatchStats;
use sim::player_state::{PlayerBody, PlayerState};
use sim::replay_file::ReplayFile;
use sim::replayed::{ReplayedMatch, Verdict};
use sim::shape_warmer::Rest;
use sim::shared::Shared;
use sim::ship_pose::ShipPose;
use sim::sim_event::SimEvent;
use sim::snapshot_field::{field, Snapshot};
use sim::spectate_order::SpectateOrder;
use sim::{Vec2, Vec3};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// LocalInputSource.PitchLimit.
pub const PITCH_LIMIT: f64 = 80.0 * std::f64::consts::PI / 180.0;

/// Written by the window each frame, read by the seat's source when the runner asks.
#[derive(Debug, Clone, Copy, Default)]
pub struct Wish {
    /// Radians round her up axis in the seat's frame; 0 looks to her bow.
    pub yaw: f64,
    /// Radians above the horizon: presentation only, never in a frame.
    pub pitch: f64,
    /// Screen-relative: x right, y down, no longer than one.
    pub stick: Vec2,
    pub buttons: i32,
    /// The seat stands still, its look kept (a menu is up).
    pub held: bool,
    /// Steps through the dry seats since the last tick (Q / E once out): never in a frame.
    pub cycle: i32,
    pub free: bool,
    pub ghost: bool,
    #[cfg(feature = "dev")]
    pub gifts: [Gift; 16],
    #[cfg(feature = "dev")]
    pub puts: [Put; 16],
}

/// A playtest's `put`: a seat dropped at a point of piece 0 to stage a shot; leaves it unrecorded.
#[cfg(feature = "dev")]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Put {
    pub seat: i32,
    pub at: [f64; 3],
    pub due: bool,
}

/// A playtest's `give` (ADR 0112): not in the input log, so a match given one is not recorded.
#[cfg(feature = "dev")]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Gift {
    pub seat: i32,
    pub kind: i32,
    pub count: i32,
}

#[cfg(feature = "dev")]
impl Wish {
    /// False while sixteen wait already.
    pub fn give(&mut self, gift: Gift) -> bool {
        match self.gifts.iter_mut().find(|slot| slot.count <= 0) {
            Some(slot) => {
                *slot = gift;
                true
            }
            None => false,
        }
    }

    /// False while sixteen wait already.
    pub fn put(&mut self, put: Put) -> bool {
        match self.puts.iter_mut().find(|slot| !slot.due) {
            Some(slot) => {
                *slot = put;
                true
            }
            None => false,
        }
    }
}

/// Its frame is the wish as it stands.
pub struct LocalInputSource {
    seat: i32,
    wish: Arc<Mutex<Wish>>,
}

impl LocalInputSource {
    pub fn new(seat: i32, wish: Arc<Mutex<Wish>>) -> LocalInputSource {
        LocalInputSource { seat, wish }
    }
}

impl InputSource for LocalInputSource {
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        let wish = *self.wish.lock().unwrap_or_else(|e| e.into_inner());
        let look = InputFrame::quantize_yaw(wish.yaw);
        if wish.held {
            return Some(InputFrame::new(
                self.seat,
                tick,
                Default::default(),
                0,
                look,
            ));
        }
        Some(InputFrame::new(
            self.seat,
            tick,
            InputFrame::from_screen(wish.stick.limit_length(1.0), look),
            wish.buttons,
            look,
        ))
    }
}

/// The view off every seat's eyes, as the window last wrote it.
#[derive(Debug, Clone, Copy, Default)]
struct Detached {
    free: bool,
    ghost: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct SeatSeen {
    pub piece: i32,
    /// Faces.Up: its look turns with it.
    pub up: i32,
    /// In her piece's ship space.
    pub feet: Vec3,
    pub facing: f64,
    pub body: PlayerBody,
    /// It stands on a ramp: its feet rise as it walks, by no step (ADR 0269).
    pub sloped: bool,
    /// In her piece's ship space, a second.
    pub vel: Vec3,
    /// Moved by no speed of its own: a scramble's script, a hit-stop's hold.
    pub carried: bool,
}

/// `alpha` of the way from `then` to `now`.
#[derive(Clone, Copy)]
pub struct Between<'s> {
    pub then: &'s Seen,
    pub now: &'s Seen,
    pub alpha: f64,
}

#[derive(Clone)]
pub struct Seen {
    pub tick: i32,
    /// -1 for none; the dusk's sun goes down by it.
    pub end_tick: i32,
    pub pose: Arc<ShipPose>,
    pub seats: Vec<SeatSeen>,
    pub snapshot: Arc<sim::snapshot_field::Snapshot>,
    pub hud: Option<Arc<HudModel>>,
    pub feed: Arc<Vec<FeedLine>>,
    /// Empty for nothing, and while the eyes are not the local seat's.
    pub prompt: Arc<str>,
    /// How far a shove reaches, for the HUD's warnings (`seat_marks::wedges`).
    pub rules: Arc<sim::brawl_rules::BrawlRules>,
    /// The colours of the bands round the chests of those holding one.
    pub bonuses: Option<Arc<sim::bonus_rules::BonusRules>>,
    /// What the people's copy of her surfaces is made from; none in a scene staged without one.
    pub config: Option<Arc<sim::match_config::MatchConfig>>,
    pub ending: Ending,
    /// The local seat's while dry, then the best-placed dry seat's or the one cycled to; -1 none.
    pub eyes: i32,
    /// The share of its lean the eye may take: 1 where nothing is near, less by a wall.
    pub eye_hold: f64,
    /// `EYE_HEIGHT`, or less under what is low over it (ADR 0079).
    pub eye_room: f64,
    /// Lower yet for what it is going under, or where it crawls.
    pub eye_wanted: f64,
    /// The shoves and her sinking's events the view kick feels.
    pub events: Arc<[SimEvent]>,
}

/// A runner's own seats, or an online client's view (`Remote`): the server's, but this one's.
#[derive(Clone, Copy)]
pub(crate) struct Shows<'a> {
    sim: &'a MatchSim,
    snapshot: &'a Arc<Snapshot>,
    state: &'a MatchState,
}

impl<'a> Shows<'a> {
    fn of(runner: &'a MatchRunner) -> Shows<'a> {
        Shows {
            sim: &runner.sim,
            snapshot: &runner.snapshot,
            state: &runner.sim.state,
        }
    }

    fn pose(&self) -> Arc<ShipPose> {
        self.sim.schedule.pose_at(self.state.tick)
    }
}

/// A server's match (ADR 0120), the local seat's corrections smoothed away.
pub struct Remote {
    played: RemoteMatch,
    /// The view's tick, phase, seats and frames: what `Shows` reads.
    state: MatchState,
    smoother: CorrectionSmoother,
}

impl Remote {
    pub fn new(played: RemoteMatch, correction_time: f64) -> Remote {
        let mut remote = Remote {
            played,
            state: MatchState::new(),
            smoother: CorrectionSmoother::new(correction_time),
        };
        remote.read_view();
        remote
    }

    /// The local seat drawn where the smoother has it.
    fn read_view(&mut self) {
        let view = self.played.client().view();
        let state = &mut self.state;
        state.tick = field(view, "tick").as_i32();
        state.phase = MatchPhase::from_i32(field(view, "phase").as_i32()).unwrap_or_default();
        state.seats.clear();
        for entry in field(view, "seats").as_records().iter() {
            state.seats.push(PlayerState::from_dict(entry));
        }
        state.up = field(view, "up").as_ints().to_vec();
        let seat = self.played.client().seat;
        if let Some(mine) = usize::try_from(seat)
            .ok()
            .and_then(|s| state.seats.get_mut(s))
        {
            mine.pos = mine.pos + self.smoother.offset;
        }
    }

    fn step(&mut self) -> Vec<SimEvent> {
        let events = self.played.step();
        self.smoother.advance(sim::ticks::Ticks::SECONDS_PER_TICK);
        self.smoother.absorb(self.played.client().correction);
        self.read_view();
        events
    }

    fn shows(&self) -> Shows<'_> {
        let client = self.played.client();
        Shows {
            sim: &client.sim,
            snapshot: client.view(),
            state: &self.state,
        }
    }
}

/// A runner here (played, watched), a replay held to its checkpoints, or a server (ADR 0120).
pub enum Stepper {
    Here(Box<MatchRunner>),
    Replay(Box<ReplayedMatch>),
    Online(Box<Remote>),
    /// A shot of the intro (ADR 0344): never decided, never over.
    Staged(Box<MatchRunner>),
}

impl Stepper {
    fn shows(&self) -> Shows<'_> {
        match self {
            Stepper::Here(runner) | Stepper::Staged(runner) => Shows::of(runner),
            Stepper::Replay(replayed) => Shows::of(replayed.runner()),
            Stepper::Online(remote) => remote.shows(),
        }
    }

    fn step(&mut self) -> Vec<SimEvent> {
        match self {
            Stepper::Here(runner) => runner.step(),
            Stepper::Replay(replayed) => {
                let stepped = replayed.step();
                if let Some(tick) = stepped.diverged {
                    eprintln!("replay: diverged at tick {tick}");
                }
                stepped.events
            }
            Stepper::Online(remote) => remote.step(),
            Stepper::Staged(runner) => crate::intro::take::step(runner),
        }
    }

    /// A replay's log used up as well.
    fn is_over(&self) -> bool {
        match self {
            Stepper::Here(runner) => runner.is_over(),
            Stepper::Replay(replayed) => replayed.done(),
            Stepper::Online(remote) => remote.played.client().is_over(),
            Stepper::Staged(_) => false,
        }
    }

    fn here(&self) -> Option<&MatchRunner> {
        match self {
            Stepper::Here(runner) | Stepper::Staged(runner) => Some(runner),
            Stepper::Replay(replayed) => Some(replayed.runner()),
            Stepper::Online(_) => None,
        }
    }

    #[cfg(feature = "dev")]
    fn here_mut(&mut self) -> Option<&mut MatchRunner> {
        match self {
            Stepper::Here(runner) => Some(runner),
            Stepper::Replay(_) | Stepper::Online(_) | Stepper::Staged(_) => None,
        }
    }
}

/// Her solids as the eye meets them, kept, and where the seat stood the tick before (ADR 0079).
#[derive(Default)]
pub(crate) struct EyeHeights {
    rooms: EyeRooms,
    was: Option<Stood>,
    /// Whose eye leant how many metres the tick before.
    leant: Option<(i32, f64)>,
}

/// Feet in the frame `up`.
#[derive(Clone, Copy)]
struct Stood {
    seat: i32,
    piece: i32,
    up: i32,
    tick: i32,
    feet: Vec3,
    sloped: bool,
}

impl EyeHeights {
    /// `Seen::eye_hold`: eased from the tick before's, whole where the eye was another seat's.
    fn hold(&mut self, shows: Shows, seat: i32, room: f64) -> f64 {
        let Some((whole, leans)) = eye_leans(shows, seat, room) else {
            self.leant = None;
            return 1.0;
        };
        let lean = match self.leant {
            Some((same, was)) if same == seat => drawing::eye_hold::leant(was, leans),
            _ => leans[1],
        };
        self.leant = Some((seat, lean));
        (lean / whole).clamp(0.0, 1.0)
    }

    /// `Seen::eye_room` and `eye_wanted`; off its feet or climbing, its whole height.
    fn of(&mut self, shows: Shows, seat: i32) -> (f64, f64) {
        let state = shows.state;
        let on_its_feet = usize::try_from(seat)
            .ok()
            .and_then(|s| state.seats.get(s))
            .filter(|p| !p.is_out() && p.body == PlayerBody::Grounded && !p.is_climbing());
        let Some(p) = on_its_feet else {
            self.was = None;
            return (eye_clearance::EYE_HEIGHT, eye_clearance::EYE_HEIGHT);
        };
        let up = state
            .up
            .get(p.piece.max(0) as usize)
            .copied()
            .unwrap_or(0)
            .max(0);
        let faces = if p.piece <= 0 {
            shows.sim.faces.clone()
        } else {
            shows.sim.pieces.borrow_mut().faces(p.piece)
        };
        let layout = faces.borrow_mut().layout(up);
        let surfaces = faces.borrow_mut().surfaces(up, None);
        let held = surfaces.borrow();
        // Her blockers as the sim stands them now: a fallen funnel's only to where it broke off.
        let same = Arc::ptr_eq(held.layout(), &layout);
        let top_of = |blocker: usize, top: f64| {
            if same {
                held.blocker_top(blocker)
            } else {
                top
            }
        };
        let rules = &shows.sim.config.rules;
        let feet = Faces::to_frame(up) * p.pos;
        let stood = Stood {
            seat,
            piece: p.piece,
            up,
            tick: state.tick,
            feet,
            sloped: held.is_ramp(p.surface),
        };
        // Its going, from where it stood the tick before: none after a cut or a carry.
        let going = match self.was.replace(stood) {
            Some(was)
                if (was.seat, was.piece, was.up, was.tick + 1)
                    == (seat, p.piece, up, state.tick) =>
            {
                let gone = feet - was.feet;
                // Off a ramp its rise is a step taken, not a way it goes on rising (ADR 0269).
                let rise = if was.sloped || stood.sloped {
                    gone.y
                } else {
                    0.0
                };
                Vec3::new(gone.x, rise, gone.z) * f64::from(sim::ticks::Ticks::RATE)
            }
            _ => Vec3::ZERO,
        };
        let room = self.rooms.of(p.piece, up, &layout);
        let may = room.eye_height_with(feet, rules.step_height, &top_of);
        let ahead = room.eye_height_ahead(feet, going, rules.step_height, &top_of);
        let crawling = rules.height_at(&held, feet) < rules.body_height;
        (may, eye_clearance::settled(ahead, crawling))
    }
}

/// Made on the match thread from its `MatchStats` (ADR 0007); cheap to copy, the models shared.
#[derive(Clone, Debug, Default)]
pub struct Ending {
    /// Nothing more is stepped here (ADR 0107: the epilogue over, or left).
    pub over: bool,
    /// Won, or all out (`MatchStats::ended`).
    pub decided: bool,
    /// The seat played plays on until the results are asked for or the epilogue ends (0107).
    pub won: bool,
    pub win: Option<Arc<WinModel>>,
    pub out_due: bool,
    pub out: Option<Arc<OutModel>>,
    /// Made once as the match was decided, its session counted first.
    pub results: Option<Arc<ResultsModel>>,
    /// None where it was never recorded or its choices no longer make it, and for a replay.
    pub replay: Option<Arc<ReplayFile>>,
    /// For the logbook, once the seat played has its place; none for a replay or a match watched.
    pub entry: Option<Arc<Entry>>,
}

/// On the match thread: the shell's MatchHud and results need the sim itself (ADR 0007).
pub struct Shell {
    lang: Language,
    keys: KeyWords,
    seats: Seats,
    hud: MatchHud,
    feed: KnockoutFeed,
    stats: Shared<MatchStats>,
    spectate: SpectateOrder,
    /// Eyes any seat, out or not (`SpectateOrder::every`); no out plate, results or session.
    replay: bool,
    chosen: i32,
    /// Shared with the window's flow.
    session: Option<Arc<Mutex<SessionTally>>>,
    ending: Ending,
    /// Made at the first prompt asked and kept.
    reach: Option<GrabReach>,
}

impl Shell {
    fn new(
        config: &MatchConfig,
        local_seat: i32,
        session: Option<Arc<Mutex<SessionTally>>>,
    ) -> Self {
        let seats = if local_seat < 0 {
            Seats::watching()
        } else {
            Seats {
                local: local_seat,
                ..Seats::offline()
            }
        };
        Self::named(config, seats, local_seat, session, false)
    }

    /// Seats named as recorded: seat 0 You where it was played here, all bots where watched.
    fn replay(config: &MatchConfig, watched: bool) -> Self {
        let seats = if watched {
            Seats::watching()
        } else {
            Seats::offline()
        };
        Self::named(config, seats, -1, None, true)
    }

    fn named(
        config: &MatchConfig,
        seats: Seats,
        local_seat: i32,
        session: Option<Arc<Mutex<SessionTally>>>,
        replay: bool,
    ) -> Self {
        let lang = Language::english();
        let keys = KeyWords::keyboard(&lang);
        let mut feed = KnockoutFeed::new();
        feed.setup(&Words::new(&lang, &keys, &seats), config.seats);
        let stats = Shared::new(MatchStats::new(config.seats, config.countdown_ticks));
        Shell {
            spectate: SpectateOrder::new(local_seat, stats.clone()),
            replay,
            chosen: 0,
            stats,
            lang,
            keys,
            seats,
            hud: MatchHud::new(),
            feed,
            session,
            ending: Ending::default(),
            reach: None,
        }
    }

    fn speak(&mut self, lang: Language, keys: KeyWords, seat_count: i32) {
        self.lang = lang;
        self.keys = keys;
        self.feed
            .setup(&Words::new(&self.lang, &self.keys, &self.seats), seat_count);
    }

    /// `over`: nothing more is stepped.
    fn tick(
        &mut self,
        shows: Shows,
        events: &[sim::sim_event::SimEvent],
        (cycle, free): (i32, Detached),
        over: bool,
    ) -> (Option<Arc<HudModel>>, Arc<Vec<FeedLine>>, Ending, i32) {
        {
            let words = Words::new(&self.lang, &self.keys, &self.seats);
            self.stats.borrow_mut().add(events);
            self.feed
                .add(&words, Some(shows.sim), shows.snapshot, events);
            self.feed.tick(sim::ticks::Ticks::SECONDS_PER_TICK as f32);
        }
        let (hud, eyes) = self.view(shows, cycle, free);

        let words = Words::new(&self.lang, &self.keys, &self.seats);
        let local_seat = self.seats.local;
        let stats = self.stats.borrow();
        let ending = &mut self.ending;
        if self.replay {
            // A replay ends at its log's last frame, its HUD up to it: no plate, no results.
            ending.over = over;
        } else {
            ending.out_due = match_results::out_due(Some(&stats), local_seat);
            if ending.entry.is_none() {
                let ship = &shows.sim.config.ship.resource_name;
                ending.entry = Entry::of(ship, &stats, local_seat).map(Arc::new);
            }
            if ending.out_due && ending.out.is_none() {
                let plate = words.out_plate(&stats, false);
                ending.out = Some(Arc::new(plate));
            }
            if stats.ended && !ending.decided {
                // The results are the win's, whatever the epilogue brings (ADR 0107).
                ending.decided = true;
                let session = self.session.as_ref().map(|tally| {
                    let mut tally = tally.lock().unwrap_or_else(|e| e.into_inner());
                    let names = match_results::session_names(stats.seats.len());
                    tally.count(&stats, &names);
                    tally.clone()
                });
                let results = words.results(shows.sim, &stats, session.as_ref(), false);
                ending.results = Some(Arc::new(results));
                ending.won = local_seat >= 0 && stats.winner == local_seat;
                if ending.won {
                    ending.win = Some(Arc::new(words.win_plate()));
                }
            }
            if over {
                ending.over = true;
                ending.out_due = false;
            }
        }
        (
            hud,
            Arc::new(self.feed.lines().to_vec()),
            self.ending.clone(),
            eyes,
        )
    }

    /// Unity's `SeatMarks.Prompt`: only while the eyes are the local seat's, dry and not free.
    fn prompt(&mut self, shows: Shows, eyes: i32, free: bool, yaw: f64) -> Arc<str> {
        let local = self.seats.local;
        if free || self.replay || local < 0 || eyes != local {
            return Arc::from("");
        }
        let snapshot = shows.snapshot;
        let seats = field(snapshot, "seats").as_records();
        let Some(me) = seats.get(local as usize) else {
            return Arc::from("");
        };
        if field(me, "out").as_bool() {
            return Arc::from("");
        }
        let sim = shows.sim;
        let config = &sim.config;
        let pose = shows.pose();
        let surfaces = sim.surfaces.borrow();
        let words = Words::new(&self.lang, &self.keys, &self.seats);
        let text = match seat_marks::prompt(
            config,
            snapshot,
            me,
            &pose,
            yaw,
            &surfaces,
            &mut self.reach,
        ) {
            Prompt::None => String::new(),
            Prompt::Climb => words.climb(),
            Prompt::Scramble => words.scramble(),
            Prompt::Catch => words.catch_hold(),
            Prompt::LetGo => words.let_go_hold(),
            Prompt::Grab(press) => words.grab(
                &press,
                snapshot,
                &config.ship,
                config.bonus_rules.as_deref(),
            ),
        };
        Arc::from(text)
    }

    /// Whose eyes, `cycle` steps on (a replay's through every seat, out or not), and the HUD.
    fn view(&mut self, shows: Shows, cycle: i32, free: Detached) -> (Option<Arc<HudModel>>, i32) {
        let snapshot = shows.snapshot;
        let eyes = if self.replay {
            if cycle != 0 {
                self.chosen =
                    SpectateOrder::every(self.chosen, cycle.signum(), shows.sim.config.seats);
            }
            self.chosen
        } else {
            if cycle != 0 {
                self.spectate.cycle(snapshot, cycle.signum());
            }
            self.spectate.target(snapshot)
        };
        let view = HudView {
            eye_seat: eyes,
            viewed: eyes,
            free: free.free,
            ghost: free.ghost,
            replay: self.replay,
            ..HudView::default()
        };
        let words = Words::new(&self.lang, &self.keys, &self.seats);
        let hud = MatchHud::shown(snapshot, &view)
            .then(|| Arc::new(self.hud.model(&words, shows.sim, snapshot, &view)));
        (hud, eyes)
    }
}

/// A replay is rebuilt from `choices`.
#[derive(Clone, Debug)]
pub struct Recording {
    pub choices: MatchChoices,
    pub rules: Arc<MatchRules>,
    pub store: ReplayStore,
    pub keep_newest: i32,
}

pub struct MatchLoop {
    stepper: Stepper,
    shell: Shell,
    eye: EyeHeights,
    kind: Kind,
    /// -1 where every seat is a bot's (watched, a replay).
    pub local_seat: i32,
    pub wish: Arc<Mutex<Wish>>,
    pub then: Seen,
    pub now: Seen,
    /// Told of each step on the thread that steps it.
    pub hearing: Option<crate::audio::Hearing>,
    /// Told of each step on the thread that steps it, as `hearing` is.
    pub sinking: Option<crate::sinking::SinkingTick>,
    /// None for a replay.
    pub recording: Option<Recording>,
    /// Once tried; `None` inside where it could not be.
    recorded: Option<Option<Arc<ReplayFile>>>,
    /// Decided and not the played seat's win, or the winner's results asked for (ADR 0107).
    finished: bool,
    /// Skip to result (ADR 0108): her sinking's drawing and the sounds not told of its ticks.
    pub quiet: bool,
    pub warming: Option<Warming>,
    /// A replay's: where it stood each five seconds, for its seeks (ADR 0202).
    pub memory: Option<crate::replay_memory::Remembered>,
}

/// Built on its own thread, taken in between steps by `Rest::by`: the match plays the same (0020).
pub struct Warming {
    rest: Arc<Rest>,
    thread: Option<std::thread::JoinHandle<i32>>,
    stop: Arc<AtomicBool>,
}

impl Warming {
    /// `Warm::Ahead`'s rest, from her match's making; `made` when that began.
    pub fn of(rest: Option<Rest>, made: std::time::Instant) -> Option<Warming> {
        let rest = rest?;
        log::info!(
            "shapes: her first minutes warmed, her match made in {:.0} ms, the rest by tick {}",
            made.elapsed().as_secs_f64() * 1e3,
            rest.by()
        );
        Some(Warming {
            rest: Arc::new(rest),
            thread: None,
            stop: Arc::new(AtomicBool::new(false)),
        })
    }

    /// Taken in once built, or waited for at `Rest::by`. True once taken in.
    fn before(&mut self, tick: i32) -> bool {
        let Some(thread) = &self.thread else {
            let (rest, stop) = (Arc::clone(&self.rest), Arc::clone(&self.stop));
            let spawned = std::thread::Builder::new()
                .name("her shapes".into())
                .spawn(move || rest.warm(Some(&|| stop.load(Ordering::Relaxed))));
            match spawned {
                Ok(thread) => self.thread = Some(thread),
                Err(why) => {
                    // Her shapes are then built by their first readers, as in a cold match.
                    log::warn!("shapes: the rest of her shapes left unwarmed: {why}");
                    return true;
                }
            }
            return false;
        };
        if tick < self.rest.by() && !thread.is_finished() {
            return false;
        }
        let waited = std::time::Instant::now();
        let how = if thread.is_finished() {
            "warmed"
        } else {
            "waited for"
        };
        let Some(Ok(built)) = self.thread.take().map(std::thread::JoinHandle::join) else {
            log::warn!("shapes: the rest of her shapes failed to warm");
            return true;
        };
        let kept = self.rest.take_in();
        log::info!(
            "shapes: the rest of her shapes {how} ({built} built, {kept} taken in before tick {tick}, {:.0} ms)",
            waited.elapsed().as_secs_f64() * 1e3
        );
        true
    }
}

impl Drop for Warming {
    /// The thread ends at its next shape.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl MatchLoop {
    /// English and the default keys until told.
    pub fn speak(&mut self, lang: Language, keys: KeyWords) {
        let seats = self.stepper.shows().sim.config.seats;
        self.shell.speak(lang, keys, seats);
        // Its HUD in the new words now: a paused match makes none at its next tick.
        let free = {
            let wish = self.wish.lock().unwrap_or_else(|e| e.into_inner());
            Detached {
                free: wish.free,
                ghost: wish.ghost,
            }
        };
        self.see_again(0, free);
    }

    /// The tick shown seen again, its eyes `cycle` seats on.
    fn see_again(&mut self, cycle: i32, free: Detached) {
        let shows = self.stepper.shows();
        let (hud, eyes) = self.shell.view(shows, cycle, free);
        let feed = Arc::clone(&self.now.feed);
        let ending = self.now.ending.clone();
        // Where its feet were stays the tick's, so the next tick's going is still measured.
        let was = self.eye.was;
        self.now = seen(shows, hud, feed, ending, eyes, &mut self.eye);
        self.eye.was = was;
    }

    fn spoken(&self) -> (String, KeyWords) {
        (self.shell.lang.code().to_string(), self.shell.keys.clone())
    }

    /// Every seat fed from its log (`match_start` makes it); `watched` as the match was.
    pub(crate) fn replay(replayed: ReplayedMatch, watched: bool) -> Self {
        let mut shell = Shell::replay(&replayed.sim().config, watched);
        let (hud, eyes) = shell.view(Shows::of(replayed.runner()), 0, Detached::default());
        let mut eye = EyeHeights::default();
        let now = seen(
            Shows::of(replayed.runner()),
            hud,
            Arc::default(),
            Ending::default(),
            eyes,
            &mut eye,
        );
        MatchLoop {
            shell,
            stepper: Stepper::Replay(Box::new(replayed)),
            eye,
            kind: Kind::Replay,
            local_seat: -1,
            wish: Arc::new(Mutex::new(Wish::default())),
            then: now.clone(),
            now,
            hearing: None,
            sinking: None,
            recording: None,
            recorded: None,
            finished: false,
            quiet: false,
            warming: None,
            memory: None,
        }
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    fn is_replay(&self) -> bool {
        self.kind == Kind::Replay
    }

    /// Stepped there from the nearest moment kept before it, else from where it stands: that tick.
    pub fn skip_to(&mut self, tick: i32, seat: i32) -> i32 {
        if !self.is_replay() {
            return self.now.tick;
        }
        let seats = self.stepper.shows().sim.config.seats;
        self.shell.chosen = seat.clamp(0, (seats - 1).max(0));
        self.resume_before(tick);
        let from = self.stepper.shows().state.tick;
        while self.stepper.shows().state.tick < tick && !self.done() {
            self.step();
        }
        let shows = self.stepper.shows();
        let (hud, eyes) = self.shell.view(shows, 0, Detached::default());
        // The shell's own: no tick was stepped where it stands on a moment kept.
        let feed = Arc::new(self.shell.feed.lines().to_vec());
        let ending = self.now.ending.clone();
        self.now = seen(shows, hud, feed, ending, eyes, &mut self.eye);
        self.then = self.now.clone();
        from
    }

    /// Put at the latest moment kept at or before `tick`, where that is ahead of it.
    fn resume_before(&mut self, tick: i32) {
        let (Some(memory), Stepper::Replay(replayed)) = (&self.memory, &mut self.stepper) else {
            return;
        };
        let memory = lock(memory);
        let Some(kept) = memory
            .before(tick)
            .filter(|kept| kept.tick > replayed.tick())
        else {
            return;
        };
        replayed.resume(&kept.stood, kept.digest.clone());
        *self.shell.stats.borrow_mut() = kept.stats.clone();
        self.shell.feed.put(kept.feed.clone());
    }

    /// Where a replay stands now, kept once for each five seconds of its match.
    fn remember(&mut self) {
        let (Some(memory), Stepper::Replay(replayed)) = (&self.memory, &self.stepper) else {
            return;
        };
        let mut memory = lock(memory);
        let tick = replayed.tick();
        if !memory.wants(tick) {
            return;
        }
        let runner = replayed.runner();
        memory.keep(crate::replay_memory::Kept {
            tick,
            stood: Arc::clone(&runner.snapshot),
            digest: runner.digest.clone(),
            stats: self.shell.stats.borrow().clone(),
            feed: self.shell.feed.lines().to_vec(),
        });
    }

    /// Over, decided and not played on (ADR 0107), or a replay's log used up.
    pub fn done(&self) -> bool {
        self.stepper.is_over() || self.finished
    }

    fn is_decided(&self) -> bool {
        self.stepper.shows().state.decided()
    }

    #[cfg(test)]
    pub fn runner(&self) -> &MatchRunner {
        self.stepper
            .here()
            .expect("an online match has no runner here")
    }

    /// The seat played won it, and plays on past the result (ADR 0107).
    fn plays_on(&self) -> bool {
        self.local_seat >= 0 && self.stepper.shows().state.winner() == self.local_seat
    }

    /// The winner's results asked for in the epilogue (ADR 0107): recorded where play ended.
    pub fn finish(&mut self) {
        if self.is_replay() || self.done() || !self.is_decided() {
            return;
        }
        self.finished = true;
        self.shell.ending.replay = self.record();
        self.shell.ending.over = true;
        self.shell.ending.out_due = false;
        self.now.ending = self.shell.ending.clone();
    }

    /// Once, as it ends or is left; one its choices could not rebuild is not saved (ADR 0062).
    pub fn record(&mut self) -> Option<Arc<ReplayFile>> {
        if let Some(done) = &self.recorded {
            return done.clone();
        }
        let recording = self.recording.as_ref().filter(|_| self.kind.records())?;
        let runner = self.stepper.here()?;
        let log = &runner.input_log;
        if log.last_tick() < log.first_tick {
            return None;
        }
        let at = shell::replays::unix_now();
        let started = std::time::Instant::now();
        let choices = MatchSetup::chosen(&recording.choices);
        let mut file = ReplayStore::record(&choices, runner, &recording.rules, at, &build_id());
        let kept = file.playable(&recording.rules).then(|| {
            let stamp = Stamp::of_unix(at, crate::flow::utc_offset_seconds());
            match recording.store.save(&file, recording.keep_newest, stamp) {
                Some(path) => log::info!(
                    "replay: saved {} in {:.0} ms",
                    path.display(),
                    started.elapsed().as_secs_f64() * 1e3
                ),
                None => log::warn!(
                    "replay: could not be saved in {}",
                    recording.store.folder.display()
                ),
            }
            Arc::new(file)
        });
        self.recorded = Some(kept.clone());
        kept
    }

    /// The match so far as a replay at `path`, for a bug report (ADR 0205); its end still recorded.
    fn snapshot(&self, path: &std::path::Path) {
        let Some(recording) = self.recording.as_ref().filter(|_| self.kind.records()) else {
            log::info!("bug report: this match is not recorded, so no replay goes with it");
            return;
        };
        let Some(runner) = self.stepper.here() else {
            return;
        };
        let choices = MatchSetup::chosen(&recording.choices);
        let at = shell::replays::unix_now();
        let file = ReplayStore::record(&choices, runner, &recording.rules, at, &build_id());
        match shell::files::write_whole(path, &file.to_bytes()) {
            Ok(()) => log::info!("bug report: the match so far in {}", path.display()),
            Err(why) => log::warn!("bug report: {}: {why}", path.display()),
        }
    }

    /// None in a replay; a match given one goes unrecorded, its log not holding the gift.
    #[cfg(feature = "dev")]
    fn take_gifts(&mut self) {
        let (gifts, puts) = {
            let mut wish = self.wish.lock().unwrap_or_else(|e| e.into_inner());
            (
                std::mem::take(&mut wish.gifts),
                std::mem::take(&mut wish.puts),
            )
        };
        if self.is_replay() {
            return;
        }
        let Some(runner) = self.stepper.here_mut() else {
            return;
        };
        for put in puts.iter().filter(|put| put.due) {
            let seat = usize::try_from(put.seat)
                .ok()
                .and_then(|seat| runner.sim.state.seats.get_mut(seat))
                .filter(|seat| !seat.is_out() && seat.piece == 0);
            if let Some(seat) = seat {
                let [x, y, z] = put.at;
                seat.pos = sim::Vec3::new(x, y, z);
                seat.vel = sim::Vec3::new(0.0, 0.0, 0.0);
                seat.body = sim::player_state::PlayerBody::Airborne;
                seat.surface = -1;
                seat.fall_from = y;
                seat.hang = 0;
                seat.climb_left = 0;
                if self.recording.take().is_some() {
                    log::info!("replay: a seat put, so this match is not recorded");
                }
            }
        }
        let kinds = runner
            .sim
            .config
            .bonus_rules
            .as_ref()
            .map_or(0, |rules| rules.kinds.len());
        for gift in gifts.iter().filter(|gift| gift.count > 0) {
            let known = usize::try_from(gift.kind).is_ok_and(|kind| kind < kinds);
            let seat = usize::try_from(gift.seat)
                .ok()
                .and_then(|seat| runner.sim.state.seats.get_mut(seat))
                .filter(|seat| !seat.is_out());
            if let (true, Some(seat)) = (known, seat) {
                seat.bonuses
                    .extend(std::iter::repeat_n(gift.kind, gift.count as usize));
                if self.recording.take().is_some() {
                    log::info!("replay: a gift given, so this match is not recorded");
                }
            }
        }
    }

    fn take_cycle(&self) -> (i32, Detached, f64) {
        let mut wish = self.wish.lock().unwrap_or_else(|e| e.into_inner());
        let detached = Detached {
            free: wish.free,
            ghost: wish.ghost,
        };
        (std::mem::take(&mut wish.cycle), detached, wish.yaw)
    }

    /// A local seat of -1 watches.
    pub fn of(
        runner: MatchRunner,
        local_seat: i32,
        wish: Arc<Mutex<Wish>>,
        session: Option<Arc<Mutex<SessionTally>>>,
    ) -> Self {
        let shell = Shell::new(&Arc::clone(&runner.sim.config), local_seat, session);
        let stepper = Stepper::Here(Box::new(runner));
        Self::stepped(stepper, Kind::of_seat(local_seat), shell, local_seat, wish)
    }

    /// A shot of the intro (ADR 0344), watched from no seat; nothing counted or recorded.
    pub(crate) fn staged(runner: MatchRunner) -> Self {
        let shell = Shell::new(&Arc::clone(&runner.sim.config), -1, None);
        let stepper = Stepper::Staged(Box::new(runner));
        Self::stepped(stepper, Kind::Staged, shell, -1, Arc::default())
    }

    /// ADR 0120: seats named as the room listed them; nothing counted or recorded.
    pub(crate) fn online(remote: Remote, wish: Arc<Mutex<Wish>>, names: Vec<String>) -> Self {
        let client = remote.played.client();
        let seat = client.seat;
        let seats = Seats {
            local: seat,
            names: Some(names),
            online: true,
        };
        let shell = Shell::named(&Arc::clone(&client.config), seats, seat, None, false);
        let stepper = Stepper::Online(Box::new(remote));
        Self::stepped(stepper, Kind::Online, shell, seat, wish)
    }

    fn stepped(
        stepper: Stepper,
        kind: Kind,
        shell: Shell,
        local_seat: i32,
        wish: Arc<Mutex<Wish>>,
    ) -> Self {
        let mut eye = EyeHeights::default();
        let now = seen(
            stepper.shows(),
            None,
            Arc::default(),
            Ending::default(),
            local_seat,
            &mut eye,
        );
        if let Some(me) = now.seats.get(local_seat.max(0) as usize) {
            wish.lock().unwrap_or_else(|e| e.into_inner()).yaw = me.facing;
        }
        MatchLoop {
            shell,
            stepper,
            eye,
            kind,
            local_seat,
            wish,
            then: now.clone(),
            now,
            hearing: None,
            sinking: None,
            recording: None,
            recorded: None,
            finished: false,
            quiet: false,
            warming: None,
            memory: None,
        }
    }

    pub fn step(&mut self) {
        if self.done() {
            return;
        }
        let t0 = std::time::Instant::now();
        let tick = self.stepper.shows().state.tick;
        if self.warming.as_mut().is_some_and(|w| w.before(tick)) {
            self.warming = None;
        }
        #[cfg(feature = "dev")]
        self.take_gifts();
        let events = self.stepper.step();
        if !self.is_replay() && self.is_decided() && !self.plays_on() {
            // Decided, and not the seat played's to play on: the results as it is won.
            self.finished = true;
        }
        let over = self.done();
        if over && !self.is_replay() {
            // Recorded as it ends: its replay goes out with the ending that says so.
            self.shell.ending.replay = self.record();
        }
        let t1 = std::time::Instant::now();
        let (cycle, free, yaw) = self.take_cycle();
        let shows = self.stepper.shows();
        let (hud, feed, ending, eyes) = self.shell.tick(shows, &events, (cycle, free), over);
        self.remember();
        let shows = self.stepper.shows();
        let prompt = self.shell.prompt(shows, eyes, free.free, yaw);
        let t2 = std::time::Instant::now();
        let mut now = seen(shows, hud, feed, ending, eyes, &mut self.eye);
        now.prompt = prompt;
        if let Some(notice) = self.replay_notice() {
            now.prompt = Arc::from(notice);
        }
        now.events = Arc::from(events.as_slice());
        self.then = std::mem::replace(&mut self.now, now);
        let t3 = std::time::Instant::now();
        let heard = if self.quiet { &[][..] } else { &events[..] };
        if let Some(hearing) = self.hearing.as_mut().filter(|_| !self.quiet || over) {
            hearing.on_tick(&self.then, &self.now, heard);
        }
        let t4 = std::time::Instant::now();
        if let Some(sinking) = self.sinking.as_mut().filter(|_| !self.quiet || over) {
            sinking.on_tick(&self.then, &self.now, heard);
        }
        let ms = |a: std::time::Instant, b: std::time::Instant| (b - a).as_secs_f64() * 1e3;
        if ms(t0, std::time::Instant::now()) > 250.0 {
            log::warn!(
                "match: tick {} parts: runner {:.0} ms, shell {:.0}, seen {:.0}, hearing {:.0}, sinking {:.0}",
                self.now.tick,
                ms(t0, t1),
                ms(t1, t2),
                ms(t2, t3),
                ms(t3, t4),
                ms(t4, std::time::Instant::now())
            );
        }
    }

    /// In the prompt's place: diverged, from then on, or too old to check, its first 5 s.
    fn replay_notice(&self) -> Option<String> {
        let Stepper::Replay(replayed) = &self.stepper else {
            return None;
        };
        match replayed.verdict() {
            Verdict::Diverged(_) => replayed.notice(),
            Verdict::Unverified if replayed.tick() < 5 * sim::ticks::Ticks::RATE => {
                replayed.notice()
            }
            _ => None,
        }
    }

    /// A replay standing still (paused, at its end) still moves its eyes as Q / E asks.
    pub fn look_again(&mut self) -> bool {
        if !self.is_replay() {
            return false;
        }
        let (cycle, free, _) = self.take_cycle();
        if cycle == 0 {
            return false;
        }
        self.see_again(cycle, free);
        true
    }
}

impl Drop for MatchLoop {
    /// A match left before its end is recorded as it stands (the Unity game's Reload).
    fn drop(&mut self) {
        self.record();
    }
}

/// What a replay is recorded and played again by (ADR 0057).
pub(crate) fn build_id() -> String {
    format!(
        "{}+{}",
        env!("CARGO_PKG_VERSION"),
        option_env!("LAST_ONE_DRY_COMMIT").unwrap_or("unknown")
    )
}

pub(crate) fn seen(
    shows: Shows,
    hud: Option<Arc<HudModel>>,
    feed: Arc<Vec<FeedLine>>,
    ending: Ending,
    eyes: i32,
    eye: &mut EyeHeights,
) -> Seen {
    let (eye_room, eye_wanted) = eye.of(shows, eyes);
    let state = shows.state;
    let sim = shows.sim;
    let surfaces = sim.surfaces.borrow();
    let seats = state
        .seats
        .iter()
        .map(|seat| SeatSeen {
            piece: seat.piece,
            up: state
                .up
                .get(seat.piece.max(0) as usize)
                .copied()
                .unwrap_or(-1)
                .max(0),
            feet: seat.pos,
            facing: seat.facing,
            body: seat.body,
            sloped: surfaces.is_ramp(seat.surface),
            vel: seat.vel,
            carried: seat.is_climbing() || seat.is_frozen(),
        })
        .collect();
    Seen {
        tick: state.tick,
        end_tick: sim.schedule.end_tick(),
        pose: shows.pose(),
        seats,
        snapshot: Arc::clone(shows.snapshot),
        hud,
        feed,
        prompt: Arc::from(""),
        rules: Arc::clone(&sim.config.rules),
        bonuses: sim.config.bonus_rules.clone(),
        config: Some(Arc::clone(&sim.config)),
        ending,
        eyes,
        eye_hold: eye.hold(shows, eyes, eye_room),
        eye_room,
        eye_wanted,
        events: Arc::from([]),
    }
}

/// Metres the eye, over its feet by the world's up, leans on a listing ship, and may (`leans`).
fn eye_leans(shows: Shows, seat: i32, room: f64) -> Option<(f64, [f64; 2])> {
    let seat = usize::try_from(seat)
        .ok()
        .and_then(|s| shows.state.seats.get(s))?;
    let up = shows
        .state
        .up
        .get(seat.piece.max(0) as usize)
        .copied()
        .unwrap_or(0)
        .max(0);
    let pose = shows.pose().of_piece(seat.piece);
    // The world's up, so high, in her piece's ship space; then all in the seat's frame.
    let world_up = pose.transform.basis.transposed() * Vec3::UP;
    let to_frame = Faces::to_frame(up);
    let rise = world_up * eye_clearance::reach((to_frame * world_up).y, room);
    let feet = to_frame * seat.pos;
    let wanted = to_frame * (seat.pos + rise);
    let upright = Vec3::new(feet.x, wanted.y, feet.z);
    let lean = upright.distance_to(wanted);
    if lean < 1e-3 {
        return None;
    }
    let faces = if seat.piece <= 0 {
        shows.sim.faces.clone()
    } else {
        shows.sim.pieces.borrow_mut().faces(seat.piece)
    };
    let surfaces = faces.borrow_mut().surfaces(up, None);
    let leans = drawing::eye_hold::leans(&surfaces.borrow(), &pose, feet, wanted);
    Some((lean, leans))
}

/// Faces.ToShip of Axes.Ahead: flat on her decks; across her on a wall she has rolled onto.
pub fn ahead(up: i32, yaw: f64) -> Vec3 {
    Faces::to_ship(up) * Vec3::new(yaw.cos(), 0.0, yaw.sin())
}

/// What the window draws a frame from (ADR 0007).
pub struct Shown {
    pub then: Seen,
    pub now: Seen,
    /// -1 where the match is watched.
    pub local_seat: i32,
    pub alpha: f64,
    wish: Arc<Mutex<Wish>>,
}

impl Shown {
    /// Unity's `SeatMarks.Wedges`: shoves coming from outside the view, while the eyes are dry.
    pub fn wedges(&self, fov_deg: f32) -> Vec<drawing::seat_marks::Wedge> {
        let wish = *self.wish();
        let eyes = self.now.eyes;
        let seats = field(&self.now.snapshot, "seats").as_records();
        let Some(me) = usize::try_from(eyes).ok().and_then(|seat| seats.get(seat)) else {
            return Vec::new();
        };
        if wish.free || field(me, "out").as_bool() {
            return Vec::new();
        }
        let yaw = if eyes == self.local_seat {
            wish.yaw
        } else {
            field(me, "facing").as_f64()
        };
        seat_marks::wedges(&self.now.rules, seats, eyes, yaw, fov_deg as f64)
    }

    #[cfg(any(test, feature = "dev"))]
    pub fn of(game: &MatchLoop) -> Self {
        Shown {
            then: game.then.clone(),
            now: game.now.clone(),
            local_seat: game.local_seat,
            alpha: 0.0,
            wish: Arc::clone(&game.wish),
        }
    }

    pub fn wish(&self) -> std::sync::MutexGuard<'_, Wish> {
        self.wish.lock().unwrap_or_else(|e| e.into_inner())
    }
}

struct Published {
    then: Seen,
    now: Seen,
    at: Instant,
}

/// What the window asks of a running match (ADR 0132); its kind says which it may be asked.
#[derive(Clone, Debug, PartialEq)]
pub enum Control {
    Pause(bool),
    /// Times the pace it was started at, from its next tick (ADR 0101).
    Pace(f64),
    /// Skip to result (ADR 0108): as fast as the CPU goes, unseen and unheard.
    Skip(bool),
    /// The winner's results asked for in the epilogue (ADR 0107): stepped no further.
    Finish,
    /// `Wish::held`.
    Hold(bool),
    /// The settings' language and keys, from its next step.
    Speak(Box<(Language, KeyWords)>),
    /// The match so far written there as a replay (ADR 0205).
    Snapshot(std::path::PathBuf),
}

/// The one pipe between the window and its match thread: what is asked, what is told back.
struct Controls {
    paused: bool,
    pace: f64,
    skip: bool,
    finish: bool,
    words: Option<(Language, KeyWords)>,
    snapshot: Option<std::path::PathBuf>,
    stop: bool,
    /// Raised once it stands still paused, its last tick published.
    still: bool,
    /// Nanoseconds from `Ticking::from`: a recorded run's frame waits for it (ADR 0121).
    due: u64,
    /// Asks sent, and how many its thread had taken as it last went round.
    sent: u64,
    taken: u64,
}

/// Its own thread (ADR 0007): a long tick holds up the match, never a frame.
pub struct Ticking {
    published: Arc<Mutex<Published>>,
    controls: Arc<Mutex<Controls>>,
    wish: Arc<Mutex<Wish>>,
    kind: Kind,
    local_seat: i32,
    /// Times the sim's own pace, before a replay's `pace`.
    speed: f64,
    clock: Arc<dyn Clock>,
    from: Instant,
    failed: Arc<Mutex<Option<Caught>>>,
    thread: Option<std::thread::JoinHandle<()>>,
    told: (String, KeyWords),
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

fn nanos(since: Duration) -> u64 {
    u64::try_from(since.as_nanos()).unwrap_or(u64::MAX)
}

/// Of the CPU's time, whatever the clock: between two publishes, so a skip shows how far it got.
const SKIP_SLICE: Duration = Duration::from_millis(100);

/// Told to stop and not yet joined.
static LEAVING: Mutex<Vec<std::thread::JoinHandle<()>>> = Mutex::new(Vec::new());

/// Waits for the matches left to be recorded (as the game ends).
pub fn finish_leaving() {
    let leaving = std::mem::take(&mut *LEAVING.lock().unwrap_or_else(|e| e.into_inner()));
    for thread in leaving {
        let _ = thread.join();
    }
}

impl Ticking {
    /// At so many times the sim's own pace (1 but in a playtest's `--speed`), by `clock`.
    pub fn start_at(
        game: MatchLoop,
        steps: Arc<Mutex<Vec<f32>>>,
        speed: f64,
        clock: Arc<dyn Clock>,
    ) -> Self {
        let speed = speed.clamp(0.05, 50.0);
        let from = clock.now();
        let published = Arc::new(Mutex::new(Published {
            then: game.then.clone(),
            now: game.now.clone(),
            at: from,
        }));
        let controls = Arc::new(Mutex::new(Controls {
            paused: false,
            pace: 1.0,
            skip: false,
            finish: false,
            words: None,
            snapshot: None,
            stop: false,
            still: false,
            due: 0,
            sent: 0,
            taken: 0,
        }));
        let (wish, kind, local_seat) = (Arc::clone(&game.wish), game.kind, game.local_seat);
        let told = game.spoken();
        let failed = Arc::new(Mutex::new(None));
        let thread = {
            let (published, controls, failed) = (
                Arc::clone(&published),
                Arc::clone(&controls),
                Arc::clone(&failed),
            );
            let clock = Arc::clone(&clock);
            std::thread::Builder::new()
                .name("match".into())
                .spawn(move || {
                    let mut game = game;
                    let ran = crate::crash::catching(|| {
                        run(
                            &mut game,
                            &published,
                            &controls,
                            &steps,
                            (speed, clock.as_ref(), from),
                        );
                    });
                    if let Err(caught) = ran {
                        // A match broken mid-tick is no replay: dropped unrecorded.
                        game.recording = None;
                        *failed.lock().unwrap_or_else(|e| e.into_inner()) = Some(caught);
                    }
                })
        };
        let thread = thread
            .map_err(|why| {
                *failed.lock().unwrap_or_else(|e| e.into_inner()) = Some(Caught {
                    text: format!("the match thread could not start: {why}"),
                    report: None,
                });
            })
            .ok();
        Ticking {
            published,
            controls,
            wish,
            kind,
            local_seat,
            speed,
            clock,
            from,
            failed,
            thread,
            told,
        }
    }

    /// The one way in once it runs; false where its kind may not be asked it (ADR 0127).
    pub fn control(&self, control: Control) -> bool {
        if !self.kind.allows(&control) {
            return false;
        }
        let mut asked = lock(&self.controls);
        match control {
            Control::Pause(paused) => (asked.paused, asked.still) = (paused, false),
            Control::Pace(pace) => asked.pace = pace.clamp(0.05, 50.0),
            Control::Skip(skip) => asked.skip = skip,
            Control::Finish => asked.finish = true,
            Control::Speak(words) => asked.words = Some(*words),
            Control::Snapshot(path) => asked.snapshot = Some(path),
            // Read by the seat's source as the runner asks, not by the loop.
            Control::Hold(held) => {
                lock(&self.wish).held = held;
                return true;
            }
        }
        asked.sent += 1;
        true
    }

    /// From its next step, where the settings changed while it plays.
    pub fn speak(&mut self, lang: &Language, keys: &KeyWords) {
        if self.told.0 == lang.code() && self.told.1 == *keys {
            return;
        }
        self.told = (lang.code().to_string(), keys.clone());
        self.control(Control::Speak(Box::new((lang.clone(), keys.clone()))));
    }

    /// Match seconds a second of its clock, as last asked.
    pub fn pace(&self) -> f64 {
        self.speed * lock(&self.controls).pace
    }

    pub fn shown(&self) -> Shown {
        if self.clock.framed() {
            self.catch_up();
        }
        let pace = lock(&self.controls).pace;
        let published = lock(&self.published);
        let since = (self.clock.now().saturating_duration_since(published.at)).as_secs_f64();
        Shown {
            then: published.then.clone(),
            now: published.now.clone(),
            local_seat: self.local_seat,
            alpha: (since * self.speed * pace / sim::ticks::Ticks::SECONDS_PER_TICK)
                .clamp(0.0, 1.0),
            wish: Arc::clone(&self.wish),
        }
    }

    /// A framed clock's frame waits for every tick due and every ask taken, ten seconds at most.
    fn catch_up(&self) {
        let now = nanos(self.clock.now().saturating_duration_since(self.from));
        let behind = || {
            let asked = lock(&self.controls);
            asked.due <= now || asked.taken != asked.sent
        };
        let waited = Instant::now();
        while behind()
            && self.thread.as_ref().is_some_and(|t| !t.is_finished())
            && waited.elapsed().as_secs() < 10
        {
            std::thread::sleep(Duration::from_micros(200));
        }
    }

    pub fn failed(&self) -> Option<Caught> {
        self.failed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Its thread has seen the pause: the tick shown is its last until it goes on.
    pub fn is_still(&self) -> bool {
        lock(&self.controls).still
    }
}

/// A tick is due as its pace stands when asked (`speed` times `pace`), at once while skipping.
fn run(
    game: &mut MatchLoop,
    published: &Mutex<Published>,
    controls: &Mutex<Controls>,
    steps: &Mutex<Vec<f32>>,
    (speed, clock, from): (f64, &dyn Clock, Instant),
) {
    // A recorded run's ticks are on its frames' clock: never late, so never let go.
    let framed = clock.framed();
    let tick = || {
        let pace = lock(controls).pace;
        Duration::from_secs_f64(sim::ticks::Ticks::SECONDS_PER_TICK / (speed * pace))
    };
    let publish = |game: &MatchLoop, at: Instant| {
        *lock(published) = Published {
            then: game.then.clone(),
            now: game.now.clone(),
            at,
        };
    };
    // From its start, not from whenever its thread got going: a framed clock may have moved.
    let mut due = from + tick();
    let mut taken = 0;
    loop {
        // The clock before the asks: a tick it finds due was due before any ask it misses.
        let at = clock.now();
        let (stop, paused, skip, finish, words, snapshot) = {
            let mut asked = lock(controls);
            asked.due = nanos(due.saturating_duration_since(from));
            (asked.taken, taken) = (taken, asked.sent);
            let finish = std::mem::take(&mut asked.finish);
            (
                asked.stop,
                asked.paused,
                asked.skip,
                finish,
                asked.words.take(),
                asked.snapshot.take(),
            )
        };
        if stop {
            break;
        }
        if let Some((lang, keys)) = words {
            game.speak(lang, keys);
            lock(published).now = game.now.clone();
        }
        if let Some(path) = snapshot {
            game.snapshot(&path);
        }
        if finish {
            game.finish();
            publish(game, clock.now());
        }
        if skip && !paused && !game.done() {
            // As fast as the ticks go, a slice at a time: told to stop or paused between two.
            game.quiet = true;
            let began = Instant::now();
            while !game.done() && began.elapsed() < SKIP_SLICE && !lock(controls).stop {
                game.step();
            }
            publish(game, clock.now());
            due = clock.now() + tick();
            continue;
        }
        game.quiet = false;
        if paused || game.done() {
            if game.look_again() {
                lock(published).now = game.now.clone();
            }
            let mut asked = lock(controls);
            asked.still = asked.paused;
            drop(asked);
            std::thread::sleep(Duration::from_millis(if framed { 1 } else { 10 }));
            due = clock.now() + tick();
            continue;
        }
        if at < due {
            let poll = if framed { 1 } else { 5 };
            std::thread::sleep((due - at).min(Duration::from_millis(poll)));
            continue;
        }
        let started = Instant::now();
        game.step();
        let ms = started.elapsed().as_secs_f32() * 1000.0;
        if ms > 250.0 {
            log::warn!(
                "match: tick {} took {ms:.0} ms{}",
                game.now.tick,
                if game.is_replay() { " (a replay)" } else { "" }
            );
        }
        lock(steps).push(ms);
        // Recorded, shown as of when it was due, so the frames between blend evenly.
        publish(game, if framed { due } else { clock.now() });
        due += tick();
        if !framed && clock.now() > due + Duration::from_millis(250) {
            due = clock.now() + tick();
        }
    }
}

impl Drop for Ticking {
    /// Not joined, so its recording never holds up the window: [`finish_leaving`] joins it.
    fn drop(&mut self) {
        lock(&self.controls).stop = true;
        if let Some(thread) = self.thread.take() {
            let mut leaving = LEAVING.lock().unwrap_or_else(|e| e.into_inner());
            leaving.retain(|left| !left.is_finished());
            leaving.push(thread);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::Frames;
    use shoal_jobs::JobPool;
    use sim::match_setup::Warm;

    struct Breaks {
        seat: i32,
        at: i32,
    }

    impl InputSource for Breaks {
        fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
            assert!(tick < self.at, "a seat broken on purpose at tick {tick}");
            let look = InputFrame::quantize_yaw(0.0);
            Some(InputFrame::new(
                self.seat,
                tick,
                Default::default(),
                0,
                look,
            ))
        }
    }

    fn tug(seated: Vec<(i32, Box<dyn InputSource>)>, store: &std::path::Path) -> MatchLoop {
        let (mut game, choices, rules) = watched("tug", seated);
        game.recording = Some(Recording {
            choices,
            rules,
            store: ReplayStore::new(store.to_path_buf()),
            keep_newest: 5,
        });
        game
    }

    /// A match of seed 1701 on a ship, watched: bots but for the seats given a source.
    fn watched(
        ship: &str,
        seated: Vec<(i32, Box<dyn InputSource>)>,
    ) -> (MatchLoop, MatchChoices, Arc<MatchRules>) {
        watched_under(ship, seated, |_| {})
    }

    fn watched_under(
        ship: &str,
        seated: Vec<(i32, Box<dyn InputSource>)>,
        changed: impl FnOnce(&mut sim::BrawlRules),
    ) -> (MatchLoop, MatchChoices, Arc<MatchRules>) {
        let mut rules =
            MatchRules::load(&bots::data_root(), MatchRules::DEFAULT_PATH).expect("the rules");
        changed(Arc::make_mut(
            rules.rules.as_mut().expect("how a body moves"),
        ));
        let rules = Arc::new(rules);
        let mut choices = MatchChoices::new();
        choices.ship = ship.into();
        choices.seed_text = "1701".into();
        choices.watch = true;
        let config = crate::flow::config_of(&rules, &choices).expect("the ship's match");
        let pool = Arc::new(JobPool::new(2));
        let mut setup = MatchSetup::bots()
            .warm(Warm::Cold)
            .spread(bots::spread(Some(&pool)));
        for (seat, source) in seated {
            setup = setup.seat(seat, source);
        }
        let runner = setup.make(&config).runner;
        let game = MatchLoop::of(runner, -1, Arc::default(), None);
        (game, choices, rules)
    }

    /// ADR 0269: over what a seat steps on and off, the eye moves a quarter as fast as its feet.
    #[test]
    fn the_eye_eases_over_the_steps_a_seat_takes_and_follows_a_ramp() {
        use crate::view::{self, StepEase, EYE_HEIGHT};
        let (mut game, ..) = watched("barque", Vec::new());
        let seats = game.now.seats.len();
        let (mut ease, mut duck) = (StepEase::default(), view::EyeDuck::default());
        let mut last = None::<(f32, f32)>;
        let (mut steps, mut climbed) = (0, 0);
        let (mut fastest_feet, mut fastest_eye) = (0.0f32, 0.0f32);
        for _ in 0..60 * sim::ticks::Ticks::RATE {
            game.step();
            let (then, now) = (&game.then, &game.now);
            for seat in 0..seats {
                let rise = view::step_rise(then, now, seat);
                let feet_rose = now.seats[seat].feet.y - then.seats[seat].feet.y;
                if now.seats[seat].sloped && feet_rose.abs() > 0.01 {
                    climbed += 1;
                    assert_eq!(rise, 0.0, "a ramp is no step");
                }
            }
            // The seat whose eyes are shown, two frames a tick as at 60 a second.
            let seat = usize::try_from(now.eyes).expect("eyes in a seat");
            let rise = view::step_rise(then, now, seat);
            steps += usize::from(rise.abs() > 0.2);
            if rise != 0.0 {
                let (room, wanted) = (now.eye_room, now.eye_wanted);
                assert_eq!(wanted, room, "tick {}: a step ducks no eye", now.tick);
            }
            for alpha in [0.5, 1.0] {
                let dt = 1.0 / 60.0;
                let (room, wanted) = view::eye_heights(then, now, seat);
                let height = duck.step(seat, room, wanted, dt);
                let free = (f64::INFINITY, f64::INFINITY);
                let off = ease.step((seat, now.tick), rise, alpha, dt, free);
                let plain = view::eye(then, now, seat, 0.0, 0.0, EYE_HEIGHT, alpha);
                let eased = view::eye(then, now, seat, 0.0, 0.0, height, alpha);
                let eased = view::raised(eased, then, now, seat, (off, alpha));
                let drawn = (plain.position.y, eased.position.y);
                if let (Some(last), true) = (last, rise != 0.0) {
                    fastest_feet = fastest_feet.max((drawn.0 - last.0).abs());
                    fastest_eye = fastest_eye.max((drawn.1 - last.1).abs());
                }
                last = Some(drawn);
            }
        }
        assert!(steps > 4, "the seat steps on and off things: {steps}");
        assert!(climbed > 30, "and her bots climb her stairs: {climbed}");
        assert!(
            fastest_feet > 0.12,
            "a step moves the feet in a tick: {fastest_feet}"
        );
        assert!(
            fastest_eye < fastest_feet * 0.25,
            "the eye {fastest_eye} m a frame, the feet {fastest_feet}"
        );
    }

    /// ADR 0279: what is drawn of a seat moves a third as far in a frame as a throw moves it.
    #[test]
    fn what_is_drawn_eases_after_the_throws_a_match_gives_its_seats() {
        use crate::view::{self, ThrowEase};
        // Put out at once, as the reference has it: ours puts few seats more than a step (ADR 0340).
        let at_once = |rules: &mut sim::BrawlRules| rules.foot_round = 0.0;
        let (mut game, ..) = watched_under("trawler", Vec::new(), at_once);
        let seats = game.now.seats.len();
        let mut eases = vec![ThrowEase::default(); seats];
        let mut last = vec![None::<(glam::DVec3, glam::DVec3)>; seats];
        let mut throws = 0;
        let (mut farthest_seat, mut farthest_drawn) = (0.0f64, 0.0f64);
        for _ in 0..90 * sim::ticks::Ticks::RATE {
            game.step();
            let (then, now) = (&game.then, &game.now);
            for seat in 0..seats {
                let throw = view::throw(then, now, seat);
                throws += usize::from(throw != glam::DVec3::ZERO);
                // Two frames a tick, as at 60 a second; beyond what the tick moved it but for the throw.
                let moved = view::dvec(now.seats[seat].feet - then.seats[seat].feet);
                let own = (moved - throw) / 2.0;
                for alpha in [0.5, 1.0] {
                    let (feet, _) = view::seat_between(then, now, seat, alpha);
                    let off = eases[seat].step((seat, now.tick), throw, alpha, 1.0 / 60.0);
                    let drawn = (feet, feet + off);
                    if let (Some(last), true) = (last[seat], throw != glam::DVec3::ZERO) {
                        farthest_seat = farthest_seat.max((drawn.0 - last.0 - own).length());
                        farthest_drawn = farthest_drawn.max((drawn.1 - last.1 - own).length());
                    }
                    last[seat] = Some(drawn);
                }
            }
        }
        assert!(throws > 10, "her seats are thrown in a match: {throws}");
        assert!(
            farthest_seat > 0.1,
            "a throw moves a seat in a tick: {farthest_seat}"
        );
        assert!(
            farthest_drawn < farthest_seat / 3.0,
            "drawn {farthest_drawn} m a frame, the seat {farthest_seat}"
        );
    }

    fn folder(name: &str) -> std::path::PathBuf {
        let folder =
            std::env::temp_dir().join(format!("last_one_dry-match-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    /// On a clock set by hand, as `--record`'s frames set theirs (ADR 0121), at the sim's own pace.
    struct OnFrames {
        ticking: Ticking,
        frames: Arc<Frames>,
    }

    impl OnFrames {
        fn start(game: MatchLoop) -> OnFrames {
            let frames = Frames::new();
            let ticking = Ticking::start_at(game, Arc::default(), 1.0, frames.clone());
            OnFrames { ticking, frames }
        }

        /// The frame drawn once its clock is so many ticks in.
        fn at(&self, ticks: f64) -> Shown {
            self.frames.set(ticks * sim::ticks::Ticks::SECONDS_PER_TICK);
            self.ticking.shown()
        }

        fn tick_at(&self, ticks: f64) -> i32 {
            self.at(ticks).now.tick
        }

        fn control(&self, control: Control) {
            assert!(self.ticking.control(control.clone()), "{control:?}");
        }
    }

    #[test]
    fn a_match_steps_each_tick_its_clock_makes_due_stands_still_paused_and_holds_its_seat() {
        let store = folder("ticks");
        let run = OnFrames::start(tug(Vec::new(), &store));
        assert_eq!(run.tick_at(0.5), 0, "none due yet");
        assert_eq!(run.tick_at(10.5), 10, "a tick each of its clock's");
        run.control(Control::Pause(true));
        assert_eq!(run.ticking.shown().now.tick, 10);
        assert!(run.ticking.is_still(), "its thread has seen the pause");
        assert_eq!(run.tick_at(100.25), 10, "paused, it stands still");
        run.control(Control::Pause(false));
        assert_eq!(run.ticking.shown().now.tick, 10);
        assert!(!run.ticking.is_still());
        // From a tick after it was let go: due at 101.25, then each one on.
        assert_eq!(run.tick_at(110.5), 20, "and goes on");
        run.control(Control::Hold(true));
        assert!(run.ticking.shown().wish().held);
        run.control(Control::Hold(false));
        assert!(!run.ticking.shown().wish().held);
        assert!(run.ticking.failed().is_none());
        drop(run);
        finish_leaving();
        let _ = std::fs::remove_dir_all(&store);
    }

    /// ADR 0101: the tick due already keeps the pace it was due at, every one after takes the new.
    #[test]
    fn a_match_paced_steps_two_or_four_ticks_a_tick_of_its_clock() {
        let store = folder("paced");
        let run = OnFrames::start(tug(Vec::new(), &store));
        assert_eq!(run.tick_at(10.5), 10);
        run.control(Control::Pace(2.0));
        assert_eq!(run.tick_at(11.0 + 10.5 / 2.0), 21, "11, then every half");
        run.control(Control::Pace(4.0));
        assert_eq!(
            run.tick_at(16.5 + 10.5 / 4.0),
            32,
            "16.5, then every quarter"
        );
        run.control(Control::Pace(1.0));
        assert_eq!(run.tick_at(19.25 + 10.5), 43, "19.25, then every one");
        drop(run);
        finish_leaving();
        let _ = std::fs::remove_dir_all(&store);
    }

    #[test]
    fn a_match_speaks_the_settings_language_once_it_changes() {
        let store = folder("speaks");
        let mut run = OnFrames::start(tug(Vec::new(), &store));
        let seats_left = |shown: Shown| shown.now.hud.map(|h| h.seats_left.clone());
        let english = seats_left(run.at(1.5)).expect("a HUD");
        assert!(english.starts_with("Seats left"), "{english}");
        let french = Language::load("fr", std::path::Path::new(&bots::data_root()));
        run.ticking.speak(&french, &KeyWords::keyboard(&french));
        let spoken = seats_left(run.at(2.5)).expect("a HUD");
        assert!(spoken.starts_with("Encore en lice"), "{spoken}");
        run.control(Control::Pause(true));
        let paused_at = run.ticking.shown().now.tick;
        let english = Language::english();
        run.ticking.speak(&english, &KeyWords::keyboard(&english));
        let shown = run.at(10.5);
        assert_eq!(shown.now.tick, paused_at, "paused, it stands");
        let again = seats_left(shown).expect("a HUD");
        assert!(
            again.starts_with("Seats left"),
            "paused, its HUD speaks at once: {again}"
        );
        drop(run);
        finish_leaving();
        let _ = std::fs::remove_dir_all(&store);
    }

    /// ADR 0108: its clock standing, a skip steps on; let go, the clock steps it again.
    #[test]
    fn a_match_skipped_runs_ahead_of_its_clock() {
        let store = folder("skip");
        let run = OnFrames::start(tug(Vec::new(), &store));
        assert_eq!(run.tick_at(3.5), 3);
        run.control(Control::Skip(true));
        // A frame waits for the skip taken: a slice of it stepped by then.
        let skipped = run.ticking.shown().now.tick;
        assert!(
            skipped > 3,
            "ahead of its clock, standing at 3.5: {skipped}"
        );
        run.control(Control::Skip(false));
        let from = run.ticking.shown().now.tick;
        assert!(from >= skipped);
        assert_eq!(run.tick_at(3.5), from, "its clock standing, it stands");
        // Due a tick after its last slice: at 4.5, then each one on.
        assert_eq!(run.tick_at(13.75), from + 10, "at its pace again");
        drop(run);
        finish_leaving();
        let _ = std::fs::remove_dir_all(&store);
    }

    #[test]
    fn a_match_left_is_recorded_on_its_own_thread() {
        let store = folder("left");
        let run = OnFrames::start(tug(Vec::new(), &store));
        assert_eq!(run.tick_at(10.5), 10);
        drop(run);
        finish_leaving();
        let kept = ReplayStore::new(store.clone()).list();
        assert_eq!(kept.len(), 1, "the match left is kept: {kept:?}");
        let _ = std::fs::remove_dir_all(&store);
    }

    #[test]
    fn a_snapshot_writes_the_match_so_far_and_it_is_still_recorded_at_its_end() {
        let store = folder("snapshot");
        let path = store.join("report").join("match.replay");
        let run = OnFrames::start(tug(Vec::new(), &store));
        assert_eq!(run.tick_at(10.5), 10);
        run.control(Control::Snapshot(path.clone()));
        assert_eq!(run.tick_at(11.5), 11, "its thread has been round since");
        let bytes = std::fs::read(&path).expect("the snapshot");
        let file = ReplayFile::from_bytes(&bytes, "").expect("a replay");
        assert!(file.ticks >= 9, "up to tick {}", file.ticks);
        assert!(
            ReplayStore::new(store.clone()).list().is_empty(),
            "not kept yet"
        );
        drop(run);
        finish_leaving();
        assert_eq!(ReplayStore::new(store.clone()).list().len(), 1);
        let _ = std::fs::remove_dir_all(&store);
    }

    /// `give` is outside the input log: a replay would play on without the gift.
    #[cfg(feature = "dev")]
    #[test]
    fn a_match_given_a_bonus_is_not_recorded() {
        for given in [false, true] {
            let store = folder(if given { "given" } else { "not-given" });
            let mut game = tug(Vec::new(), &store);
            for _ in 0..5 {
                game.step();
            }
            if given {
                let gift = Gift {
                    seat: 0,
                    kind: 0,
                    count: 2,
                };
                assert!(game.wish.lock().unwrap().give(gift));
            }
            for _ in 0..5 {
                game.step();
            }
            let bonuses = game.runner().sim.state.seats[0].bonuses.len();
            assert_eq!(bonuses, if given { 2 } else { 0 }, "given: {given}");
            assert_eq!(game.record().is_none(), given, "given: {given}");
            let kept = ReplayStore::new(store.clone()).list();
            assert_eq!(kept.len(), usize::from(!given), "given: {given}: {kept:?}");
            let _ = std::fs::remove_dir_all(&store);
        }
    }

    #[test]
    fn a_panic_in_a_tick_is_kept_and_the_match_is_not_recorded() {
        let store = folder("broken");
        let breaks: Box<dyn InputSource> = Box::new(Breaks { seat: 0, at: 5 });
        let run = OnFrames::start(tug(vec![(0, breaks)], &store));
        // A frame waits for no thread that has ended.
        let stood = run.tick_at(20.5);
        let caught = run.ticking.failed().expect("the panic is kept");
        assert!(caught.text.contains("broken on purpose"), "{}", caught.text);
        assert_eq!(stood, 5, "the last tick published stands");
        drop(run);
        finish_leaving();
        assert!(ReplayStore::new(store.clone()).list().is_empty());
        let _ = std::fs::remove_dir_all(&store);
    }
}
