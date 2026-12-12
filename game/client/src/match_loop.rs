//! The match as the client plays it, the one thing that steps it at the sim's 30 Hz: the local
//! seat from the window's keys and every other seat a bot on the job pool, recorded (ADR 0019);
//! or a server's match through this player's client, not recorded (ADR 0120).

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
use sim::match_sim::MatchSim;
use sim::match_state::{MatchPhase, MatchState};
use sim::match_stats::MatchStats;
use sim::player_state::{PlayerBody, PlayerState};
use sim::replay_file::{ReplayCheck, ReplayFile, Verdict};
use sim::shape_warmer::{Rest, ShapeWarmer};
use sim::shared::Shared;
use sim::ship_pose::ShipPose;
use sim::sim_event::SimEvent;
use sim::snapshot_field::{field, Snapshot};
use sim::spectate_order::SpectateOrder;
use sim::{Vec2, Vec3};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// How far the look may tip up or down from the horizon (LocalInputSource.PitchLimit).
pub const PITCH_LIMIT: f64 = 80.0 * std::f64::consts::PI / 180.0;

/// What the local player wants this tick: the window writes it each frame, the seat's
/// source reads it when the runner asks for a frame.
#[derive(Debug, Clone, Copy, Default)]
pub struct Wish {
    /// Radians round her up axis in the frame the seat stands in; 0 looks to her bow.
    pub yaw: f64,
    /// Radians above the horizon: presentation only, never in a frame.
    pub pitch: f64,
    /// The move as a screen-relative stick: x right, y down, no longer than one.
    pub stick: Vec2,
    /// `InputFrame` button bits held.
    pub buttons: i32,
    /// While set the seat stands still: no move, no button, its look kept (a menu is up).
    pub held: bool,
    /// Steps through the dry seats asked for since the last tick (Q / E once out), taken by
    /// the match thread's `SpectateOrder`: never in a frame.
    pub cycle: i32,
    /// The eye flies free: the spectating line says so.
    pub free: bool,
    /// The ghost walks: the spectating line says so.
    pub ghost: bool,
    /// Bonuses a playtest gives (`give`), taken by the match thread before its next tick.
    #[cfg(feature = "dev")]
    pub gifts: [Gift; 16],
}

/// Bonuses of a kind a playtest gives a seat (`give`, ADR 0112): a developer's tool only. The
/// input log does not hold them, so a match given one is not recorded: its replay would part.
#[cfg(feature = "dev")]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Gift {
    pub seat: i32,
    pub kind: i32,
    pub count: i32,
}

#[cfg(feature = "dev")]
impl Wish {
    /// A gift put by for the match thread; false while sixteen wait already.
    pub fn give(&mut self, gift: Gift) -> bool {
        match self.gifts.iter_mut().find(|slot| slot.count <= 0) {
            Some(slot) => {
                *slot = gift;
                true
            }
            None => false,
        }
    }
}

/// The local seat's source (LocalInputSource): its frame is the wish as it stands.
pub struct LocalInputSource {
    seat: i32,
    wish: Arc<Mutex<Wish>>,
}

impl LocalInputSource {
    /// A seat's source reading the wish the window writes.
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

/// Whether the view is off every seat's eyes, as the window last wrote it: the eye flying
/// free, or the ghost walking.
#[derive(Debug, Clone, Copy, Default)]
struct Detached {
    free: bool,
    ghost: bool,
}

/// A seat as a tick showed it.
#[derive(Debug, Clone, Copy)]
pub struct SeatSeen {
    pub piece: i32,
    /// The frame of faces it stands in (Faces.Up): its look turns with it.
    pub up: i32,
    /// Its feet, in her piece's ship space.
    pub feet: Vec3,
    pub facing: f64,
    pub body: PlayerBody,
}

/// A moment between two ticks shown: `alpha` of the way from `then` to `now`.
#[derive(Clone, Copy)]
pub struct Between<'s> {
    pub then: &'s Seen,
    pub now: &'s Seen,
    pub alpha: f64,
}

