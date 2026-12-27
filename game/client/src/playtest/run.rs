//! A run: its script obeyed on its clock, a frame at a time, and what the window is to do for it.

use super::device::Device;
use super::hands::{let_go, Chaos, Fight, Monkey};
use super::labels::{all_placed, find_label, on_screen, pressable, Label};
use super::places::{afloat, behind_seat, near_seat, way_to, wrap, Place};
use super::script::{kind_named, parse, Command, Step};
use super::told::{state_line, Log, Told};
use crate::clock::Clock;
use crate::seen::{SeatSeen, Shown};
use crate::wish::{Gift, Put, Wish, PITCH_LIMIT};
use std::ops::ControlFlow;
use std::sync::Arc;
use std::time::Instant;

const SLOW_FRAME_MS: f64 = 50.0;
/// Seconds of wall clock the run goes on for once the match has ended.
const AFTER_OVER: f64 = 4.0;

/// What the window is to do this frame for the playtest.
#[derive(Default, Debug)]
pub struct Asked {
    pub shots: Vec<String>,
    pub free: Option<bool>,
    pub place: Option<Place>,
    pub online: Option<String>,
    pub quit: bool,
    pub record: Option<Option<String>>,
    pub glide: Option<(f64, [f32; 3], [f32; 3])>,
    /// Eased there, never cut to.
    pub tracked: Option<Place>,
    pub pace: Option<f64>,
    pub hud: Option<bool>,
    /// Degrees.
    pub fov: Option<f64>,
    pub view: Option<shoal_render::DebugView>,
}

pub struct FrameNote<'a> {
    pub fps: f32,
    pub frame_ms: f64,
    /// Where the last frame was drawn from, metres in the world.
    pub eye: [f32; 3],
    /// EV100; asked only when a state is written, as it waits on the GPU.
    pub exposure: &'a dyn Fn() -> f32,
    pub labels: Vec<Label>,
}

/// The frame as the script's commands see it.
#[derive(Clone, Copy)]
struct Now<'a> {
    game: Option<&'a Shown>,
    me: Option<SeatSeen>,
    /// The script's.
    clock: f64,
    /// Of match, for the log.
    seconds: f64,
    labels: &'a [Label],
}

impl Now<'_> {
    fn seat(&self, change: impl FnOnce(&mut Wish)) {
        match self.game {
            Some(game) => change(&mut game.wish()),
            None => println!("playtest: no match yet for a seat's command"),
        }
    }
}

struct Shot {
    path: String,
    /// The script's clock.
    asked_at: f64,
    written: bool,
}

/// The script held until words are on screen.
struct Until {
    words: String,
    since: f64,
    most: f64,
    /// When the script meant it to start: what follows is put back by as long as it came late.
    due: f64,
}

pub struct Playtest {
    steps: Vec<Step>,
    next: usize,
    until: Option<Until>,
    /// The script, if any, has only the eye and the log.
    pub autopilot: bool,
    /// Seconds of match.
    quit_after: Option<f64>,

    /// The wall's, or a recorded run's frames'.
    run_clock: Arc<dyn Clock>,
    started: Instant,
    clock: f64,
    /// By the wall clock until a match is shown.
    menu: bool,
    wall_from_match: bool,
    /// The script's clock as the match ended: from there it runs by the wall.
    over_at: Option<(Instant, f64)>,

    log: Log,
    told: Told,
    every: f64,
    logged_at: f64,
    last_tick: i32,
    frames: u64,
    slow: u64,
    shot_taken: bool,
    shots: Vec<Shot>,

    device: Device,
    spin: f64,
    /// The script's looks are from the seat's facing as the match began.
    facing0: Option<f64>,
    chaos: Option<Chaos>,
    monkey: Option<Monkey>,
    fight: Option<Fight>,
    /// Seat, metres behind, metres above.
    track: Option<(i32, f64, f64)>,
}

// After the last frame is drawn: a shot asked on the run's last frame is saved by then.
impl Drop for Playtest {
    fn drop(&mut self) {
        self.shots_unwritten();
    }
}

