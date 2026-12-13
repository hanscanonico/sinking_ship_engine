//! The one thing that steps the match at 30 Hz: here, recorded (ADR 0019), or a server's (0120).

use crate::crash::Caught;
use drawing::correction_smoother::CorrectionSmoother;
use drawing::seat_marks::{self, Prompt};
use net::{PlayedMatch, RemoteMatch};
use shell::knockout_feed::{FeedLine, KnockoutFeed};
use shell::match_hud::{HudModel, HudView, MatchHud};
use shell::match_results::{self, OutModel, ResultsModel, WinModel};
use shell::replays::{ReplayStore, Stamp};
use shell::session::SessionTally;
use shell::{KeyWords, Language, Seats, Words};
use shoal_jobs::{JobPool, Task};
use sim::eye_clearance::{self, EyeRooms};
use sim::faces::Faces;
use sim::grab_reach::GrabReach;
use sim::input_frame::InputFrame;
use sim::input_source::InputSource;
use sim::match_choices::MatchChoices;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;
use sim::match_runner::MatchRunner;
use sim::match_setup::{MatchSetup, Ready, Warm};
use sim::match_sim::MatchSim;
use sim::match_state::{MatchPhase, MatchState};
use sim::match_stats::MatchStats;
use sim::player_state::{PlayerBody, PlayerState};
use sim::replay_file::{ReplayCheck, ReplayFile, Verdict};
use sim::shape_warmer::Rest;
use sim::shared::Shared;
use sim::ship_pose::ShipPose;
use sim::sim_event::SimEvent;
use sim::snapshot_field::{field, Snapshot};
use sim::spectate_order::SpectateOrder;
use sim::{Vec2, Vec3};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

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

/// A runner here (played, watched, a replay), or a server (ADR 0120).
pub enum Stepper {
    Here(Box<MatchRunner>),
    Online(Box<Remote>),
}

impl Stepper {
    fn shows(&self) -> Shows<'_> {
        match self {
            Stepper::Here(runner) => Shows::of(runner),
            Stepper::Online(remote) => remote.shows(),
        }
    }

    fn step(&mut self) -> Vec<SimEvent> {
        match self {
            Stepper::Here(runner) => runner.step(),
            Stepper::Online(remote) => remote.step(),
        }
    }

    fn is_over(&self) -> bool {
        match self {
            Stepper::Here(runner) => runner.is_over(),
            Stepper::Online(remote) => remote.played.client().is_over(),
        }
    }

    fn here(&self) -> Option<&MatchRunner> {
        match self {
            Stepper::Here(runner) => Some(runner),
            Stepper::Online(_) => None,
        }
    }

    #[cfg(feature = "dev")]
    fn here_mut(&mut self) -> Option<&mut MatchRunner> {
        match self {
            Stepper::Here(runner) => Some(runner),
            Stepper::Online(_) => None,
        }
    }
}

/// Her solids as the eye meets them, kept, and where the seat stood the tick before (ADR 0079).
#[derive(Default)]
pub(crate) struct EyeHeights {
    rooms: EyeRooms,
    was: Option<Stood>,
}

/// Feet in the frame `up`.
#[derive(Clone, Copy)]
struct Stood {
    seat: i32,
    piece: i32,
    up: i32,
    tick: i32,
    feet: Vec3,
}