/// What one tick showed: her pose and her seats.
#[derive(Clone)]
pub struct Seen {
    pub tick: i32,
    /// The tick her sinking ends on (`SinkSchedule::end_tick`, read on the match thread); -1
    /// for none. The dusk's sun goes down by it.
    pub end_tick: i32,
    pub pose: Arc<ShipPose>,
    pub seats: Vec<SeatSeen>,
    /// The tick's snapshot, what the figures are posed from.
    pub snapshot: Arc<sim::snapshot_field::Snapshot>,
    /// The HUD as this tick shows it (the shell's MatchHud), while it is up.
    pub hud: Option<Arc<HudModel>>,
    /// The knockout feed's lines as of this tick.
    pub feed: Arc<Vec<FeedLine>>,
    /// The prompt under the crosshair (`seat_marks::prompt`, worded by `Words::grab` or
    /// `Words::climb`): what a Grab press would do, or that pressing on would climb out;
    /// empty for nothing, and while the eyes are not the local seat's.
    pub prompt: Arc<str>,
    /// The match's brawl rules: how far a shove reaches, for the HUD's warnings of one coming
    /// (`seat_marks::wedges`).
    pub rules: Arc<sim::brawl_rules::BrawlRules>,
    /// The match's kinds of bonus, if it has any: the colours of the bands round the chests of
    /// those holding them (`seat_charge::band_colours`).
    pub bonuses: Option<Arc<sim::bonus_rules::BonusRules>>,
    /// The match's config: what the people's own copy of her surfaces is made from (the
    /// scuffs of a brace, `brawl_marks`); none in a scene staged without one.
    pub config: Option<Arc<sim::match_config::MatchConfig>>,
    /// How the match stands towards its end: the out plate, the results.
    pub ending: Ending,
    /// The seat whose eyes the view is in (`SpectateOrder`): the local seat's while it is
    /// dry, then the best-placed dry seat's or the one cycled to; -1 for none.
    pub eyes: i32,
    /// How much of its lean off its body's upright the eye of `eyes` may take (`eye_hold`):
    /// 1 where nothing is near, less where a wall would stand in its way.
    pub eye_hold: f64,
    /// How high over its feet the eye of `eyes` may stand as of this tick (ADR 0079):
    /// `EYE_HEIGHT`, or less under what is low over it (`EyeRoom::eye_height`).
    pub eye_room: f64,
    /// How high it wants to stand: lower yet for what it is going under, or where it crawls.
    pub eye_wanted: f64,
    /// What happened on the tick: the shoves and her sinking's events the view kick feels.
    pub events: Arc<[SimEvent]>,
}

/// What a tick is shown from: the sim that knows her (her ship, her pieces, her schedule), its
/// snapshot, and the seats as the tick has them: a runner's own, or an online client's view
/// (`Remote`), whose seats are the server's but this one's, predicted.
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

    /// Her pose at the tick shown.
    fn pose(&self) -> Arc<ShipPose> {
        self.sim.schedule.pose_at(self.state.tick)
    }
}

/// A server's match as this player's client steps it (ADR 0120): the view's seats read into a
/// state of their own each beat, the local seat's corrections drawn away (`CorrectionSmoother`).
pub struct Remote {
    played: RemoteMatch,
    /// The view's tick, phase, seats and frames of her pieces: what `Shows` reads.
    state: MatchState,
    smoother: CorrectionSmoother,
}

impl Remote {
    /// A server's match, its local seat's corrections drawn away within `correction_time`.
    pub fn new(played: RemoteMatch, correction_time: f64) -> Remote {
        let mut remote = Remote {
            played,
            state: MatchState::new(),
            smoother: CorrectionSmoother::new(correction_time),
        };
        remote.read_view();
        remote
    }

    /// The view's seats and frames, its tick and phase, as the state `Shows` reads; the local
    /// seat drawn where the smoother has it.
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

    /// One beat: this seat's frames sent, the server's snapshots taken in, the view a tick on.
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

/// What steps the match: a runner here (played, watched, a replay), or a server (ADR 0120).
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

    /// One beat stepped: the events it raised.
    fn step(&mut self) -> Vec<SimEvent> {
        match self {
            Stepper::Here(runner) => runner.step(),
            Stepper::Online(remote) => remote.step(),
        }
    }

    /// The match is over, as its runner or its server says.
    fn is_over(&self) -> bool {
        match self {
            Stepper::Here(runner) => runner.is_over(),
            Stepper::Online(remote) => remote.played.client().is_over(),
        }
    }

