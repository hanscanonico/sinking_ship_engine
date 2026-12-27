//! Script commands (`;` or a line apart, `#` comments), on the match's clock, else the wall's:
//!
//! | command | does |
//! |---|---|
//! | `wait S` | the commands after it run S seconds of match later |
//! | `at S` | the commands after it run at S seconds of match |
//! | `move X Y` | the stick, screen-wise: x right, y down (`move 0 -1` walks ahead) |
//! | `stop` | the stick let go |
//! | `look YAW [PITCH]` | the look, degrees, from the way the seat faced as the match began |
//! | `turn DEG` | the look turned so many degrees (right positive) |
//! | `spin DEG_PER_S` | the look kept turning (0 stops it) |
//! | `pitch DEG` | the look's tilt above the horizon |
//! | `hold NAME…` / `release NAME…` | buttons held: shove, brace, jump, grab |
//! | `tap NAME [S]` | a button held so long (a tenth of a second unless said) |
//! | `shot PATH` | the frame saved as a picture |
//! | `log` / `every S` | the state written to the log now / every S seconds (0 stops) |
//! | `free` / `follow` | the eye flies free / goes back behind the seat's eyes |
//! | `next` / `previous` | once out, the eyes of the next / previous dry seat (Q / E) |
//! | `key NAME` | a key tapped for a frame (`enter`, `escape`, `space`, `tab`, `up`, `a`, `f1`…) |
//! | `type WORDS` | WORDS typed in one frame, as a text field hears them (a bug report's, F8) |
//! | `hold_key NAME` / `release_key NAME` | a key held down / let go; from the first held, the keys drive the seat through the player's bindings (and `move`, `hold` no longer do) |
//! | `pad NAME` / `hold_pad NAME` / `release_pad NAME` | a pad's button tapped for a frame / held / let go: a, b, x, y, lb, rb, lt, rt, back, start, l3, r3, up, down, left, right; as `hold_key`, the last two leave the seat to the keys and the pad |
//! | `unplug` | the pad in hand pulled out: the match pauses and says so (ADR 0212) |
//! | `stick left\|right X Y` | a pad's stick held there, x right, y down (`stick left 0 0` lets go) |
//! | `click X Y` / `point X Y` | the pointer put at X, Y (fractions of the window) and clicked / not |
//! | `press WORDS` | the button, tab or key the UI last drew WORDS on clicked (any case; a button's whole words first, then any holding them); logged when none is. A plate or the results hear no press for 0.7 s of wall as they come up (`PRESS_GUARD`): at `--speed N`, wait 0.7 × N s of match first |
//! | `labels` | every word on screen logged, with where it would be pressed |
//! | `outside` | the free eye off her quarter, all of her in view (as `--outside`) |
//! | `camera X Y Z TX TY TZ` | the free eye at X Y Z looking at TX TY TZ, metres from where she floats now (her heading and heel not followed) |
//! | `near SEAT [M]` | the free eye M metres (2 unless said) before a seat's chest, looking at it |
//! | `face [SEAT]` | the local seat's look turned to a seat, or the way most others near stand |
//! | `until WORDS [S]` | the script held until WORDS are on screen (at most S seconds, 600 if not given); what follows is put back by as long as they came late |
//! | `fight` / `fight off` | the nearest dry seat on the same piece of her chased, faced and shoved when near |
//! | `monkey [SEED]` / `monkey off` | random presses of what the UI shows (never Quit, nor the window's mode) and random keys, every 0.3 to 1 s, from a seed: the screens' flow shaken for crashes and dead ends |
//! | `chaos [SEED]` / `chaos off` | random hands: the stick, the look and the buttons changed every half second to two, from a seed |
//! | `put SEAT X Y Z` | a seat dropped at X Y Z of her data (y over the main deck), before she breaks; the match goes unrecorded |
//! | `give KIND [N] [SEAT]` | N bonuses of a kind (its title, `finder`, `heavy_hands`…, or its number) put in a seat's hands, the local seat's unless said; the replay does not hold them |
//! | `online quick\|create\|join CODE` | straight onto the server (`--server`, else the release's): a quick game, a room made, or a room joined, under `--name` or the name kept; `--autopilot` plays the seat |
//! | `quit` | the game ends |
//! | `rec [NAME]` / `rec off` | with `--record DIR`, each frame saved into DIR (DIR/NAME) from now / no longer |
//! | `glide S X Y Z TX TY TZ` | the free eye eased over S seconds to X Y Z, looking at TX TY TZ (as `camera` places them) |
//! | `track SEAT [BACK] [UP]` / `track off` | the free eye kept behind and above a seat (4, 2 m); a BACK below 0 is before it, looking back at it |
//! | `pace X` | the match at X times the pace it was started at |
//! | `hud off` / `hud on` | the HUD, the feed and the menus not drawn / drawn again (while off, a replay hears no Space nor Esc: `key space` first) |
//! | `fov DEG` | the eye's field of view, top to bottom |
//! | `view NAME` | a buffer the frame is drawn from shown in its place (`depth`, `normals`, `grid`…; `off` the frame), as F3 cycles them (ADR 0136) |
//!
//! A key, a click and a shot each end their frame's commands: the rest run on the next.