impl Playtest {
    /// `script` is a file's path or the commands themselves; `log` `-` is the standard output.
    pub fn new(
        script: Option<&str>,
        autopilot: bool,
        menu: bool,
        log: &str,
        quit_after: Option<f64>,
        run_clock: Arc<dyn Clock>,
    ) -> Result<Playtest, String> {
        let text = match script {
            Some(s) if std::path::Path::new(s).is_file() => {
                std::fs::read_to_string(s).map_err(|e| format!("{s}: {e}"))?
            }
            Some(s) => s.to_string(),
            None => String::new(),
        };
        let steps = parse(&text)?;
        let path = log;
        let log = Log::open(path)?;
        println!(
            "playtest: {} steps{}, log to {path}",
            steps.len(),
            if autopilot { ", a bot in the seat" } else { "" }
        );
        Ok(Playtest {
            steps,
            next: 0,
            until: None,
            autopilot,
            quit_after,
            started: run_clock.now(),
            run_clock,
            clock: 0.0,
            menu,
            wall_from_match: false,
            over_at: None,
            log,
            told: Told::default(),
            every: 0.0,
            logged_at: f64::NEG_INFINITY,
            last_tick: -1,
            frames: 0,
            slow: 0,
            shot_taken: false,
            shots: Vec::new(),
            device: Device::default(),
            spin: 0.0,
            facing0: None,
            chaos: None,
            monkey: None,
            fight: None,
            track: None,
        })
    }

    /// A replay opened paused (`--replay`): its match clock stands still, so the wall's runs it.
    pub fn timed_from_match_shown(mut self) -> Playtest {
        self.menu = true;
        self.wall_from_match = true;
        self
    }

    /// Its slow frames and frame times are then not its own (ADR 0290).
    pub fn beside(mut self, who: &str) -> Playtest {
        self.log.event(0.0, "beside", who);
        self
    }

    /// With no match shown the script waits, unless `--menu` runs it by the wall clock.
    pub fn frame(&mut self, game: Option<&Shown>, dt: f64, note: FrameNote<'_>) -> Asked {
        let mut asked = Asked::default();
        self.frames += 1;
        self.device.next_frame();
        let Some(clock) = self.tell_time(game) else {
            return asked;
        };
        let now = Now {
            game,
            me: game.and_then(|g| g.now.seats.get(g.local_seat.max(0) as usize).copied()),
            clock,
            seconds: game.map_or(clock, seconds_of),
            labels: &note.labels,
        };
        if let Some(game) = game {
            self.count_slow(&now, note.frame_ms);
            self.turn_look(game, now.me, dt);
        }
        if self.held(&now) {
            return asked;
        }
        while let Some(step) = self.steps.get(self.next).filter(|step| step.at <= clock) {
            let command = step.command.clone();
            self.next += 1;
            if self.obey(command, &now, &mut asked).is_break() {
                break;
            }
        }
        if let (Some((seat, back, up)), Some(game)) = (self.track, game) {
            asked.tracked = behind_seat(game, seat, back, up);
        }
        self.play_hands(&now);
        if let Some(game) = game {
            self.write_state(game, now.seconds, &note);
            self.told.watch(game, now.seconds, &mut self.log);
            if game.now.ending.over && self.over_at.is_none() {
                self.over_at = Some((self.run_clock.now(), clock));
            }
            if self.quit_after.is_some_and(|q| now.seconds >= q) {
                self.log.event(now.seconds, "quit", "--quit-after reached");
                asked.quit = true;
            }
        }
        if let Some((at, _)) = self.over_at {
            asked.quit |= self.since(at) >= AFTER_OVER && !self.menu;
        }
        if asked.quit {
            let summary = format!(
                "{} frames, {} slow (over {SLOW_FRAME_MS} ms)",
                self.frames, self.slow
            );
            self.log.event(now.seconds, "end", &summary);
        }
        asked
    }

    fn since(&self, then: Instant) -> f64 {
        self.run_clock
            .now()
            .saturating_duration_since(then)
            .as_secs_f64()
    }