    /// The runner of a match stepped here; `None` for a server's.
    fn here(&self) -> Option<&MatchRunner> {
        match self {
            Stepper::Here(runner) => Some(runner),
            Stepper::Online(_) => None,
        }
    }

    /// See [`Stepper::here`].
    #[cfg(feature = "dev")]
    fn here_mut(&mut self) -> Option<&mut MatchRunner> {
        match self {
            Stepper::Here(runner) => Some(runner),
            Stepper::Online(_) => None,
        }
    }
}

/// What the height of the eye is reckoned from, tick after tick (ADR 0079): her solids as the
/// eye meets them, kept, and where the seat looked through stood the tick before.
#[derive(Default)]
pub(crate) struct EyeHeights {
    rooms: EyeRooms,
    was: Option<Stood>,
}

/// Where a seat stood on a tick: its piece, its frame and its feet in that frame.
#[derive(Clone, Copy)]
struct Stood {
    seat: i32,
    piece: i32,
    up: i32,
    tick: i32,
    feet: Vec3,
}

impl EyeHeights {
    /// How high the eye of a seat may stand over its feet as the runner's match stands, and
    /// how high it wants to (`Seen::eye_room`, `Seen::eye_wanted`). A seat off its feet or
    /// climbing stands its whole height, as the eye check has it (`bots::checks`).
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

/// How the match stands towards its end as of a tick, made on the match thread from its
/// `MatchStats` and the sim (ADR 0007): the out plate once the seat played is out, the win's
/// plate as it wins, the results once it is over. Cheap to copy: the models are shared.
#[derive(Clone, Debug, Default)]
pub struct Ending {
    /// The match is over: nothing more is stepped here (ADR 0107: the epilogue over, or left).
    pub over: bool,
    /// The match has its result: won, or all out (`MatchStats::ended`).
    pub decided: bool,
    /// The seat played has won it, and plays on until the results are asked for or the
    /// epilogue ends (ADR 0107).
    pub won: bool,
    /// The win's plate's model, made as the seat played won.
    pub win: Option<Arc<WinModel>>,
    /// The out plate is due: the seat played is out and the match goes on
    /// (`match_results::out_due`).
    pub out_due: bool,
    /// The out plate's model, made as the seat played went out.
    pub out: Option<Arc<OutModel>>,
    /// The results, made once as the match was decided (its session counted first).
    pub results: Option<Arc<ResultsModel>>,
    /// The match's replay, recorded and saved as it ended; none where it could not be (one
    /// never recorded, or its choices no longer make it), and none for a replay watched.
    pub replay: Option<Arc<ReplayFile>>,
}

/// What the HUD, the feed and the match's end are worded and kept with, on the match thread:
/// the shell's MatchHud and its results need the sim itself, so their models are made where
/// the sim is (ADR 0007).
pub struct Shell {
    lang: Language,
    keys: KeyWords,
    seats: Seats,
    hud: MatchHud,
    feed: KnockoutFeed,
    stats: Shared<MatchStats>,
    /// Whose eyes the view is in (the single picker).
    spectate: SpectateOrder,
    /// A replay: its eyes are the seat chosen, any seat out or not (`SpectateOrder::every`),
    /// and it has no out plate, no results and no session.
    replay: bool,
    /// The seat a replay is seen through.
    chosen: i32,
    /// The session the match is counted in at its end, shared with the window's flow.
    session: Option<Arc<Mutex<SessionTally>>>,
    ending: Ending,
    /// What a Grab press would reach, made at the first prompt asked and kept.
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

    /// A replay's: nobody plays, its seats named as the match recorded named them (seat 0
    /// You where it was played here, every seat a bot where it was watched), seen through
    /// seat 0's eyes at first.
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

    /// Words the HUD and the feed in a language, with these keys' names. The feed's seats
    /// are named again in it.
    fn speak(&mut self, lang: Language, keys: KeyWords, seat_count: i32) {
        self.lang = lang;
        self.keys = keys;
        self.feed
            .setup(&Words::new(&self.lang, &self.keys, &self.seats), seat_count);
    }

    /// A tick's HUD, feed and ending, from its sim, its snapshot and its events.
    /// `cycle` the steps through the dry seats asked for since the last tick, `free` whether
    /// the eye flies free or the ghost walks, `over` whether nothing more is stepped.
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