mod hands;
mod labels;
mod places;
mod script;
#[cfg(test)]
mod tests;
mod told;

use crate::clock::Clock;
use crate::match_loop::{Shown, PITCH_LIMIT};
use hands::{monkey_may_press, random};
use labels::{find_label, matches_words};
use places::{afloat, behind_seat, facing_most, near_seat, wrap, Place};
use script::{button, kind_named, parse, Command, Step};
use shoal_app::{KeyCode, PadButton};
use sim::input_frame::InputFrame;
use sim::player_state::PlayerBody;
use std::fmt::Write as _;
use std::sync::Arc;
use told::{json, state_line};

pub const SLOW_FRAME_MS: f64 = 50.0;
/// Seconds of wall clock the run goes on for once the match has ended.
pub const AFTER_OVER: f64 = 4.0;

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
    /// Words, where each would be pressed (fractions of the window), and whether pressable.
    pub labels: Vec<(String, (f64, f64), bool)>,
}

pub struct Playtest {
    steps: Vec<Step>,
    next: usize,
    /// The script, if any, has only the eye and the log.
    pub autopilot: bool,
    /// Seconds of match.
    quit_after: Option<f64>,
    log: Box<dyn std::io::Write + Send>,
    every: f64,
    logged_at: f64,
    spin: f64,
    /// The script's looks are from the seat's facing as the match began.
    facing0: Option<f64>,
    body: Option<PlayerBody>,
    feed: Vec<String>,
    banner: String,
    chips: Vec<String>,
    left: String,
    /// The script's clock then: from there it runs by the wall.
    over_at: Option<(std::time::Instant, f64)>,
    results_logged: bool,
    /// The match plays on after the win is told (ADR 0107).
    won_logged: bool,
    last_tick: i32,
    frames: u64,
    slow: u64,
    shot_taken: bool,
    /// Each `shot`: its path, the script's clock it was asked at, whether it was written.
    shots: Vec<(String, f64, bool)>,
    eyes: i32,
    /// By the wall clock until a match is shown.
    menu: bool,
    wall_from_match: bool,
    started: std::time::Instant,
    clock: f64,
    /// The wall's, or a recorded run's frames'.
    run_clock: Arc<dyn Clock>,
    held_keys: Vec<KeyCode>,
    taps: Vec<KeyCode>,
    typed: String,
    held_pad: Vec<PadButton>,
    pad_taps: Vec<PadButton>,
    /// The left's and the right's.
    sticks: [(f32, f32); 2],
    /// The script's last press was a pad's, as the hints then say.
    on_pad: bool,
    /// Pulled out this frame.
    unplugged: bool,
    pointer: Option<(f64, f64)>,
    /// Whether it went down this frame (else it lets go).
    clicking: Option<((f64, f64), bool)>,
    /// The generator's state, and when the hands next change.
    chaos: Option<(u64, f64)>,
    monkey: Option<(u64, f64)>,
    /// From the first `hold_key`, the keys drive the seat through the player's bindings.
    keyed: bool,
    /// Words, since when, at most how long, and when the script meant it to start.
    until: Option<(String, f64, f64, f64)>,
    /// The seat chased last, and the clock the shove was last pressed at.
    fight: Option<(i32, f64)>,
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
    /// A replay opened paused (`--replay`): its match clock stands still, so the wall's runs it.
    pub fn timed_from_match_shown(mut self) -> Playtest {
        self.menu = true;
        self.wall_from_match = true;
        self
    }

