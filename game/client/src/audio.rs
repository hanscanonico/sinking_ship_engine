//! The match as heard (the Unity game's MatchAudio): every step the match takes, `drawing`'s
//! CuePlanner turns the two snapshots and the step's events into cues; each frame they play
//! through `game/sound` on Shoal's mixer — in the head for the seat whose ears the view is in,
//! from where they happen for everyone and everything else —, each bonus aboard hums where it
//! lies, the finder pings from the one nearest the listening seat, and under them the sea,
//! the wind, the rush and the lap follow the ears (AmbienceMix), with the match's tune.
//!
//! Two halves for the two threads (ADR 0007):
//!
//! - [`Hearing`], on the match thread: owns the CuePlanner (it asks her `SinkSchedule`, which
//!   answers one thread at a time — the match thread's), plans each step, and reads what
//!   needs the schedule (each bonus's piece of her, her pose a second ago). It publishes
//!   under a mutex held only to append and swap.
//! - [`MatchAudio`], on the window thread: the match's mix. Each frame it takes what was
//!   published, places each positional cue by its piece's world matrix and moves the
//!   listener, the beds, the hums and the ping.
//!
//! Around them [`Audio`], one for the process on the window thread: the output (not `Send`,
//! opened anew if its device goes), the kit decoded once on a thread of its own as the game
//! starts, the tune across the menu and the match, the menu's sea and wind, and the menus'
//! sounds. Reads snapshots, events and poses only (D5): nothing here reaches the sim.

use crate::match_loop::Seen;
use drawing::cue_planner::CuePlanner;
use drawing::fx_pieces;
use drawing::sinking_fx::whole;
use drawing::sound_cue::SoundCue;
use glam::{Mat4, Vec3};
use shell::GameSettings;
use shoal_audio::{AudioEngine, Bus, Controller, EngineConfig, Listener};
#[cfg(test)]
use shoal_audio::{Mixer, MixerConfig};
use sim::match_config::MatchConfig;
use sim::room_index::RoomIndex;
use sim::ship_pose::ShipPose;
use sim::sim_event::SimEvent;
use sim::sink_schedule::SinkSchedule;
use sim::snapshot_field::Snapshot;
use sim::ticks::Ticks;
use sound::ambience::Surroundings;
use sound::bonus::BonusAboard;
use sound::music::{Music, Tune};
use sound::readings::{self, Aboard, Sinking};
use sound::ui::UiEvent;
use sound::{Clips, CuePlayed, Ears, MatchSound, SoundKit};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// Cues kept for the window at most: a window that stops taking them (minimised) drops the
/// oldest rather than playing a backlog.
pub const MAX_PENDING: usize = 256;

/// Voices at once: Unity's 32 placed and 8 in the head, the four beds, the hums and the ping.
pub const VOICES: usize = 64;

/// How long a volume takes to move to a new setting, seconds: a slider dragged does not zip.
pub const VOLUME_RAMP: f32 = 0.05;

/// The settings' volumes as Shoal's buses take them (the Unity game's: the master on the
/// listener, the music on the tune, the effects on every cue, bed and hum, and the UI's
/// sounds): linear gains, each 0…1.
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

/// `assets/audio` ([`crate::asset_path`]).
pub fn kit_dir() -> PathBuf {
    crate::asset_path("audio")
}

/// What the match thread read off the newest step, for the frames until the next.
#[derive(Clone)]
struct Latest {
    tick: i32,
    snapshot: Arc<Snapshot>,
    /// Her pose at the tick, and a second before (her pace).
    pose: Arc<ShipPose>,
    before: Arc<ShipPose>,
    /// Each bonus aboard, on the piece of her it lies along.
    hums: Vec<(Aboard, i32)>,
    /// The bonus the finder seeks, its piece, and how far it is from the listening seat's feet.
    sought: Option<(Aboard, i32, f64)>,
}

#[derive(Default)]
struct Published {
    cues: Vec<SoundCue>,
    latest: Option<Latest>,
}

struct Shared {
    /// The seat whose ears the view is in; -1 for none (an observer, the free camera).
    listener_seat: AtomicI32,
    published: Mutex<Published>,
}