    /// The prompt under the crosshair (Unity's `SeatMarks.Prompt`): while the eyes are the
    /// local seat's, dry and not flying free, what a Grab press would do on deck looking along
    /// `yaw`, or that pressing on would climb out of the sea; empty otherwise.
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

    /// Whose eyes the view is in as the runner's match stands, `cycle` steps on from where
    /// it was (a match's dry seats by `SpectateOrder`; a replay's every seat, out or not, by
    /// `SpectateOrder::every`), and the HUD it shows from them.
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

/// What a match played or watched is recorded as, and where its replay is kept: the choices
/// that made it (a replay is rebuilt from them), the match rules they answer to, the store,
/// and how many of the newest it keeps (`ReplayRules::keep_newest`).
#[derive(Clone, Debug)]
pub struct Recording {
    pub choices: MatchChoices,
    pub rules: Arc<MatchRules>,
    pub store: ReplayStore,
    pub keep_newest: i32,
}

/// The match, stepped.
pub struct MatchLoop {
    /// What steps it: a runner here, or a server's match (ADR 0120).
    stepper: Stepper,
    shell: Shell,
    /// What the height of the eye looked through is reckoned from (ADR 0079).
    eye: EyeHeights,
    /// The seat played here; -1 where every seat is a bot's (watched).
    pub local_seat: i32,
    pub wish: Arc<Mutex<Wish>>,
    pub then: Seen,
    pub now: Seen,
    /// The match heard (`audio::Hearing`): told of each step on the thread that steps it.
    pub hearing: Option<crate::audio::Hearing>,
    /// Her sinking as drawn (`sinking::SinkingTick`): told of each step on the thread that
    /// steps it, as `hearing` is.
    pub sinking: Option<crate::sinking::SinkingTick>,
    /// Where the match is recorded to, as it ends or is left; none for a replay.
    pub recording: Option<Recording>,
    /// The replay recorded, once it has been (or tried and could not be: `None` inside).
    recorded: Option<Option<Arc<ReplayFile>>>,
    /// A replay's end: one past its log's last tick; none for a match played or watched.
    replay_end: Option<i32>,
    /// A replay's checkpoints, held to it as it plays (ADR 0057); none for a match.
    check: Option<ReplayCheck>,
    /// Nothing more is stepped though the sim would go on: the match decided with the seat
    /// played not its winner, or the winner's results asked for (ADR 0107).
    finished: bool,
    /// Stepped unseen and unheard (Skip to result, ADR 0108): her sinking's drawing and the
    /// match's sounds are not told of its ticks.
    pub quiet: bool,
    /// Her shapes past her first minutes, warmed beside her and taken in between her steps.
    pub warming: Option<Warming>,
}

/// The rest of her shapes (`ShapeWarmer::Rest`, ADR 0020), built on a thread of its own once she
/// is first stepped and taken into hers between two steps, by `Rest::by` at the latest. It builds
/// what her first reader would have built: the match plays the same.
pub struct Warming {
    rest: Arc<Rest>,
    thread: Option<std::thread::JoinHandle<i32>>,
    stop: Arc<AtomicBool>,
}

impl Warming {
    /// Her shapes for her making and her first minutes built now, on this thread, before
    /// anything else reads her stock; the rest left to warm. None without a physical sinking.
    pub fn ahead(sim: &MatchSim, replayed: bool) -> Option<Warming> {
        let started = std::time::Instant::now();
        let rest = ShapeWarmer::ahead(sim, replayed, ShapeWarmer::AHEAD_TICKS)?;
        log::info!(
            "shapes: her first minutes warmed in {:.0} ms, the rest by tick {}",
            started.elapsed().as_secs_f64() * 1e3,
            rest.by()
        );
        Some(Warming {
            rest: Arc::new(rest),
            thread: None,
            stop: Arc::new(AtomicBool::new(false)),
        })
    }

