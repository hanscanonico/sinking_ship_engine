//! The match on a thread of its own, stepped as its pace says and told what the window asks.

use super::{MatchLoop, Seen, Shown, Wish};
use crate::clock::Clock;
use crate::crash::Caught;
use crate::match_start::Kind;
use shell::{KeyWords, Language};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(super) struct Published {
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
pub(super) struct Controls {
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

pub(super) fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn nanos(since: Duration) -> u64 {
    u64::try_from(since.as_nanos()).unwrap_or(u64::MAX)
}

/// Of the CPU's time, whatever the clock: between two publishes, so a skip shows how far it got.
pub(super) const SKIP_SLICE: Duration = Duration::from_millis(100);

/// Told to stop and not yet joined.
pub(super) static LEAVING: Mutex<Vec<std::thread::JoinHandle<()>>> = Mutex::new(Vec::new());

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
pub(super) fn run(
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