impl Shared {
    fn published(&self) -> std::sync::MutexGuard<'_, Published> {
        self.published.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The match thread's half: plans each step's cues (CuePlanner, from one thread only).
pub struct Hearing {
    config: Arc<MatchConfig>,
    local_seat: i32,
    /// Made at the first step, once the match has built her schedule (never on the window
    /// thread, where asking for it would bake her sinking).
    planner: Option<CuePlanner>,
    shared: Arc<Shared>,
}

impl Hearing {
    /// After each step of the match, on its thread: the snapshots either side of the step
    /// (`MatchLoop::then` and `now`) and the events it raised.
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
        let cues = planner.plan(&previous.snapshot, &current.snapshot, events);

        let layout = &self.config.ship;
        let pose = &current.pose;
        let piece_of = |aboard: &Aboard| piece_along(&schedule, pose, aboard);
        let hums = readings::aboard(&current.snapshot, layout)
            .into_iter()
            .map(|aboard| (aboard, piece_of(&aboard)))
            .collect();
        let sought = readings::sought(&current.snapshot, layout, seat)
            .map(|(aboard, distance)| (aboard, piece_of(&aboard), distance));
        let before = schedule.pose_at((current.tick - Ticks::RATE).max(0));
        let latest = Latest {
            tick: current.tick,
            snapshot: Arc::clone(&current.snapshot),
            pose: Arc::clone(pose),
            before,
            hums,
            sought,
        };

        let mut published = self.shared.published();
        published.cues.extend(cues);
        let over = published.cues.len().saturating_sub(MAX_PENDING);
        published.cues.drain(..over);
        published.latest = Some(latest);
    }
}

/// The piece of her a ship point lies along (FxPieces.At): her whole while she is whole.
fn piece_along(schedule: &SinkSchedule, pose: &ShipPose, aboard: &Aboard) -> i32 {
    if whole(pose) {
        0
    } else {
        fx_pieces::along(&pose.standing, schedule, aboard.at.x)
    }
}

/// Where the mix goes.
enum Output {
    /// The sound card, or the silent backend with none (`AudioEngine::new`).
    Engine(AudioEngine),
    /// A controller whose mixer a test pulls.
    #[cfg(test)]
    Offline(Controller),
}

impl Output {
    /// Opens the output anew if its device went; its controller's update.
    fn update(&mut self) {
        match self {
            Output::Engine(engine) => engine.update(),
            #[cfg(test)]
            Output::Offline(ctl) => ctl.update(),
        }
    }

    fn ctl(&mut self) -> &mut Controller {
        match self {
            Output::Engine(engine) => engine,
            #[cfg(test)]
            Output::Offline(ctl) => ctl,
        }
    }

    fn sample_rate(&self) -> u32 {
        match self {
            Output::Engine(engine) => engine.sample_rate(),
            #[cfg(test)]
            Output::Offline(ctl) => ctl.sample_rate(),
        }
    }
}

/// The kit and its sounds, decoded.
pub struct Loaded {
    kit: SoundKit,
    clips: Clips,
}

/// What has been heard, for a log line and the tests.
#[derive(Clone, Debug, Default)]
pub struct Heard {
    /// Cues taken from the match thread while the kit was in.
    pub cues: usize,
    /// Of those, the ones a voice sounds.
    pub sounded: usize,
    /// Per kind (C#'s names), the cues taken.
    pub kinds: BTreeMap<String, usize>,
    /// The sounds a cue asked for that the kit does not have or that would not load, by name.
    pub missing: BTreeMap<String, usize>,
}

/// The game heard, from its start to its end: the output, the kit, the tune, the menu's beds
/// and sounds, and the match heard while there is one.
pub struct Audio {
    out: Output,
    loading: Option<JoinHandle<Result<Loaded, String>>>,
    loaded: Option<Loaded>,
    music: Music,
    /// The menu's sea and wind, while no match is heard.
    menu: Option<MatchSound>,
    /// The match heard, from the moment it is begun.
    pub game: Option<MatchAudio>,
}

impl Audio {
    /// The game heard on the default output device (the silent backend with none, or with
    /// `SHOAL_AUDIO=silent`), the kit loading from `assets/audio` on a thread of its own.
    pub fn new() -> Audio {
        let engine = AudioEngine::new(EngineConfig {
            max_voices: VOICES,
            ..EngineConfig::default()
        });
        log::info!("audio: {}", engine.backend());
        Audio::with_output(Output::Engine(engine), kit_dir())
    }

    /// The game heard into a mixer the caller pulls ([`Mixer::render`]): no device.
    #[cfg(test)]
    pub fn offline(sample_rate: u32) -> (Audio, Mixer) {
        let (ctl, mixer) = shoal_audio::mixer(MixerConfig {
            sample_rate,
            max_voices: VOICES,
            command_capacity: 1024,
        });
        (Audio::with_output(Output::Offline(ctl), kit_dir()), mixer)
    }

