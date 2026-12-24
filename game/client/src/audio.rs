//! The match heard: planned on the match thread, mixed on the window's (ADR 0007).

use crate::match_loop::{MatchLoop, Seen, Wish};
use crate::view;
use drawing::cue_planner::{CuePlanner, RunningWater, WindingLift};
use drawing::fx_pieces;
use drawing::plumes::{self, Plume};
use drawing::room_sound::{Carried, Listening, RoomSound};
use drawing::sinking_fx::whole;
use drawing::sound_cue::SoundCue;
use glam::{Mat4, Vec3};
use shell::GameSettings;
use shoal_audio::{
    AudioEngine, Bus, Controller, EngineConfig, Listener, Mixer, MixerConfig, Space, Squeeze,
};
use sim::match_config::MatchConfig;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sim_event::SimEvent;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::flood_cell::CellKind;
use sim::snapshot_field::Snapshot;
use sim::ticks::Ticks;
use sound::acoustics::{self, Arrival};
use sound::ambience::Surroundings;
use sound::bonus::BonusAboard;
use sound::captions::{Caption, Captions};
use sound::film::Film;
use sound::kept::{self, Kept, Pour};
use sound::music::{Music, Tune};
use sound::readings::{self, Aboard, Sinking};
use sound::score::{self, Moment};
use sound::ui::UiEvent;
use sound::{Clips, CuePlayed, Ears, MatchSound, SoundKit};
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;

/// A minimised window drops the oldest rather than play a backlog.
pub const MAX_PENDING: usize = 256;

/// A freighter's thickest seconds pass Unity's 64 (ADR 0182).
pub const VOICES: usize = 96;

/// Seconds, so a dragged slider does not zip.
pub const VOLUME_RAMP: f32 = 0.05;

/// Linear gains 0..1, on the buses as the Unity game put them.
pub fn bus_volumes(settings: &GameSettings) -> [(Bus, f32); 5] {
    let effects = settings.effects.clamp(0.0, 1.0);
    [
        (Bus::Master, settings.master.clamp(0.0, 1.0)),
        (Bus::Music, settings.music.clamp(0.0, 1.0)),
        (Bus::Sfx, effects),
        (Bus::Ambience, effects),
        (Bus::Ui, effects),
    ]
}

pub fn kit_dir() -> PathBuf {
    crate::asset_path("audio")
}

/// What the match thread read off the newest step, for the frames until the next.
#[derive(Clone)]
struct Latest {
    tick: i32,
    snapshot: Arc<Snapshot>,
    pose: Arc<ShipPose>,
    /// A second before `pose`: her pace.
    before: Arc<ShipPose>,
    /// Each bonus on the piece of her it lies along.
    hums: Vec<(Aboard, i32)>,
    /// The finder's bonus, its piece, and its distance from the listening seat's feet.
    sought: Option<(Aboard, i32, f64)>,
    running: Vec<RunningWater>,
    /// The tick she was struck at.
    struck: Option<i32>,
    /// The tick she is to be, or was: the score's blow falls with it.
    hit: Option<i32>,
    /// The fires nearest the listener that burn: where, on which piece, how well (0 to 1).
    fires: Vec<(sim::Vec3, i32, f32)>,
    /// Her rooms straining: where, on which piece, how near each is to bursting (0 to 1).
    straining: Vec<(sim::Vec3, i32, f32)>,
    winding: Vec<WindingLift>,
}

/// Metres off a room bursting stuns the ears in full, those it fades over, and seconds it lasts.
const STUNS_WITHIN: f32 = 3.0;
const STUNS_FADES: f32 = 5.0;
const STUNNED_FOR: f32 = 2.6;
/// Seconds the blast itself is heard whole for, before they dull.
const STUNS_AFTER: f32 = 0.22;

/// A room burst beside the ears: how hard, 0 to 1, and the seconds since.
#[derive(Clone, Copy, Default)]
struct Stun {
    hard: f32,
    since: f32,
}

impl Stun {
    fn now(&self) -> f32 {
        let dulled = self.since - STUNS_AFTER;
        if dulled < 0.0 {
            return 0.0;
        }
        self.hard * (1.0 - dulled / STUNNED_FOR).max(0.0)
    }
}

fn straining(schedule: &SinkSchedule, pose: &ShipPose, tick: i32) -> Vec<(sim::Vec3, i32, f32)> {
    let strained = schedule.bursts().iter().filter(|burst| burst.strains(tick));
    strained
        .map(|burst| {
            let at = burst.opening.centre;
            let piece = if whole(pose) {
                0
            } else {
                fx_pieces::along(&pose.standing, schedule, at.x)
            };
            let lasts = (burst.at - burst.warned_at).max(1) as f32;
            (at, piece, (tick - burst.warned_at) as f32 / lasts)
        })
        .collect()
}

/// The fires told of each tick.
const FIRES_HEARD: usize = 3;
/// A fire burning under this share has been reached by the water.
const QUENCHED: f64 = 0.5;

#[derive(Default)]
struct Published {
    cues: Vec<SoundCue>,
    latest: Option<Latest>,
}

struct Shared {
    /// -1 for none (an observer, the free camera).
    listener_seat: AtomicI32,
    published: Mutex<Published>,
}

impl Shared {
    fn published(&self) -> std::sync::MutexGuard<'_, Published> {
        self.published.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Her poses of the last second: the schedule keeps fewer, and would make one anew each tick.
#[derive(Default)]
struct Past(VecDeque<(i32, Arc<ShipPose>)>);

impl Past {
    /// The schedule's pose a second before `tick`, whose own is `now`.
    fn second_before(
        &mut self,
        tick: i32,
        now: &Arc<ShipPose>,
        schedule: &SinkSchedule,
    ) -> Arc<ShipPose> {
        let wanted = (tick - Ticks::RATE).max(0);
        self.0.retain(|(kept, _)| (wanted..tick).contains(kept));
        self.0.push_back((tick, Arc::clone(now)));
        match self.0.iter().find(|(kept, _)| *kept == wanted) {
            Some((_, pose)) => Arc::clone(pose),
            None => schedule.pose_at(wanted),
        }
    }
}

/// The match thread's half (CuePlanner works from one thread only).
pub struct Hearing {
    past: Past,
    config: Arc<MatchConfig>,
    local_seat: i32,
    /// Made at the first step: on the window thread, asking for her schedule would bake her.
    planner: Option<CuePlanner>,
    /// Her furnaces' grates, and how each burned last tick; found at the first step.
    fires: Option<Vec<(sim::Vec3, f64)>>,
    shared: Arc<Shared>,
}

impl Hearing {
    /// The nearest fires that burn, and a cue for each the water has just reached.
    fn fires(
        &mut self,
        current: &Seen,
        schedule: &SinkSchedule,
        seat: i32,
        cues: &mut Vec<SoundCue>,
    ) -> Vec<(sim::Vec3, i32, f32)> {
        let layout = &self.config.ship;
        let fires = self.fires.get_or_insert_with(|| {
            let grates = drawing::furnaces::fires(layout);
            // Those out by the first step, at a cut or a seek, are not heard going out.
            grates.iter().map(|fire| (fire.grate, 0.0)).collect()
        });
        let pose = &current.pose;
        let ears = usize::try_from(seat)
            .ok()
            .and_then(|seat| current.seats.get(seat))
            .map_or(sim::Vec3::ZERO, |seat| seat.feet);
        let mut burning = Vec::new();
        for (grate, was) in fires.iter_mut() {
            let (on, piece) = if whole(pose) {
                (Arc::clone(pose), 0)
            } else {
                let piece = fx_pieces::along(&pose.standing, schedule, grate.x);
                (pose.of_piece(piece), piece)
            };
            let now = drawing::furnaces::burning(&on, *grate);
            if now < QUENCHED && *was >= QUENCHED {
                let mut quench =
                    SoundCue::new(drawing::sound_cue::CueKind::Quench, current.tick, -1);
                (quench.position, quench.positional, quench.piece) = (*grate, true, piece);
                cues.push(quench);
            }
            *was = now;
            if now > 0.0 {
                burning.push((*grate, piece, now as f32));
            }
        }
        burning.sort_by(|a, b| {
            let far = |at: &sim::Vec3| at.distance_squared_to(ears);
            far(&a.0).total_cmp(&far(&b.0))
        });
        burning.truncate(FIRES_HEARD);
        burning
    }