    /// The script's clock, never back; `None` while it waits for a match.
    fn tell_time(&mut self, game: Option<&Shown>) -> Option<f64> {
        if self.wall_from_match {
            game?;
            self.wall_from_match = false;
            self.started = self.run_clock.now();
        }
        // From the menu, the wall's (a pause stops the match's); past the match's end, the wall's.
        let clock = match (game, self.over_at) {
            _ if self.menu => self.since(self.started),
            (Some(_), Some((at, from))) => from + self.since(at),
            (Some(game), None) => seconds_of(game),
            (None, _) => return None,
        };
        self.clock = clock.max(self.clock);
        Some(self.clock)
    }

    fn count_slow(&mut self, now: &Now, frame_ms: f64) {
        // The first second draws her load, and the frame after a shot paid for saving it.
        let shot_before = std::mem::take(&mut self.shot_taken);
        if frame_ms > SLOW_FRAME_MS && now.seconds > 1.0 && !shot_before {
            self.slow += 1;
            let what = format!("{frame_ms:.1} ms");
            self.log.event(now.seconds, "slow frame", &what);
        }
    }

    /// The look follows the bot in the seat, and turns by the script's spin.
    fn turn_look(&mut self, game: &Shown, me: Option<SeatSeen>, dt: f64) {
        if self.facing0.is_none() {
            self.facing0 = me.map(|m| m.facing);
        }
        let mut wish = game.wish();
        if let Some(me) = me.filter(|_| self.autopilot) {
            let off = wrap(me.facing - wish.yaw);
            wish.yaw += off * (dt * 4.0).min(1.0);
            wish.pitch = -0.12;
        }
        wish.yaw += self.spin.to_radians() * dt;
    }

    /// Whether the script still waits for its words.
    fn held(&mut self, now: &Now) -> bool {
        let Some(until) = &self.until else {
            return false;
        };
        let waited = now.clock - until.since;
        let seen = on_screen(now.labels, &until.words);
        if !seen && waited <= until.most {
            return true;
        }
        let seen = if seen { "seen" } else { "NOT seen" };
        let what = format!("{:?} {seen} after {waited:.1} s", until.words);
        self.log.event(now.seconds, "until", &what);
        for step in &mut self.steps[self.next..] {
            step.at += now.clock - until.due;
        }
        self.until = None;
        false
    }

