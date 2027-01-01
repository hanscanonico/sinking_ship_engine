//! What to play made into a match ready to run (ADR 0127): played, watched, a replay or a server's.

use crate::audio::Hearing;
use crate::clock::Clock;
use crate::match_loop::{MatchLoop, Remote, Ticking, Warming};
use crate::match_order::{At, Kind, Online, Order};
use crate::sinking::SinkingTick;
use crate::wish::{LocalInputSource, Wish};
use shell::{KeyWords, Language};
use shoal_jobs::{JobPool, Task};
use shoal_os::time::Instant;
use sim::match_config::MatchConfig;
use sim::match_setup::{self, MatchSetup, Warm};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// What the window hands a match made: her sinking's half before a skip, the sounds after.
pub struct Hookup {
    pub sinking: Option<SinkingTick>,
    pub hearing: Option<Hearing>,
    pub words: Option<(Language, KeyWords)>,
    /// `--speed`.
    pub speed: f64,
    /// Each tick's milliseconds, for the times at exit.
    pub steps: Arc<Mutex<Vec<f32>>>,
}

impl Default for Hookup {
    fn default() -> Self {
        Hookup {
            sinking: None,
            hearing: None,
            words: None,
            speed: 1.0,
            steps: Arc::default(),
        }
    }
}

/// Made on a task of its own while the window draws her (ADR 0060), finished on the window.
pub struct MatchStart {
    making: Task<MatchLoop>,
    at: Option<At>,
    /// A replay stepped to its moment: seconds, where nothing was kept near it.
    placing: Option<Task<Made>>,
    left: Left,
}

/// Dropped with its start: a replay left is stepped no further.
#[derive(Default)]
struct Left(Arc<AtomicBool>);

impl Drop for Left {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl MatchStart {
    /// `by_bot`: a playtest's autopilot plays the seat, still the one the eye and HUD are for.
    pub fn begin(order: Order, pool: &Arc<JobPool>, by_bot: bool) -> MatchStart {
        let at = match &order {
            Order::Replay { at, .. } => *at,
            _ => None,
        };
        let pool = Arc::clone(pool);
        MatchStart {
            making: Task::spawn("match", move || make(order, &pool, by_bot)),
            at,
            placing: None,
            left: Left::default(),
        }
    }

    /// Of one not ordered at a moment.
    pub fn is_made(&self) -> bool {
        self.making.is_done()
    }

    /// None until made and at its moment; `hookup` asked for once, as soon as it is made.
    pub fn poll(&mut self, hookup: impl FnOnce() -> Hookup) -> Option<Result<Made, String>> {
        if let Some(placing) = &self.placing {
            return placing.take();
        }
        let game = match self.making.take()? {
            Ok(game) => game,
            Err(why) => return Some(Err(why)),
        };
        let (hookup, left) = (hookup(), Arc::clone(&self.left.0));
        let Some(at) = self.at else {
            return Some(Ok(finish(game, None, hookup, &left)));
        };
        self.placing = Some(Task::spawn("replay's moment", move || {
            finish(game, Some(at), hookup, &left)
        }));
        None
    }

    /// On this thread, for a shot or a test.
    #[cfg(any(test, feature = "dev"))]
    pub fn wait(self, hookup: Hookup) -> Result<Made, String> {
        let (at, left) = (self.at, self.left);
        let game = self.making.wait()?;
        Ok(finish(game, at, hookup, &left.0))
    }
}

/// Ready to run: `start` puts it on its thread (ADR 0007), or `game` is stepped here.
pub struct Made {
    pub game: MatchLoop,
    speed: f64,
    steps: Arc<Mutex<Vec<f32>>>,
}

impl Made {
    #[cfg(test)]
    pub fn speed(&self) -> f64 {
        self.speed
    }

    pub fn eye_free(&self) -> bool {
        self.game.kind().eye_starts_free(self.game.local_seat)
    }