    /// Before her step at `tick`: the rest begun on its thread, and taken in once it is
    /// built, or at its tick at the latest (waited for there). True once taken in.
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
    /// A match left stops its warming, for nothing; the thread ends at its next shape.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Her sinking chosen before her match is made of it, the must-sink rule's bakes side by side
/// on up to four of the threads the frame leaves (ADR 0088): one after another, they are what
/// a big ship's start waits for longest.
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

/// How many of the rule's bakes run at once: half the hardware threads, four at most.
fn bake_width() -> usize {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    (threads / 2).clamp(1, 4)
}

/// A match's sinking baked ahead of Play on a thread of its own (`Effect::BakeAhead`, ADR
/// 0088): the match made of the same choices shares its rule and finds it chosen, or waits
/// for what is left. Dropped, it gives up at its bakes' next slice.
pub struct BakeAhead {
    config: Arc<MatchConfig>,
    stop: Arc<AtomicBool>,
}

impl BakeAhead {
    /// Begins baking a config's sinking; none where no thread can be had (her match bakes it).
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

    /// Lets it bake to its end where a match begun is of its sinking: that match waits for it.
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
    /// Its HUD and feed worded in a language, with these keys' names (English and the
    /// default keys until told).
    pub fn speak(&mut self, lang: Language, keys: KeyWords) {
        let seats = self.stepper.shows().sim.config.seats;
        self.shell.speak(lang, keys, seats);
    }

    /// The language's code and the keys' words its HUD and feed speak.
    fn spoken(&self) -> (String, KeyWords) {
        (self.shell.lang.code().to_string(), self.shell.keys.clone())
    }

    /// A match of a config with the local player at a seat and bots at the rest, made on a
    /// task of its own (her sinking baked, her bots' floors made on the pool) while the
    /// window draws her.
    #[cfg(feature = "dev")]
    pub fn begin(config: Arc<MatchConfig>, pool: Arc<JobPool>, local_seat: i32) -> Task<Self> {
        Self::begin_in(config, pool, local_seat, None)
    }

    /// [`MatchLoop::begin`], counted at its end in a session's tally (which the window keeps
    /// across matches and begins before each). A local seat of -1 plays nobody here: every
    /// seat a bot (the menu's Watch).
    #[cfg(any(test, feature = "dev"))]
    pub fn begin_in(
        config: Arc<MatchConfig>,
        pool: Arc<JobPool>,
        local_seat: i32,
        session: Option<Arc<Mutex<SessionTally>>>,
    ) -> Task<Self> {
        Self::begin_played(config, pool, local_seat, session, false)
    }

    /// [`MatchLoop::begin_in`], the local seat played by a bot where `by_bot` (a playtest's
    /// autopilot): it is still the seat the eye, the HUD and the results are for.
    pub fn begin_played(
        config: Arc<MatchConfig>,
        pool: Arc<JobPool>,
        local_seat: i32,
        session: Option<Arc<Mutex<SessionTally>>>,
        by_bot: bool,
    ) -> Task<Self> {
        Task::spawn("match", move || {
            let wish = Arc::new(Mutex::new(Wish::default()));
            let mut played: Vec<(i32, Box<dyn InputSource>)> = Vec::new();
            if local_seat >= 0 && !by_bot {
                let local = LocalInputSource::new(local_seat, Arc::clone(&wish));
                played.push((local_seat, Box::new(local)));
            }
            choose_sinking(&config);
            let sim = MatchSim::create(&config);
            let warming = Warming::ahead(&sim, false);
            let runner = bots::with_seats_on(sim, &pool, played);
            let mut game = MatchLoop::of(runner, local_seat, wish, session);
            game.warming = warming;
            game
        })
    }

    /// A replay watched: a match of its config, made on a task, every seat fed its frames from the
    /// replay's input log to its last frame. Nobody plays; the view starts in seat 0's eyes.
    pub fn begin_replay(config: Arc<MatchConfig>, replay: Arc<ReplayFile>) -> Task<Self> {
        Task::spawn("match", move || MatchLoop::replaying(&config, &replay))
    }

    /// A server's match (ADR 0120) made on a task: her shapes for its first minutes warmed, its
    /// seats named as the room listed them, the local seat's corrections drawn away within
    /// `correction_time`. Its frames are whatever `RoomClient::play` was handed.
    pub fn begin_online(
        played: RemoteMatch,
        wish: Arc<Mutex<Wish>>,
        names: Vec<String>,
        correction_time: f64,
    ) -> Task<Self> {
        Task::spawn("match", move || {
            let warming = Warming::ahead(&played.client.sim, false);
            let mut game = MatchLoop::online(Remote::new(played, correction_time), wish, names);
            game.warming = warming;
            game
        })
    }