impl EyeHeights {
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
        };
        // Its going, from where it stood the tick before: none after a cut or a carry.
        let going = match self.was.replace(stood) {
            Some(was)
                if (was.seat, was.piece, was.up, was.tick + 1)
                    == (seat, p.piece, up, state.tick) =>
            {
                (feet - was.feet) * f64::from(sim::ticks::Ticks::RATE)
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
    /// -1 where every seat is a bot's (watched).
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
    /// One past its log's last tick; none for a match played or watched.
    replay_end: Option<i32>,
    /// Held to the replay as it plays (ADR 0057).
    check: Option<ReplayCheck>,
    /// Decided and not the played seat's win, or the winner's results asked for (ADR 0107).
    finished: bool,
    /// Skip to result (ADR 0108): her sinking's drawing and the sounds not told of its ticks.
    pub quiet: bool,
    pub warming: Option<Warming>,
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

/// The must-sink rule's bakes side by side (ADR 0088): in turn, a big ship's start waits longest.
fn choose_sinking(config: &MatchConfig) {
    let Some(rule) = config.choosing() else {
        return;
    };
    let ahead = rule.borrow().is_done();
    let width = bake_width();
    let began = std::time::Instant::now();
    // A sinking still baking ahead (`BakeAhead`) is waited for here: one host at a time.
    let beside = bots::bake::sinking_beside(config, width);
    // Where a thread could not be had, the rest is baked here, in turn.
    let bakes = config.sinking().map_or(0, |choice| choice.bakes);
    let how = match (ahead, beside) {
        (true, _) => "baked ahead",
        (false, true) => "at once",
        (false, false) => "at once, then in turn",
    };
    log::info!(
        "her sinking chosen in {:.0} ms: {bakes} bakes, up to {width} {how}",
        began.elapsed().as_secs_f64() * 1e3
    );
}

fn bake_width() -> usize {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    (threads / 2).clamp(1, 4)
}

/// Baked ahead of Play (ADR 0088): the match of the same choices shares its rule, or waits for it.
pub struct BakeAhead {
    config: Arc<MatchConfig>,
    stop: Arc<AtomicBool>,
}

impl BakeAhead {
    /// None where no thread can be had: her match bakes it.
    pub fn begin(config: Arc<MatchConfig>) -> Option<BakeAhead> {
        let stop = Arc::new(AtomicBool::new(false));
        let (baked, until) = (Arc::clone(&config), Arc::clone(&stop));
        let spawned = std::thread::Builder::new()
            .name("sinking ahead".into())
            .spawn(move || {
                let began = std::time::Instant::now();
                if bots::bake::sinking_beside_until(&baked, bake_width(), &until) {
                    log::info!(
                        "her sinking baked ahead in {:.0} ms ({}, seed {})",
                        began.elapsed().as_secs_f64() * 1e3,
                        baked.ship.resource_name,
                        baked.match_seed
                    );
                }
            });
        spawned.ok().map(|_| BakeAhead { config, stop })
    }

    /// Bakes on where the match begun is of its sinking: that match waits for it.
    pub fn leave_to(mut self, config: &MatchConfig) {
        if config.same_sinking(Some(&self.config)) {
            self.stop = Arc::default();
        }
    }
}

impl Drop for BakeAhead {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

impl MatchLoop {
    /// English and the default keys until told.
    pub fn speak(&mut self, lang: Language, keys: KeyWords) {
        let seats = self.stepper.shows().sim.config.seats;
        self.shell.speak(lang, keys, seats);
    }

    fn spoken(&self) -> (String, KeyWords) {
        (self.shell.lang.code().to_string(), self.shell.keys.clone())
    }

    /// Made on a task of its own while the window draws her.
    #[cfg(feature = "dev")]
    pub fn begin(config: Arc<MatchConfig>, pool: Arc<JobPool>, local_seat: i32) -> Task<Self> {
        Self::begin_in(config, pool, local_seat, None)
    }

    /// A local seat of -1 plays nobody here: every seat a bot (the menu's Watch).
    #[cfg(any(test, feature = "dev"))]
    pub fn begin_in(
        config: Arc<MatchConfig>,
        pool: Arc<JobPool>,
        local_seat: i32,
        session: Option<Arc<Mutex<SessionTally>>>,
    ) -> Task<Self> {
        Self::begin_played(config, pool, local_seat, session, false)
    }

    /// `by_bot`: a playtest's autopilot, still the seat the eye, HUD and results are for.
    pub fn begin_played(
        config: Arc<MatchConfig>,
        pool: Arc<JobPool>,
        local_seat: i32,
        session: Option<Arc<Mutex<SessionTally>>>,
        by_bot: bool,
    ) -> Task<Self> {
        Task::spawn("match", move || {
            let wish = Arc::new(Mutex::new(Wish::default()));
            let mut setup = MatchSetup::bots().spread(bots::spread(Some(&pool)));
            if local_seat >= 0 && !by_bot {
                let local = LocalInputSource::new(local_seat, Arc::clone(&wish));
                setup = setup.seat(local_seat, Box::new(local));
            }
            choose_sinking(&config);
            let made = std::time::Instant::now();
            let Ready { runner, rest } = setup.make(&config);
            let mut game = MatchLoop::of(runner, local_seat, wish, session);
            game.warming = Warming::of(rest, made);
            game
        })
    }

    pub fn begin_replay(config: Arc<MatchConfig>, replay: Arc<ReplayFile>) -> Task<Self> {
        Task::spawn("match", move || MatchLoop::replaying(&config, &replay))
    }

    /// ADR 0120; its frames are whatever `RoomClient::play` was handed.
    pub fn begin_online(
        played: RemoteMatch,
        wish: Arc<Mutex<Wish>>,
        names: Vec<String>,
        correction_time: f64,
    ) -> Task<Self> {
        Task::spawn("match", move || {
            let made = std::time::Instant::now();
            let warming = Warming::of(Warm::Ahead.shapes_of(&played.client.sim, true), made);
            let mut game = MatchLoop::online(Remote::new(played, correction_time), wish, names);
            game.warming = warming;
            game
        })
    }

    pub fn replaying(config: &Arc<MatchConfig>, replay: &ReplayFile) -> Self {
        let log = replay.log.as_ref().expect("a replay's log");
        choose_sinking(config);
        let made = std::time::Instant::now();
        let Ready { runner, rest } = MatchSetup::given(replay.replay_sources()).make(config);
        let warming = Warming::of(rest, made);
        let watched = replay.choices.as_ref().is_some_and(|c| c.watch);
        let mut shell = Shell::replay(config, watched);
        let (hud, eyes) = shell.view(Shows::of(&runner), 0, Detached::default());
        let mut eye = EyeHeights::default();
        let now = seen(
            Shows::of(&runner),
            hud,
            Arc::default(),
            Ending::default(),
            eyes,
            &mut eye,
        );
        MatchLoop {
            shell,
            stepper: Stepper::Here(Box::new(runner)),
            eye,
            local_seat: -1,
            wish: Arc::new(Mutex::new(Wish::default())),
            then: now.clone(),
            now,
            hearing: None,
            sinking: None,
            recording: None,
            recorded: None,
            replay_end: Some(log.last_tick() + 1),
            check: Some(ReplayCheck::of(replay, &build_id())),
            finished: false,
            quiet: false,
            warming,
        }
    }

    pub fn is_replay(&self) -> bool {
        self.replay_end.is_some()
    }

    /// Every tick stepped, so she shows there what watching to it shows (`--replay --at`).
    pub fn skip_to(&mut self, tick: i32, seat: i32) {
        if !self.is_replay() {
            return;
        }
        let seats = self.stepper.shows().sim.config.seats;
        self.shell.chosen = seat.clamp(0, (seats - 1).max(0));
        while self.now.tick < tick && !self.done() {
            self.step();
        }
        let shows = self.stepper.shows();
        let (hud, eyes) = self.shell.view(shows, 0, Detached::default());
        let feed = Arc::clone(&self.now.feed);
        let ending = self.now.ending.clone();
        self.now = seen(shows, hud, feed, ending, eyes, &mut self.eye);
        self.then = self.now.clone();
    }

    /// Over, decided and not played on (ADR 0107), or a replay's log used up.
    pub fn done(&self) -> bool {
        self.stepper.is_over()
            || self.finished
            || self
                .replay_end
                .is_some_and(|end| self.stepper.shows().state.tick >= end)
    }

    fn is_decided(&self) -> bool {
        self.stepper.shows().state.decided()
    }

    pub fn is_online(&self) -> bool {
        self.stepper.here().is_none()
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
        let recording = self.recording.as_ref()?;
        // Online, never yet (ADR 0120): the other seats' frames never reach this client.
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
        let Some(runner) = self.stepper.here_mut() else {
            return;
        };
        if self.replay_end.is_some() {
            return;
        }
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
        Self::stepped(Stepper::Here(Box::new(runner)), shell, local_seat, wish)
    }

    /// ADR 0120: seats named as the room listed them; nothing counted or recorded.
    pub fn online(remote: Remote, wish: Arc<Mutex<Wish>>, names: Vec<String>) -> Self {
        let client = remote.played.client();
        let seat = client.seat;
        let seats = Seats {
            local: seat,
            names: Some(names),
            online: true,
        };
        let shell = Shell::named(&Arc::clone(&client.config), seats, seat, None, false);
        Self::stepped(Stepper::Online(Box::new(remote)), shell, seat, wish)
    }

    fn stepped(stepper: Stepper, shell: Shell, local_seat: i32, wish: Arc<Mutex<Wish>>) -> Self {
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
            local_seat,
            wish,
            then: now.clone(),
            now,
            hearing: None,
            sinking: None,
            recording: None,
            recorded: None,
            replay_end: None,
            check: None,
            finished: false,
            quiet: false,
            warming: None,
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
    fn replay_notice(&mut self) -> Option<String> {
        let check = self.check.as_mut()?;
        let runner = self.stepper.here()?;
        if let Some(tick) = check.check_runner(runner) {
            eprintln!("replay: diverged at tick {tick}");
        }
        match check.verdict() {
            Verdict::Diverged(_) => check.notice(),
            Verdict::Unverified if runner.tick() < 5 * sim::ticks::Ticks::RATE => check.notice(),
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
        let shows = self.stepper.shows();
        let (hud, eyes) = self.shell.view(shows, cycle, free);
        let feed = Arc::clone(&self.now.feed);
        let ending = self.now.ending.clone();
        self.now = seen(shows, hud, feed, ending, eyes, &mut self.eye);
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
        eye_hold: eye_hold(shows, eyes, eye_room),
        eye_room,
        eye_wanted,
        events: Arc::from([]),
    }
}

/// Unity's `EyeHold.Held`: the eye over its feet by the world's up, which leans on a listing ship.
fn eye_hold(shows: Shows, seat: i32, room: f64) -> f64 {
    let Some(seat) = usize::try_from(seat)
        .ok()
        .and_then(|s| shows.state.seats.get(s))
    else {
        return 1.0;
    };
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
        return 1.0;
    }
    let faces = if seat.piece <= 0 {
        shows.sim.faces.clone()
    } else {
        shows.sim.pieces.borrow_mut().faces(seat.piece)
    };
    let surfaces = faces.borrow_mut().surfaces(up, None);
    let held = drawing::eye_hold::held(&surfaces.borrow(), &pose, feet, wanted);
    (upright.distance_to(held) / lean).clamp(0.0, 1.0)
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
    at: std::time::Instant,
}

/// Its own thread (ADR 0007): a long tick holds up the match, never a frame.
pub struct Ticking {
    published: Arc<Mutex<Published>>,
    wish: Arc<Mutex<Wish>>,
    local_seat: i32,
    /// Times the sim's own pace, before a replay's `pace`.
    speed: f64,
    /// Nanoseconds from `due_from`: a recorded run's frame waits for it ([`crate::record`]).
    due: Arc<AtomicU64>,
    due_from: std::time::Instant,
    /// A replay viewer's 1, 2 or 4 (ADR 0101), an f64's bits.
    pace: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    /// Raised once it stands still paused, its last tick published.
    still: Arc<AtomicBool>,
    ahead: Ahead,
    failed: Arc<Mutex<Option<Caught>>>,
    thread: Option<std::thread::JoinHandle<()>>,
    /// Taken before the next step.
    words: Arc<Mutex<Option<(Language, KeyWords)>>>,
    told: (String, KeyWords),
}

/// Skip to result, unseen (ADR 0108), or step no further: the winner's Results (ADR 0107).
#[derive(Clone, Default)]
struct Ahead {
    skip: Arc<AtomicBool>,
    finish: Arc<AtomicBool>,
}

/// Between two ticks published, so the window shows how far a skip has got.
const SKIP_SLICE: std::time::Duration = std::time::Duration::from_millis(100);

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
    /// At so many times the sim's own pace (1 but in a playtest's `--speed`).
    pub fn start_at(game: MatchLoop, steps: Arc<Mutex<Vec<f32>>>, speed: f64) -> Self {
        let speed = speed.clamp(0.05, 50.0);
        let published = Arc::new(Mutex::new(Published {
            then: game.then.clone(),
            now: game.now.clone(),
            at: crate::record::now(),
        }));
        let due_from = crate::record::now();
        let due = Arc::new(AtomicU64::new(0));
        let (wish, local_seat) = (Arc::clone(&game.wish), game.local_seat);
        let told = game.spoken();
        let words = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let paused = Arc::new(AtomicBool::new(false));
        let still = Arc::new(AtomicBool::new(false));
        let failed = Arc::new(Mutex::new(None));
        let pace = Arc::new(AtomicU64::new(1f64.to_bits()));
        let ahead = Ahead::default();
        let thread = {
            let (published, stop, failed) = (
                Arc::clone(&published),
                Arc::clone(&stop),
                Arc::clone(&failed),
            );
            let pause = (Arc::clone(&paused), Arc::clone(&still));
            let pace = Arc::clone(&pace);
            let words = Arc::clone(&words);
            let asked = ahead.clone();
            let due = (Arc::clone(&due), due_from);
            std::thread::Builder::new()
                .name("match".into())
                .spawn(move || {
                    let mut game = game;
                    let ran = crate::crash::catching(|| {
                        run(
                            &mut game,
                            &published,
                            (&stop, &asked),
                            &pause,
                            &words,
                            &steps,
                            (speed, &pace, (&due.0, due.1)),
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
            wish,
            local_seat,
            speed,
            due,
            due_from,
            pace,
            stop,
            paused,
            still,
            ahead,
            failed,
            thread,
            words,
            told,
        }
    }

    /// From its next step, where the settings changed while it plays.
    pub fn speak(&mut self, lang: &Language, keys: &KeyWords) {
        if self.told.0 == lang.code() && self.told.1 == *keys {
            return;
        }
        self.told = (lang.code().to_string(), keys.clone());
        *self.words.lock().unwrap_or_else(|e| e.into_inner()) = Some((lang.clone(), keys.clone()));
    }

    pub fn shown(&self) -> Shown {
        if crate::record::is_virtual() {
            self.catch_up();
        }
        let published = self.published.lock().unwrap_or_else(|e| e.into_inner());
        let since = (crate::record::now().saturating_duration_since(published.at)).as_secs_f64();
        Shown {
            then: published.then.clone(),
            now: published.now.clone(),
            local_seat: self.local_seat,
            alpha: (since * self.speed * paced(&self.pace) / sim::ticks::Ticks::SECONDS_PER_TICK)
                .clamp(0.0, 1.0),
            wish: Arc::clone(&self.wish),
        }
    }

    /// A recorded run's frame waits for every tick due, ten seconds at most for a stuck thread.
    fn catch_up(&self) {
        let now = crate::record::now().saturating_duration_since(self.due_from);
        let waited = std::time::Instant::now();
        while u128::from(self.due.load(Ordering::SeqCst)) <= now.as_nanos()
            && self.thread.as_ref().is_some_and(|t| !t.is_finished())
            && waited.elapsed().as_secs() < 10
        {
            std::thread::sleep(std::time::Duration::from_micros(200));
        }
    }

    pub fn failed(&self) -> Option<Caught> {
        self.failed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn pause(&self, paused: bool) {
        self.still.store(false, Ordering::SeqCst);
        self.paused.store(paused, Ordering::SeqCst);
    }

    /// Its thread has seen the pause: the tick shown is its last until it goes on.
    pub fn is_still(&self) -> bool {
        self.still.load(Ordering::SeqCst)
    }

    /// Times the pace it was started at, from its next tick (ADR 0101).
    pub fn set_pace(&self, pace: f64) {
        self.pace
            .store(pace.clamp(0.05, 50.0).to_bits(), Ordering::Relaxed);
    }

    /// Skip to result (ADR 0108): as fast as the CPU goes, unseen and unheard.
    pub fn skip(&self, skipping: bool) {
        self.ahead.skip.store(skipping, Ordering::SeqCst);
    }

    /// The winner's results asked for in the epilogue (ADR 0107).
    pub fn finish(&self) {
        self.ahead.finish.store(true, Ordering::SeqCst);
    }

    pub fn hold(&self, held: bool) {
        self.wish.lock().unwrap_or_else(|e| e.into_inner()).held = held;
    }
}

fn paced(pace: &AtomicU64) -> f64 {
    f64::from_bits(pace.load(Ordering::Relaxed))
}

/// A tick is due as its pace stands when asked (`speed` times `pace`), at once while skipping.
fn run(
    game: &mut MatchLoop,
    published: &Mutex<Published>,
    (stop, ahead): (&AtomicBool, &Ahead),
    (paused, still): &(Arc<AtomicBool>, Arc<AtomicBool>),
    words: &Mutex<Option<(Language, KeyWords)>>,
    steps: &Mutex<Vec<f32>>,
    (speed, pace, (due_shared, due_from)): (f64, &AtomicU64, (&AtomicU64, std::time::Instant)),
) {
    use crate::record::now;
    use std::time::{Duration, Instant};
    // A recorded run's ticks are on its frames' clock: never late, so never let go.
    let recorded = crate::record::is_virtual();
    let tick =
        || Duration::from_secs_f64(sim::ticks::Ticks::SECONDS_PER_TICK / (speed * paced(pace)));
    let publish = |game: &MatchLoop, at: Instant| {
        *published.lock().unwrap_or_else(|e| e.into_inner()) = Published {
            then: game.then.clone(),
            now: game.now.clone(),
            at,
        };
    };
    let mut due = now() + tick();
    while !stop.load(Ordering::Relaxed) {
        let from = due.saturating_duration_since(due_from).as_nanos();
        due_shared.store(u64::try_from(from).unwrap_or(u64::MAX), Ordering::SeqCst);
        if let Some((lang, keys)) = words.lock().unwrap_or_else(|e| e.into_inner()).take() {
            game.speak(lang, keys);
        }
        if ahead.finish.swap(false, Ordering::SeqCst) {
            game.finish();
            publish(game, now());
        }
        let skipping = ahead.skip.load(Ordering::SeqCst) && !paused.load(Ordering::SeqCst);
        if skipping && !game.done() {
            // As fast as the ticks go, a slice at a time: told to stop or paused between two.
            game.quiet = true;
            let began = Instant::now();
            while !game.done() && began.elapsed() < SKIP_SLICE && !stop.load(Ordering::Relaxed) {
                game.step();
            }
            publish(game, now());
            due = now() + tick();
            continue;
        }
        game.quiet = false;
        if paused.load(Ordering::SeqCst) || game.done() {
            if game.look_again() {
                published.lock().unwrap_or_else(|e| e.into_inner()).now = game.now.clone();
            }
            still.store(paused.load(Ordering::SeqCst), Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(if recorded { 1 } else { 10 }));
            due = now() + tick();
            continue;
        }
        let at = now();
        if at < due {
            let poll = if recorded { 1 } else { 5 };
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
        steps.lock().unwrap_or_else(|e| e.into_inner()).push(ms);
        // Recorded, shown as of when it was due, so the frames between blend evenly.
        publish(game, if recorded { due } else { Instant::now() });
        due += tick();
        if !recorded && Instant::now() > due + Duration::from_millis(250) {
            due = Instant::now() + tick();
        }
    }
}

impl Drop for Ticking {
    /// Not joined, so its recording never holds up the window: [`finish_leaving`] joins it.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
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
    use std::time::{Duration, Instant};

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
        let rules = Arc::new(
            MatchRules::load(&bots::data_root(), MatchRules::DEFAULT_PATH).expect("the rules"),
        );
        let mut choices = MatchChoices::new();
        choices.ship = "tug".into();
        choices.seed_text = "1701".into();
        choices.watch = true;
        let config = crate::flow::config_of(&rules, &choices).expect("the tug's match");
        let pool = Arc::new(JobPool::new(2));
        let mut setup = MatchSetup::bots()
            .warm(Warm::Cold)
            .spread(bots::spread(Some(&pool)));
        for (seat, source) in seated {
            setup = setup.seat(seat, source);
        }
        let runner = setup.make(&config).runner;
        let mut game = MatchLoop::of(runner, -1, Arc::default(), None);
        game.recording = Some(Recording {
            choices,
            rules,
            store: ReplayStore::new(store.to_path_buf()),
            keep_newest: 5,
        });
        game
    }

    fn folder(name: &str) -> std::path::PathBuf {
        let folder =
            std::env::temp_dir().join(format!("last_one_dry-match-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    fn until(done: impl Fn() -> bool) -> bool {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(10) {
            if done() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        done()
    }

    #[test]
    fn a_match_ticks_on_its_thread_stands_still_paused_and_holds_its_seat() {
        let store = folder("ticks");
        let ticking = Ticking::start_at(tug(Vec::new(), &store), Arc::default(), 20.0);
        assert!(until(|| ticking.shown().now.tick > 3), "it ticks");
        ticking.pause(true);
        // Its tick under way when paused is published first: counted from once it stands.
        assert!(until(|| ticking.is_still()), "it stands still");
        let paused_at = ticking.shown().now.tick;
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(
            ticking.shown().now.tick,
            paused_at,
            "paused, it stands still"
        );
        ticking.pause(false);
        assert!(
            until(|| ticking.shown().now.tick > paused_at + 2),
            "and goes on"
        );
        ticking.hold(true);
        assert!(ticking.shown().wish().held);
        ticking.hold(false);
        assert!(!ticking.shown().wish().held);
        assert!(ticking.failed().is_none());
        drop(ticking);
        finish_leaving();
        let _ = std::fs::remove_dir_all(&store);
    }

    #[test]
    fn a_match_speaks_the_settings_language_once_it_changes() {
        let store = folder("speaks");
        let mut ticking = Ticking::start_at(tug(Vec::new(), &store), Arc::default(), 20.0);
        let seats_left = |t: &Ticking| t.shown().now.hud.map(|h| h.seats_left.clone());
        assert!(until(|| seats_left(&ticking).is_some()), "a HUD");
        let english = seats_left(&ticking).expect("a HUD");
        assert!(english.starts_with("Seats left"), "{english}");
        let french = Language::load("fr", std::path::Path::new(&bots::data_root()));
        ticking.speak(&french, &KeyWords::keyboard(&french));
        assert!(
            until(|| seats_left(&ticking).is_some_and(|s| s.starts_with("Encore en lice"))),
            "{:?}",
            seats_left(&ticking)
        );
        drop(ticking);
        finish_leaving();
        let _ = std::fs::remove_dir_all(&store);
    }

    #[test]
    fn a_match_skipped_runs_ahead_of_its_pace() {
        let store = folder("skip");
        let ticking = Ticking::start_at(tug(Vec::new(), &store), Arc::default(), 1.0);
        assert!(until(|| ticking.shown().now.tick > 3), "it ticks");
        ticking.skip(true);
        let from = ticking.shown().now.tick;
        std::thread::sleep(Duration::from_millis(1000));
        let skipped = ticking.shown().now.tick - from;
        assert!(skipped > 120, "{skipped} ticks skipped in a second");
        ticking.skip(false);
        std::thread::sleep(Duration::from_millis(200));
        let from = ticking.shown().now.tick;
        std::thread::sleep(Duration::from_millis(500));
        let paced = ticking.shown().now.tick - from;
        assert!(paced <= 20, "{paced} ticks in half a second at its pace");
        drop(ticking);
        finish_leaving();
        let _ = std::fs::remove_dir_all(&store);
    }

    #[test]
    fn a_match_left_is_recorded_on_its_own_thread() {
        let store = folder("left");
        let ticking = Ticking::start_at(tug(Vec::new(), &store), Arc::default(), 20.0);
        assert!(until(|| ticking.shown().now.tick > 10));
        drop(ticking);
        finish_leaving();
        let kept = ReplayStore::new(store.clone()).list();
        assert_eq!(kept.len(), 1, "the match left is kept: {kept:?}");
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
        let ticking = Ticking::start_at(tug(vec![(0, breaks)], &store), Arc::default(), 20.0);
        assert!(until(|| ticking.failed().is_some()), "the panic is kept");
        let caught = ticking.failed().unwrap();
        assert!(caught.text.contains("broken on purpose"), "{}", caught.text);
        let stood = ticking.shown().now.tick;
        assert!(stood <= 5, "the last tick published stands: {stood}");
        drop(ticking);
        finish_leaving();
        assert!(ReplayStore::new(store.clone()).list().is_empty());
        let _ = std::fs::remove_dir_all(&store);
    }
}