    /// `previous` and `current` are `MatchLoop::then` and `now`.
    pub fn on_tick(&mut self, previous: &Seen, current: &Seen, events: &[SimEvent]) {
        let schedule = self.config.schedule();
        let (config, local_seat) = (&self.config, self.local_seat);
        let planner = self.planner.get_or_insert_with(|| {
            CuePlanner::new(
                config,
                config.ship.platforms.len() as i32,
                Arc::clone(&schedule),
                local_seat,
            )
        });
        let seat = self.shared.listener_seat.load(Ordering::Relaxed);
        planner.listener_seat = seat;
        let mut cues = planner.plan(&previous.snapshot, &current.snapshot, events);
        let running = planner.running(&current.pose);
        let winding = planner.winding(&previous.pose, &current.pose);
        let fires = self.fires(current, &schedule, seat, &mut cues);
        let hit = schedule.hit_tick();

        let layout = &self.config.ship;
        let pose = &current.pose;
        let piece_of = |aboard: &Aboard| piece_along(&schedule, pose, aboard);
        let hums = readings::aboard(&current.snapshot, layout)
            .into_iter()
            .map(|aboard| (aboard, piece_of(&aboard)))
            .collect();
        let sought = readings::sought(&current.snapshot, layout, seat)
            .map(|(aboard, distance)| (aboard, piece_of(&aboard), distance));
        let before = self.past.second_before(current.tick, pose, &schedule);
        let latest = Latest {
            tick: current.tick,
            snapshot: Arc::clone(&current.snapshot),
            pose: Arc::clone(pose),
            before,
            hums,
            sought,
            running,
            struck: (hit >= 0 && current.tick >= hit).then_some(hit),
            hit: (hit >= 0).then_some(hit),
            fires,
            straining: straining(&schedule, pose, current.tick),
            winding,
        };

        let mut published = self.shared.published();
        published.cues.extend(cues);
        let over = published.cues.len().saturating_sub(MAX_PENDING);
        published.cues.drain(..over);
        published.latest = Some(latest);
    }
}

/// FxPieces.At.
fn piece_along(schedule: &SinkSchedule, pose: &ShipPose, aboard: &Aboard) -> i32 {
    if whole(pose) {
        0
    } else {
        fx_pieces::along(&pose.standing, schedule, aboard.at.x)
    }
}

enum Output {
    /// The sound card, or the silent backend with none.
    Engine(AudioEngine),
    /// The caller pulls the mixer.
    Offline(Controller),
}

impl Output {
    /// Opens the output anew if its device went.
    fn update(&mut self) {
        match self {
            Output::Engine(engine) => engine.update(),
            Output::Offline(ctl) => ctl.update(),
        }
    }

    fn ctl(&mut self) -> &mut Controller {
        match self {
            Output::Engine(engine) => engine,
            Output::Offline(ctl) => ctl,
        }
    }

    fn sample_rate(&self) -> u32 {
        match self {
            Output::Engine(engine) => engine.sample_rate(),
            Output::Offline(ctl) => ctl.sample_rate(),
        }
    }
}

#[derive(Clone)]
pub struct Loaded {
    kit: SoundKit,
    clips: Clips,
}

impl Loaded {
    fn read(rate: u32) -> Result<Loaded, String> {
        let started = std::time::Instant::now();
        let kit = SoundKit::load(kit_dir())?;
        let mut clips = Clips::new(&kit, rate);
        for failed in clips.preload() {
            log::warn!("audio: {failed}");
        }
        log::info!("audio: the kit decoded in {:?}", started.elapsed());
        Ok(Loaded { kit, clips })
    }
}

/// For a log line and the tests.
#[derive(Clone, Debug, Default)]
pub struct Heard {
    /// Taken from the match thread while the kit was in.
    pub cues: usize,
    pub sounded: usize,
    /// By C#'s names.
    pub kinds: BTreeMap<String, usize>,
    /// Sounds missing from the kit or that would not load, by name.
    pub missing: BTreeMap<String, usize>,
}

pub struct Audio {
    out: Output,
    loading: Option<JoinHandle<Result<Loaded, String>>>,
    loaded: Option<Loaded>,
    music: Music,
    /// The menu's sea and wind, while no match is heard.
    menu: Option<MatchSound>,
    pub game: Option<MatchAudio>,
    /// The window is not the one in front.
    behind: bool,
    /// Where the ears were last frame, and the way they faced.
    ears: (Vec3, Vec3),
    /// While a film is on, it alone is heard.
    film: Option<Film>,
    /// The settings have the music at none.
    musicless: bool,
}

impl Audio {
    /// The silent backend with no device or with `SHOAL_AUDIO=silent`; the kit loads on a thread.
    pub fn new(silent: bool) -> Audio {
        let config = EngineConfig {
            max_voices: VOICES,
            ..EngineConfig::default()
        };
        let engine = if silent {
            AudioEngine::silent(config)
        } else {
            AudioEngine::new(config)
        };
        log::info!("audio: {}", engine.backend());
        Audio::with_output(Output::Engine(engine))
    }

    /// No device: the caller pulls the mixer ([`Mixer::render`]).
    pub fn offline(sample_rate: u32) -> (Audio, Mixer) {
        let (ctl, mixer) = shoal_audio::mixer(MixerConfig {
            sample_rate,
            max_voices: VOICES,
            command_capacity: 1024,
        });
        (Audio::with_output(Output::Offline(ctl)), mixer)
    }

    fn with_output(out: Output) -> Self {
        let rate = out.sample_rate();
        #[cfg(not(test))]
        let read = Loaded::read;
        #[cfg(test)]
        let read = tests::read_once;
        let loading = std::thread::Builder::new()
            .name("audio load".into())
            .spawn(move || read(rate))
            .map_err(|why| log::warn!("audio: no thread to load the kit on: {why}"))
            .ok();
        Audio {
            out,
            loading,
            loaded: None,
            music: Music::new(),
            menu: None,
            game: None,
            behind: false,
            ears: (Vec3::ZERO, Vec3::NEG_Z),
            film: None,
            musicless: false,
        }
    }

    /// From here nothing is heard but [`Audio::film`] and [`Audio::film_score`].
    pub fn begin_film(&mut self) {
        self.hush();
        self.film = Some(Film::default());
    }

    /// An act of the kit's `music.film` over the one before; `None` cuts it dead.
    pub fn film_score(&mut self, act: Option<&str>) {
        if let Some(loaded) = &mut self.loaded {
            let (kit, clips) = (&loaded.kit, &mut loaded.clips);
            if let Err(why) = self.music.act(self.out.ctl(), clips, kit, act) {
                log::warn!("audio: the film's music {act:?}: {why}");
            }
        }
    }

    /// One of the kit's `film` sounds.
    pub fn film(&mut self, name: &str) {
        if let (Some(film), Some(loaded)) = (&mut self.film, &mut self.loaded) {
            let (kit, clips) = (&loaded.kit, &mut loaded.clips);
            if let Err(why) = film.play(self.out.ctl(), clips, kit, name) {
                log::warn!("audio: the film's {name}: {why}");
            }
        }
    }

    /// Over or skipped: what still sounds of it fades under the menu's.
    pub fn end_film(&mut self) {
        let Some(film) = self.film.take() else {
            return;
        };
        film.stop(self.out.ctl());
        if let Some(loaded) = &mut self.loaded {
            sound::film::let_go(&mut loaded.clips, &loaded.kit);
        }
    }