    pub fn start(self, clock: Arc<dyn Clock>) -> Ticking {
        Ticking::start_at(self.game, self.steps, self.speed, clock)
    }
}

fn make(order: Order, pool: &Arc<JobPool>, by_bot: bool) -> MatchLoop {
    match order {
        Order::Played {
            config,
            seat,
            session,
            recording,
        } => {
            let wish = Arc::new(Mutex::new(Wish::default()));
            let mut setup = MatchSetup::bots().spread(bots::spread(Some(pool)));
            if seat >= 0 && !by_bot {
                let local = LocalInputSource::new(seat, Arc::clone(&wish));
                setup = setup.seat(seat, Box::new(local));
            }
            choose_sinking(&config);
            let made = Instant::now();
            let match_setup::Ready { runner, rest } = setup.make(&config);
            let mut game = MatchLoop::of(runner, seat, wish, session);
            game.warming = Warming::of(rest, made);
            game.recording = recording.map(|r| *r).filter(|_| game.kind().records());
            game
        }
        Order::Replay { replay, kept, .. } => {
            choose_sinking(replay.config());
            let made = Instant::now();
            let (replayed, rest) = replay.play(Warm::Ahead);
            let watched = replay.file().choices.as_ref().is_some_and(|c| c.watch);
            let mut game = MatchLoop::replay(replayed, watched);
            game.warming = Warming::of(rest, made);
            game.memory = Some(kept);
            game
        }
        Order::Online(online) => {
            let Online {
                played,
                wish,
                names,
                correction_time,
            } = *online;
            let made = Instant::now();
            let warming = Warming::of(Warm::Ahead.shapes_of(&played.client.sim, true), made);
            let mut game = MatchLoop::online(Remote::new(played, correction_time), wish, names);
            game.warming = warming;
            game
        }
        Order::Staged { config, staged } => {
            let made = Instant::now();
            let game = MatchLoop::staged((staged.made)(&config), staged.step);
            log::info!(
                "intro: a match at tick {} in {:.0} ms",
                game.now.tick,
                made.elapsed().as_secs_f64() * 1e3
            );
            game
        }
    }
}

fn finish(mut game: MatchLoop, at: Option<At>, hookup: Hookup, left: &AtomicBool) -> Made {
    let Hookup {
        sinking,
        hearing,
        words,
        speed,
        steps,
    } = hookup;
    game.sinking = sinking;
    // Before it is stepped anywhere: its feed is put in words as it goes.
    if let Some((lang, keys)) = words {
        game.speak(lang, keys);
    }
    // Stepped there before it is heard, so no sound is owed.
    if let Some(at) = at {
        let skipping = Instant::now();
        let from = game.skip_to(at.tick, at.seat, left);
        log::info!(
            "replay: at tick {} in seat {}'s eyes, stepped from tick {from} in {:.2} s",
            game.now.tick,
            at.seat,
            skipping.elapsed().as_secs_f64()
        );
    }
    game.hearing = hearing;
    let kind = game.kind();
    log::info!(
        "{} made: {} seats, you at seat {}, {:.2} s since start",
        if kind == Kind::Replay {
            "replay"
        } else {
            "match"
        },
        game.now.seats.len(),
        game.local_seat,
        crate::STARTED
            .get()
            .map_or(0.0, |t| t.elapsed().as_secs_f64())
    );
    if kind.speed(speed) != speed {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| log::info!("online: --speed is ignored, the match is 1x"));
    }
    Made {
        speed: kind.speed(speed),
        game,
        steps,
    }
}