    fn with_output(out: Output, dir: PathBuf) -> Self {
        let rate = out.sample_rate();
        let loading = std::thread::Builder::new()
            .name("audio load".into())
            .spawn(move || {
                let started = std::time::Instant::now();
                let kit = SoundKit::load(&dir)?;
                let mut clips = Clips::new(&kit, rate);
                for failed in clips.preload_effects(&kit) {
                    log::warn!("audio: {failed}");
                }
                for tune in [&kit.music.menu, &kit.music.r#match] {
                    if let Err(why) = clips.load(tune) {
                        log::warn!("audio: {why}");
                    }
                }
                log::info!("audio: the kit decoded in {:?}", started.elapsed());
                Ok(Loaded { kit, clips })
            })
            .map_err(|why| log::warn!("audio: no thread to load the kit on: {why}"))
            .ok();
        Audio {
            out,
            loading,
            loaded: None,
            music: Music::new(),
            menu: None,
            game: None,
        }
    }

    /// A match heard from now on (its seat `local_seat`: the match it wins rings the bell),
    /// over the one before; the menu's beds go.
    pub fn begin_match(&mut self, config: &Arc<MatchConfig>, local_seat: i32) {
        self.end_match();
        let ctl = self.out.ctl();
        if let Some(menu) = &mut self.menu {
            menu.stop(ctl);
        }
        self.menu = None;
        self.game = Some(MatchAudio::new(config, local_seat));
    }

    /// The match heard no more: its beds, hums and cues fade; the menu's come back.
    pub fn end_match(&mut self) {
        if let Some(mut game) = self.game.take() {
            game.stop(self.out.ctl());
        }
    }

    /// The match's thread's half, for `MatchLoop::hearing`; none with no match begun.
    pub fn hearing(&self) -> Option<Hearing> {
        self.game.as_ref().map(MatchAudio::hearing)
    }

    /// The settings' volumes on the mix ([`bus_volumes`]), moved to over [`VOLUME_RAMP`].
    pub fn set_volumes(&mut self, settings: &GameSettings) {
        let ctl = self.out.ctl();
        for (bus, gain) in bus_volumes(settings) {
            ctl.set_bus_volume(bus, gain, VOLUME_RAMP);
        }
    }

    /// A control of the menus pointed at or pressed (the Unity game's UiSounds).
    pub fn ui(&mut self, event: UiEvent) {
        if let Some(loaded) = &mut self.loaded {
            sound::ui::play(self.out.ctl(), &mut loaded.clips, &loaded.kit, event);
        }
    }

    /// Whether the kit has loaded, taking it in if it just has.
    pub fn is_loaded(&mut self) -> bool {
        if self.loading.as_ref().is_some_and(|t| t.is_finished()) {
            self.take_loaded();
        }
        self.loaded.is_some()
    }

    /// Waits for the kit (tests).
    #[cfg(test)]
    pub fn wait_loaded(&mut self) -> bool {
        self.take_loaded();
        self.loaded.is_some()
    }

    fn take_loaded(&mut self) {
        let Some(loading) = self.loading.take() else {
            return;
        };
        match loading.join() {
            Ok(Ok(loaded)) => self.loaded = Some(loaded),
            Ok(Err(why)) => log::warn!("audio: no sound kit: {why}"),
            Err(_) => log::warn!("audio: the kit's loading panicked"),
        }
    }