    /// Neither a match nor the menu.
    fn hush(&mut self) {
        self.end_match();
        let ctl = self.out.ctl();
        if let Some(mut menu) = self.menu.take() {
            menu.stop(ctl);
        }
        ctl.set_space(Space::OPEN, acoustics::SPACE_RAMP);
        self.music.leave_match(ctl);
    }

    /// `local_seat` is the player's own; -1 for a match watched, which follows the seat listened to.
    pub fn begin_match(&mut self, config: &Arc<MatchConfig>, local_seat: i32) {
        self.hush();
        self.game = Some(MatchAudio::new(config, local_seat));
    }

    /// Its beds, hums and cues fade; the menu's come back.
    pub fn end_match(&mut self) {
        if let Some(mut game) = self.game.take() {
            game.stop(self.out.ctl());
            let heard = &game.heard;
            log::info!(
                "audio: a match of {} cues, {} sounded: {:?}; missing {:?}",
                heard.cues,
                heard.sounded,
                heard.kinds,
                heard.missing
            );
        }
    }

    /// For `MatchLoop::hearing`.
    pub fn hearing(&self) -> Option<Hearing> {
        self.game.as_ref().map(MatchAudio::hearing)
    }

    pub fn set_volumes(&mut self, settings: &GameSettings) {
        self.musicless = settings.music <= 0.0;
        let muted = self.behind && settings.mute_in_background;
        let ctl = self.out.ctl();
        for (bus, gain) in bus_volumes(settings) {
            let gain = if muted && bus == Bus::Master {
                0.0
            } else {
                gain
            };
            ctl.set_bus_volume(bus, gain, VOLUME_RAMP);
        }
        self.listening(settings.night_sound, settings.mono);
    }

    /// As the settings' night mode and mono sound have it.
    pub fn listening(&mut self, night: bool, mono: bool) {
        let ctl = self.out.ctl();
        ctl.set_mono(mono);
        ctl.set_squeeze(night.then_some(Squeeze::NIGHT));
    }

    /// Behind another window it falls silent, where the settings say so, and comes back in front.
    pub fn window_in_front(&mut self, in_front: bool, settings: &GameSettings) {
        self.behind = !in_front;
        self.set_volumes(settings);
    }

    /// The Unity game's UiSounds.
    pub fn ui(&mut self, event: UiEvent) {
        if let Some(loaded) = &mut self.loaded {
            sound::ui::play(self.out.ctl(), &mut loaded.clips, &loaded.kit, event);
        }
    }

    /// Its kit is on the way still; one that failed is not.
    pub fn loads(&mut self) -> bool {
        !self.is_loaded() && self.loading.is_some()
    }

    pub fn is_loaded(&mut self) -> bool {
        if self.loading.as_ref().is_some_and(|t| t.is_finished()) {
            self.take_loaded();
        }
        self.loaded.is_some()
    }

    pub fn wait_loaded(&mut self) -> bool {
        self.take_loaded();
        self.loaded.is_some()
    }

    fn take_loaded(&mut self) {
        let Some(loading) = self.loading.take() else {
            return;
        };
        match loading.join() {
            Ok(Ok(mut loaded)) => {
                if self.film.is_none() {
                    sound::film::let_go(&mut loaded.clips, &loaded.kit);
                }
                self.loaded = Some(loaded);
            }
            Ok(Err(why)) => log::warn!("audio: no sound kit: {why}"),
            Err(_) => log::warn!("audio: the kit's loading panicked"),
        }
    }

    /// `piece`: each piece of her world matrix as drawn this frame; none in the menu.
    pub fn on_frame(
        &mut self,
        dt: f32,
        eye: Vec3,
        forward: Vec3,
        piece: Option<&dyn Fn(i32) -> Mat4>,
    ) {
        self.is_loaded();
        self.ears = (eye, forward.normalize_or(Vec3::NEG_Z));
        let ctl = self.out.ctl();
        ctl.set_listener(Listener {
            position: eye,
            forward: forward.normalize_or(Vec3::NEG_Z),
            up: Vec3::Y,
        });
        let Some(loaded) = &mut self.loaded else {
            // Until the kit is in, the match's cues are dropped.
            if let Some(game) = &self.game {
                game.shared.published().cues.clear();
            }
            self.out.update();
            return;
        };
        if self.film.is_some() {
            self.out.update();
            return;
        }
        let tune = match &self.game {
            None => Some(Tune::Menu),
            // The menu's piece plays on while a match is made.
            Some(game) => game.begun().then_some(Tune::Match),
        };
        if let Some(tune) = tune {
            self.music.play(ctl, &mut loaded.clips, &loaded.kit, tune);
        }
        match (&mut self.game, piece) {
            (Some(game), Some(piece)) => {
                game.musicless = self.musicless;
                game.on_frame(ctl, loaded, dt, eye, piece);
                if std::mem::take(&mut game.sought_back) {
                    self.music.leave_match(ctl);
                }
                let score = &mut self.music.score;
                let (kit, clips) = (&loaded.kit, &mut loaded.clips);
                for (moment, within) in game.moments.drain(..) {
                    score.moment(ctl, clips, kit, moment, within);
                }
                score.update(ctl, clips, kit, dt, game.tension);
                score.dull(ctl, game.dulled);
            }
            (Some(_), None) => {}
            (None, _) => {
                let (kit, clips) = (&loaded.kit, &mut loaded.clips);
                let menu = self.menu.get_or_insert_with(|| {
                    let ears = Ears {
                        listener_seat: None,
                        local_seat: None,
                    };
                    MatchSound::start(ctl, clips, kit, false, ears, 1)
                });
                let around = Surroundings {
                    above_sea: eye.y - readings::EYE_HEIGHT as f32,
                    ..Surroundings::default()
                };
                menu.update(
                    ctl,
                    clips,
                    kit,
                    dt,
                    sound::Heard {
                        surroundings: around,
                        aboard: &[],
                        sought: None,
                        kept: Kept::default(),
                    },
                );
            }
        }
        self.out.update();
    }

    fn heard(&self) -> Heard {
        self.game
            .as_ref()
            .map(|g| g.heard.clone())
            .unwrap_or_default()
    }

    /// Her gulls that cried this frame, each where it flies in the world; heard the next.
    pub fn gulls(&mut self, cried: &[Vec3]) {
        if let Some(game) = &mut self.game {
            game.cries.extend_from_slice(cried);
        }
    }

    /// The match's sounds of the last seconds in words, each by its side of the ears now.
    pub fn captions(&self) -> Vec<Caption> {
        self.game
            .as_ref()
            .map_or(Vec::new(), |g| g.captions.shown(self.ears.0, self.ears.1))
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.end_match();
        let ctl = self.out.ctl();
        if let Some(menu) = &mut self.menu {
            menu.stop(ctl);
        }
        if let Some(loaded) = &self.loaded {
            self.music.stop(ctl, &loaded.kit);
        }
    }
}

/// The match's mix on the window thread.
pub struct MatchAudio {
    config: Arc<MatchConfig>,
    /// The first in a match watched.
    local_seat: i32,
    watched: bool,
    /// Match seconds a second heard.
    pub pace: f32,
    /// The music is off, so the match's end rings as an effect.
    musicless: bool,
    shared: Arc<Shared>,
    sound: Option<MatchSound>,
    /// Made on a thread of its own; until then every sound comes straight.
    rooms: Arc<OnceLock<RoomSound>>,
    space: Space,
    engines: Vec<Engine>,
    /// [`score::tension`], 0 outside a live match.
    tension: f32,
    turns: Turns,
    sought_back: bool,
    /// Hz the listener's ears are dulled to, under water or by a blast.
    dulled: Option<f32>,
    /// Moments the score is to mark, each with the seconds until its blow.
    moments: Vec<(Moment, f32)>,
    /// Her space: where her alarm bell hangs.
    bell: Vec3,
    funnels: Vec<Plume>,
    read_tick: i32,
    sinking: Sinking,
    captions: Captions,
    cries: Vec<Vec3>,
    stun: Stun,
    pub heard: Heard,
}

impl MatchAudio {
    fn new(config: &Arc<MatchConfig>, local_seat: i32) -> MatchAudio {
        let watched = local_seat < 0;
        let local_seat = local_seat.max(0);
        MatchAudio {
            config: Arc::clone(config),
            local_seat,
            watched,
            pace: 1.0,
            musicless: false,
            shared: Arc::new(Shared {
                listener_seat: AtomicI32::new(local_seat),
                published: Mutex::new(Published::default()),
            }),
            sound: None,
            rooms: rooms_of(config),
            space: Space::OPEN,
            engines: engines_of(&config.ship),
            tension: 0.0,
            turns: Turns::default(),
            sought_back: false,
            dulled: None,
            moments: Vec::new(),
            bell: bell_of(&config.ship),
            funnels: plumes::plumes(&config.ship),
            read_tick: -1,
            sinking: Sinking::default(),
            captions: Captions::default(),
            cries: Vec::new(),
            stun: Stun::default(),
            heard: Heard::default(),
        }
    }