    /// Breaks where the frame's commands end: the next wait for what this one does to be seen.
    fn obey(&mut self, command: Command, now: &Now, asked: &mut Asked) -> ControlFlow<()> {
        const ENDS: ControlFlow<()> = ControlFlow::Break(());
        let pitched = |deg: f64| deg.to_radians().clamp(-PITCH_LIMIT, PITCH_LIMIT);
        match command {
            Command::Move(x, y) => now.seat(|w| w.stick = sim::Vec2::new(x, y)),
            Command::Look(yaw, pitch) => {
                let facing = self.facing0.unwrap_or(0.0);
                now.seat(|w| {
                    w.yaw = facing + yaw.to_radians();
                    w.pitch = pitch.map_or(w.pitch, pitched);
                });
            }
            Command::Turn(deg) => now.seat(|w| w.yaw += deg.to_radians()),
            Command::Spin(rate) => self.spin = rate,
            Command::Pitch(deg) => now.seat(|w| w.pitch = pitched(deg)),
            Command::Hold(bits) => now.seat(|w| w.buttons |= bits),
            Command::Release(bits) => now.seat(|w| w.buttons &= !bits),
            Command::Face(to) => self.face(now, to),
            Command::Give(name, count, to) => self.give(now, &name, count, to),
            Command::Put(seat, at) => self.put(now, seat, at),

            Command::Key(key) => {
                self.device.tap(key);
                return ENDS;
            }
            Command::Type(words) => {
                self.device.type_words(words);
                return ENDS;
            }
            Command::HoldKey(key, down) => {
                self.device.hold_key(key, down);
                if down {
                    return ENDS;
                }
            }
            Command::Pad(button) => {
                self.device.tap_pad(button);
                return ENDS;
            }
            Command::HoldPad(button, down) => {
                self.device.hold_pad(button, down);
                if down {
                    return ENDS;
                }
            }
            Command::Unplug => {
                self.device.unplug();
                return ENDS;
            }
            Command::Stick(right, at) => self.device.stick(right, at),
            Command::Point(x, y) => self.device.point((x, y)),
            Command::Click(x, y) => {
                self.device.click((x, y));
                return ENDS;
            }
            Command::Press(words) => return self.press(now, &words),
            Command::Until(words, most) => {
                self.until = Some(Until {
                    words,
                    since: now.clock,
                    most,
                    due: self.steps[self.next - 1].at,
                });
                return ENDS;
            }

            // Taken as the commands before it left the frame.
            Command::Shot(path) => {
                self.shots.push(Shot {
                    path: path.clone(),
                    asked_at: now.seconds,
                    written: false,
                });
                asked.shots.push(path);
                self.shot_taken = true;
                return ENDS;
            }
            Command::Log => self.logged_at = f64::NEG_INFINITY,
            Command::Every(s) => self.every = s,
            Command::Labels => {
                let all = all_placed(now.labels);
                self.log.event(now.seconds, "labels", &all);
            }

            Command::Fight(on) => {
                self.fight = on.then(Fight::new);
                if !on {
                    now.seat(let_go);
                }
            }
            Command::Chaos(seed) => {
                self.chaos = seed.map(|seed| Chaos::new(seed, now.clock));
                if seed.is_none() {
                    now.seat(let_go);
                }
            }
            Command::Monkey(seed) => self.monkey = seed.map(|seed| Monkey::new(seed, now.clock)),

            Command::Free(free) => asked.free = Some(free),
            Command::Cycle(step) => {
                now.seat(|w| w.cycle += step);
                asked.free = Some(false);
            }
            Command::Place(place) => {
                asked.free = Some(true);
                asked.place = Some(match place {
                    Place::At(at, to) => Place::At(afloat(now.game, at), afloat(now.game, to)),
                    outside => outside,
                });
            }
            Command::Near(seat, metres) => {
                match now.game.and_then(|g| near_seat(g, seat, metres)) {
                    Some(place) => {
                        asked.free = Some(true);
                        asked.place = Some(place);
                    }
                    None => {
                        let what = format!("no seat {seat} in this match");
                        self.log.event(now.seconds, "near", &what);
                    }
                }
            }
            Command::Glide(secs, to, at) => {
                self.track = None;
                asked.free = Some(true);
                asked.glide = Some((secs, afloat(now.game, to), afloat(now.game, at)));
            }
            Command::Track(track) => {
                self.track = track;
                if track.is_some() {
                    asked.free = Some(true);
                }
            }

            Command::Online(ask) => {
                self.log.event(now.seconds, "online", &ask);
                asked.online = Some(ask);
            }
            Command::Rec(into) => {
                let what = into.as_deref().map_or("off".into(), |n| format!("on {n}"));
                self.log.event(now.seconds, "record", &what);
                asked.record = Some(into);
            }
            Command::Pace(pace) => asked.pace = Some(pace),
            Command::Hud(on) => asked.hud = Some(on),
            Command::Fov(deg) => asked.fov = Some(deg),
            Command::View(view) => asked.view = Some(view),
            Command::Quit => asked.quit = true,
        }
        ControlFlow::Continue(())
    }

    fn press(&mut self, now: &Now, words: &str) -> ControlFlow<()> {
        let Some((x, y)) = find_label(now.labels, words) else {
            let what = format!(
                "no {words:?} to press; pressable: {}",
                pressable(now.labels)
            );
            self.log.event(now.seconds, "press failed", &what);
            return ControlFlow::Continue(());
        };
        let what = format!("{words} at ({x:.3}, {y:.3})");
        self.log.event(now.seconds, "press", &what);
        self.device.click((x, y));
        ControlFlow::Break(())
    }

    fn face(&mut self, now: &Now, to: Option<i32>) {
        let way = now.game.zip(now.me.as_ref());
        match way.and_then(|(game, me)| way_to(game, me, to)) {
            Some(yaw) => now.seat(|w| {
                w.yaw = yaw;
                w.pitch = 0.0;
            }),
            None => {
                let what = "no seat to face on this piece";
                self.log.event(now.seconds, "face", what);
            }
        }
    }