/// The must-sink rule's bakes side by side (ADR 0088): in turn, a big ship's start waits longest.
fn choose_sinking(config: &MatchConfig) {
    let Some(rule) = config.choosing() else {
        return;
    };
    let ahead = rule.borrow().is_done();
    let width = bake_width();
    let began = Instant::now();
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
    let threads = shoal_os::thread::available_parallelism().map_or(4, |n| n.get());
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
        let spawned = shoal_os::thread::Builder::new()
            .name("sinking ahead".into())
            .spawn(move || {
                let began = Instant::now();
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

/// As the window makes it, with nothing of the window's handed it.
#[cfg(test)]
pub(crate) fn made_here(order: Order) -> Made {
    let pool = Arc::new(JobPool::new(2));
    MatchStart::begin(order, &pool, false)
        .wait(Hookup::default())
        .expect("the match made")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow::{asked, Effect, Flow, Setup};
    use crate::match_order::{Control, Recording};
    use crate::replay_memory::Remembered;
    use crate::sinking::SinkingShow;
    use shell::replays::ReplayStore;
    use sim::match_choices::MatchChoices;
    use sim::match_rules::MatchRules;
    use sim::replayed::Replay;

    #[test]
    fn what_each_kind_may_do() {
        // Kind, pause, pace, skip, records, speed at --speed 3, an unseated eye free.
        let table = [
            (Kind::Played, true, true, true, true, 3.0, true),
            (Kind::Watched, true, true, true, true, 3.0, true),
            (Kind::Replay, true, true, false, false, 3.0, false),
            (Kind::Online, false, false, false, false, 1.0, true),
            (Kind::Staged, true, true, false, false, 3.0, true),
        ];
        for (kind, pause, pace, skip, records, speed, free) in table {
            let may = (
                kind.allows(&Control::Pause(true)) && kind.allows(&Control::Pause(false)),
                kind.allows(&Control::Pace(2.0)),
                kind.allows(&Control::Skip(true)),
                kind.records(),
                kind.speed(3.0),
                kind.eye_starts_free(-1),
            );
            assert_eq!(may, (pause, pace, skip, records, speed, free), "{kind:?}");
            assert!(!kind.eye_starts_free(0), "{kind:?}: a seat's eyes");
            assert!(kind.allows(&Control::Finish) && kind.allows(&Control::Hold(true)));
            let snapshot = Control::Snapshot(std::path::PathBuf::from("match.replay"));
            assert_eq!(
                kind.allows(&snapshot),
                records,
                "{kind:?}: a report's replay"
            );
        }
        assert_eq!(Kind::of_seat(-1), Kind::Watched);
        assert_eq!(Kind::of_seat(0), Kind::Played);
    }

    #[test]
    fn what_each_kind_has_the_screens_do() {
        // Kind, Esc pauses it, in a room, rematches, its replay offered, an unseated eye held.
        let table = [
            (Kind::Played, true, false, true, true, false),
            (Kind::Watched, true, false, true, true, false),
            (Kind::Replay, true, false, false, false, false),
            (Kind::Online, false, true, false, false, true),
            (Kind::Staged, true, false, false, false, false),
        ];
        for (kind, pauses, room, rematches, replay, held) in table {
            let may = (
                kind.pauses_the_match(),
                kind.in_a_room(),
                kind.rematches(),
                kind.records(),
                kind.holds_seat(-1),
            );
            assert_eq!(may, (pauses, room, rematches, replay, held), "{kind:?}");
            assert!(!kind.holds_seat(0), "{kind:?}: a seat played is let go");
            assert_eq!(kind.allows(&Control::Pause(true)), pauses, "{kind:?}");
        }
    }

    #[test]
    fn a_moment_argued_is_a_tick_stood_still_at() {
        let at = At::argued(Some(61.5), Some(3));
        assert_eq!(
            at,
            At {
                tick: 1845,
                seat: 3,
                paused: true
            }
        );
        assert_eq!(
            At::argued(None, Some(2)),
            At {
                seat: 2,
                ..At::default()
            }
        );
    }

    fn tug() -> (Arc<MatchRules>, MatchChoices, Arc<MatchConfig>) {
        watched("tug", false)
    }

    fn watched(ship: &str, fast: bool) -> (Arc<MatchRules>, MatchChoices, Arc<MatchConfig>) {
        let rules = Arc::new(
            MatchRules::load(&bots::data_root(), MatchRules::DEFAULT_PATH).expect("the rules"),
        );
        let mut choices = MatchChoices::new().with_seed("1701");
        choices.ship = ship.into();
        choices.watch = true;
        choices.fast = fast;
        let config = crate::flow::config_of(&rules, &choices).expect("her match");
        (rules, choices, config)
    }

    fn folder(name: &str) -> std::path::PathBuf {
        let folder =
            std::env::temp_dir().join(format!("last_one_dry-start-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn a_played_order_records_and_play_does_not() {
        let store = folder("played");
        let (rules, choices, config) = tug();
        for recorded in [true, false] {
            let recording = recorded.then(|| {
                Box::new(Recording {
                    choices: choices.clone(),
                    rules: Arc::clone(&rules),
                    store: ReplayStore::new(store.clone()),
                    keep_newest: 5,
                })
            });
            let order = Order::Played {
                config: Arc::clone(&config),
                seat: 0,
                session: None,
                recording,
            };
            let mut made = made_here(order);
            assert_eq!(made.game.kind(), Kind::Played);
            assert!(!made.eye_free(), "in its seat's eyes");
            for _ in 0..30 {
                made.game.step();
            }
            assert_eq!(made.game.record().is_some(), recorded, "{recorded}");
        }
        assert_eq!(ReplayStore::new(store.clone()).list().len(), 1);
        let _ = std::fs::remove_dir_all(&store);
    }

    #[test]
    fn a_replay_ordered_at_30_s_starts_at_that_tick_in_that_seats_eyes() {
        let store = folder("at");
        let (rules, choices, config) = tug();
        let order = Order::Played {
            config,
            seat: -1,
            session: None,
            recording: Some(Box::new(Recording {
                choices,
                rules,
                store: ReplayStore::new(store.clone()),
                keep_newest: 5,
            })),
        };
        let mut watched = made_here(order);
        assert_eq!(watched.game.kind(), Kind::Watched);
        assert!(watched.eye_free(), "a watcher's eye flies free");
        let thirty = 30 * sim::ticks::Ticks::RATE;
        while watched.game.now.tick <= thirty + 10 {
            assert!(!watched.game.done(), "the tug's match lasts past 30 s");
            watched.game.step();
        }
        let file = watched.game.record().expect("recorded");
        drop(watched);

        // As `--replay FILE --at 0:30 --seat 2` has it.
        let mut flow = Flow::new(Setup {
            data_root: bots::data_root().into(),
            settings_folder: store.join("settings"),
            photos: store.join("photos"),
            credits: crate::flow::credits_register(),
            seed: 1,
            system_language: String::new(),
        })
        .expect("the flow");
        let at = At::argued(Some(30.0), Some(2));
        let order = asked(flow.watch_file(&file.to_bytes(), at).expect("today's"));
        assert!(matches!(&order, Order::Replay { at: Some(asked), .. } if *asked == at));
        let made = made_here(order);
        assert_eq!(made.game.kind(), Kind::Replay);
        assert_eq!(made.game.now.tick, thirty, "stepped to its moment");
        assert_eq!(made.game.now.eyes, 2, "in seat 2's eyes");
        assert!(!made.eye_free());
        let effects = flow.made(Ok(()));
        assert!(effects
            .iter()
            .any(|e| matches!(e, Effect::Control(Control::Pause(true)))));
        assert!(flow.replay_paused(), "standing still there");
        let replay = Replay::open(
            (*file).clone(),
            flow.rules(),
            &crate::match_loop::build_id(),
        );
        let order = Order::Replay {
            replay: replay.expect("today's"),
            at: None,
            kept: Arc::default(),
        };
        let made = made_here(order);
        assert_eq!(
            (made.game.now.tick, made.game.now.eyes),
            (0, 0),
            "from its start"
        );

        // Sought (ADR 0202): one keeps where it stood as it steps, the next steps on from there.
        let open = |kept: &Remembered| {
            let build = crate::match_loop::build_id();
            let replay = Replay::open((*file).clone(), flow.rules(), &build);
            made_here(Order::Replay {
                replay: replay.expect("today's"),
                at: None,
                kept: Arc::clone(kept),
            })
        };
        let every = crate::replay_memory::EVERY;
        let kept = Remembered::default();
        let stay = AtomicBool::new(false);
        let mut first = open(&kept);
        let from = first.game.skip_to(thirty, 1, &stay);
        assert_eq!(from, 0, "nothing kept yet");
        let mut sought = open(&kept);
        let wanted = 3 * every + 40;
        let from = sought.game.skip_to(wanted, 1, &stay);
        assert_eq!(from, 3 * every, "on from the moment kept");
        let mut straight = open(&Remembered::default());
        assert_eq!(straight.game.skip_to(wanted, 1, &stay), 0);
        let stands = |made: &Made| {
            let now = &made.game.now;
            let said = now
                .hud
                .as_ref()
                .map(|hud| (hud.clock.clone(), hud.spectating.clone()));
            let digest = made.game.runner().digest.hex().to_owned();
            (now.tick, now.eyes, digest, said, Arc::clone(&now.feed))
        };
        assert_eq!(stands(&sought), stands(&straight));
        assert_eq!(sought.game.now.tick, wanted);
        // Onto a moment kept itself: put there, no tick stepped, and the same again.
        assert_eq!(sought.game.skip_to(4 * every, 1, &stay), 4 * every);
        assert_eq!(sought.game.now.tick, 4 * every);
        let mut onto = open(&kept);
        let mut onto_drawn = drawn(&mut onto);
        assert_eq!(onto.game.skip_to(4 * every, 1, &stay), 4 * every);
        assert_eq!(stands(&onto), stands(&sought));
        assert!(
            onto_drawn.take_plan().is_some(),
            "paused there, she is drawn"
        );
        let mut start = open(&kept);
        let mut start_drawn = drawn(&mut start);
        assert_eq!(start.game.skip_to(0, 1, &stay), 0);
        assert!(start_drawn.take_plan().is_some(), "and at its start");

        // Aside from the window, which asks each frame; left, it is stepped no further.
        let build = crate::match_loop::build_id();
        let replay = Replay::open((*file).clone(), flow.rules(), &build);
        let order = Order::Replay {
            replay: replay.expect("today's"),
            at: Some(At::argued(Some(30.0), Some(2))),
            kept: Arc::default(),
        };
        let mut start = MatchStart::begin(order, &Arc::new(JobPool::new(1)), false);
        let mut hooked = 0;
        let made = loop {
            let made = start.poll(|| {
                hooked += 1;
                Hookup::default()
            });
            if let Some(made) = made {
                break made.expect("made");
            }
            std::thread::yield_now();
        };
        assert_eq!((made.game.now.tick, hooked), (thirty, 1));
        let mut left = open(&Remembered::default());
        left.game.skip_to(thirty, 1, &AtomicBool::new(true));
        assert_eq!(left.game.now.tick, 0);
        let _ = std::fs::remove_dir_all(&store);
    }

    fn drawn(made: &mut Made) -> SinkingShow {
        let show = SinkingShow::new(&made.game.runner().sim.config, None);
        made.game.sinking = Some(show.ticker());
        show
    }

    #[test]
    fn a_replay_sought_past_a_rooms_burst_bursts_it_no_second_time() {
        let store = folder("burst");
        let (rules, choices, config) = watched("freighter", true);
        let every = crate::replay_memory::EVERY;
        let burst = config.schedule().bursts().first().expect("one bursts").at;
        let (after, wanted) = (
            (burst / every + 1) * every,
            (burst / every + 1) * every + 10,
        );
        let mut played = made_here(Order::Played {
            config,
            seat: -1,
            session: None,
            recording: Some(Box::new(Recording {
                choices,
                rules: Arc::clone(&rules),
                store: ReplayStore::new(store.clone()),
                keep_newest: 5,
            })),
        });
        while played.game.now.tick <= wanted {
            assert!(!played.game.done(), "it lasts past {wanted}");
            played.game.step();
        }
        let file = played.game.record().expect("recorded");
        drop(played);
        let open = |kept: &Remembered| {
            let build = crate::match_loop::build_id();
            let replay = Replay::open((*file).clone(), &rules, &build);
            made_here(Order::Replay {
                replay: replay.expect("today's"),
                at: None,
                kept: Arc::clone(kept),
            })
        };
        let (kept, stay) = (Remembered::default(), AtomicBool::new(false));
        let mut straight = open(&kept);
        let whole = drawn(&mut straight);
        assert_eq!(straight.game.skip_to(wanted, 0, &stay), 0);
        let mut sought = open(&kept);
        let since = drawn(&mut sought);
        assert_eq!(sought.game.skip_to(wanted, 0, &stay), after);
        let blown = |show: &SinkingShow| -> Vec<(i32, usize)> {
            let told = show.told().into_iter().filter(|(tick, _)| *tick > after);
            let told = told.map(|(tick, cues)| {
                // What stays torn is laid again, by the first step told.
                let cues = cues
                    .iter()
                    .filter(|cue| cue.what != drawing::fx_cue::Kind::Rent);
                (tick, cues.count())
            });
            told.collect()
        };
        assert_eq!(blown(&since).len(), 10);
        assert_eq!(blown(&since), blown(&whole));
        let _ = std::fs::remove_dir_all(&store);
    }
}