    /// For `MatchLoop::hearing` before the match ticks; one per match.
    fn hearing(&self) -> Hearing {
        Hearing {
            past: Past::default(),
            config: Arc::clone(&self.config),
            local_seat: self.local_seat,
            planner: None,
            fires: None,
            shared: Arc::clone(&self.shared),
        }
    }

    /// Its own sounds in the head, its room and water heard; `None` for the free camera.
    pub fn set_listener_seat(&self, seat: Option<usize>) {
        let seat = seat.map_or(-1, |s| s as i32);
        self.shared.listener_seat.store(seat, Ordering::Relaxed);
    }

    /// The match has stepped, so there is something to hear of it.
    fn begun(&self) -> bool {
        self.shared.published().latest.is_some()
    }

    fn stop(&mut self, ctl: &mut Controller) {
        if let Some(sound) = &mut self.sound {
            sound.stop(ctl);
        }
    }

    fn on_frame(
        &mut self,
        ctl: &mut Controller,
        loaded: &mut Loaded,
        dt: f32,
        eye: Vec3,
        piece: &dyn Fn(i32) -> Mat4,
    ) {
        self.captions.pass(dt);
        let (cues, latest) = {
            let mut published = self.shared.published();
            (
                std::mem::take(&mut published.cues),
                published.latest.clone(),
            )
        };
        let (kit, clips) = (&loaded.kit, &mut loaded.clips);
        let (config, local_seat) = (&self.config, self.local_seat);
        let sound = self.sound.get_or_insert_with(|| {
            let ears = Ears {
                listener_seat: None,
                local_seat: usize::try_from(local_seat).ok(),
            };
            MatchSound::start(ctl, clips, kit, true, ears, config.match_seed as u64)
        });
        let seat = self.shared.listener_seat.load(Ordering::Relaxed);
        let on = latest.as_ref().map_or(0, |latest| {
            readings::eye_piece(&latest.snapshot, seat, &latest.pose)
        });
        let ears = piece(on).inverse().transform_point3(eye);
        let rooms = Arc::clone(&self.rooms);
        let listening = rooms
            .get()
            .zip(latest.as_ref())
            .map(|(rooms, latest)| rooms.listen(&latest.pose, ears));
        let arriving = Arriving {
            listening: listening.as_ref(),
            on,
            eye,
            piece,
        };
        for cue in &cues {
            self.heard.cues += 1;
            *self.heard.kinds.entry(cue.kind.name().into()).or_default() += 1;
            let Some(mut mapped) = readings::cue_of(cue, Vec3::ZERO) else {
                *self
                    .heard
                    .missing
                    .entry(cue.kind.name().into())
                    .or_default() += 1;
                continue;
            };
            if let Some(ends) = Moment::of(mapped.kind).filter(|_| !self.musicless) {
                self.heard.sounded += 1;
                self.moments.push((ends, 0.0));
                continue;
            }
            if cue.positional {
                let heard = arriving.hear(mapped.kind, glam_of(cue.position), cue.piece);
                let source = piece(cue.piece).transform_point3(glam_of(cue.position));
                self.captions.hear(mapped.kind, source, eye, heard.gain);
                if mapped.kind == sound::CueKind::Burst {
                    let off = (source.distance(eye) - STUNS_WITHIN).max(0.0);
                    let hard = heard.gain.min(1.0) * (-off / STUNS_FADES).exp();
                    if hard > self.stun.now() {
                        self.stun = Stun { hard, since: 0.0 };
                    }
                }
                mapped.at = heard.at;
                mapped.gain *= heard.gain;
                mapped.hz = heard.hz;
            }
            match sound.play_cue(ctl, clips, kit, &mapped) {
                CuePlayed::Sounded(_) => self.heard.sounded += 1,
                CuePlayed::Silent => {}
                CuePlayed::Missing(name) => *self.heard.missing.entry(name).or_default() += 1,
            }
        }
        // The open air's: under a deck they come as faint as the sky does.
        let open = listening.as_ref().map_or(1.0, |listening| {
            1.0 - acoustics::shelter(listening.outside())
        });
        for at in self.cries.drain(..) {
            let cry = sound::Cue {
                kind: sound::CueKind::Gull,
                seat: None,
                at,
                positional: true,
                gain: 0.25 + 0.75 * open,
                on: sound::Ground::Wood,
                heavy: false,
                hz: None,
            };
            *self.heard.kinds.entry("Gull".into()).or_default() += 1;
            if let CuePlayed::Missing(name) = sound.play_cue(ctl, clips, kit, &cry) {
                *self.heard.missing.entry(name).or_default() += 1;
            }
        }

        let mut surroundings = Surroundings {
            above_sea: eye.y - readings::EYE_HEIGHT as f32,
            ..Surroundings::default()
        };
        let mut aboard = Vec::new();
        let mut sought = None;
        let mut pours = Vec::new();
        let mut kept = Kept::default();
        if let Some(latest) = &latest {
            let piece_pose = latest.pose.of_piece(on);
            let at = sim_of(eye);
            if latest.tick != self.read_tick {
                self.read_tick = latest.tick;
                let in_ship = readings::in_ship(&piece_pose, at);
                self.sinking = readings::read_sinking(&latest.pose, &latest.before, on, in_ship);
            }
            let under = readings::ears_under(&piece_pose, at);
            let shelter = listening
                .as_ref()
                .map_or(0.0, |listening| acoustics::shelter(listening.outside()));
            surroundings = readings::surroundings(eye.y as f64, under, shelter, self.sinking);
            let space = match listening.as_ref().and_then(Listening::room) {
                _ if under => acoustics::UNDER,
                Some(room) => {
                    let water = listening
                        .as_ref()
                        .map_or(0.0, |listening| listening.water(&piece_pose, ears));
                    acoustics::space_of(&room, water)
                }
                None => acoustics::ON_DECK,
            };
            if differs(self.space, space) {
                self.space = space;
                ctl.set_space(space, acoustics::SPACE_RAMP);
            }
            aboard = latest
                .hums
                .iter()
                .map(|(bonus, on)| {
                    let heard = arriving.hear(sound::CueKind::Hum, glam_of(bonus.at), *on);
                    BonusAboard {
                        spot: bonus.spot,
                        heard,
                        away: eye.distance(heard.at),
                    }
                })
                .collect();
            sought = latest.sought.map(|(bonus, on, distance)| {
                (piece(on).transform_point3(glam_of(bonus.at)), distance)
            });
            pours.extend(latest.running.iter().map(|water| Pour {
                opening: water.opening,
                heard: arriving.hear(sound::CueKind::Pour, glam_of(water.at), water.piece),
                flow: water.flow as f32,
            }));
            kept::loudest_first(&mut pours, eye);
            kept.engine = engine_heard(&self.engines, &latest.pose, &arriving);
            kept.alarm = latest.struck.map(|struck| {
                let since = (latest.tick - struck) as f32 / Ticks::RATE as f32;
                (arriving.hear(sound::CueKind::Horn, self.bell, on), since)
            });
            let loudest = |a: &Arrival, b: &Arrival| {
                let far = |heard: &Arrival| eye.distance(heard.at) / heard.gain;
                far(a).total_cmp(&far(b))
            };
            kept.fire = latest
                .fires
                .iter()
                .map(|(at, piece, burns)| {
                    let heard = arriving.hear(sound::CueKind::Quench, glam_of(*at), *piece);
                    (heard, *burns)
                })
                .min_by(|(a, _), (b, _)| loudest(a, b));
            if whole(&latest.pose) {
                let pose = &latest.pose;
                let down = |plume: &Plume| {
                    let fallen = pose.falls.iter().chain(&pose.felled);
                    let mut fallen = fallen.map(|fall| &fall.fitting.name);
                    plume
                        .funnel
                        .as_ref()
                        .is_some_and(|name| fallen.any(|f| f == name))
                };
                kept.funnel = self
                    .funnels
                    .iter()
                    .filter(|plume| !down(plume))
                    .map(|plume| arriving.hear(sound::CueKind::Horn, plume.mouth, 0))
                    .min_by(loudest);
            }
            kept.seams = latest
                .straining
                .iter()
                .map(|(at, piece, near)| {
                    let heard = arriving.hear(sound::CueKind::Strain, glam_of(*at), *piece);
                    (heard, *near)
                })
                .min_by(|(a, _), (b, _)| loudest(a, b));
            kept.lift = latest
                .winding
                .iter()
                .map(|lift| {
                    let heard = arriving.hear(sound::CueKind::Gate, glam_of(lift.at), lift.piece);
                    (heard, lift.pace as f32)
                })
                .min_by(|(a, _), (b, _)| loudest(a, b));
            kept.body = readings::body(
                &latest.snapshot,
                seat,
                &self.config.rules,
                self.config.bonus_rules.as_ref(),
                under,
            );
            let sinking = latest.struck.is_some();
            let heat = sound.heat();
            let stakes =
                readings::stakes(&latest.snapshot, sinking, &surroundings, heat, kept.body);
            self.tension = stakes.map_or(0.0, |stakes| score::tension(&stakes));
            self.sought_back |= latest.tick + Ticks::RATE < self.turns.last.tick;
            if let Some(stakes) = stakes {
                let own = if self.watched { seat } else { local_seat };
                let now = Standing {
                    tick: latest.tick,
                    hit: latest.hit,
                    left: stakes.left,
                    seat: own,
                    out: readings::is_out(&latest.snapshot, own),
                };
                let lead = kit.music.moments.struck.blow;
                self.moments.extend(self.turns.of(now, lead, self.pace));
            }
        }
        surroundings.stunned = self.stun.now();
        self.stun.since += dt;
        let beds = sound.update(
            ctl,
            clips,
            kit,
            dt,
            sound::Heard {
                surroundings,
                aboard: &aboard,
                sought,
                kept: Kept {
                    pours: &pours,
                    ..kept
                },
            },
        );
        self.dulled = beds.dulled();
    }
}

/// Where the match stands, as the score's moments are told from it.
#[derive(Clone, Copy, Default)]
struct Standing {
    tick: i32,
    /// The tick of the ice.
    hit: Option<i32>,
    left: usize,
    /// The seat whose going out is marked, and whether it has.
    seat: i32,
    out: bool,
}

/// What the score has marked of the match, so that each moment is told once.
#[derive(Default)]
struct Turns {
    last: Standing,
    struck: bool,
}

impl Turns {
    /// A moment is one lived through: a replay sought past it is not told of it.
    fn of(&mut self, now: Standing, lead: f32, pace: f32) -> Option<(Moment, f32)> {
        let last = std::mem::replace(&mut self.last, now);
        let lived = (0..=Ticks::RATE).contains(&(now.tick - last.tick));
        if let Some(hit) = now.hit {
            let within = (hit - now.tick) as f32 / (Ticks::RATE as f32 * pace);
            if !self.struck && within <= lead {
                self.struck = true;
                // A frame or two late is still with the blow.
                return (within > -0.3).then_some((Moment::Struck, within));
            }
            self.struck &= now.tick >= last.tick || within <= lead;
        }
        if !lived {
            return None;
        }
        if last.left > 2 && now.left == 2 {
            return Some((Moment::TwoLeft, 0.0));
        }
        let went = now.out && !last.out && now.seat == last.seat;
        (went && now.left > 2).then_some((Moment::Out, 0.0))
    }
}

/// `ShipPose::lit`: driven by her generators.
const MAINS: u8 = 2;

struct Engine {
    cell: usize,
    /// Her space.
    at: Vec3,
    floor: sim::Vec3,
}

/// Metres of water over its floor that drown an engine.
const DROWNS: f64 = 1.0;

/// Her engine rooms, or where none is named one, her largest machinery space.
fn engines_of(ship: &ShipLayout) -> Vec<Engine> {
    let Some(structure) = &ship.structure else {
        return Vec::new();
    };
    let machinery = |named: bool| {
        structure
            .cells
            .iter()
            .enumerate()
            .filter(move |(_, cell)| {
                cell.kind == CellKind::Machinery && (!named || cell.name.contains("engine"))
            })
            .map(|(at, cell)| {
                let size = cell.high - cell.low;
                (size.x * size.y * size.z, at, cell)
            })
    };
    let mut found: Vec<_> = machinery(true).collect();
    if found.is_empty() {
        found.extend(machinery(false).max_by(|a, b| a.0.total_cmp(&b.0)));
    }
    found
        .into_iter()
        .map(|(_, cell, of)| {
            let middle = (of.low + of.high) * 0.5;
            let floor = sim::Vec3::new(middle.x, of.low.y, middle.z);
            Engine {
                cell,
                at: glam_of(floor) + Vec3::Y * 1.5,
                floor,
            }
        })
        .collect()
}

/// Her wheelhouse, or over the middle of her highest deck.
fn bell_of(ship: &ShipLayout) -> Vec3 {
    let over = |area: sim::rect2::Rect2, floor: f64| {
        let middle = area.get_center();
        Vec3::new(middle.x as f32, floor as f32 + 2.0, middle.y as f32)
    };
    let wheelhouse = ship.rooms.iter().find(|room| room.name == "wheelhouse");
    if let Some(room) = wheelhouse {
        return over(room.area, room.floor_height);
    }
    ship.platforms
        .iter()
        .max_by(|a, b| a.height.total_cmp(&b.height))
        .map_or(Vec3::ZERO, |deck| over(deck.area, deck.height))
}

fn rooms_of(config: &Arc<MatchConfig>) -> Arc<OnceLock<RoomSound>> {
    let rooms = Arc::new(OnceLock::new());
    let (made, ship) = (Arc::clone(&rooms), Arc::clone(&config.ship));
    let spawned = std::thread::Builder::new()
        .name("her rooms' sound".into())
        .spawn(move || {
            let _ = made.set(RoomSound::new(&ship));
        });
    if let Err(why) = spawned {
        log::warn!("audio: no thread for her rooms' sound: {why}");
    }
    rooms
}

/// Enough to be heard: a room's water creeps up without a command a frame.
fn differs(a: Space, b: Space) -> bool {
    let far = |a: f32, b: f32| (a - b).abs() > 0.03 * a.abs().max(b.abs());
    far(a.level, b.level)
        || far(a.decay, b.decay)
        || far(a.damping_hz, b.damping_hz)
        || far(a.reach, b.reach)
        || far(a.size, b.size)
}

struct Arriving<'a> {
    listening: Option<&'a Listening<'a>>,
    /// The ears' piece of her.
    on: i32,
    eye: Vec3,
    piece: &'a dyn Fn(i32) -> Mat4,
}