    /// The local seat's unless said, else the one whose eyes are shown.
    fn give(&mut self, now: &Now, name: &str, count: i32, to: Option<i32>) {
        let kinds = now.game.and_then(|g| g.now.bonuses.as_deref());
        let kind = kinds.and_then(|rules| kind_named(&rules.kinds, name));
        let own = |g: &Shown| match g.local_seat {
            seat @ 0.. => seat,
            _ => g.now.eyes,
        };
        let what = match (kind, to.or(now.game.map(own))) {
            (Some(kind), Some(seat)) => {
                let mut given = false;
                now.seat(|w| given = w.give(Gift { seat, kind, count }));
                if given {
                    format!("{count} × {name} to seat {seat}")
                } else {
                    format!("{name}: sixteen gifts wait already")
                }
            }
            _ => format!("no kind {name:?} or no seat in this match"),
        };
        self.log.event(now.seconds, "give", &what);
    }

    fn put(&mut self, now: &Now, seat: i32, at: [f64; 3]) {
        let due = true;
        let mut queued = false;
        now.seat(|w| queued = w.put(Put { seat, at, due }));
        let what = if queued {
            format!("seat {seat} to {:.1} {:.1} {:.1}", at[0], at[1], at[2])
        } else {
            "sixteen puts wait already".to_owned()
        };
        self.log.event(now.seconds, "put", &what);
    }

    fn play_hands(&mut self, now: &Now) {
        if let Some(monkey) = self.monkey.as_mut().filter(|_| self.until.is_none()) {
            if let Some(what) = monkey.play(now.clock, now.labels, &mut self.device) {
                self.log.event(now.seconds, "monkey", &what);
            }
        }
        let Some(game) = now.game else {
            return;
        };
        if let Some(chaos) = &mut self.chaos {
            chaos.play(now.clock, game);
        }
        if let (Some(fight), Some(me)) = (&mut self.fight, &now.me) {
            if let Some(what) = fight.play(now.clock, game, me) {
                self.log.event(now.seconds, "chasing", &what);
            }
        }
    }

    fn write_state(&mut self, game: &Shown, seconds: f64, note: &FrameNote<'_>) {
        let due = self.logged_at == f64::NEG_INFINITY
            || (self.every > 0.0 && seconds - self.logged_at >= self.every);
        if due && game.now.tick != self.last_tick {
            self.logged_at = seconds;
            self.log.write(&state_line(game, seconds, note));
        }
        self.last_tick = game.now.tick;
    }

    /// A frame saved for a `shot` (or `--grab`), or the reason it was not.
    pub fn shot_saved(&mut self, path: &str, failed: Option<String>) {
        let mut waiting = self.shots.iter_mut().filter(|s| !s.written);
        let asked = waiting.find(|s| s.path == path);
        let at = asked.as_ref().map_or(self.clock, |s| s.asked_at);
        match failed {
            None => {
                if let Some(shot) = asked {
                    shot.written = true;
                }
                self.log.event(at, "shot", path);
            }
            Some(why) => {
                let what = format!("{path}: {why}");
                self.log.event(at, "shot failed", &what);
            }
        }
    }

    /// The script's shots no frame was saved for, by the time the run ends.
    fn shots_unwritten(&mut self) {
        if self.shots.is_empty() {
            return;
        }
        for shot in self.shots.iter().filter(|s| !s.written) {
            let what = format!("{}: no frame drawn after it", shot.path);
            self.log.event(shot.asked_at, "shot failed", &what);
        }
        let written = self.shots.iter().filter(|s| s.written).count();
        let what = format!("{written} of {} written", self.shots.len());
        self.log.event(self.clock, "shots", &what);
    }

    /// From the first `hold_key`, the keys drive the seat through the player's bindings.
    pub fn keyed(&self) -> bool {
        self.device.keyed()
    }

    /// The window's input with the script's keys, pad and pointer put in; `None` if it has none.
    pub fn input(
        &self,
        base: &shoal_app::Input,
        size: (u32, u32),
        grab_asked: bool,
    ) -> Option<shoal_app::Input> {
        self.device.input(base, size, grab_asked)
    }
}

fn seconds_of(game: &Shown) -> f64 {
    f64::from(game.now.tick) * sim::ticks::Ticks::SECONDS_PER_TICK
}