    /// [`MatchLoop::begin_replay`], made on this thread.
    pub fn replaying(config: &Arc<MatchConfig>, replay: &ReplayFile) -> Self {
        let log = replay.log.as_ref().expect("a replay's log");
        choose_sinking(config);
        let sim = MatchSim::create(config);
        let warming = Warming::ahead(&sim, true);
        let runner = MatchRunner::new(sim, replay.replay_sources());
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

    /// A replay watched, not a match played.
    pub fn is_replay(&self) -> bool {
        self.replay_end.is_some()
    }

    /// A replay stepped on at once to `tick` (or its end), its eyes in `seat`'s
    /// (`--replay FILE --at MM:SS --seat N`). Every tick is stepped: what she shows there
    /// (her pieces, her water) is what watching to it shows.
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

    /// Nothing more to step: the match is over, decided and not played on (ADR 0107), or a
    /// replay's log is used up.
    pub fn done(&self) -> bool {
        self.stepper.is_over()
            || self.finished
            || self
                .replay_end
                .is_some_and(|end| self.stepper.shows().state.tick >= end)
    }

    /// Whether the match has its result: won, or all out.
    fn is_decided(&self) -> bool {
        self.stepper.shows().state.decided()
    }

    /// The match is a server's, played or watched from here (ADR 0120).
    pub fn is_online(&self) -> bool {
        self.stepper.here().is_none()
    }

    /// The runner that steps a match played here (tests read its digest and its log).
    #[cfg(test)]
    pub fn runner(&self) -> &MatchRunner {
        self.stepper
            .here()
            .expect("an online match has no runner here")
    }

    /// Whether the match goes on past its result here: the seat played won it (ADR 0107).
    fn plays_on(&self) -> bool {
        self.local_seat >= 0 && self.stepper.shows().state.winner() == self.local_seat
    }

    /// The winner's results asked for in the epilogue (ADR 0107): nothing more is stepped, the
    /// match is recorded where play ended, and its ending says it is over.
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

    /// Records the match as its replay and saves it, once: as it ends or is left early. Not a
    /// replay's, nor one with no tick stepped; a crowd's is kept as one (ADR 0062), one its
    /// choices could not rebuild is recorded and not saved.
    pub fn record(&mut self) -> Option<Arc<ReplayFile>> {
        if let Some(done) = &self.recorded {
            return done.clone();
        }
        let recording = self.recording.as_ref()?;
        // An online match is never recorded (not yet: ADR 0120): its log is the server's, and
        // the other seats' frames never reach this client.
        let runner = self.stepper.here()?;
        let log = &runner.input_log;
        if log.last_tick() < log.first_tick {
            return None;
        }
        let at = shell::replays::unix_now();
        let started = std::time::Instant::now();
        let mut choices = recording.choices.clone();
        choices.crowd = choices.seats >= sim::crowd::FEWEST;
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

    /// A playtest's gifts put in their seats' hands (`Wish::give`), the seat's rules made anew
    /// by the tick as for a bonus taken; none in a replay, nor to a seat out or a kind unknown.
    /// A match given one goes unrecorded: its log does not hold the gift.
    #[cfg(feature = "dev")]
    fn take_gifts(&mut self) {
        let gifts = std::mem::take(&mut self.wish.lock().unwrap_or_else(|e| e.into_inner()).gifts);
        let Some(runner) = self.stepper.here_mut() else {
            return;
        };
        if self.replay_end.is_some() {
            return;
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

    /// The steps through the seats asked for since they were last taken, whether the eye
    /// flies free or the ghost walks, and the local seat's look.
    fn take_cycle(&self) -> (i32, Detached, f64) {
        let mut wish = self.wish.lock().unwrap_or_else(|e| e.into_inner());
        let detached = Detached {
            free: wish.free,
            ghost: wish.ghost,
        };
        (std::mem::take(&mut wish.cycle), detached, wish.yaw)
    }

    /// A runner's match, stepped from here, the local seat's wish turned the way it faces (a
    /// seat of -1 watches), counted at its end in `session`.
    pub fn of(
        runner: MatchRunner,
        local_seat: i32,
        wish: Arc<Mutex<Wish>>,
        session: Option<Arc<Mutex<SessionTally>>>,
    ) -> Self {
        let shell = Shell::new(&Arc::clone(&runner.sim.config), local_seat, session);
        Self::stepped(Stepper::Here(Box::new(runner)), shell, local_seat, wish)
    }

    /// A server's match (ADR 0120), stepped from here as a runner's is: the local seat's wish
    /// turned the way it faces (a seat of -1 watches), its seats named as the room listed them.
    /// Its frames are whatever `RoomClient::play` was handed; nothing is counted or recorded.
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

    /// One tick of the match.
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

    /// What a replay shows in its prompt's place: that it diverged from the match recorded,
    /// from then on, or for its first five seconds that it is too old to be checked.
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

    /// While a replay stands still (paused, or at its end): the eyes moved as Q / E asked,
    /// the tick shown again through them; whether there was anything to move.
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

/// The build a replay is recorded by and played again by (ADR 0057): the game's version and
/// the commit its build script found, where it has one.
pub(crate) fn build_id() -> String {
    format!(
        "{}+{}",
        env!("CARGO_PKG_VERSION"),
        option_env!("LAST_ONE_DRY_COMMIT").unwrap_or("unknown")
    )
}

/// What the match shows now.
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

/// How much of its lean the eye of a seat may take (Unity's `MatchView.Look` with
/// `EyeHold.Held`): its eye stands over its feet along the world's up, which on a listing ship
/// leans off its body's upright, and is held this side of a wall. As high as `room` lets it.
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

/// Where a seat facing a yaw in the frame `up` looks, in her ship space (Faces.ToShip of
/// Axes.Ahead): on her decks, flat; on a wall she has rolled onto, across her.
pub fn ahead(up: i32, yaw: f64) -> Vec3 {
    Faces::to_ship(up) * Vec3::new(yaw.cos(), 0.0, yaw.sin())
}

/// What the window draws a frame from (ADR 0007): the last two ticks the match thread
/// published, how far the clock has gone from the newer towards the next, and the local seat's
/// wish to write into.
pub struct Shown {
    pub then: Seen,
    pub now: Seen,
    /// The seat played here; -1 where the match is watched.
    pub local_seat: i32,
    pub alpha: f64,
    wish: Arc<Mutex<Wish>>,
}

impl Shown {
    /// A wedge at the screen's edge for each shove coming from outside a view `fov_deg` across
    /// (Unity's `SeatMarks.Wedges`): from the eyes the view is in, while they are a dry seat's
    /// and the eye does not fly free, looking along the local seat's look or the seat's facing.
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

    /// A match stepped on this thread, drawn at its last tick (a shot).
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

/// The last two ticks published, and when the newer was.
struct Published {
    then: Seen,
    now: Seen,
    at: std::time::Instant,
}

/// The match stepped on a thread of its own at the sim's 30 Hz (ADR 0007), so a long tick holds
/// up the match and never a frame. More than a quarter second behind, it restarts its clock from
/// now rather than race; paused, it stands still. A panic in a tick is kept: [`Ticking::failed`].
pub struct Ticking {
    published: Arc<Mutex<Published>>,
    wish: Arc<Mutex<Wish>>,
    local_seat: i32,
    /// Times the sim's own pace it is stepped at, before a replay's `pace`.
    speed: f64,
    /// When its next tick is due, by the run's clock (nanoseconds from `due_from`): a recorded
    /// run's frame waits for the match to reach it ([`crate::record`]).
    due: Arc<AtomicU64>,
    due_from: std::time::Instant,
    /// What a replay's viewer asks over that (1, 2, 4: ADR 0101), an f64's bits.
    pace: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    /// Raised by the match thread once it stands still paused, its last tick published.
    still: Arc<AtomicBool>,
    /// How the match is asked to step on (ADR 0107, 0108): to its result unseen, or no further.
    ahead: Ahead,
    failed: Arc<Mutex<Option<Caught>>>,
    thread: Option<std::thread::JoinHandle<()>>,
    /// Words asked for its HUD and feed (the settings changed), taken before the next step.
    words: Arc<Mutex<Option<(Language, KeyWords)>>>,
    /// The language's code and the keys' words it was last told.
    told: (String, KeyWords),
}

/// What the window asks of the match thread beyond its pace: to step to the result as fast as
/// it can, unseen (Skip to result, ADR 0108), or to step no further (the winner's Results, ADR
/// 0107).
#[derive(Clone, Default)]
struct Ahead {
    skip: Arc<AtomicBool>,
    finish: Arc<AtomicBool>,
}

/// How long a skip steps between two ticks published: the window shows how far it has got.
const SKIP_SLICE: std::time::Duration = std::time::Duration::from_millis(100);

/// The match threads told to stop and not yet joined.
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

    /// Its HUD and feed worded in this language with these keys from its next step, where
    /// they are not what it was last told (the settings changed while it plays).
    pub fn speak(&mut self, lang: &Language, keys: &KeyWords) {
        if self.told.0 == lang.code() && self.told.1 == *keys {
            return;
        }
        self.told = (lang.code().to_string(), keys.clone());
        *self.words.lock().unwrap_or_else(|e| e.into_inner()) = Some((lang.clone(), keys.clone()));
    }

    /// What to draw this frame.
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

    /// A recorded run's frame held until the match has stepped every tick due by the run's
    /// clock (ten seconds at most: a match thread stuck is not waited for forever).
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

    /// Why the match thread died, once it has: the panic it caught, and its report.
    pub fn failed(&self) -> Option<Caught> {
        self.failed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Stands the match still (paused) or lets it go on.
    pub fn pause(&self, paused: bool) {
        self.still.store(false, Ordering::SeqCst);
        self.paused.store(paused, Ordering::SeqCst);
    }

    /// Whether the match stands still as paused: its thread has seen the pause, and the tick
    /// shown is its last until it goes on.
    pub fn is_still(&self) -> bool {
        self.still.load(Ordering::SeqCst)
    }

    /// Steps it at so many times the pace it was started at, from its next tick (a replay
    /// watched faster: ADR 0101).
    pub fn set_pace(&self, pace: f64) {
        self.pace
            .store(pace.clamp(0.05, 50.0).to_bits(), Ordering::Relaxed);
    }

    /// Steps the match to its result as fast as the CPU goes, unseen and unheard, or back at its
    /// pace (Skip to result, ADR 0108).
    pub fn skip(&self, skipping: bool) {
        self.ahead.skip.store(skipping, Ordering::SeqCst);
    }

    /// Steps the match no further: the winner's results asked for in the epilogue (ADR 0107).
    pub fn finish(&self) {
        self.ahead.finish.store(true, Ordering::SeqCst);
    }

    /// Holds the local seat still (`Wish::held`: a menu is up, the match over) or gives it back.
    pub fn hold(&self, held: bool) {
        self.wish.lock().unwrap_or_else(|e| e.into_inner()).held = held;
    }
}

/// A pace kept as an f64's bits.
fn paced(pace: &AtomicU64) -> f64 {
    f64::from_bits(pace.load(Ordering::Relaxed))
}

/// The match thread's loop: a tick when due, published, until told to stop; a tick is due
/// as its pace stands when it is asked (`speed` times `pace`), or at once while skipping.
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
            // A tick this long stands the match still for the eye: said.
            log::warn!(
                "match: tick {} took {ms:.0} ms{}",
                game.now.tick,
                if game.is_replay() { " (a replay)" } else { "" }
            );
        }
        steps.lock().unwrap_or_else(|e| e.into_inner()).push(ms);
        // Recorded, the tick is shown as of when it was due: the frames between it and the
        // next blend them evenly.
        publish(game, if recorded { due } else { Instant::now() });
        due += tick();
        if !recorded && Instant::now() > due + Duration::from_millis(250) {
            due = Instant::now() + tick();
        }
    }
}

impl Drop for Ticking {
    /// Told to stop, not joined: its last tick and its recording never hold up the window
    /// ([`finish_leaving`] joins it as the game ends).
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

    /// A seat that stands still, and panics at a tick.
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

    /// The tug's match watched (seed 1701), its seats given, every other a bot's; and the
    /// recording that would keep it in `store`.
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
        let runner = bots::with_seats(&config, &pool, seated);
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

    /// Waits up to ten seconds for `done`.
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

    /// Skip to result (ADR 0108): at its pace a second is 30 ticks; skipped, the match runs
    /// ahead as fast as its ticks go, and back at its pace once the skip is called off.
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

    /// A playtest's `give` is outside the input log: the match given one keeps no replay, which
    /// would play on without it; one given none keeps its replay.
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