impl Arriving<'_> {
    /// `at` in the space of `piece`; from another piece of her, over open water, it comes straight.
    fn hear(&self, kind: sound::CueKind, at: Vec3, piece: i32) -> Arrival {
        let source = (self.piece)(piece).transform_point3(at);
        let carried = match self.listening {
            Some(listening) if piece == self.on => listening.hear(at),
            _ => Carried::Straight,
        };
        let on = (self.piece)(self.on);
        acoustics::arrive(kind, carried, self.eye, source, |p| on.transform_point3(p))
    }
}

/// The engine heard loudest, and whether it still turns; none once she has parted.
fn engine_heard(
    engines: &[Engine],
    pose: &ShipPose,
    arriving: &Arriving,
) -> Option<(Arrival, bool)> {
    if !whole(pose) {
        return None;
    }
    engines
        .iter()
        .map(|engine| {
            let level = pose.levels.get(engine.cell).copied();
            let dry = level.is_none_or(|level| level - pose.world_height(engine.floor) < DROWNS);
            let lit = pose
                .lit
                .get(engine.cell)
                .is_none_or(|&power| power == MAINS);
            let heard = arriving.hear(sound::CueKind::Creak, engine.at, 0);
            (heard, dry && lit)
        })
        .min_by(|(a, _), (b, _)| {
            let far = |heard: &Arrival| arriving.eye.distance(heard.at) / heard.gain;
            far(a).total_cmp(&far(b))
        })
}