    /// Its slow frames and frame times are then not its own (ADR 0290).
    pub fn beside(mut self, who: &str) -> Playtest {
        self.event(0.0, "beside", who);
        self
    }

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
        let log: Box<dyn std::io::Write + Send> = if log == "-" {
            Box::new(std::io::stdout())
        } else {
            if let Some(dir) = std::path::Path::new(log).parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            Box::new(std::io::BufWriter::new(
                std::fs::File::create(log).map_err(|e| format!("{log}: {e}"))?,
            ))
        };
        println!(
            "playtest: {} steps{}, log to {path}",
            steps.len(),
            if autopilot { ", a bot in the seat" } else { "" }
        );
        Ok(Playtest {
            steps,
            next: 0,
            autopilot,
            quit_after,
            log,
            every: 0.0,
            logged_at: f64::NEG_INFINITY,
            spin: 0.0,
            facing0: None,
            body: None,
            feed: Vec::new(),
            banner: String::new(),
            chips: Vec::new(),
            left: String::new(),
            over_at: None,
            results_logged: false,
            won_logged: false,
            last_tick: -1,
            frames: 0,
            slow: 0,
            shot_taken: false,
            shots: Vec::new(),
            eyes: i32::MIN,
            menu,
            wall_from_match: false,
            started: run_clock.now(),
            clock: 0.0,
            run_clock,
            held_keys: Vec::new(),
            taps: Vec::new(),
            typed: String::new(),
            held_pad: Vec::new(),
            pad_taps: Vec::new(),
            sticks: [(0.0, 0.0); 2],
            on_pad: false,
            unplugged: false,
            pointer: None,
            clicking: None,
            chaos: None,
            monkey: None,
            fight: None,
            track: None,
            until: None,
            keyed: false,
        })
    }

    fn since(&self, then: std::time::Instant) -> f64 {
        self.run_clock
            .now()
            .saturating_duration_since(then)
            .as_secs_f64()
    }

    fn write(&mut self, line: &str) {
        let _ = writeln!(self.log, "{line}");
        let _ = self.log.flush();
    }

    fn event(&mut self, seconds: f64, kind: &str, what: &str) {
        let line = format!(
            "{{\"t\":{seconds:.2},\"event\":{},\"what\":{}}}",
            json(kind),
            json(what)
        );
        println!("playtest {seconds:7.2}s {kind}: {what}");
        self.write(&line);
    }

    /// With no match shown the script waits, unless `--menu` runs it by the wall clock.
    pub fn frame(&mut self, game: Option<&Shown>, dt: f64, note: FrameNote<'_>) -> Asked {
        let mut asked = Asked::default();
        self.frames += 1;
        self.taps.clear();
        self.typed.clear();
        self.pad_taps.clear();
        self.unplugged = false;
        // A click lets go the frame after it went down.
        self.clicking = self
            .clicking
            .take()
            .filter(|c| c.1)
            .map(|(at, _)| (at, false));
        if self.wall_from_match {
            if game.is_none() {
                return asked;
            }
            self.wall_from_match = false;
            self.started = self.run_clock.now();
        }
        let wall = self.since(self.started);
        let in_match = game.map(|g| f64::from(g.now.tick) * sim::ticks::Ticks::SECONDS_PER_TICK);
        // From the menu, the wall's (a pause stops the match's); past the match's end, the wall's.
        let clock = match (in_match, self.over_at) {
            _ if self.menu => wall,
            (Some(_), Some((at, from))) => from + self.since(at),
            (Some(m), None) => m,
            (None, _) => return asked,
        }
        .max(self.clock);
        self.clock = clock;
        let seconds = in_match.unwrap_or(clock);
        let me = game.and_then(|g| g.now.seats.get(g.local_seat.max(0) as usize).copied());
        if let Some(game) = game {
            // The first second draws her load, and the frame after a shot paid for saving it.
            let shot_before = std::mem::take(&mut self.shot_taken);
            if note.frame_ms > SLOW_FRAME_MS && seconds > 1.0 && !shot_before {
                self.slow += 1;
                self.event(seconds, "slow frame", &format!("{:.1} ms", note.frame_ms));
            }
            if self.facing0.is_none() {
                self.facing0 = me.map(|m| m.facing);
            }
            let mut wish = game.wish();
            if self.autopilot {
                if let Some(me) = me {
                    let off = wrap(me.facing - wish.yaw);
                    wish.yaw += off * (dt * 4.0).min(1.0);
                    wish.pitch = -0.12;
                }
            }
            wish.yaw += self.spin.to_radians() * dt;
        }
        if let Some((words, since, most, due)) = self.until.clone() {
            let seen = find_label(&note.labels, &words).is_some()
                || note.labels.iter().any(|l| matches_words(&l.0, &words));
            if seen || clock - since > most {
                let what = format!(
                    "{words:?} {} after {:.1} s",
                    if seen { "seen" } else { "NOT seen" },
                    clock - since
                );
                self.event(seconds, "until", &what);
                for step in &mut self.steps[self.next..] {
                    step.at += clock - due;
                }
                self.until = None;
            } else {
                return asked;
            }
        }
        while self.next < self.steps.len() && self.steps[self.next].at <= clock {
            let command = self.steps[self.next].command.clone();
            self.next += 1;
            let mut wish = game.map(|g| g.wish());
            let mut seat = |change: &mut dyn FnMut(&mut crate::match_loop::Wish)| match &mut wish {
                Some(wish) => change(wish),
                None => println!("playtest: no match yet for a seat's command"),
            };
            match command {
                Command::Move(x, y) => seat(&mut |w| w.stick = sim::Vec2::new(x, y)),
                Command::Look(yaw, pitch) => {
                    let facing = self.facing0.unwrap_or(0.0);
                    seat(&mut |w| {
                        w.yaw = facing + yaw.to_radians();
                        if let Some(p) = pitch {
                            w.pitch = p.to_radians().clamp(-PITCH_LIMIT, PITCH_LIMIT);
                        }
                    });
                }
                Command::Turn(deg) => seat(&mut |w| w.yaw += deg.to_radians()),
                Command::Spin(rate) => self.spin = rate,
                Command::Pitch(deg) => {
                    seat(&mut |w| w.pitch = deg.to_radians().clamp(-PITCH_LIMIT, PITCH_LIMIT));
                }
                Command::Hold(bits) => seat(&mut |w| w.buttons |= bits),
                Command::Release(bits) => seat(&mut |w| w.buttons &= !bits),
                // Taken as the commands before it left the frame: the rest wait for the next.
                Command::Shot(path) => {
                    self.shots.push((path.clone(), seconds, false));
                    asked.shots.push(path);
                    self.shot_taken = true;
                    break;
                }
                Command::Log => self.logged_at = f64::NEG_INFINITY,
                Command::Every(s) => self.every = s,
                Command::Free(free) => asked.free = Some(free),
                Command::Place(place) => {
                    asked.free = Some(true);
                    asked.place = Some(match place {
                        Place::At(at, to) => Place::At(afloat(game, at), afloat(game, to)),
                        outside => outside,
                    });
                }
                Command::Cycle(step) => {
                    seat(&mut |w| w.cycle += step);
                    asked.free = Some(false);
                }
                // A key or a click is one frame's: what comes after waits for the next.
                Command::Key(key) => {
                    self.on_pad = false;
                    self.taps.push(key);
                    break;
                }
                Command::Type(words) => {
                    self.on_pad = false;
                    self.typed = words;
                    break;
                }
                Command::HoldKey(key, down) => {
                    self.on_pad = false;
                    self.keyed = true;
                    self.held_keys.retain(|k| *k != key);
                    if down {
                        self.held_keys.push(key);
                        self.taps.push(key);
                        break;
                    }
                }
                Command::Pad(button) => {
                    self.on_pad = true;
                    self.pad_taps.push(button);
                    break;
                }
                Command::Unplug => {
                    self.unplugged = self.on_pad;
                    self.on_pad = false;
                    self.held_pad.clear();
                    self.sticks = [(0.0, 0.0); 2];
                    break;
                }
                Command::HoldPad(button, down) => {
                    self.on_pad = true;
                    self.keyed = true;
                    self.held_pad.retain(|b| *b != button);
                    if down {
                        self.held_pad.push(button);
                        self.pad_taps.push(button);
                        break;
                    }
                }
                Command::Stick(right, at) => {
                    self.on_pad = true;
                    self.keyed = true;
                    self.sticks[usize::from(right)] = at;
                }
                Command::Click(x, y) => {
                    self.pointer = Some((x, y));
                    self.clicking = Some(((x, y), true));
                    break;
                }
                Command::Point(x, y) => self.pointer = Some((x, y)),
                Command::Press(words) => match find_label(&note.labels, &words) {
                    Some((x, y)) => {
                        self.event(seconds, "press", &format!("{words} at ({x:.3}, {y:.3})"));
                        self.pointer = Some((x, y));
                        self.clicking = Some(((x, y), true));
                        break;
                    }
                    None => {
                        let seen = note
                            .labels
                            .iter()
                            .filter(|l| l.2)
                            .map(|l| l.0.as_str())
                            .collect::<Vec<_>>()
                            .join(" | ");
                        self.event(
                            seconds,
                            "press failed",
                            &format!("no {words:?} to press; pressable: {seen}"),
                        );
                    }
                },
                Command::Until(words, most) => {
                    let due = self.steps[self.next - 1].at;
                    self.until = Some((words, clock, most, due));
                    break;
                }
                Command::Labels => {
                    let all = note
                        .labels
                        .iter()
                        .map(|(t, (x, y), p)| {
                            format!("{t} ({x:.3}, {y:.3}){}", if *p { " [press]" } else { "" })
                        })
                        .collect::<Vec<_>>()
                        .join(" | ");
                    self.event(seconds, "labels", &all);
                }
                Command::Give(name, count, to) => {
                    let kinds = game.and_then(|g| g.now.bonuses.as_deref());
                    let kind = kinds.and_then(|rules| kind_named(&rules.kinds, &name));
                    let to = to.or(game.map(|g| {
                        if g.local_seat >= 0 {
                            g.local_seat
                        } else {
                            g.now.eyes
                        }
                    }));
                    let what = match (kind, to) {
                        (Some(kind), Some(to)) => {
                            let gift = crate::match_loop::Gift {
                                seat: to,
                                kind,
                                count,
                            };
                            let mut given = false;
                            seat(&mut |w| given = w.give(gift));
                            if given {
                                format!("{count} × {name} to seat {to}")
                            } else {
                                format!("{name}: sixteen gifts wait already")
                            }
                        }
                        _ => format!("no kind {name:?} or no seat in this match"),
                    };
                    self.event(seconds, "give", &what);
                }
                Command::Put(to, at) => {
                    let put = crate::match_loop::Put {
                        seat: to,
                        at,
                        due: true,
                    };
                    let mut queued = false;
                    seat(&mut |w| queued = w.put(put));
                    let what = if queued {
                        format!("seat {to} to {:.1} {:.1} {:.1}", at[0], at[1], at[2])
                    } else {
                        "sixteen puts wait already".to_owned()
                    };
                    self.event(seconds, "put", &what);
                }
                Command::Near(at, metres) => match game.and_then(|g| near_seat(g, at, metres)) {
                    Some(place) => {
                        asked.free = Some(true);
                        asked.place = Some(place);
                    }
                    None => self.event(seconds, "near", &format!("no seat {at} in this match")),
                },
                Command::Face(to) => {
                    let way = game.zip(me).and_then(|(g, me)| {
                        let others: Vec<sim::Vec3> = g
                            .now
                            .seats
                            .iter()
                            .enumerate()
                            .filter(|(i, s)| {
                                *i as i32 != g.local_seat
                                    && s.body != PlayerBody::Out
                                    && s.piece == me.piece
                                    && to.is_none_or(|to| *i as i32 == to)
                            })
                            .map(|(_, s)| sim::Faces::to_frame(me.up) * (s.feet - me.feet))
                            .collect();
                        match to {
                            Some(_) => others.first().map(|o| o.z.atan2(o.x)),
                            None => {
                                let range = g.now.bonuses.as_ref().map_or_else(
                                    || sim::bonus_rules::BonusRules::default().finder_seat_range,
                                    |rules| rules.finder_seat_range,
                                );
                                facing_most(&others, range)
                            }
                        }
                    });
                    match way {
                        Some(yaw) => seat(&mut |w| {
                            w.yaw = yaw;
                            w.pitch = 0.0;
                        }),
                        None => self.event(seconds, "face", "no seat to face on this piece"),
                    }
                }
                Command::Fight(on) => {
                    self.fight = on.then_some((-1, f64::NEG_INFINITY));
                    if !on {
                        seat(&mut |w| {
                            w.stick = sim::Vec2::new(0.0, 0.0);
                            w.buttons = 0;
                        });
                    }
                }
                Command::Chaos(seed) => {
                    self.chaos = seed.map(|s| (s.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1, clock));
                    if seed.is_none() {
                        seat(&mut |w| {
                            w.stick = sim::Vec2::new(0.0, 0.0);
                            w.buttons = 0;
                        });
                    }
                }
                Command::Monkey(seed) => {
                    self.monkey = seed.map(|s| (s.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1, clock));
                }
                Command::Online(ask) => {
                    self.event(seconds, "online", &ask);
                    asked.online = Some(ask);
                }
                Command::Quit => asked.quit = true,
                Command::Rec(into) => {
                    let what = into.as_deref().map_or("off".into(), |n| format!("on {n}"));
                    self.event(seconds, "record", &what);
                    asked.record = Some(into);
                }
                Command::Glide(secs, to, at) => {
                    self.track = None;
                    asked.free = Some(true);
                    asked.glide = Some((secs, afloat(game, to), afloat(game, at)));
                }
                Command::Track(track) => {
                    self.track = track;
                    if track.is_some() {
                        asked.free = Some(true);
                    }
                }
                Command::Pace(pace) => asked.pace = Some(pace),
                Command::Hud(on) => asked.hud = Some(on),
                Command::Fov(deg) => asked.fov = Some(deg),
                Command::View(view) => asked.view = Some(view),
            }
        }
        if let (Some((seat, back, up)), Some(game)) = (self.track, game) {
            asked.tracked = behind_seat(game, seat, back, up);
        }
        if let Some((mut state, at)) = self.monkey {
            if clock >= at && self.until.is_none() {
                let pressable: Vec<&(String, (f64, f64), bool)> = note
                    .labels
                    .iter()
                    .filter(|l| l.2 && monkey_may_press(&l.0))
                    .collect();
                let what = if !pressable.is_empty() && random(&mut state) < 0.6 {
                    let pick = pressable[(random(&mut state) * pressable.len() as f64) as usize];
                    let (x, y) = pick.1;
                    self.pointer = Some((x, y));
                    self.clicking = Some(((x, y), true));
                    format!("press {}", pick.0)
                } else {
                    let keys = [
                        ("escape", KeyCode::Escape),
                        ("enter", KeyCode::Enter),
                        ("space", KeyCode::Space),
                        ("up", KeyCode::ArrowUp),
                        ("down", KeyCode::ArrowDown),
                        ("left", KeyCode::ArrowLeft),
                        ("right", KeyCode::ArrowRight),
                        ("tab", KeyCode::Tab),
                        ("q", KeyCode::KeyQ),
                        ("e", KeyCode::KeyE),
                        ("c", KeyCode::KeyC),
                        ("r", KeyCode::KeyR),
                    ];
                    let (name, key) = keys[(random(&mut state) * keys.len() as f64) as usize];
                    self.taps.push(key);
                    format!("key {name}")
                };
                self.event(seconds, "monkey", &what);
                self.monkey = Some((state, clock + 0.3 + random(&mut state) * 0.7));
            }
        }
        if let (Some((state, at)), Some(game)) = (&mut self.chaos, game) {
            if clock >= *at {
                let mut next = || {
                    // xorshift64*: the same hands for the same seed.
                    *state ^= *state >> 12;
                    *state ^= *state << 25;
                    *state ^= *state >> 27;
                    (state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
                };
                let mut wish = game.wish();
                let (angle, reach) = (next() * std::f64::consts::TAU, next().sqrt());
                wish.stick = sim::Vec2::new(angle.cos() * reach, angle.sin() * reach);
                wish.yaw += (next() - 0.5) * std::f64::consts::PI;
                wish.pitch = ((next() - 0.5) * 80f64).to_radians();
                let mut buttons = 0;
                for bit in [
                    InputFrame::SHOVE,
                    InputFrame::BRACE,
                    InputFrame::JUMP,
                    InputFrame::GRAB,
                ] {
                    if next() < 0.2 {
                        buttons |= bit;
                    }
                }
                wish.buttons = buttons;
                *at = clock + 0.5 + next() * 1.5;
            }
        }
        if let (Some(fight), Some(game), Some(me)) = (self.fight, game, me) {
            let seat = game.local_seat.max(0) as usize;
            let target = game
                .now
                .seats
                .iter()
                .enumerate()
                .filter(|(i, s)| *i != seat && s.body != PlayerBody::Out && s.piece == me.piece)
                .map(|(i, s)| {
                    // The seat chased keeps the chase until another is clearly nearer.
                    let off = (s.feet - me.feet).length();
                    (i, s, off, if i as i32 == fight.0 { off * 0.7 } else { off })
                })
                .min_by(|a, b| a.3.total_cmp(&b.3))
                .map(|(i, s, off, _)| (i, s, off));
            let mut wish = game.wish();
            match target {
                Some((index, them, distance)) => {
                    if index as i32 != fight.0 {
                        drop(wish);
                        let what = format!("seat {index}, {distance:.1} m off");
                        self.event(seconds, "chasing", &what);
                        wish = game.wish();
                    }
                    let way = sim::Faces::to_frame(me.up) * (them.feet - me.feet);
                    wish.yaw = way.z.atan2(way.x);
                    wish.pitch = 0.0;
                    let near = distance < 1.6;
                    wish.stick = sim::Vec2::new(0.0, if distance > 0.9 { -1.0 } else { 0.0 });
                    let mut pressed_at = fight.1;
                    if near && clock - pressed_at > 0.5 {
                        wish.buttons |= InputFrame::SHOVE;
                        pressed_at = clock;
                    } else if clock - pressed_at > 0.15 {
                        wish.buttons &= !InputFrame::SHOVE;
                    }
                    if them.feet.y - me.feet.y > 0.6 && distance < 4.0 {
                        wish.buttons |= InputFrame::JUMP;
                    } else {
                        wish.buttons &= !InputFrame::JUMP;
                    }
                    self.fight = Some((index as i32, pressed_at));
                }
                None => {
                    wish.stick = sim::Vec2::new(0.0, 0.0);
                    wish.buttons = 0;
                }
            }
        }
        if let Some(game) = game {
            let due = self.logged_at == f64::NEG_INFINITY
                || (self.every > 0.0 && seconds - self.logged_at >= self.every);
            if due && game.now.tick != self.last_tick {
                self.logged_at = seconds;
                let line = state_line(game, seconds, &note);
                self.write(&line);
            }
            self.last_tick = game.now.tick;
            self.watch(game, seconds);
            if self.quit_after.is_some_and(|q| seconds >= q) {
                self.event(seconds, "quit", "--quit-after reached");
                asked.quit = true;
            }
        }
        if let Some((at, _)) = self.over_at {
            if self.since(at) >= AFTER_OVER && !self.menu {
                asked.quit = true;
            }
        }
        if asked.quit {
            let summary = format!(
                "{} frames, {} slow (over {SLOW_FRAME_MS} ms)",
                self.frames, self.slow
            );
            self.event(seconds, "end", &summary);
        }
        asked
    }

    pub fn keyed(&self) -> bool {
        self.keyed
    }

    /// A frame saved for a `shot` (or `--grab`), or the reason it was not.
    pub fn shot_saved(&mut self, path: &str, failed: Option<String>) {
        let asked = self.shots.iter_mut().find(|s| s.0 == path && !s.2);
        let at = asked.as_ref().map_or(self.clock, |s| s.1);
        match failed {
            None => {
                if let Some(shot) = asked {
                    shot.2 = true;
                }
                self.event(at, "shot", path);
            }
            Some(why) => self.event(at, "shot failed", &format!("{path}: {why}")),
        }
    }

    /// The script's shots no frame was saved for, by the time the run ends.
    fn shots_unwritten(&mut self) {
        let written = self.shots.iter().filter(|s| s.2).count();
        let missing: Vec<_> = self.shots.iter().filter(|s| !s.2).cloned().collect();
        for (path, at, _) in &missing {
            self.event(
                *at,
                "shot failed",
                &format!("{path}: no frame drawn after it"),
            );
        }
        if !self.shots.is_empty() {
            let of = format!("{written} of {} written", self.shots.len());
            self.event(self.clock, "shots", &of);
        }
    }

    /// The window's input with the script's keys, pad and pointer put in; `None` if it has none.
    pub fn input(
        &self,
        base: &shoal_app::Input,
        size: (u32, u32),
        grab_asked: bool,
    ) -> Option<shoal_app::Input> {
        let keys = !self.held_keys.is_empty() || !self.taps.is_empty() || !self.typed.is_empty();
        let none = !self.on_pad && !self.unplugged && !keys && self.pointer.is_none();
        if none && !self.keyed {
            return None;
        }
        let mut input = base.clone();
        if self.keyed {
            // The owner's own mouse, moved while the script plays the seat, turned its look.
            input.mouse_delta = (0.0, 0.0);
        }
        if self.unplugged {
            input.lose_pad();
        }
        for key in &self.held_keys {
            input.inject_key(*key, self.taps.contains(key));
        }
        for key in &self.taps {
            input.inject_key(*key, true);
        }
        input.typed.push_str(&self.typed);
        if let Some((x, y)) = self.pointer {
            let at = (x * f64::from(size.0), y * f64::from(size.1));
            let held = self
                .clicking
                .filter(|c| c.1)
                .map(|(_, fresh)| (shoal_app::MouseButton::Left, fresh));
            input.inject_mouse(at, held);
        }
        if self.on_pad {
            // The match's or the menus' as the flow has it, whatever window has the focus.
            input.grabbed = grab_asked;
            input.inject_sticks(self.sticks[0], self.sticks[1]);
            for button in self.held_pad.iter().chain(&self.pad_taps) {
                input.inject_pad(*button, self.pad_taps.contains(button));
            }
        }
        Some(input)
    }

    fn watch(&mut self, game: &Shown, seconds: f64) {
        let seat = game.local_seat.max(0) as usize;
        if let Some(me) = game.now.seats.get(seat) {
            if self.body != Some(me.body) {
                if self.body.is_some() {
                    let what = format!(
                        "{:?} -> {:?} at piece {} feet ({:.1}, {:.1}, {:.1})",
                        self.body.unwrap_or_default(),
                        me.body,
                        me.piece,
                        me.feet.x,
                        me.feet.y,
                        me.feet.z
                    );
                    self.event(seconds, "body", &what);
                }
                self.body = Some(me.body);
            }
        }
        if game.now.eyes != self.eyes {
            if self.eyes != i32::MIN {
                let what = format!("seat {} -> seat {}", self.eyes, game.now.eyes);
                self.event(seconds, "eyes", &what);
            }
            self.eyes = game.now.eyes;
        }
        let feed: Vec<String> = game.now.feed.iter().map(|l| l.text.clone()).collect();
        let fresh: Vec<String> = feed
            .iter()
            .filter(|l| !self.feed.contains(l))
            .cloned()
            .collect();
        for line in fresh {
            self.event(seconds, "feed", &line);
        }
        self.feed = feed;
        if let Some(hud) = game.now.hud.as_deref() {
            if !hud.banner.is_empty() && hud.banner != self.banner {
                let banner = hud.banner.clone();
                self.event(seconds, "banner", &banner);
            }
            self.banner = hud.banner.clone();
            for chip in hud.chips.clone() {
                if !self.chips.contains(&chip) {
                    self.event(seconds, "chip", &chip);
                }
            }
            self.chips = hud.chips.clone();
            if hud.seats_left != self.left {
                self.left = hud.seats_left.clone();
                let left = self.left.clone();
                self.event(seconds, "seats", &left);
            }
        }
        let ending = &game.now.ending;
        if ending.won && !self.won_logged {
            self.won_logged = true;
            self.event(seconds, "won", "the seat played won; the match plays on");
        }
        if ending.over && self.over_at.is_none() {
            self.over_at = Some((self.run_clock.now(), self.clock));
            self.event(seconds, "over", "the match is over");
        }
        if let (Some(results), false) = (&ending.results, self.results_logged) {
            self.results_logged = true;
            let mut what = format!("{} | {}", results.title, results.fate);
            for row in results.rows.iter().take(4) {
                let _ = write!(what, " | {row:?}");
            }
            self.event(seconds, "results", &what);
        }
    }
}