    /// Each frame on the window thread, `dt` seconds after the last: the ears at `eye` looking
    /// along `forward` (the camera's). With a match shown, `piece` the world matrix of each
    /// piece of her as drawn this frame (`view::matrix(view::place(then, now, piece, alpha))`);
    /// with none, the menu's tune and its sea and wind round the eye.
    pub fn on_frame(
        &mut self,
        dt: f32,
        eye: Vec3,
        forward: Vec3,
        piece: Option<&dyn Fn(i32) -> Mat4>,
    ) {
        self.is_loaded();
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
        let tune = if self.game.is_some() {
            Tune::Match
        } else {
            Tune::Menu
        };
        self.music.play(ctl, &mut loaded.clips, &loaded.kit, tune);
        match (&mut self.game, piece) {
            (Some(game), Some(piece)) => game.on_frame(ctl, loaded, dt, eye, piece),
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
                menu.update(ctl, clips, kit, dt, around, &[], None);
            }
        }
        self.out.update();
    }

    /// The match heard, if one is (tests).
    #[cfg(test)]
    fn heard(&self) -> Heard {
        self.game
            .as_ref()
            .map(|g| g.heard.clone())
            .unwrap_or_default()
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

/// The match's mix on the window thread: its beds, hums and ping, and the cues the match
/// thread published.
pub struct MatchAudio {
    config: Arc<MatchConfig>,
    local_seat: i32,
    shared: Arc<Shared>,
    sound: Option<MatchSound>,
    rooms: RoomIndex,
    read_tick: i32,
    sinking: Sinking,
    /// What has been heard so far.
    pub heard: Heard,
}

impl MatchAudio {
    fn new(config: &Arc<MatchConfig>, local_seat: i32) -> MatchAudio {
        MatchAudio {
            config: Arc::clone(config),
            local_seat,
            shared: Arc::new(Shared {
                listener_seat: AtomicI32::new(local_seat),
                published: Mutex::new(Published::default()),
            }),
            sound: None,
            rooms: RoomIndex::new(Arc::clone(&config.ship)),
            read_tick: -1,
            sinking: Sinking::default(),
            heard: Heard::default(),
        }
    }

    /// The match thread's half, to hand to `MatchLoop::hearing` before the match starts
    /// ticking. One per match.
    fn hearing(&self) -> Hearing {
        Hearing {
            config: Arc::clone(&self.config),
            local_seat: self.local_seat,
            planner: None,
            shared: Arc::clone(&self.shared),
        }
    }

    /// The seat whose ears the view is in (its own sounds are in the head, its room and its
    /// water are heard); `None` for the free camera or an observer.
    pub fn set_listener_seat(&self, seat: Option<usize>) {
        let seat = seat.map_or(-1, |s| s as i32);
        self.shared.listener_seat.store(seat, Ordering::Relaxed);
    }

    fn stop(&mut self, ctl: &mut Controller) {
        if let Some(sound) = &mut self.sound {
            sound.stop(ctl);
        }
    }

    /// A frame of the match heard, the kit in.
    fn on_frame(
        &mut self,
        ctl: &mut Controller,
        loaded: &mut Loaded,
        dt: f32,
        eye: Vec3,
        piece: &dyn Fn(i32) -> Mat4,
    ) {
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
        for cue in &cues {
            self.heard.cues += 1;
            *self.heard.kinds.entry(cue.kind.name().into()).or_default() += 1;
            let world = if cue.positional {
                piece(cue.piece).transform_point3(glam_of(cue.position))
            } else {
                Vec3::ZERO
            };
            let Some(mapped) = readings::cue_of(cue, world) else {
                *self
                    .heard
                    .missing
                    .entry(cue.kind.name().into())
                    .or_default() += 1;
                continue;
            };
            match sound.play_cue(ctl, clips, kit, &mapped) {
                CuePlayed::Sounded(_) => self.heard.sounded += 1,
                CuePlayed::Silent => {}
                CuePlayed::Missing(name) => *self.heard.missing.entry(name).or_default() += 1,
            }
        }

        let seat = self.shared.listener_seat.load(Ordering::Relaxed);
        let mut surroundings = Surroundings {
            above_sea: eye.y - readings::EYE_HEIGHT as f32,
            ..Surroundings::default()
        };
        let mut aboard = Vec::new();
        let mut sought = None;
        if let Some(latest) = &latest {
            let on = readings::eye_piece(&latest.snapshot, seat, &latest.pose);
            let piece_pose = latest.pose.of_piece(on);
            let ears = sim_of(eye);
            if latest.tick != self.read_tick {
                self.read_tick = latest.tick;
                let in_ship = readings::in_ship(&piece_pose, ears);
                self.sinking = readings::read_sinking(&latest.pose, &latest.before, on, in_ship);
            }
            let under = readings::ears_under(&piece_pose, ears);
            let step = self.config.rules.step_height;
            let enclosed = readings::enclosed(&self.rooms, &latest.snapshot, seat, step);
            surroundings = readings::surroundings(eye.y as f64, under, enclosed, self.sinking);
            let place = |at: sim::Vec3, on: i32| piece(on).transform_point3(glam_of(at));
            aboard = latest
                .hums
                .iter()
                .map(|(bonus, on)| BonusAboard {
                    spot: bonus.spot,
                    at: place(bonus.at, *on),
                })
                .collect();
            sought = latest
                .sought
                .map(|(bonus, on, distance)| (place(bonus.at, on), distance));
        }
        sound.update(ctl, clips, kit, dt, surroundings, &aboard, sought);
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
    use crate::match_loop::{MatchLoop, Wish};
    use crate::view;
    use sim::match_args::{MatchArgs, RunMatch};

    const RATE: u32 = 48_000;

    /// The trawler's match as `bots::config("trawler", 1701, 8)` makes it, her sinking on the
    /// fast clock.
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

    /// A match of bots at every seat, stepped as the match thread steps it.
    fn bots_match(config: &Arc<MatchConfig>) -> MatchLoop {
        let runner = bots::bots_only(config, None);
        MatchLoop::of(runner, 0, Arc::new(Mutex::new(Wish::default())), None)
    }

    #[test]
    fn a_bot_match_on_the_trawler_is_heard_and_every_sound_is_in_the_kit() {
        let config = trawler();
        let (mut audio, mut mixer) = Audio::offline(RATE);
        assert!(audio.wait_loaded(), "the kit loads");
        audio.begin_match(&config, 0);
        let mut game = bots_match(&config);
        game.hearing = audio.hearing();
        audio.game.as_ref().unwrap().set_listener_seat(Some(0));
        let per_tick = (RATE as f64 * Ticks::SECONDS_PER_TICK) as usize;
        let mut buffer = vec![0.0f32; per_tick * 2];
        let mut loudest = 0.0f32;
        let mut most_voices = 0;
        let (mut clipped, mut samples) = (0usize, 0usize);
        while !game.runner.is_over() && game.runner.tick() < 120 * Ticks::RATE {
            game.step();
            let (then, now) = (&game.then, &game.now);
            let camera = view::eye(then, now, 0, now.seats[0].facing, 0.0, 1.0);
            let piece = |p: i32| {
                let (at, turn) = view::place(then, now, p, 1.0);
                view::matrix(at, turn)
            };
            audio.on_frame(
                Ticks::SECONDS_PER_TICK as f32,
                camera.position,
                camera.forward(),
                Some(&piece),
            );
            mixer.render(&mut buffer);
            most_voices = most_voices.max(mixer.active_voices());
            loudest = buffer.iter().fold(loudest, |m, s| m.max(s.abs()));
            clipped += buffer.iter().filter(|s| s.abs() >= 0.999).count();
            samples += buffer.len();
        }

        let heard = &audio.heard();
        let told = format!("{heard:?}");
        let clipped = clipped as f64 / samples.max(1) as f64;
        eprintln!(
            "tick {}: {told}; {most_voices} voices at most, peak {loudest}, {:.3}% clipped",
            game.now.tick,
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

    /// The match heard, then the master turned down to nothing: silence.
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
            let camera = view::eye(then, now, 0, now.seats[0].facing, 0.0, 1.0);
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

    /// Frames of the menu: what is heard, at its loudest.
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

    /// The menu has its tune and its sea and wind, the match its own, and the menu's come back
    /// once the match is left; the same tune carries on, never started over.
    #[test]
    fn the_menu_is_heard_and_gives_way_to_the_match() {
        let (mut audio, mut mixer) = Audio::offline(RATE);
        assert!(audio.wait_loaded());
        assert!(
            menu_frames(&mut audio, &mut mixer, 120) > 0.001,
            "the menu heard"
        );
        let kit = &audio.loaded.as_ref().unwrap().kit;
        let (menu_tune, match_tune) = (kit.music.menu.clone(), kit.music.r#match.clone());
        assert_eq!(audio.music.current(), Some(menu_tune.as_str()));
        assert!(audio.menu.is_some(), "its sea and wind");
        let voices = mixer.active_voices();
        assert!(voices >= 3, "a tune and two beds: {voices}");

        audio.begin_match(&trawler(), 0);
        assert!(audio.menu.is_none(), "the menu's beds go with a match");
        audio.on_frame(0.016, Vec3::Y, Vec3::NEG_Z, Some(&|_| Mat4::IDENTITY));
        assert_eq!(audio.music.current(), Some(match_tune.as_str()));

        audio.end_match();
        menu_frames(&mut audio, &mut mixer, 2);
        assert_eq!(audio.music.current(), Some(menu_tune.as_str()));
        assert!(audio.menu.is_some(), "back with the menu");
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