/// A match of bots as one seat hears it, with no device and as fast as it steps.
pub struct Recorded {
    audio: Audio,
    mixer: Mixer,
    game: MatchLoop,
    seat: usize,
    /// Her space: the ears stood here, not at the seat's eyes.
    pub stood: Option<Vec3>,
    /// Her gulls by day, on the match's clock (the window's are on the sea's).
    wheels: Vec<drawing::gulls::Wheel>,
    buffer: Vec<f32>,
}

impl Recorded {
    pub fn new(config: &Arc<MatchConfig>, seat: usize, rate: u32) -> Result<Recorded, String> {
        let (mut audio, mixer) = Audio::offline(rate);
        if !audio.wait_loaded() {
            return Err("the sound kit does not load".to_owned());
        }
        audio.begin_match(config, seat as i32);
        let runner = bots::bots_only(config, None);
        let wish = Arc::new(Mutex::new(Wish::default()));
        let mut game = MatchLoop::of(runner, seat as i32, wish, None);
        game.hearing = audio.hearing();
        if let Some(heard) = &audio.game {
            heard.set_listener_seat(Some(seat));
            while heard.rooms.get().is_none() {
                std::thread::yield_now();
            }
        }
        let frames = (f64::from(rate) * Ticks::SECONDS_PER_TICK) as usize;
        Ok(Recorded {
            audio,
            mixer,
            game,
            seat,
            stood: None,
            wheels: drawing::gulls::wheeling(
                &config.ship,
                crate::dressing::waterline(&config.ship),
            ),
            buffer: vec![0.0; frames * 2],
        })
    }

    pub fn listening(&mut self, night: bool, mono: bool) {
        self.audio.listening(night, mono);
    }

    /// Only the cues and kept sounds named are heard, `music` the score and `beds` the sea and wind.
    pub fn only(&mut self, names: &[&str]) {
        if let Some(loaded) = &mut self.audio.loaded {
            loaded.kit.only(names);
        }
        if !names.contains(&"beds") {
            let ctl = self.audio.out.ctl();
            ctl.set_bus_volume(Bus::Ambience, 0.0, 0.0);
        }
    }

    /// The next tick's sound, interleaved stereo; None once the match is over.
    pub fn tick(&mut self) -> Option<&[f32]> {
        if self.game.done() {
            return None;
        }
        self.game.step();
        let (then, now) = (&self.game.then, &self.game.now);
        let facing = now.seats[self.seat].facing;
        let camera = view::eye(then, now, self.seat, facing, 0.0, view::EYE_HEIGHT, 1.0);
        let piece = |p: i32| {
            let (at, turn) = view::place(then, now, p, 1.0);
            view::matrix(at, turn)
        };
        let seconds = now.tick as f32 * Ticks::SECONDS_PER_TICK as f32;
        let before = seconds - Ticks::SECONDS_PER_TICK as f32;
        let cried: Vec<Vec3> = self
            .wheels
            .iter()
            .filter_map(|wheel| wheel.cries(before, seconds, 0.0))
            .collect();
        self.audio.gulls(&cried);
        self.audio.on_frame(
            Ticks::SECONDS_PER_TICK as f32,
            self.stood
                .map_or(camera.position, |at| piece(0).transform_point3(at)),
            camera.forward(),
            Some(&piece),
        );
        self.mixer.render(&mut self.buffer);
        Some(&self.buffer)
    }

    /// The room the ears are in as the mixer has it.
    pub fn space(&self) -> Space {
        self.audio.game.as_ref().map_or(Space::OPEN, |g| g.space)
    }

    pub fn heard(&self) -> Heard {
        self.audio.heard()
    }

    pub fn captions(&self) -> Vec<Caption> {
        self.audio.captions()
    }

    /// Her engine's pace and her steam, each 0 to 1, and how many pours are kept sounding.
    pub fn kept(&self) -> (f32, f32, usize) {
        let sound = self.audio.game.as_ref().and_then(|g| g.sound.as_ref());
        sound.map_or((0.0, 0.0, 0), |s| {
            (s.kept.spin(), s.kept.steam(), s.kept.pours_kept())
        })
    }

    /// How tense the match is, and how far in each of the score's layers is.
    pub fn score(&self) -> (f32, &[f32]) {
        let tension = self.audio.game.as_ref().map_or(0.0, |g| g.tension);
        (tension, self.audio.music.score.levels())
    }

    pub fn moment(&self) -> Option<Moment> {
        self.audio.music.score.sounding()
    }

    pub fn voices(&self) -> usize {
        self.mixer.active_voices()
    }
}

fn glam_of(v: sim::Vec3) -> Vec3 {
    Vec3::new(v.x as f32, v.y as f32, v.z as f32)
}

fn sim_of(v: Vec3) -> sim::Vec3 {
    sim::Vec3::new(v.x as f64, v.y as f64, v.z as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::match_args::{MatchArgs, RunMatch};

    const RATE: u32 = 48_000;

    /// A kit decoded is some 200 MB, twice that while it is read, and the tests run side by side.
    pub fn read_once(rate: u32) -> Result<Loaded, String> {
        static READ: Mutex<Vec<(u32, Loaded)>> = Mutex::new(Vec::new());
        let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, loaded)) = read.iter().find(|(at, _)| *at == rate) {
            return Ok(loaded.clone());
        }
        let loaded = Loaded::read(rate)?;
        read.push((rate, loaded.clone()));
        Ok(loaded)
    }

    /// Her sinking on the fast clock.
    fn trawler() -> Arc<MatchConfig> {
        let args = MatchArgs::parse(&[
            "--ship=trawler".to_owned(),
            "--seed=1701".to_owned(),
            "--seats=8".to_owned(),
            "--fast".to_owned(),
            format!("--data={}", bots::data_root()),
        ]);
        let mut problems = Vec::new();
        RunMatch::chosen_config(&args, &mut problems)
            .unwrap_or_else(|| panic!("no match: {}", problems.join("; ")))
    }

    fn bots_match(config: &Arc<MatchConfig>) -> MatchLoop {
        let runner = bots::bots_only(config, None);
        MatchLoop::of(runner, 0, Arc::new(Mutex::new(Wish::default())), None)
    }

    #[test]
    fn a_bot_match_on_the_trawler_is_heard_and_every_sound_is_in_the_kit() {
        let config = trawler();
        let mut match_heard = Recorded::new(&config, 0, RATE).expect("the kit loads");
        let mut loudest = 0.0f32;
        let mut most_voices = 0;
        let mut ticks = 0;
        let mut captioned = std::collections::BTreeSet::new();
        let (mut clipped, mut samples) = (0usize, 0usize);
        while ticks < 120 * Ticks::RATE {
            let Some(tick) = match_heard.tick() else {
                break;
            };
            loudest = tick.iter().fold(loudest, |m, s| m.max(s.abs()));
            clipped += tick.iter().filter(|s| s.abs() >= 0.999).count();
            samples += tick.len();
            most_voices = most_voices.max(match_heard.voices());
            captioned.extend(match_heard.captions().iter().map(|c| c.words));
            ticks += 1;
        }
        assert!(captioned.contains("Footsteps"), "{captioned:?}");
        assert!(
            captioned.len() > 3,
            "a match's sounds are told: {captioned:?}"
        );

        let heard = &match_heard.heard();
        let told = format!("{heard:?}");
        let clipped = clipped as f64 / samples.max(1) as f64;
        eprintln!(
            "tick {ticks}: {told}; {most_voices} voices at most, peak {loudest}, {:.3}% clipped",
            clipped * 100.0
        );
        assert!(heard.missing.is_empty(), "no sound missing: {told}");
        assert!(heard.cues > 100, "a match is heard: {told}");
        assert!(
            heard.sounded * 10 >= heard.cues * 9,
            "nearly every cue sounds: {told}"
        );
        for kind in ["Footstep", "Grunt", "Creak", "Holed"] {
            assert!(heard.kinds.contains_key(kind), "{kind}: {told}");
        }
        assert!(most_voices > 4, "cues over the beds: {most_voices}");
        assert!(loudest > 0.01 && loudest.is_finite(), "heard: {loudest}");
        assert!(
            loudest <= shoal_audio::LIMIT_CEILING && clipped == 0.0,
            "the master limiter holds the mix under full scale: {loudest}"
        );
    }

    #[test]
    fn the_settings_volumes_reach_the_buses() {
        let settings = GameSettings {
            master: 0.5,
            music: 0.25,
            effects: 0.75,
            ..GameSettings::default()
        };
        let volumes = bus_volumes(&settings);
        assert_eq!(
            volumes,
            [
                (Bus::Master, 0.5),
                (Bus::Music, 0.25),
                (Bus::Sfx, 0.75),
                (Bus::Ambience, 0.75),
                (Bus::Ui, 0.75),
            ]
        );
        let loud = GameSettings {
            master: 7.0,
            music: -1.0,
            ..GameSettings::default()
        };
        assert_eq!(bus_volumes(&loud)[0], (Bus::Master, 1.0));
        assert_eq!(bus_volumes(&loud)[1], (Bus::Music, 0.0));
    }

    #[test]
    fn the_master_volume_at_nothing_silences_the_match() {
        let config = trawler();
        let (mut audio, mut mixer) = Audio::offline(RATE);
        assert!(audio.wait_loaded());
        audio.begin_match(&config, 0);
        let mut game = bots_match(&config);
        game.hearing = audio.hearing();
        let per_tick = (RATE as f64 * Ticks::SECONDS_PER_TICK) as usize;
        let mut buffer = vec![0.0f32; per_tick * 2];
        let mut frame = |audio: &mut Audio, game: &mut MatchLoop, mixer: &mut Mixer| {
            game.step();
            let (then, now) = (&game.then, &game.now);
            let camera = view::eye(
                then,
                now,
                0,
                now.seats[0].facing,
                0.0,
                view::EYE_HEIGHT,
                1.0,
            );
            let piece = |p: i32| {
                let (at, turn) = view::place(then, now, p, 1.0);
                view::matrix(at, turn)
            };
            let dt = Ticks::SECONDS_PER_TICK as f32;
            audio.on_frame(dt, camera.position, camera.forward(), Some(&piece));
            mixer.render(&mut buffer);
            buffer.iter().fold(0.0f32, |m, s| m.max(s.abs()))
        };
        let mut heard = 0.0f32;
        for _ in 0..30 {
            heard = heard.max(frame(&mut audio, &mut game, &mut mixer));
        }
        assert!(heard > 0.001, "heard at the settings' volumes: {heard}");
        audio.set_volumes(&GameSettings {
            master: 0.0,
            ..GameSettings::default()
        });
        frame(&mut audio, &mut game, &mut mixer);
        frame(&mut audio, &mut game, &mut mixer);
        for _ in 0..10 {
            assert_eq!(frame(&mut audio, &mut game, &mut mixer), 0.0);
        }

        let settings = GameSettings::default();
        audio.set_volumes(&settings);
        let mut loudest = |audio: &mut Audio, frames: usize| {
            let heard = (0..frames).map(|_| frame(audio, &mut game, &mut mixer));
            heard.fold(0.0f32, f32::max)
        };
        assert!(
            loudest(&mut audio, 10) > 0.001,
            "back at the settings' volumes"
        );
        audio.window_in_front(false, &settings);
        loudest(&mut audio, 2);
        assert_eq!(loudest(&mut audio, 10), 0.0, "silent behind another window");
        audio.window_in_front(true, &settings);
        assert!(loudest(&mut audio, 10) > 0.001, "and back in front");
        let playing_on = GameSettings {
            mute_in_background: false,
            ..GameSettings::default()
        };
        audio.window_in_front(false, &playing_on);
        loudest(&mut audio, 2);
        assert!(loudest(&mut audio, 10) > 0.001, "heard behind, where asked");
    }

    #[test]
    fn cues_wait_for_the_window_and_a_backlog_is_dropped() {
        let config = trawler();
        let (mut audio, _mixer) = Audio::offline(RATE);
        audio.begin_match(&config, 0);
        let mut game = bots_match(&config);
        game.hearing = audio.hearing();
        for _ in 0..30 * 20 {
            game.step();
        }
        let shared = Arc::clone(&audio.game.as_ref().unwrap().shared);
        let pending = shared.published().cues.len();
        assert!(pending > 0 && pending <= MAX_PENDING, "{pending}");
        assert_eq!(
            shared.published().latest.as_ref().map(|l| l.tick),
            Some(game.now.tick)
        );
        audio.wait_loaded();
        audio.on_frame(
            0.016,
            Vec3::new(0.0, 5.0, 0.0),
            Vec3::X,
            Some(&|_| Mat4::IDENTITY),
        );
        assert!(shared.published().cues.is_empty(), "taken");
        assert_eq!(audio.heard().cues, pending);
    }

    #[test]
    fn the_listening_seat_is_the_planners() {
        let config = trawler();
        let (mut whole, _mixer) = Audio::offline(RATE);
        whole.begin_match(&config, 2);
        let audio = whole.game.as_ref().unwrap();
        assert_eq!(audio.shared.listener_seat.load(Ordering::Relaxed), 2);
        audio.set_listener_seat(None);
        let mut hearing = audio.hearing();
        let game = bots_match(&config);
        hearing.on_tick(&game.then, &game.now, &[]);
        assert_eq!(hearing.planner.as_ref().unwrap().listener_seat, -1);
        audio.set_listener_seat(Some(5));
        hearing.on_tick(&game.then, &game.now, &[]);
        assert_eq!(hearing.planner.as_ref().unwrap().listener_seat, 5);
    }

    /// The loudest heard.
    fn menu_frames(audio: &mut Audio, mixer: &mut Mixer, frames: usize) -> f32 {
        let mut buffer = vec![0.0f32; (RATE / 60) as usize * 2];
        let mut loudest = 0.0f32;
        for _ in 0..frames {
            audio.on_frame(1.0 / 60.0, Vec3::new(0.0, 12.0, 0.0), Vec3::NEG_Z, None);
            mixer.render(&mut buffer);
            loudest = buffer.iter().fold(loudest, |m, s| m.max(s.abs()));
        }
        loudest
    }

    /// Kept from its own tick or, after a jump, made: the schedule's pose a second before.
    #[test]
    fn her_pose_a_second_before_is_the_schedules_and_made_once() {
        let schedule = trawler().schedule();
        let told = |pose: &ShipPose| (pose.sink, pose.trim_deg, pose.heel_deg, pose.levels.clone());
        let mut past = Past::default();
        let mut kept = BTreeMap::new();
        for tick in (0..80).chain(3000..3080).chain(40..60) {
            let now = schedule.pose_at(tick);
            kept.insert(tick, Arc::clone(&now));
            let before = past.second_before(tick, &now, &schedule);
            let wanted = (tick - Ticks::RATE).max(0);
            assert_eq!(told(&before), told(&schedule.posed(wanted)), "at {tick}");
            if tick >= 30 && !kept.contains_key(&3000) {
                assert!(Arc::ptr_eq(&before, &kept[&wanted]), "made anew at {tick}");
            }
        }
        assert!(past.0.len() <= Ticks::RATE as usize + 1);
    }

    /// The menu's tune carries on after a match, never started over.
    #[test]
    fn the_menu_is_heard_and_gives_way_to_the_match() {
        let (mut audio, mut mixer) = Audio::offline(RATE);
        assert!(audio.wait_loaded());
        assert!(
            menu_frames(&mut audio, &mut mixer, 120) > 0.001,
            "the menu heard"
        );
        assert_eq!(audio.music.current(), Some(Tune::Menu));
        assert!(audio.menu.is_some(), "its sea and wind");
        let voices = mixer.active_voices();
        assert!(voices >= 3, "a tune and two beds: {voices}");

        let config = trawler();
        audio.begin_match(&config, 0);
        assert!(audio.menu.is_none(), "the menu's beds go with a match");
        let frame = |audio: &mut Audio| {
            audio.on_frame(0.016, Vec3::Y, Vec3::NEG_Z, Some(&|_| Mat4::IDENTITY));
        };
        frame(&mut audio);
        let loading = audio.music.current();
        assert_eq!(loading, Some(Tune::Menu), "until the match steps");
        let mut game = bots_match(&config);
        game.hearing = audio.hearing();
        game.step();
        frame(&mut audio);
        assert_eq!(audio.music.current(), Some(Tune::Match));

        // The match won, its layers are gone; the next one has them again.
        audio.game.as_mut().unwrap().moments = vec![(Moment::Won, 0.0)];
        frame(&mut audio);
        mixer.render(&mut vec![0.0; RATE as usize]);
        frame(&mut audio);
        assert!(audio.music.score.levels().is_empty());
        audio.begin_match(&config, 0);
        game.hearing = audio.hearing();
        game.step();
        frame(&mut audio);
        assert!(!audio.music.score.levels().is_empty());
        assert_eq!(audio.music.score.sounding(), None);

        audio.end_match();
        menu_frames(&mut audio, &mut mixer, 2);
        assert_eq!(audio.music.current(), Some(Tune::Menu));
        assert!(audio.menu.is_some(), "back with the menu");
    }

    #[test]
    fn each_moment_is_told_once_and_only_as_it_is_lived() {
        let mut turns = Turns::default();
        let mut at =
            |tick: i32, left: usize, out: bool| turns.of(standing(tick, left, out), 0.6, 1.0);
        assert_eq!(at(10, 8, false), None);
        assert_eq!(at(20, 8, false), None);
        let (moment, within) = at(282, 8, false).expect("ahead of the ice");
        assert_eq!(moment, Moment::Struck);
        assert!((within - 0.6).abs() < 1e-6);
        assert_eq!(at(300, 8, false), None, "once");
        assert_eq!(at(320, 5, true), Some((Moment::Out, 0.0)));
        assert_eq!(at(330, 2, true), Some((Moment::TwoLeft, 0.0)));
        assert_eq!(at(340, 2, true), None);
        // Sought back to before the ice, then past everything.
        assert_eq!(at(100, 8, false), None);
        assert_eq!(at(9_000, 2, true), None);
    }

    /// Struck at tick 300.
    fn standing(tick: i32, left: usize, out: bool) -> Standing {
        Standing {
            tick,
            hit: Some(300),
            left,
            seat: 0,
            out,
        }
    }

    #[test]
    fn a_replay_run_fast_asks_for_the_ice_as_long_before_it_is_heard() {
        let mut turns = Turns::default();
        assert_eq!(turns.of(standing(200, 8, false), 0.6, 4.0), None);
        let (moment, within) = turns
            .of(standing(228, 8, false), 0.6, 4.0)
            .expect("the ice");
        assert_eq!(moment, Moment::Struck);
        assert!((within - 0.6).abs() < 1e-6, "{within}");
        let slowed = turns.of(standing(230, 8, false), 0.6, 1.0);
        assert_eq!(slowed, None);
        assert_eq!(turns.of(standing(290, 8, false), 0.6, 1.0), None, "once");
    }

    #[test]
    fn a_match_watched_marks_the_watched_seats_going_out_not_a_change_of_eyes() {
        let mut turns = Turns::default();
        let mut watch = |tick: i32, seat: i32, out: bool| {
            let now = Standing {
                seat,
                ..standing(tick, 5, out)
            };
            turns.of(now, 0.6, 1.0)
        };
        assert_eq!(watch(400, 5, false), None);
        assert_eq!(watch(410, 3, true), None, "eyes on a seat long out");
        assert_eq!(watch(420, 5, false), None);
        assert_eq!(watch(430, 5, true), Some((Moment::Out, 0.0)));

        let config = trawler();
        let watched = MatchAudio::new(&config, -1);
        assert!(watched.watched && watched.local_seat == 0);
        assert!(!MatchAudio::new(&config, 2).watched);
    }

    #[test]
    fn the_match_won_is_heard_with_the_music_off() {
        let config = trawler();
        let ends = |music: f32| {
            let (mut audio, mut mixer) = Audio::offline(RATE);
            assert!(audio.wait_loaded());
            audio.set_volumes(&GameSettings {
                music,
                ..GameSettings::default()
            });
            audio.begin_match(&config, 0);
            let mut game = bots_match(&config);
            game.hearing = audio.hearing();
            game.step();
            let won = SoundCue::new(drawing::sound_cue::CueKind::WinSting, 1, -1);
            let shared = Arc::clone(&audio.game.as_ref().unwrap().shared);
            shared.published().cues = vec![won];
            audio.on_frame(0.016, Vec3::Y, Vec3::NEG_Z, Some(&|_| Mat4::IDENTITY));
            mixer.render(&mut vec![0.0; 256]);
            assert_eq!(audio.heard().sounded, 1);
            audio.music.score.sounding()
        };
        assert_eq!(ends(0.8), Some(Moment::Won));
        assert_eq!(ends(0.0), None, "an effect of its own");
    }

    /// Its track and its act, and neither the menu's tune nor its sea; skipped, both are back.
    #[test]
    fn a_film_alone_is_heard_and_the_menu_after_it() {
        let (mut audio, mut mixer) = Audio::offline(RATE);
        audio.begin_film();
        assert!(audio.wait_loaded());
        menu_frames(&mut audio, &mut mixer, 2);
        assert_eq!((audio.music.current(), mixer.active_voices()), (None, 0));
        let (track, act) = {
            let kit = &audio.loaded.as_ref().unwrap().kit;
            let track = kit.film.keys().next().unwrap().clone();
            (track, kit.music.film.keys().next().unwrap().clone())
        };
        audio.film_score(Some(&act));
        audio.film(&track);
        menu_frames(&mut audio, &mut mixer, 2);
        assert_eq!((audio.music.current(), mixer.active_voices()), (None, 2));
        audio.end_film();
        menu_frames(&mut audio, &mut mixer, 180);
        assert_eq!(audio.music.current(), Some(Tune::Menu));
        assert!(audio.menu.is_some());
        audio.film(&track);
        let before = mixer.active_voices();
        menu_frames(&mut audio, &mut mixer, 1);
        assert_eq!(mixer.active_voices(), before, "no film, no track of it");
    }

    #[test]
    fn a_control_pressed_or_pointed_at_is_heard() {
        let (mut audio, mut mixer) = Audio::offline(RATE);
        assert!(audio.wait_loaded());
        audio.set_volumes(&GameSettings {
            music: 0.0,
            ..GameSettings::default()
        });
        let before = mixer.active_voices();
        audio.ui(UiEvent::Pressed);
        audio.ui(UiEvent::Selected);
        let mut buffer = vec![0.0f32; 256];
        mixer.render(&mut buffer);
        assert_eq!(mixer.active_voices(), before + 2);
    }
}
